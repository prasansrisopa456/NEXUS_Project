// What `trace.nx` needs beside the runtime, which knows what trace a task
// is in: the spans, their numbers, and the queue of those that have ended.
#define _DEFAULT_SOURCE
#define _DARWIN_C_SOURCE
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#ifdef __APPLE__
#include <sys/random.h>
#endif

_Noreturn void nxrt_panic(const char *message, int32_t line);
void *nxrt_traced(void);
void *nxrt_traced_retain(void *traced);
void nxrt_traced_release(void *traced);
void nxrt_traced_enter(void *traced);
void nxrt_traced_leave(void *traced);
int32_t nxrt_failing(void);

// A value of a span is cut at so many bytes, and a span takes so many
// values: what a client sends must not fill the memory.
#define VALUE_BYTES 2048
#define VALUES 64
// What another system adds to a trace is passed on up to this length.
#define STATE_BYTES 512

enum { TEXT, NUMBER, FLAG };

struct value {
    char *name;
    int32_t type;
    int64_t number;
    char *text;
};

// It begins as the runtime's `NxTraced` does.
struct span {
    _Atomic int64_t refs;
    void (*end)(void *);
    uint64_t high, low;
    uint64_t id, parent;
    // Whether it goes to who collects. Those of one trace do or do not
    // together.
    bool kept;
    // Whether the number of the trace was made by chance, which the header
    // says (Trace Context, level 2).
    bool random;
    // What the program sees of it while it is open; and it ends once.
    _Atomic bool locked;
    bool ended;
    int32_t kind;
    char *name;
    char *state;
    // When it began, on the clock of the wall and on the steady one, and
    // how long it took, all in nanoseconds.
    int64_t began, steady, took;
    bool failed;
    char *reason;
    struct value *values;
    int32_t count;
    // In the queue.
    struct span *next;
};

// How many tracers are open: 0 or 1. With none nothing is traced.
static _Atomic int open_now;
// One trace in how many is kept that begins here, or 0 for none, and
// whether the numbers that a request brings are followed.
static _Atomic int64_t one_in;
static _Atomic bool following;

static pthread_mutex_t queue_lock = PTHREAD_MUTEX_INITIALIZER;
static struct span *queue_first, **queue_last = &queue_first;
static int64_t queue_count, queue_room, queue_lost;

static void *room_for(size_t bytes) {
    void *room = calloc(1, bytes);
    if (room == NULL) nxrt_panic("out of memory", 0);
    return room;
}

static int64_t clock_nanos(clockid_t clock) {
    struct timespec now;
    clock_gettime(clock, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

static void lock_span(struct span *span) {
    while (atomic_exchange_explicit(&span->locked, true, memory_order_acquire)) sched_yield();
}

static void unlock_span(struct span *span) { atomic_store_explicit(&span->locked, false, memory_order_release); }

// ---- numbers ----

// They have to differ, and need not be secret: one start from the system
// for each thread, and from there on steps of a generator (splitmix64).
// Not inline, since a task may go on on another thread.
__attribute__((noinline)) static uint64_t random_number(void) {
    static _Thread_local uint64_t state;
    static _Thread_local bool ready;
    __asm__ volatile("" ::: "memory");
    if (!ready) {
        if (getentropy(&state, sizeof state) != 0) state = (uint64_t)clock_nanos(CLOCK_REALTIME) ^ (uint64_t)(uintptr_t)&state;
        ready = true;
    }
    uint64_t z = (state += 0x9E3779B97F4A7C15u);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9u;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBu;
    return z ^ (z >> 31);
}

static uint64_t new_id(void) {
    uint64_t id;
    while ((id = random_number()) == 0) {
    }
    return id;
}

// ---- text ----

// A copy that is cut at `most` bytes, never inside a character, with a `?`
// for each byte that is not UTF-8: whoever reads it takes nothing else.
static char *copy_text(const char *from, int32_t count, int32_t most) {
    const unsigned char *bytes = (const unsigned char *)from;
    char *copy = room_for((size_t)(count < most ? count : most) + 1);
    int32_t length = 0;
    for (int32_t i = 0; i < count;) {
        unsigned char first = bytes[i];
        int32_t size = first < 0x80 ? 1 : first >= 0xC2 && first < 0xE0 ? 2 : (first & 0xF0) == 0xE0 ? 3 : first >= 0xF0 && first < 0xF5 ? 4 : 0;
        bool fine = size > 0 && i + size <= count && first != 0;
        for (int32_t k = 1; fine && k < size; k++) fine = (bytes[i + k] & 0xC0) == 0x80;
        if (fine && size == 3) fine = !(first == 0xE0 && bytes[i + 1] < 0xA0) && !(first == 0xED && bytes[i + 1] > 0x9F);
        if (fine && size == 4) fine = !(first == 0xF0 && bytes[i + 1] < 0x90) && !(first == 0xF4 && bytes[i + 1] > 0x8F);
        if (!fine) size = 1;
        if (length + size > most) break;
        if (fine) memcpy(copy + length, bytes + i, (size_t)size);
        else copy[length] = '?';
        length += size;
        i += size;
    }
    return copy;
}

// ---- the header `traceparent` (W3C Trace Context) ----

// `count` digits of base 16, small letters only, or false.
static bool digits(const char *text, int32_t count, uint64_t *into) {
    uint64_t number = 0;
    for (int32_t i = 0; i < count; i++) {
        char c = text[i];
        if (c >= '0' && c <= '9') number = number << 4 | (uint64_t)(c - '0');
        else if (c >= 'a' && c <= 'f') number = number << 4 | (uint64_t)(c - 'a' + 10);
        else return false;
    }
    *into = number;
    return true;
}

// `00-<32 digits>-<16 digits>-<2 digits>`. A later version may have more
// after it, and is read as far as this one goes.
static bool read_parent(const char *text, int32_t count, struct span *into) {
    uint64_t version, flags;
    if (count < 55 || !digits(text, 2, &version) || version == 0xFF) return false;
    if (version == 0 ? count != 55 : count > 55 && text[55] != '-') return false;
    if (text[2] != '-' || text[35] != '-' || text[52] != '-') return false;
    if (!digits(text + 3, 16, &into->high) || !digits(text + 19, 16, &into->low) || !digits(text + 36, 16, &into->parent) || !digits(text + 53, 2, &flags)) return false;
    into->kept = flags & 1;
    into->random = flags >> 1 & 1;
    return (into->high | into->low) != 0 && into->parent != 0;
}

static bool is_small(char c) { return (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9'); }

// One member of `tracestate`, `key=value`, as Trace Context says that it
// is written.
static bool is_member(const char *text, int32_t count) {
    int32_t key = 0;
    while (key < count && (is_small(text[key]) || (text[key] != 0 && strchr("_-*/@", text[key]) != NULL))) key++;
    if (key == 0 || key > 256 || !is_small(text[0]) || key == count || text[key] != '=') return false;
    int32_t length = count - key - 1;
    if (length < 1 || length > 256) return false;
    for (int32_t i = key + 1; i < count; i++) {
        if (text[i] < 0x20 || text[i] > 0x7E || text[i] == '=') return false;
    }
    return true;
}

// What came beside it for others is passed on, without the spaces between
// its members. If one of them is wrong, or there are too many, none is.
static char *read_state(const char *text, int32_t count) {
    // The spaces are not counted, but do not go on without end.
    if (count <= 0 || count > 8 * STATE_BYTES) return NULL;
    char *copy = room_for((size_t)count + 1);
    int32_t length = 0, members = 0;
    for (int32_t at = 0; at <= count;) {
        int32_t end = at;
        while (end < count && text[end] != ',') end++;
        int32_t from = at, to = end;
        while (from < to && (text[from] == ' ' || text[from] == '\t')) from++;
        while (to > from && (text[to - 1] == ' ' || text[to - 1] == '\t')) to--;
        at = end + 1;
        if (from == to) continue;
        if (++members > 32 || !is_member(text + from, to - from) || length + 1 + to - from > STATE_BYTES) {
            free(copy);
            return NULL;
        }
        if (length > 0) copy[length++] = ',';
        memcpy(copy + length, text + from, (size_t)(to - from));
        length += to - from;
    }
    return copy;
}

// ---- spans ----

static void free_span(void *handle) {
    struct span *span = handle;
    for (int32_t i = 0; i < span->count; i++) {
        free(span->values[i].name);
        free(span->values[i].text);
    }
    free(span->values);
    free(span->name);
    free(span->state);
    free(span->reason);
    free(span);
}

int32_t nxtrace_on(void) { return atomic_load_explicit(&open_now, memory_order_relaxed) != 0; }

// Begins a span, and returns it, or NULL if there is nothing to follow. The
// caller is in it from here on, unless `beside`, for work that goes on when
// the caller has left.
//
// With `outer` it is where a trace comes into the program: with a
// `parent` that is right it goes on with that one, else it begins one.
// Without, it is a part of what the caller is in, or, if `alone`, begins a
// trace if the caller is in none.
void *nxtrace_begin(int32_t kind, const char *name, int32_t name_count, int32_t outer, int32_t alone, int32_t beside, const char *parent, int32_t parent_count, const char *state, int32_t state_count) {
    if (!nxtrace_on()) return NULL;
    struct span *in = outer ? NULL : nxrt_traced();
    // The parts of a trace that nobody keeps are not made: what they
    // start and ask is told the number of the whole.
    if (in != NULL ? !in->kept : !outer && !alone) return NULL;
    struct span *span = room_for(sizeof *span);
    atomic_init(&span->refs, 1);
    span->end = free_span;
    if (in != NULL) {
        span->high = in->high;
        span->low = in->low;
        span->parent = in->id;
        span->kept = true;
        span->random = in->random;
        if (in->state != NULL) span->state = copy_text(in->state, (int32_t)strlen(in->state), STATE_BYTES);
    } else if (outer && atomic_load_explicit(&following, memory_order_relaxed) && read_parent(parent, parent_count, span)) {
        span->state = read_state(state, state_count);
    } else {
        int64_t of = atomic_load_explicit(&one_in, memory_order_relaxed);
        span->high = new_id();
        span->low = new_id();
        span->parent = 0;
        span->random = true;
        span->kept = of > 0 && random_number() % (uint64_t)of == 0;
    }
    span->id = new_id();
    span->kind = kind;
    span->name = copy_text(name, name_count, VALUE_BYTES);
    span->began = clock_nanos(CLOCK_REALTIME);
    span->steady = clock_nanos(CLOCK_MONOTONIC);
    if (!beside) nxrt_traced_enter(span);
    return span;
}

// Ends it, and gives up the caller's share. One that is kept goes to the
// queue, or, if that is full, is counted.
void nxtrace_end(void *handle) {
    struct span *span = handle;
    if (span == NULL) return;
    nxrt_traced_leave(span);
    lock_span(span);
    span->ended = true;
    span->took = clock_nanos(CLOCK_MONOTONIC) - span->steady;
    if (nxrt_failing() && !span->failed) {
        span->failed = true;
        span->reason = copy_text("the call failed", 15, 15);
    }
    unlock_span(span);
    if (span->kept) {
        pthread_mutex_lock(&queue_lock);
        bool room = nxtrace_on() && queue_count < queue_room;
        if (room) {
            *queue_last = nxrt_traced_retain(span);
            queue_last = &span->next;
            queue_count++;
        } else if (nxtrace_on()) {
            queue_lost++;
        }
        pthread_mutex_unlock(&queue_lock);
    }
    nxrt_traced_release(span);
}

// The caller is in no trace until `nxtrace_leave_none`.
void nxtrace_enter_none(void) { nxrt_traced_enter(NULL); }
void nxtrace_leave_none(void) { nxrt_traced_leave(NULL); }

// The span that is meant: this one, or, with NULL, what the caller is in,
// if it is still open and kept. It is locked.
static struct span *writable(void *handle) {
    struct span *span = handle != NULL ? handle : nxrt_traced();
    if (span == NULL || !span->kept) return NULL;
    lock_span(span);
    if (!span->ended) return span;
    unlock_span(span);
    return NULL;
}

int32_t nxtrace_kept(void *handle) {
    struct span *span = handle != NULL ? handle : nxrt_traced();
    return span != NULL && span->kept;
}

void nxtrace_put(void *handle, const char *name, int32_t name_count, int32_t type, int64_t number, const char *text, int32_t text_count) {
    struct span *span = writable(handle);
    if (span == NULL) return;
    char *key = copy_text(name, name_count, VALUE_BYTES);
    struct value *value = NULL;
    // The same name again changes what it is.
    for (int32_t i = 0; i < span->count && value == NULL; i++) {
        if (strcmp(span->values[i].name, key) == 0) value = &span->values[i];
    }
    if (value == NULL && span->count < VALUES) {
        if (span->count % 8 == 0) {
            struct value *more = realloc(span->values, (size_t)(span->count + 8) * sizeof *more);
            if (more == NULL) nxrt_panic("out of memory", 0);
            span->values = more;
        }
        value = &span->values[span->count++];
        *value = (struct value){.name = key};
        key = NULL;
    }
    free(key);
    if (value != NULL) {
        free(value->text);
        value->text = type == TEXT ? copy_text(text, text_count, VALUE_BYTES) : NULL;
        value->type = type;
        value->number = number;
    }
    unlock_span(span);
}

void nxtrace_name(void *handle, const char *name, int32_t count) {
    struct span *span = writable(handle);
    if (span == NULL) return;
    free(span->name);
    span->name = copy_text(name, count, VALUE_BYTES);
    unlock_span(span);
}

void nxtrace_fail(void *handle, const char *reason, int32_t count) {
    struct span *span = writable(handle);
    if (span == NULL) return;
    free(span->reason);
    span->failed = true;
    span->reason = copy_text(reason, count, VALUE_BYTES);
    unlock_span(span);
}

static void put_digits(char *into, uint64_t number) {
    for (int i = 15; i >= 0; i--, number >>= 4) into[i] = "0123456789abcdef"[number & 15];
}

// The numbers as text: 0 the trace (32), 1 the span (16), 2 its parent
// (16, or nothing), 3 `traceparent` (55). Of this span, or, with NULL, of
// what the caller is in. Returns the length.
int32_t nxtrace_text(void *handle, int32_t which, char *into) {
    struct span *span = handle != NULL ? handle : nxrt_traced();
    if (span == NULL) return 0;
    if (which == 0) {
        put_digits(into, span->high);
        put_digits(into + 16, span->low);
        return 32;
    }
    if (which == 1) {
        put_digits(into, span->id);
        return 16;
    }
    if (which == 2) {
        if (span->parent == 0) return 0;
        put_digits(into, span->parent);
        return 16;
    }
    memcpy(into, "00-", 3);
    put_digits(into + 3, span->high);
    put_digits(into + 19, span->low);
    into[35] = '-';
    put_digits(into + 36, span->id);
    into[52] = '-';
    into[53] = '0';
    into[54] = (char)('0' + span->kept + 2 * span->random);
    return 55;
}

// What others added to the trace, or nothing. It does not change.
const char *nxtrace_state(void *handle) {
    struct span *span = handle != NULL ? handle : nxrt_traced();
    return span != NULL && span->state != NULL ? span->state : "";
}

// ---- who collects ----

// False if a tracer is open already.
int32_t nxtrace_open(int64_t of, int32_t follow, int64_t room) {
    pthread_mutex_lock(&queue_lock);
    bool first = !nxtrace_on();
    if (first) {
        atomic_store(&one_in, of);
        atomic_store(&following, follow != 0);
        queue_room = room;
        queue_lost = 0;
        atomic_store(&open_now, 1);
    }
    pthread_mutex_unlock(&queue_lock);
    return first;
}

void nxtrace_close(void) {
    pthread_mutex_lock(&queue_lock);
    atomic_store(&open_now, 0);
    pthread_mutex_unlock(&queue_lock);
}

// All that is in the queue, as a list that is the caller's, and how many
// found no room since the last time.
void *nxtrace_take(void) {
    pthread_mutex_lock(&queue_lock);
    struct span *first = queue_first;
    queue_first = NULL;
    queue_last = &queue_first;
    queue_count = 0;
    pthread_mutex_unlock(&queue_lock);
    return first;
}

int64_t nxtrace_lost(void) {
    pthread_mutex_lock(&queue_lock);
    int64_t lost = queue_lost;
    queue_lost = 0;
    pthread_mutex_unlock(&queue_lock);
    return lost;
}

// The next of the list; this one is let go.
void *nxtrace_next(void *handle) {
    struct span *span = handle, *next = span->next;
    span->next = NULL;
    nxrt_traced_release(span);
    return next;
}

int64_t nxtrace_number(void *handle, int32_t which) {
    struct span *span = handle;
    int64_t numbers[] = {span->kind, span->began, span->took, span->failed, span->count};
    return numbers[which];
}

const char *nxtrace_words(void *handle, int32_t which) {
    struct span *span = handle;
    const char *words = which == 0 ? span->name : span->reason;
    return words != NULL ? words : "";
}

int64_t nxtrace_value(void *handle, int32_t at, int32_t which) {
    struct value *value = &((struct span *)handle)->values[at];
    return which == 0 ? value->type : value->number;
}

const char *nxtrace_value_text(void *handle, int32_t at, int32_t which) {
    struct value *value = &((struct span *)handle)->values[at];
    const char *text = which == 0 ? value->name : value->text;
    return text != NULL ? text : "";
}
