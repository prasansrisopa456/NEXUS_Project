// Runtime support for programs built by the NEXUS bootstrap compiler.
// The compiler embeds this file and compiles it together with each program.

#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <poll.h>
#include <pthread.h>
#include <sched.h>
#include <setjmp.h>
#include <stdbool.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <unwind.h>
#if defined(__APPLE__) || defined(__FreeBSD__) || defined(__NetBSD__) || defined(__OpenBSD__)
#include <sys/event.h>
#define NX_KQUEUE 1
#endif

// Layout must match `%String` in the generated LLVM IR.
typedef struct {
    char *data;
    int64_t len;
    int64_t cap;
} NxString;

// A list: `len` elements of one size in one heap block.
typedef struct {
    char *data;
    int64_t len;
    int64_t cap;
} NxList;

// Number of heap blocks currently owned by the program.
static _Atomic int64_t live_blocks = 0;

// The blocks are counted only when the count is asked for: a number
// that every thread writes on every allocation is a place where all
// the threads of a server wait for each other.
static bool counting = false;

__attribute__((constructor)) static void start_counting(void) {
    counting = getenv("NEXUS_LEAK_CHECK") != NULL;
}

static inline void block_made(void) {
    if (counting) live_blocks++;
}

static inline void block_gone(void) {
    if (counting) live_blocks--;
}

// Names of the program's source files, written by the compiler. A line
// number in imported module `n` is passed as `n * 1000000 + line`.
extern const char *const nxrt_files[];

// A boundary that a failure returns to: `nxrt_attempt` makes one. A
// failure inside it is a forced unwind of the stack. The landing blocks
// that the compiler writes drop what each function holds, and the unwind
// ends at the frame of the boundary. Outside every boundary a failure
// ends the program.
typedef struct NxBoundary {
    jmp_buf back;
    uintptr_t frame;
    struct NxBoundary *outer;
    // Why the call failed. Each boundary has its own, so that a `Drop`
    // that runs on the way out can have a boundary of its own.
    char reason[512];
} NxBoundary;

// `tasks.c`: tasks with stacks of their own.
void *nxrt_task_self(void);
int32_t nxrt_task_park(int32_t fd, int32_t events, int64_t wait);
void nxrt_task_yield(void);
int *nxrt_errno(void);
void nxrt_errno_set(int value);
void nxrt_task_wake(void *task);

// A shared value that waits to be ended, and how.
struct NxReleasing {
    void *block;
    void (*drop)(void *);
};

// The room for what a task says that it does, with a zero byte.
#define LABEL 128

// The part of a trace that a flow is in (`std/trace.c`), of which the
// runtime knows the number of the trace and how to let go of it.
typedef struct NxTraced {
    _Atomic int64_t refs;
    void (*end)(struct NxTraced *);
    uint64_t high, low;
} NxTraced;

// What the flow is in now, and behind it what it is in again after that.
// With NULL it is in no trace.
typedef struct NxFrame {
    NxTraced *traced;
    struct NxFrame *behind;
} NxFrame;

// What follows one line of calls: a thread, or a task that has a stack
// of its own (`tasks.c`) and shares its thread with others.
typedef struct NxFlow {
    NxBoundary *boundary;
    struct _Unwind_Exception unwinding;
    // Whether a failure is on its way to the boundary: what a `Drop` that
    // runs on the way can ask.
    bool failing;
    // Shared values that wait to be ended (`nxrt_shared_release`).
    struct NxReleasing *releasing;
    int64_t releasing_count, releasing_room;
    bool in_release;
    // The group whose task this is (`NxStop`), or NULL.
    struct NxStop *stop;
    // The time on the steady clock at which the waits of the call that
    // runs give up, or 0 for none. It is not a group's: a limit on one
    // call of a task, and gone when that ends.
    int64_t limit;
    // How many waits that must not be given up the flow is inside of.
    int shields;
    // For a task (`tasks.c`), the task and its place among those of its
    // group, which a request to stop wakes. NULL for a thread.
    void *task;
    struct NxFlow *group_next, **group_link;
    // What `nxrt_look` tells of it (`std/inspect`). The flow writes these
    // and another thread may read them, each by itself: a wait may be
    // told of with the time of the one before.
    //
    // The number of the task, or 0 for the first thread and for one that
    // runs no task, and since when it runs.
    _Atomic int64_t number, begun;
    // Why it waits, or 0; on what; and since when.
    _Atomic int why;
    _Atomic int64_t on, since;
    // What the changes are that the caller waits for (`nxrt_purpose`).
    int purpose;
    int64_t purpose_on;
    // Since when it waits for a change that may take several waits.
    int64_t change_since;
    // What the task says that it does, since when, and what guards the
    // two for a few instructions.
    _Atomic bool labelling;
    int64_t labelled;
    char label[LABEL];
    // The name that it asks the system for, or where it connects to.
    char at[80];
    // The trace it is in. The flow alone changes this, under `labelling`.
    NxFrame *frame;
} NxFlow;

static _Thread_local NxFlow flow_of_thread;
// The task that the thread runs now, or NULL for the thread itself.
static _Thread_local NxFlow *flow_of_task;

// For what reads or writes a variable of the thread on a worker and on the
// tasks that it runs. ThreadSanitizer is told that these are not in order
// with each other (`leave` of `tasks.c`), so that it sees where two tasks
// need a lock; but here they are one thread.
#if defined(__clang__)
#define NX_OF_THREAD __attribute__((no_sanitize("thread")))
#else
#define NX_OF_THREAD
#endif

// Never inlined, and asked again after every wait: a task may go on on
// another thread, and the compiler must not keep the address that a
// variable of the thread had before.
NX_OF_THREAD __attribute__((noinline)) static NxFlow *here(void) {
    __asm__ volatile("" ::: "memory");
    return flow_of_task != NULL ? flow_of_task : &flow_of_thread;
}

void *nxrt_flow_new(void *task) {
    NxFlow *flow = calloc(1, sizeof *flow);
    if (flow != NULL) flow->task = task;
    return flow;
}

void nxrt_flow_free(void *flow) { free(flow); }

// The thread runs this task from here on; with NULL, itself again.
NX_OF_THREAD void nxrt_flow_use(void *flow) { flow_of_task = flow; }

// ---- what a flow does, for who looks ----

// Why a flow waits. `std/inspect.nx` has the words for these numbers.
enum { WAITS_READ = 1, WAITS_WRITE, WAITS_TIME, WAITS_LOCK, WAITS_CHANGE, WAITS_GROUP, WAITS_RESULT, WAITS_RECEIVE, WAITS_SEND, WAITS_NAME, WAITS_CONNECT, WAITS_SOCKETS };

static int64_t steady_nanos(void);
_Noreturn void nxrt_die(const char *message, int32_t line);

static void label_lock(NxFlow *flow) {
    while (atomic_exchange_explicit(&flow->labelling, true, memory_order_acquire)) sched_yield();
}

static void label_unlock(NxFlow *flow) { atomic_store_explicit(&flow->labelling, false, memory_order_release); }

// The caller waits from here on. A wait for a change is told as what it is
// for, if that was said.
void nxrt_waits(int32_t why, int64_t on) {
    NxFlow *flow = here();
    if (why == WAITS_CHANGE && flow->purpose != 0) {
        why = flow->purpose;
        on = flow->purpose_on;
    }
    atomic_store_explicit(&flow->on, on, memory_order_relaxed);
    atomic_store_explicit(&flow->since, steady_nanos(), memory_order_relaxed);
    atomic_store_explicit(&flow->why, why, memory_order_relaxed);
}

// `nxrt_waits`, for a change that the caller looks for again and again.
// With `again` it has waited for this one before, and since then.
void nxrt_waits_change(int32_t why, bool again) {
    NxFlow *flow = here();
    int64_t since = flow->change_since;
    nxrt_waits(why, 0);
    if (again) atomic_store_explicit(&flow->since, since, memory_order_relaxed);
    else flow->change_since = atomic_load_explicit(&flow->since, memory_order_relaxed);
}

void nxrt_waits_no_more(void) { atomic_store_explicit(&here()->why, 0, memory_order_relaxed); }

// Says what the changes are that the caller waits for from here on; 0 for
// no more than changes.
void nxrt_purpose(int32_t why, int64_t on) {
    NxFlow *flow = here();
    flow->purpose = why;
    flow->purpose_on = on;
}

// Adds bytes to a label that has `length` and room for `room`. A label is shown to a person,
// and may be what somebody sent: what is not UTF-8, or tells a terminal
// something, is a `?`. What is longer than there is room for is cut.
static size_t label_add(char *label, size_t room, size_t length, const unsigned char *bytes, int32_t count) {
    for (int32_t i = 0; i < count;) {
        unsigned char first = bytes[i];
        int32_t size = first < 0x80 ? 1 : first >= 0xC2 && first < 0xE0 ? 2 : (first & 0xF0) == 0xE0 ? 3 : first >= 0xF0 && first < 0xF5 ? 4 : 0;
        bool fine = size > 0 && i + size <= count;
        for (int32_t k = 1; fine && k < size; k++) fine = (bytes[i + k] & 0xC0) == 0x80;
        // The longer forms of what has a shorter one, halves of a pair,
        // what is past the last character, and the second row of
        // characters that steer a terminal.
        if (fine && size == 3) fine = !(first == 0xE0 && bytes[i + 1] < 0xA0) && !(first == 0xED && bytes[i + 1] > 0x9F);
        if (fine && size == 4) fine = !(first == 0xF0 && bytes[i + 1] < 0x90) && !(first == 0xF4 && bytes[i + 1] > 0x8F);
        if (first < 0x20 || first == 0x7F || (fine && first == 0xC2 && bytes[i + 1] < 0xA0)) fine = false;
        if (!fine) size = 1;
        if (length + (size_t)size >= room) break;
        if (fine) memcpy(label + length, bytes + i, (size_t)size);
        else label[length] = '?';
        length += (size_t)size;
        i += size;
    }
    return length;
}

// `nxrt_waits`, for a name or an address.
void nxrt_waits_at(int32_t why, const char *at) {
    NxFlow *flow = here();
    label_lock(flow);
    flow->at[label_add(flow->at, sizeof flow->at, 0, (const unsigned char *)at, (int32_t)strnlen(at, 256))] = 0;
    label_unlock(flow);
    nxrt_waits(why, 0);
}

// How many look at the tasks from time to time: what a server says of its
// requests costs something, and is said only then.
static _Atomic int watched;

void nxrt_watch(int32_t by) { atomic_fetch_add(&watched, by); }

int32_t nxrt_watched(void) { return atomic_load_explicit(&watched, memory_order_relaxed) > 0; }

// The caller does this from here on: `a`, and after a space `b` if there
// is one. Nothing, if both are empty.
void nxrt_label(const char *a, int32_t a_count, const char *b, int32_t b_count) {
    NxFlow *flow = here();
    int64_t now = a_count + b_count > 0 ? steady_nanos() : 0;
    label_lock(flow);
    size_t length = label_add(flow->label, LABEL, 0, (const unsigned char *)a, a_count);
    if (a_count > 0 && b_count > 0) length = label_add(flow->label, LABEL, length, (const unsigned char *)" ", 1);
    length = label_add(flow->label, LABEL, length, (const unsigned char *)b, b_count);
    flow->label[length] = 0;
    flow->labelled = now;
    label_unlock(flow);
}

// Whether the caller has said what it does.
int32_t nxrt_labelled(void) { return here()->labelled != 0; }

// ---- the trace that a flow is in ----

// What the caller is in, or NULL. It is the caller's to use until it
// leaves it.
void *nxrt_traced(void) {
    NxFrame *frame = here()->frame;
    return frame != NULL ? frame->traced : NULL;
}

void *nxrt_traced_retain(void *handle) {
    NxTraced *traced = handle;
    if (traced != NULL) atomic_fetch_add_explicit(&traced->refs, 1, memory_order_relaxed);
    return handle;
}

void nxrt_traced_release(void *handle) {
    NxTraced *traced = handle;
    if (traced != NULL && atomic_fetch_sub_explicit(&traced->refs, 1, memory_order_acq_rel) == 1) traced->end(traced);
}

// The caller is in this from here on, or, with NULL, in no trace.
void nxrt_traced_enter(void *handle) {
    NxFlow *flow = here();
    if (handle == NULL && flow->frame == NULL) return;
    NxFrame *frame = malloc(sizeof *frame);
    if (frame == NULL) nxrt_die("out of memory", 0);
    frame->traced = nxrt_traced_retain(handle);
    frame->behind = flow->frame;
    label_lock(flow);
    flow->frame = frame;
    label_unlock(flow);
}

// The caller leaves this, and everything that it went into after it and
// has not left. Nothing, if it is not in it: another task has ended it.
void nxrt_traced_leave(void *handle) {
    NxFlow *flow = here();
    NxFrame *last = flow->frame;
    while (last != NULL && last->traced != handle) last = last->behind;
    if (last == NULL) return;
    NxFrame *frame = flow->frame;
    label_lock(flow);
    flow->frame = last->behind;
    label_unlock(flow);
    for (;;) {
        NxFrame *behind = frame->behind;
        bool done = frame == last;
        nxrt_traced_release(frame->traced);
        free(frame);
        if (done) return;
        frame = behind;
    }
}

// The caller is a task that has ended: it is in nothing.
static void leave_all(NxFlow *flow) {
    label_lock(flow);
    NxFrame *frame = flow->frame;
    flow->frame = NULL;
    label_unlock(flow);
    while (frame != NULL) {
        NxFrame *behind = frame->behind;
        nxrt_traced_release(frame->traced);
        free(frame);
        frame = behind;
    }
}

// Numbers for tasks and groups, never the same twice. A thread takes many
// at once, so that those that start tasks do not all write to one place.
#define NUMBERS 1024
static _Atomic int64_t numbers = 1;
static _Thread_local int64_t next_number, last_number;

NX_OF_THREAD __attribute__((noinline)) static int64_t new_number(void) {
    __asm__ volatile("" ::: "memory");
    if (next_number == last_number) {
        next_number = atomic_fetch_add_explicit(&numbers, NUMBERS, memory_order_relaxed);
        last_number = next_number + NUMBERS;
    }
    return next_number++;
}

static NxFlow *flow_of_main;
static int64_t started_at;

__attribute__((constructor)) static void remember_main(void) {
    flow_of_main = &flow_of_thread;
    started_at = steady_nanos();
    atomic_store(&flow_of_main->begun, started_at);
}

// What tells one flow from every other that is alive.
const void *nxrt_flow_self(void) { return here(); }

static void write_reason(char *out, size_t size, const char *message, int32_t line) {
    int32_t file = line / 1000000;
    if (line <= 0) {
        // The C of the library has no line of the program to name.
        snprintf(out, size, "%s", message);
    } else if (file > 0) {
        snprintf(out, size, "%s (%s, line %d)", message, nxrt_files[file], line % 1000000);
    } else {
        snprintf(out, size, "%s (line %d)", message, line);
    }
}

static _Noreturn void end_program(const char *reason) {
    fflush(NULL);
    dprintf(2, "panic: %s\n", reason);
    exit(101);
}

// A failure that no boundary can be trusted after.
_Noreturn void nxrt_die(const char *message, int32_t line) {
    char reason[512];
    write_reason(reason, sizeof reason, message, line);
    end_program(reason);
}

// A failure that was on its way out of a `Drop`, or of a function that C
// called, which cannot be left this way. The compiler calls this from
// the landing block around each.
_Noreturn void nxrt_fatal(void) {
    NxBoundary *boundary = here()->boundary;
    end_program(boundary != NULL ? boundary->reason : "a failure that cannot be caught");
}

static _Unwind_Reason_Code stop_at_boundary(int version, _Unwind_Action actions, _Unwind_Exception_Class kind,
                                            struct _Unwind_Exception *exception, struct _Unwind_Context *context,
                                            void *unused) {
    (void)version;
    (void)kind;
    (void)exception;
    (void)unused;
    // The stack grows down: the first frame that is not below the
    // boundary's is the boundary's or one of its callers.
    NxBoundary *boundary = here()->boundary;
    if ((actions & _UA_END_OF_STACK) || (uintptr_t)_Unwind_GetCFA(context) >= boundary->frame) {
        _longjmp(boundary->back, 1);
    }
    return _URC_NO_REASON;
}

// Why the failure that is on its way out happened: what a `Drop` that
// runs on the way can note.
const char *nxrt_failure_reason(void) {
    NxBoundary *boundary = here()->boundary;
    return boundary != NULL ? boundary->reason : "";
}

int32_t nxrt_failing(void) {
    return here()->failing;
}

_Noreturn void nxrt_panic(const char *message, int32_t line) {
    NxFlow *flow = here();
    NxBoundary *boundary = flow->boundary;
    if (boundary == NULL) {
        nxrt_die(message, line);
    }
    write_reason(boundary->reason, sizeof boundary->reason, message, line);
    flow->failing = true;
    memset(&flow->unwinding, 0, sizeof flow->unwinding);
    _Unwind_ForcedUnwind(&flow->unwinding, stop_at_boundary, NULL);
    // The unwind returns only if it could not go on.
    end_program(boundary->reason);
}

void nxrt_string_from_ptr(NxString *out, const char *text, int32_t line);

// Runs `work(context)`. True if it returned; then `failure` is empty.
// False if it failed; then `failure` says why.
bool nxrt_attempt(void (*work)(void *), void *context, NxString *failure) {
    // What a flow keeps is at one address for its whole life, on
    // whichever thread it runs.
    NxFlow *flow = here();
    NxBoundary mine;
    mine.outer = flow->boundary;
    mine.frame = (uintptr_t)__builtin_frame_address(0);
    // A boundary can be set by a `Drop` while a failure is on its way:
    // what runs inside it has not failed.
    const bool was_failing = flow->failing;
    flow->failing = false;
    if (_setjmp(mine.back) != 0) {
        flow->failing = was_failing;
        flow->boundary = mine.outer;
        nxrt_string_from_ptr(failure, mine.reason, 0);
        return false;
    }
    flow->boundary = &mine;
    work(context);
    flow->failing = was_failing;
    flow->boundary = mine.outer;
    nxrt_string_from_ptr(failure, "", 0);
    return true;
}

// Called when `main` returns. With NEXUS_LEAK_CHECK set, a program that
// has not released all of its memory exits with code 102.
int32_t nxrt_finish(int32_t code) {
    if (counting && live_blocks != 0) {
        fflush(NULL);
        dprintf(2, "leak check failed: %lld heap block(s) not released\n", (long long)live_blocks);
        return 102;
    }
    return code;
}

int32_t nxrt_str_len(const char *text) {
    return (int32_t)strlen(text);
}

int32_t nxrt_str_byte(const char *text, int32_t index, int32_t line) {
    if (index < 0 || (size_t)index >= strlen(text)) {
        nxrt_panic("string index out of range", line);
    }
    return (unsigned char)text[index];
}

// No string has more bytes, and no list more elements, than an `i32` can
// count: lengths and indexes are `i32` in a program, and the generated code
// tells the optimizer that a length is never larger (`INLINE` in `llvm.rs`).
#define MOST INT32_MAX

// The block of the longest string there can be. A function of its own,
// since as a part of `reserve` it made every short string cost 1 ns more.
static __attribute__((noinline, cold)) int64_t largest_block(int64_t needed) {
    if (needed > MOST) {
        nxrt_die("a string cannot have more than 2147483647 bytes", 0);
    }
    return (int64_t)MOST + 1;
}

static void reserve(NxString *s, int64_t extra) {
    int64_t needed = s->len + extra;
    if (needed <= s->cap) {
        return;
    }
    // The block has one byte more than the capacity, for a 0 byte
    // after the text. Everything that changes the text writes it, so
    // that giving the string to C code neither moves its bytes nor
    // writes to them: a string that is only borrowed, by this thread
    // or by several at once, is only read.
    // The size of the block doubles, so the capacity is one less than
    // a power of two.
    int64_t size = s->cap < 7 ? 8 : (s->cap + 1) * 2;
    if (size < needed + 1) {
        size = needed + 1;
    }
    if (size > (int64_t)MOST + 1) {
        size = largest_block(needed);
    }
    char *data = realloc(s->data, (size_t)size);
    if (data == NULL) {
        nxrt_die("out of memory", 0);
    }
    if (s->data == NULL) {
        block_made();
    }
    s->data = data;
    s->cap = size - 1;
    s->data[s->len] = 0;
}

static void append_bytes(NxString *s, const char *bytes, int64_t count) {
    if (count > 0) {
        reserve(s, count);
        char *at = s->data + s->len;
        // Most texts are short: two moves that may overlap in place of
        // a call.
        if (count >= 8 && count <= 16) {
            uint64_t first, last;
            memcpy(&first, bytes, 8);
            memcpy(&last, bytes + count - 8, 8);
            memcpy(at, &first, 8);
            memcpy(at + count - 8, &last, 8);
        } else if (count >= 4 && count < 8) {
            uint32_t first, last;
            memcpy(&first, bytes, 4);
            memcpy(&last, bytes + count - 4, 4);
            memcpy(at, &first, 4);
            memcpy(at + count - 4, &last, 4);
        } else {
            memcpy(at, bytes, (size_t)count);
        }
        s->len += count;
        s->data[s->len] = 0;
    }
}

// ---- pointers for C code ----

void *nxrt_ptr_null(void) {
    return NULL;
}

bool nxrt_ptr_is_null(const void *pointer) {
    return pointer == NULL;
}

// The bytes of a string, followed by a 0 byte. The pointer is good
// until the string is changed or destroyed. Nothing is written here:
// the 0 is already there, put by whatever changed the string last, so
// threads that share a borrow of one string can all ask for this.
const char *nxrt_string_ptr(const NxString *s) {
    if (s->data == NULL) {
        return "";
    }
    // A part of a string, `&text[a..b]`, has the capacity -1. It is
    // followed by the rest of the string and not by a 0 byte, and
    // nothing may be written after it. A whole string that a function
    // returned a borrow of has the capacity -2, and its spare byte.
    return s->data;
}

// The same, for C code that reads up to the first 0 byte: a string
// with a 0 byte in it would be read only in part, so it is refused.
const char *nxrt_string_cstr(const NxString *s, int32_t line) {
    if (s->len > 0 && memchr(s->data, 0, (size_t)s->len) != NULL) {
        nxrt_panic("the string has a 0 byte in it, so C code would read only a part of it", line);
    }
    if (s->cap == -1 && s->data != NULL) {
        nxrt_panic("a part of a string has no 0 byte after it; copy it with `string_slice` for C code that needs one", line);
    }
    return nxrt_string_ptr(s);
}

void *nxrt_ptr_offset(char *pointer, int64_t bytes) {
    return pointer + bytes;
}

// Reads and writes of the C types that NEXUS has no type for. They are
// done with `memcpy`, so the address does not have to be aligned.
#define NX_READ(name, ctype, result) \
    result nxrt_ptr_read_##name(const void *pointer) { \
        ctype value; \
        memcpy(&value, pointer, sizeof value); \
        return (result)value; \
    }
#define NX_WRITE(name, ctype, from) \
    void nxrt_ptr_write_##name(void *pointer, from wide) { \
        ctype value = (ctype)wide; \
        memcpy(pointer, &value, sizeof value); \
    }
NX_READ(i8, int8_t, int32_t)
NX_READ(u8, uint8_t, int32_t)
NX_READ(i16, int16_t, int32_t)
NX_READ(u16, uint16_t, int32_t)
NX_READ(u32, uint32_t, int64_t)
NX_READ(f32, float, double)
NX_WRITE(i8, uint8_t, int32_t)
NX_WRITE(i16, uint16_t, int32_t)
NX_WRITE(u32, uint32_t, int64_t)
NX_WRITE(f32, float, double)

// Makes room for `count` more bytes and returns where they go. C code
// writes there, and `nxrt_string_added` then says how many it wrote.
char *nxrt_string_spare(NxString *s, int32_t count, int32_t line) {
    if (count < 0) {
        nxrt_panic("negative number of bytes", line);
    }
    reserve(s, count > 0 ? count : 1);
    return s->data + s->len;
}

void nxrt_string_added(NxString *s, int32_t count, int32_t line) {
    if (count < 0 || count > s->cap - s->len) {
        nxrt_panic("more bytes were added than the string has room for", line);
    }
    s->len += count;
    if (s->data != NULL) {
        s->data[s->len] = 0;
    }
}

void nxrt_string_new(NxString *out) {
    out->data = NULL;
    out->len = 0;
    out->cap = 0;
}

void nxrt_string_from(NxString *out, const char *text) {
    nxrt_string_new(out);
    append_bytes(out, text, (int64_t)strlen(text));
}

// A copy of a C string as a `String`.
void nxrt_string_from_ptr(NxString *out, const char *text, int32_t line) {
    if (text == NULL) {
        nxrt_panic("the pointer is null", line);
    }
    nxrt_string_from(out, text);
}

// A copy of `count` bytes as a `String`, whatever the bytes are.
void nxrt_string_from_bytes(NxString *out, const char *bytes, int32_t count, int32_t line) {
    if (count < 0) {
        nxrt_panic("negative number of bytes", line);
    }
    if (bytes == NULL && count > 0) {
        nxrt_panic("the pointer is null", line);
    }
    nxrt_string_new(out);
    append_bytes(out, bytes, count);
}

void nxrt_string_clone(NxString *out, const NxString *s) {
    nxrt_string_new(out);
    append_bytes(out, s->data, s->len);
}

// Releases the memory of a string. The compiler guarantees that this is
// called exactly once for every string value.
void nxrt_string_drop(NxString *s) {
    if (s->data != NULL) {
        free(s->data);
        block_gone();
    }
}

int32_t nxrt_string_len(const NxString *s) {
    return (int32_t)s->len;
}

int32_t nxrt_string_byte(const NxString *s, int32_t index, int32_t line) {
    if (index < 0 || index >= s->len) {
        nxrt_panic("string index out of range", line);
    }
    return (unsigned char)s->data[index];
}

bool nxrt_string_eq(const NxString *a, const NxString *b) {
    return a->len == b->len && (a->len == 0 || memcmp(a->data, b->data, (size_t)a->len) == 0);
}

void nxrt_string_push(NxString *s, int32_t byte, int32_t line) {
    if (byte < 0 || byte > 255) {
        nxrt_panic("byte value out of range", line);
    }
    char c = (char)byte;
    append_bytes(s, &c, 1);
}

void nxrt_string_push_str(NxString *s, const char *text) {
    append_bytes(s, text, (int64_t)strlen(text));
}

// Text whose length the compiler knows, where the string has no room for
// it: `nxin_string_push_text` does the rest.
void nxrt_string_push_bytes(NxString *s, const char *bytes, int64_t count) {
    append_bytes(s, bytes, count);
}

void nxrt_string_append(NxString *s, const NxString *other) {
    append_bytes(s, other->data, other->len);
}

// Whether a character starts at `index`, if the string is UTF-8: the
// byte there does not continue a character. The end of the string
// counts as a start, so that a part may end there.
bool nxrt_string_is_char_start(const NxString *s, int32_t index, int32_t line) {
    if (index < 0 || index > s->len) {
        nxrt_panic("string index out of range", line);
    }
    return index == s->len || ((unsigned char)s->data[index] & 0xC0) != 0x80;
}

void nxrt_string_slice(NxString *out, const NxString *s, int32_t start, int32_t end, int32_t line) {
    if (start < 0 || end < start || end > s->len) {
        nxrt_panic("string slice out of range", line);
    }
    nxrt_string_new(out);
    append_bytes(out, s->data + start, end - start);
}

void nxrt_string_push_int(NxString *s, int64_t value) {
    // The digits are written from the last one backwards.
    char text[24];
    char *end = text + sizeof text, *at = end;
    uint64_t rest = value < 0 ? 0 - (uint64_t)value : (uint64_t)value;
    do {
        *--at = (char)('0' + rest % 10);
        rest /= 10;
    } while (rest != 0);
    if (value < 0) {
        *--at = '-';
    }
    append_bytes(s, at, end - at);
}

// Appends the shortest text that reads back as the same number.
void nxrt_string_push_float(NxString *s, double value) {
    char text[40];
    int count = 0;
    for (int digits = 15; digits <= 17; digits++) {
        count = snprintf(text, sizeof text, "%.*g", digits, value);
        if (strtod(text, NULL) == value) {
            break;
        }
    }
    append_bytes(s, text, count);
}

// Copies a string into a NUL-terminated buffer if it is made of an
// optional minus sign and then only the bytes that a number can hold.
static char *number_text(const NxString *s, char *small, size_t small_size) {
    char *text = (size_t)s->len < small_size ? small : malloc((size_t)s->len + 1);
    if (text == NULL) {
        nxrt_die("out of memory", 0);
    }
    if (s->len > 0) {
        memcpy(text, s->data, (size_t)s->len);
    }
    text[s->len] = '\0';
    return text;
}

static bool is_digit(char c) {
    return c >= '0' && c <= '9';
}

// Accepts digits with an optional minus sign, fraction and exponent,
// and nothing else: no spaces, no `inf`, no hexadecimal.
bool nxrt_string_to_float(const NxString *s, double *out) {
    char small[64];
    char *text = number_text(s, small, sizeof small);
    const char *p = text;
    bool ok = true;
    if (*p == '-') {
        p++;
    }
    if (!is_digit(*p)) {
        ok = false;
    }
    while (is_digit(*p)) {
        p++;
    }
    if (ok && *p == '.') {
        p++;
        if (!is_digit(*p)) {
            ok = false;
        }
        while (is_digit(*p)) {
            p++;
        }
    }
    if (ok && (*p == 'e' || *p == 'E')) {
        p++;
        if (*p == '+' || *p == '-') {
            p++;
        }
        if (!is_digit(*p)) {
            ok = false;
        }
        while (is_digit(*p)) {
            p++;
        }
    }
    if (ok && p == text + s->len) {
        *out = strtod(text, NULL);
        ok = !isinf(*out);
    } else {
        ok = false;
    }
    if (text != small) {
        free(text);
    }
    return ok;
}

bool nxrt_string_to_int(const NxString *s, int64_t *out) {
    char small[64];
    char *text = number_text(s, small, sizeof small);
    const char *p = text;
    if (*p == '-') {
        p++;
    }
    bool ok = is_digit(*p);
    while (is_digit(*p)) {
        p++;
    }
    if (ok && p == text + s->len) {
        nxrt_errno_set(0);
        *out = strtoll(text, NULL, 10);
        ok = errno == 0;
    } else {
        ok = false;
    }
    if (text != small) {
        free(text);
    }
    return ok;
}

static int64_t hash_bytes(const char *bytes, size_t count) {
    uint64_t h = 14695981039346656037ULL;
    for (size_t i = 0; i < count; i++) {
        h = (h ^ (unsigned char)bytes[i]) * 1099511628211ULL;
    }
    return (int64_t)h;
}

bool nxrt_str_eq(const char *a, const char *b) {
    return strcmp(a, b) == 0;
}

int64_t nxrt_str_hash(const char *text) {
    return hash_bytes(text, strlen(text));
}

int64_t nxrt_string_hash(const NxString *s) {
    return hash_bytes(s->data, (size_t)s->len);
}

// ---- values of any type ----
//
// The compiler emits one NxType for every type of the program. The
// functions below go through a value part by part with its help.

typedef struct NxType NxType;

typedef struct {
    const char *name;
    int64_t offset;
    const NxType *type;
} NxField;

typedef struct {
    const char *name;
    int32_t count;
    const NxField *fields;
} NxVariant;

struct NxType {
    int32_t kind;
    int64_t size;
    const char *name;
    int32_t count;
    const void *parts;
    const NxType *element;
};

enum { NX_I32, NX_I64, NX_F64, NX_BOOL, NX_STR, NX_STRING, NX_LIST, NX_STRUCT, NX_ENUM, NX_ARENA, NX_HANDLE, NX_SHARED, NX_PTR, NX_BOUND };

// A shared value is a heap block: the number of owners, then the value.
typedef struct {
    int64_t count;
} NxShared;

// An arena keeps its values in slots of one heap block. A slot starts
// with a header, and the value follows it. A handle is the index of a
// slot together with the generation the slot had when the value was
// added. Removing a value raises the generation of its slot, so a handle
// to a removed value never matches again, even when the slot is reused.
// The layout must match `%Arena` in the generated LLVM IR.
typedef struct {
    char *data;
    int32_t len;   // slots in use or on the free list
    int32_t cap;   // slots allocated
    int32_t free;  // first free slot, or -1
    int32_t count; // values in the arena
} NxArena;

typedef struct {
    uint32_t generation;
    int32_t next; // NX_FULL, or the next free slot, or -1
} NxSlot;

enum { NX_FULL = -2 };


static char *arena_block(char *old, size_t old_bytes, size_t bytes);

static int64_t stride(int64_t size) {
    return (int64_t)sizeof(NxSlot) + ((size + 7) & ~(int64_t)7);
}

static NxSlot *slot_at(const NxArena *arena, int64_t index, int64_t size) {
    return (NxSlot *)(arena->data + index * stride(size));
}

// The slot a handle names, or NULL if its value is gone.
static NxSlot *find_slot(const NxArena *arena, int64_t handle, int64_t size) {
    uint32_t index = (uint32_t)handle, generation = (uint32_t)((uint64_t)handle >> 32);
    if (index >= (uint32_t)arena->len) {
        return NULL;
    }
    NxSlot *slot = slot_at(arena, index, size);
    return slot->next == NX_FULL && slot->generation == generation ? slot : NULL;
}

void nxrt_arena_new(NxArena *out);
int64_t nxrt_arena_add(NxArena *arena, const void *value, int64_t size);

void nxrt_list_new(NxList *out);
void nxrt_list_push(NxList *list, const void *value, int64_t size);

static int32_t sign(int64_t n) {
    return n < 0 ? -1 : n > 0 ? 1 : 0;
}

static int32_t compare_fields(const NxField *fields, int32_t count, const char *a, const char *b);

// -1 if a comes first, 1 if b does, 0 if neither. Strings are ordered
// by their bytes, a list by its first different element, a struct by
// its first different field, and an enum by its variant, then its values.
int32_t nxrt_compare(const NxType *t, const void *a, const void *b) {
    switch (t->kind) {
    case NX_I32: {
        int32_t x = *(const int32_t *)a, y = *(const int32_t *)b;
        return x < y ? -1 : x > y ? 1 : 0;
    }
    case NX_I64: {
        int64_t x = *(const int64_t *)a, y = *(const int64_t *)b;
        return x < y ? -1 : x > y ? 1 : 0;
    }
    case NX_F64: {
        double x = *(const double *)a, y = *(const double *)b;
        return x < y ? -1 : x > y ? 1 : 0;
    }
    case NX_BOOL:
        return sign((*(const unsigned char *)a & 1) - (*(const unsigned char *)b & 1));
    case NX_STR:
        return sign(strcmp(*(const char *const *)a, *(const char *const *)b));
    case NX_STRING: {
        const NxString *x = a, *y = b;
        int64_t shared = x->len < y->len ? x->len : y->len;
        int order = shared > 0 ? memcmp(x->data, y->data, (size_t)shared) : 0;
        return order != 0 ? sign(order) : sign(x->len - y->len);
    }
    case NX_LIST: {
        const NxList *x = a, *y = b;
        int64_t shared = x->len < y->len ? x->len : y->len;
        for (int64_t i = 0; i < shared; i++) {
            int32_t order = nxrt_compare(t->element, x->data + i * t->element->size, y->data + i * t->element->size);
            if (order != 0) {
                return order;
            }
        }
        return sign(x->len - y->len);
    }
    case NX_STRUCT:
        return compare_fields(t->parts, t->count, a, b);
    case NX_BOUND:
    case NX_PTR: {
        uintptr_t x = *(const uintptr_t *)a, y = *(const uintptr_t *)b;
        return x < y ? -1 : x > y ? 1 : 0;
    }
    case NX_SHARED:
        return nxrt_compare(t->element, *(NxShared *const *)a + 1, *(NxShared *const *)b + 1);
    case NX_HANDLE: {
        uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
        // By slot first, then by generation.
        uint64_t p = x << 32 | x >> 32, q = y << 32 | y >> 32;
        return p < q ? -1 : p > q ? 1 : 0;
    }
    case NX_ARENA: {
        // Slot by slot: an empty slot comes before a value.
        const NxArena *x = a, *y = b;
        int64_t size = t->element->size;
        int32_t shared = x->len < y->len ? x->len : y->len;
        for (int32_t i = 0; i < shared; i++) {
            const NxSlot *p = slot_at(x, i, size), *q = slot_at(y, i, size);
            bool full = p->next == NX_FULL;
            if (full != (q->next == NX_FULL)) {
                return full ? 1 : -1;
            }
            int32_t order = full ? nxrt_compare(t->element, p + 1, q + 1) : 0;
            if (order != 0) {
                return order;
            }
        }
        return sign((int64_t)x->len - y->len);
    }
    default: {
        int32_t x = *(const int32_t *)a, y = *(const int32_t *)b;
        if (x != y) {
            return x < y ? -1 : 1;
        }
        const NxVariant *variant = (const NxVariant *)t->parts + x;
        return compare_fields(variant->fields, variant->count, a, b);
    }
    }
}

static int32_t compare_fields(const NxField *fields, int32_t count, const char *a, const char *b) {
    for (int32_t i = 0; i < count; i++) {
        int32_t order = nxrt_compare(fields[i].type, a + fields[i].offset, b + fields[i].offset);
        if (order != 0) {
            return order;
        }
    }
    return 0;
}

static void clone_fields(const NxField *fields, int32_t count, char *out, const char *in);

// Copies a value together with everything it owns.
void nxrt_clone(const NxType *t, void *out, const void *in) {
    switch (t->kind) {
    case NX_STRING:
        nxrt_string_clone(out, in);
        break;
    case NX_LIST: {
        const NxList *list = in;
        int64_t size = t->element->size;
        char small[64];
        char *element = size <= (int64_t)sizeof small ? small : malloc((size_t)size);
        if (element == NULL) {
            nxrt_die("out of memory", 0);
        }
        nxrt_list_new(out);
        for (int64_t i = 0; i < list->len; i++) {
            nxrt_clone(t->element, element, list->data + i * size);
            nxrt_list_push(out, element, size);
        }
        if (element != small) {
            free(element);
        }
        break;
    }
    case NX_STRUCT:
        memcpy(out, in, (size_t)t->size);
        clone_fields(t->parts, t->count, out, in);
        break;
    case NX_BOUND:
    case NX_SHARED: {
        // Another owner of the same value. A function with its state
        // starts with the number of its owners too.
        NxShared *block = *(NxShared *const *)in;
        __atomic_add_fetch(&block->count, 1, __ATOMIC_SEQ_CST);
        *(NxShared **)out = block;
        break;
    }
    case NX_ARENA: {
        // The copy has the same slots and generations, so a handle to a
        // value of the arena names the copy of that value in the copy.
        const NxArena *arena = in;
        NxArena *copy = out;
        int64_t size = t->element->size;
        *copy = *arena;
        if (arena->data == NULL) {
            break;
        }
        copy->data = arena_block(NULL, 0, (size_t)(arena->cap * stride(size)));
        if (copy->data == NULL) {
            nxrt_die("out of memory", 0);
        }
        block_made();
        for (int32_t i = 0; i < arena->len; i++) {
            const NxSlot *from = slot_at(arena, i, size);
            NxSlot *to = slot_at(copy, i, size);
            *to = *from;
            if (from->next == NX_FULL) {
                nxrt_clone(t->element, to + 1, from + 1);
            }
        }
        break;
    }
    case NX_ENUM: {
        memcpy(out, in, (size_t)t->size);
        const NxVariant *variant = (const NxVariant *)t->parts + *(const int32_t *)in;
        clone_fields(variant->fields, variant->count, out, in);
        break;
    }
    default:
        memcpy(out, in, (size_t)t->size);
    }
}

static void clone_fields(const NxField *fields, int32_t count, char *out, const char *in) {
    for (int32_t i = 0; i < count; i++) {
        nxrt_clone(fields[i].type, out + fields[i].offset, in + fields[i].offset);
    }
}

static void show_quoted(NxString *out, const char *bytes, int64_t count) {
    append_bytes(out, "\"", 1);
    for (int64_t i = 0; i < count; i++) {
        if (bytes[i] == '"' || bytes[i] == '\\') {
            append_bytes(out, "\\", 1);
        }
        append_bytes(out, bytes + i, 1);
    }
    append_bytes(out, "\"", 1);
}

// Appends the text of a value. A string inside another value is quoted.
static void show(const NxType *t, NxString *out, const void *p, bool nested) {
    switch (t->kind) {
    case NX_I32:
        nxrt_string_push_int(out, *(const int32_t *)p);
        break;
    case NX_I64:
        nxrt_string_push_int(out, *(const int64_t *)p);
        break;
    case NX_F64:
        nxrt_string_push_float(out, *(const double *)p);
        break;
    case NX_BOOL:
        nxrt_string_push_str(out, *(const unsigned char *)p & 1 ? "true" : "false");
        break;
    case NX_STR: {
        const char *text = *(const char *const *)p;
        if (nested) {
            show_quoted(out, text, (int64_t)strlen(text));
        } else {
            nxrt_string_push_str(out, text);
        }
        break;
    }
    case NX_STRING: {
        const NxString *s = p;
        if (nested) {
            show_quoted(out, s->data, s->len);
        } else {
            append_bytes(out, s->data, s->len);
        }
        break;
    }
    case NX_LIST: {
        const NxList *list = p;
        append_bytes(out, "[", 1);
        for (int64_t i = 0; i < list->len; i++) {
            if (i > 0) {
                append_bytes(out, ", ", 2);
            }
            show(t->element, out, list->data + i * t->element->size, true);
        }
        append_bytes(out, "]", 1);
        break;
    }
    case NX_BOUND:
        nxrt_string_push_str(out, t->name);
        break;
    case NX_PTR: {
        // A function value is shown as its type.
        if (t->name != NULL) {
            nxrt_string_push_str(out, t->name);
            break;
        }
        char text[32];
        // Not `%p`: what that prints is up to the C library, and the
        // address 0 is `0x0` on macOS and `(nil)` on Linux.
        snprintf(text, sizeof text, "Ptr(0x%llx)", (unsigned long long)*(const uintptr_t *)p);
        nxrt_string_push_str(out, text);
        break;
    }
    case NX_SHARED:
        nxrt_string_push_str(out, "Shared(");
        show(t->element, out, *(NxShared *const *)p + 1, true);
        append_bytes(out, ")", 1);
        break;
    case NX_HANDLE:
        nxrt_string_push_str(out, "Handle(");
        nxrt_string_push_int(out, (int64_t)(uint32_t) * (const uint64_t *)p);
        append_bytes(out, ")", 1);
        break;
    case NX_ARENA: {
        const NxArena *arena = p;
        bool first = true;
        nxrt_string_push_str(out, "Arena[");
        for (int32_t i = 0; i < arena->len; i++) {
            const NxSlot *slot = slot_at(arena, i, t->element->size);
            if (slot->next != NX_FULL) {
                continue;
            }
            if (!first) {
                append_bytes(out, ", ", 2);
            }
            first = false;
            show(t->element, out, slot + 1, true);
        }
        append_bytes(out, "]", 1);
        break;
    }
    case NX_STRUCT: {
        const NxField *fields = t->parts;
        nxrt_string_push_str(out, t->name);
        nxrt_string_push_str(out, t->count > 0 ? " { " : " {");
        for (int32_t i = 0; i < t->count; i++) {
            if (i > 0) {
                append_bytes(out, ", ", 2);
            }
            nxrt_string_push_str(out, fields[i].name);
            append_bytes(out, ": ", 2);
            show(fields[i].type, out, (const char *)p + fields[i].offset, true);
        }
        nxrt_string_push_str(out, t->count > 0 ? " }" : "}");
        break;
    }
    default: {
        const NxVariant *variant = (const NxVariant *)t->parts + *(const int32_t *)p;
        nxrt_string_push_str(out, t->name);
        append_bytes(out, ".", 1);
        nxrt_string_push_str(out, variant->name);
        for (int32_t i = 0; i < variant->count; i++) {
            append_bytes(out, i == 0 ? "(" : ", ", i == 0 ? 1 : 2);
            show(variant->fields[i].type, out, (const char *)p + variant->fields[i].offset, true);
        }
        if (variant->count > 0) {
            append_bytes(out, ")", 1);
        }
    }
    }
}

void nxrt_to_string(const NxType *t, NxString *out, const void *value) {
    nxrt_string_new(out);
    show(t, out, value, false);
}

void nxrt_string_print(const NxString *s) {
    if (s->len > 0) {
        fwrite(s->data, 1, (size_t)s->len, stdout);
    }
    fputc('\n', stdout);
}

// ---- lists ----
//
// A list keeps its elements in one heap block. The compiler passes the
// size of an element in bytes; the layout must match `%List` in the
// generated LLVM IR.

void nxrt_list_new(NxList *out) {
    out->data = NULL;
    out->len = 0;
    out->cap = 0;
}

void nxrt_list_push(NxList *list, const void *value, int64_t size) {
    if (list->len == list->cap) {
        if (list->len >= MOST) {
            nxrt_die("a list cannot have more than 2147483647 elements", 0);
        }
        int64_t cap = list->cap < 4 ? 4 : list->cap * 2;
        if (cap > MOST) {
            cap = MOST;
        }
        // At least one byte, so that a list of empty values still has a block.
        char *data = realloc(list->data, (size_t)(cap * size) + 1);
        if (data == NULL) {
            nxrt_die("out of memory", 0);
        }
        if (list->data == NULL) {
            block_made();
        }
        list->data = data;
        list->cap = cap;
    }
    memcpy(list->data + list->len * size, value, (size_t)size);
    list->len++;
}

void nxrt_list_pop(NxList *list, void *out, int64_t size, int32_t line) {
    if (list->len == 0) {
        nxrt_panic("pop from an empty list", line);
    }
    list->len--;
    memcpy(out, list->data + list->len * size, (size_t)size);
}

// Takes the element at `index` out and closes the gap.
void nxrt_list_remove(NxList *list, void *out, int32_t index, int64_t size, int32_t line) {
    if (index < 0 || index >= list->len) {
        nxrt_panic("list index out of range", line);
    }
    char *at = list->data + index * size;
    memcpy(out, at, (size_t)size);
    list->len--;
    memmove(at, at + size, (size_t)((list->len - index) * size));
}

int32_t nxrt_list_len(const NxList *list) {
    return (int32_t)list->len;
}

void *nxrt_list_at(const NxList *list, int32_t index, int64_t size, int32_t line) {
    if (index < 0 || index >= list->len) {
        nxrt_panic("list index out of range", line);
    }
    return list->data + (int64_t)index * size;
}

void nxrt_list_swap(NxList *list, int32_t a, int32_t b, int64_t size, int32_t line) {
    char *first = nxrt_list_at(list, a, size, line);
    char *second = nxrt_list_at(list, b, size, line);
    for (int64_t i = 0; i < size && first != second; i++) {
        char byte = first[i];
        first[i] = second[i];
        second[i] = byte;
    }
}

// Releases the buffer. The elements have been destroyed by the caller.
void nxrt_list_free(NxList *list) {
    if (list->data != NULL) {
        free(list->data);
        block_gone();
    }
}

// ---- arenas ----

// The memory of an arena starts at a multiple of 64 bytes, the size of
// a line of the cache. `malloc` gives a large block an address that is
// 16 past a multiple of 4096, and a slot of 32 bytes then lies across
// two lines half of the time. A walk over a few hundred values needs
// half as many lines again, which is the difference between fitting in
// the first cache and not on some processors.
//
// The block that `malloc` gave is larger by what the alignment needs,
// and its address is kept in the word before the memory of the arena.
// It grows with `realloc`, which for a large block moves no bytes.
static char *arena_block(char *old, size_t old_bytes, size_t bytes) {
    char *old_raw = old == NULL ? NULL : ((char **)old)[-1];
    size_t old_offset = old == NULL ? 0 : (size_t)(old - old_raw);
    char *raw = realloc(old_raw, bytes + 64 + sizeof(char *));
    if (raw == NULL) {
        return NULL;
    }
    char *data = (char *)(((uintptr_t)raw + sizeof(char *) + 63) & ~(uintptr_t)63);
    // The values are where they were in the block; that is where they
    // belong unless the new block is aligned differently.
    if (old != NULL && raw + old_offset != data) {
        memmove(data, raw + old_offset, old_bytes);
    }
    ((char **)data)[-1] = raw;
    return data;
}

static void arena_release(char *data) {
    free(((char **)data)[-1]);
}

void nxrt_arena_new(NxArena *out) {
    out->data = NULL;
    out->len = 0;
    out->cap = 0;
    out->free = -1;
    out->count = 0;
}

int64_t nxrt_arena_add(NxArena *arena, const void *value, int64_t size) {
    int32_t index = arena->free;
    NxSlot *slot;
    if (index >= 0) {
        slot = slot_at(arena, index, size);
        arena->free = slot->next;
    } else {
        if (arena->len == arena->cap) {
            if (arena->cap > INT32_MAX / 2) {
                nxrt_die("arena is full", 0);
            }
            int32_t cap = arena->cap < 4 ? 4 : arena->cap * 2;
            char *data = arena_block(arena->data, (size_t)(arena->cap * stride(size)), (size_t)(cap * stride(size)));
            if (data == NULL) {
                nxrt_die("out of memory", 0);
            }
            if (arena->data == NULL) {
                block_made();
            }
            arena->data = data;
            arena->cap = cap;
        }
        index = arena->len++;
        slot = slot_at(arena, index, size);
        slot->generation = 1;
    }
    slot->next = NX_FULL;
    memcpy(slot + 1, value, (size_t)size);
    arena->count++;
    return (int64_t)((uint64_t)slot->generation << 32 | (uint32_t)index);
}

bool nxrt_arena_has(const NxArena *arena, int64_t handle, int64_t size) {
    return find_slot(arena, handle, size) != NULL;
}

void *nxrt_arena_at(const NxArena *arena, int64_t handle, int64_t size, int32_t line) {
    NxSlot *slot = find_slot(arena, handle, size);
    if (slot == NULL) {
        nxrt_panic("the value of this handle is not in the arena", line);
    }
    return slot + 1;
}

void nxrt_arena_remove(NxArena *arena, void *out, int64_t handle, int64_t size, int32_t line) {
    NxSlot *slot = (NxSlot *)nxrt_arena_at(arena, handle, size, line) - 1;
    memcpy(out, slot + 1, (size_t)size);
    slot->generation++;
    slot->next = arena->free;
    arena->free = (int32_t)(uint32_t)handle;
    arena->count--;
}

int32_t nxrt_arena_len(const NxArena *arena) {
    return arena->count;
}

// The handles of all values, in the order of their slots.
void nxrt_arena_handles(NxList *out, const NxArena *arena, int64_t size) {
    nxrt_list_new(out);
    for (int32_t i = 0; i < arena->len; i++) {
        const NxSlot *slot = slot_at(arena, i, size);
        if (slot->next == NX_FULL) {
            int64_t handle = (int64_t)((uint64_t)slot->generation << 32 | (uint32_t)i);
            nxrt_list_push(out, &handle, (int64_t)sizeof handle);
        }
    }
}

// Destroys the values that are left with `drop`, if they own anything,
// and releases the block.
void nxrt_arena_free(NxArena *arena, int64_t size, void (*drop)(void *)) {
    if (arena->data == NULL) {
        return;
    }
    for (int32_t i = 0; drop != NULL && i < arena->len; i++) {
        NxSlot *slot = slot_at(arena, i, size);
        if (slot->next == NX_FULL) {
            drop(slot + 1);
        }
    }
    arena_release(arena->data);
    block_gone();
}

// ---- functions with state ----

// A function with its state is a heap block that its owners count, as
// they do for a shared value. The state follows the header and is
// never changed, so owners in different threads can call the function
// at the same time. The layout must match the call in the generated
// LLVM IR.
typedef struct {
    int64_t count;
    void *code;
    void (*drop)(void *);
    int64_t plain;   // not 0: the function takes no state
} NxBound;

void *nxrt_bound_new(const void *state, int64_t size, void *code, void (*drop)(void *), int64_t plain) {
    NxBound *block = malloc(sizeof(NxBound) + (size_t)size);
    if (block == NULL) {
        nxrt_die("out of memory", 0);
    }
    block_made();
    block->count = 1;
    block->code = code;
    block->drop = drop;
    block->plain = plain;
    if (size > 0) {
        memcpy(block + 1, state, (size_t)size);
    }
    return block;
}

// Another owner of the function at an address that the program got
// from one of its owners.
void *nxrt_bound_share(NxBound *block) {
    __atomic_add_fetch(&block->count, 1, __ATOMIC_SEQ_CST);
    return block;
}

// An owner goes away. The last one destroys the state.
void nxrt_bound_drop(NxBound **slot) {
    NxBound *block = *slot;
    if (__atomic_sub_fetch(&block->count, 1, __ATOMIC_SEQ_CST) != 0) {
        return;
    }
    if (block->drop != NULL) {
        block->drop(block + 1);
    }
    free(block);
    block_gone();
}

// ---- shared values ----

// Moves a value to the heap, with one owner.
void *nxrt_shared_new(const void *value, int64_t size) {
    NxShared *block = malloc(sizeof(NxShared) + (size_t)size);
    if (block == NULL) {
        nxrt_die("out of memory", 0);
    }
    block_made();
    block->count = 1;
    memcpy(block + 1, value, (size_t)size);
    return block;
}

// Called by the last owner. Destroys the value with `drop`, if it owns
// anything, and releases the block.
//
// The value may own other shared values, and destroying them comes back
// here. Those are put on a list and handled by the call that is already
// running, so a long chain of shared values does not use up the stack.
void nxrt_shared_release(NxShared *block, void (*drop)(void *)) {
    // The list is the flow's: a `drop` here may wait, and the values
    // that another task releases meanwhile are not for this one.
    NxFlow *flow = here();
    if (flow->in_release) {
        if (flow->releasing_count == flow->releasing_room) {
            flow->releasing_room = flow->releasing_room < 16 ? 16 : flow->releasing_room * 2;
            flow->releasing = realloc(flow->releasing, (size_t)flow->releasing_room * sizeof *flow->releasing);
            if (flow->releasing == NULL) {
                nxrt_die("out of memory", 0);
            }
        }
        flow->releasing[flow->releasing_count++] = (struct NxReleasing){block, drop};
        return;
    }
    flow->in_release = true;
    for (;;) {
        if (drop != NULL) {
            drop(block + 1);
        }
        free(block);
        block_gone();
        if (flow->releasing_count == 0) {
            break;
        }
        flow->releasing_count--;
        block = flow->releasing[flow->releasing_count].block;
        drop = flow->releasing[flow->releasing_count].drop;
    }
    flow->in_release = false;
    free(flow->releasing);
    flow->releasing = NULL;
    flow->releasing_room = 0;
}

// Makes `*slot` the only owner of its value. If there are other owners,
// it gets a copy of the value and leaves the old one to them.
void nxrt_shared_unique(NxShared **slot, const NxType *value, void (*drop)(void *)) {
    NxShared *old = *slot;
    if (__atomic_load_n(&old->count, __ATOMIC_SEQ_CST) == 1) {
        return;
    }
    NxShared *block = malloc(sizeof(NxShared) + (size_t)value->size);
    if (block == NULL) {
        nxrt_die("out of memory", 0);
    }
    block_made();
    block->count = 1;
    nxrt_clone(value, block + 1, old + 1);
    *slot = block;
    // The others still own the old value. If the last of them went away
    // in another thread meanwhile, it is destroyed here.
    if (__atomic_sub_fetch(&old->count, 1, __ATOMIC_SEQ_CST) == 0) {
        nxrt_shared_release(old, drop);
    }
}

// ---- asking tasks to stop ----
//
// A group of tasks has one of these, and each of its tasks runs with
// it as the thread's own. A task is asked to stop, never made to: the
// request is a flag, or a time after which the flag counts as set, and
// every wait that can give "nothing" as its answer looks at it. A
// group that is made inside a task has that task's as its parent, so a
// request reaches the tasks of the tasks.
//
// A task that waits on a socket has to be woken when it is asked. Each
// such task has something of its own that the group can wake: on
// Linux a pipe, which the task waits on beside the socket with `poll`;
// on macOS and the BSDs the `kqueue` that the thread waits with, which
// takes an event from another thread. The group knows these of its
// tasks. One pipe for the group, which every task waits on, was
// measured first: with 16 threads it cost an eighth of the requests a
// server answers, since every wait of every thread went through one
// object of the system.
typedef struct NxStop {
    _Atomic int refs;
    _Atomic int stopped;
    // A reading of the steady clock, or 0 for none.
    _Atomic int64_t deadline;
    // Guards the pipes and the groups below.
    pthread_mutex_t mutex;
    // What wakes each task that waits on sockets: the writing end of
    // its pipe, or its `kqueue`. Where both can be, a pipe is kept as
    // `PIPE_WAKE(end)`, below zero.
    int *pipes;
    int pipe_count, pipe_room;
    struct NxStop *parent;
    // The tasks of this group that are tasks of `tasks.c` and run it now.
    NxFlow *tasks;
    // The groups made inside tasks of this one, and this one's place
    // among those of its parent, or, without one, among `roots`.
    struct NxStop *below, *next, *before;
    // For who looks: its own number, and that of the task that made it.
    int64_t number, maker;
} NxStop;

// The groups that were not made inside a task: through them every task is
// found.
static pthread_mutex_t roots_lock = PTHREAD_MUTEX_INITIALIZER;
static NxStop *roots;

// The same both ways: a pipe end to what is kept, and back.
#define PIPE_WAKE(end) (-(end) - 1)

// The pipe of this thread's task: -1 until it is asked for, -2 if the
// system gave none.
static _Thread_local int wake_read = -1, wake_write = -1;

static int64_t steady_nanos(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

// One for a new group, with one owner. Its parent is the one of the
// thread that makes it.
void *nxrt_stop_new(void) {
    NxStop *stop = calloc(1, sizeof *stop);
    if (stop == NULL) nxrt_die("out of memory", 0);
    atomic_init(&stop->refs, 1);
    pthread_mutex_init(&stop->mutex, NULL);
    // A group made under a limit is inside it, like its tasks.
    atomic_init(&stop->deadline, here()->limit);
    NxStop *parent = here()->stop;
    stop->parent = parent;
    stop->number = new_number();
    stop->maker = atomic_load_explicit(&here()->number, memory_order_relaxed);
    if (parent != NULL) atomic_fetch_add(&parent->refs, 1);
    pthread_mutex_t *lock = parent != NULL ? &parent->mutex : &roots_lock;
    NxStop **first = parent != NULL ? &parent->below : &roots;
    pthread_mutex_lock(lock);
    stop->next = *first;
    if (stop->next != NULL) stop->next->before = stop;
    *first = stop;
    pthread_mutex_unlock(lock);
    return stop;
}

void nxrt_stop_retain(void *handle) {
    atomic_fetch_add(&((NxStop *)handle)->refs, 1);
}

void nxrt_stop_release(void *handle) {
    NxStop *stop = handle;
    while (stop != NULL && atomic_fetch_sub(&stop->refs, 1) == 1) {
        NxStop *parent = stop->parent;
        // Out of the list before the memory goes: a request that walks
        // the list, or who looks, holds its lock.
        pthread_mutex_t *lock = parent != NULL ? &parent->mutex : &roots_lock;
        pthread_mutex_lock(lock);
        if (stop->before != NULL) stop->before->next = stop->next;
        else if (parent != NULL) parent->below = stop->next;
        else roots = stop->next;
        if (stop->next != NULL) stop->next->before = stop->before;
        pthread_mutex_unlock(lock);
        pthread_mutex_destroy(&stop->mutex);
        free(stop->pipes);
        free(stop);
        stop = parent;
    }
}

// Wakes the tasks of a group that wait on sockets, and those of the
// groups below, so that each looks again at the flag and at the times.
static void wake_all(NxStop *stop) {
    pthread_mutex_lock(&stop->mutex);
    for (int i = 0; i < stop->pipe_count; i++) {
        int wake = stop->pipes[i];
#ifdef NX_KQUEUE
        if (wake >= 0) {
            struct kevent user;
            EV_SET(&user, 1, EVFILT_USER, 0, NOTE_TRIGGER, 0, NULL);
            kevent(wake, &user, 1, NULL, 0, NULL);
            continue;
        }
        wake = PIPE_WAKE(wake);
#endif
        // The pipe does not block. One that is full wakes its task
        // already.
        (void)!write(wake, "", 1);
    }
    for (NxFlow *flow = stop->tasks; flow != NULL; flow = flow->group_next) {
        // A thread is woken by its pipe or its `kqueue`, above.
        if (flow->task != NULL) nxrt_task_wake(flow->task);
    }
    for (NxStop *below = stop->below; below != NULL; below = below->next) {
        wake_all(below);
    }
    pthread_mutex_unlock(&stop->mutex);
}

// Asks for a stop now. It cannot be taken back.
void nxrt_stop_now(void *handle) {
    NxStop *stop = handle;
    atomic_store(&stop->stopped, 1);
    wake_all(stop);
}

// A time `wait` nanoseconds after `now`, or the last time the clock can
// tell if that is further.
static int64_t time_after(int64_t now, int64_t wait) {
    return wait > INT64_MAX - now ? INT64_MAX : now + wait;
}

// Asks for a stop `wait` nanoseconds from now, unless an earlier time
// is already set.
void nxrt_stop_by(void *handle, int64_t wait) {
    NxStop *stop = handle;
    int64_t now = steady_nanos();
    int64_t at = wait <= 0 ? now : time_after(now, wait);
    int64_t set = atomic_load(&stop->deadline);
    while (set == 0 || at < set) {
        if (atomic_compare_exchange_weak(&stop->deadline, &set, at)) {
            // A task that sleeps already has not seen this time.
            wake_all(stop);
            return;
        }
    }
}

static bool stop_asked(NxStop *stop, int64_t now) {
    for (; stop != NULL; stop = stop->parent) {
        int64_t deadline = atomic_load(&stop->deadline);
        if (atomic_load(&stop->stopped) || (deadline != 0 && now >= deadline)) return true;
    }
    return false;
}

// True if what this thread runs is to give up its waits: its task was
// asked to stop, or the call is over its limit.
static bool here_asked(int64_t now) {
    NxFlow *flow = here();
    if (flow->limit != 0 && now >= flow->limit) return true;
    return flow->stop != NULL && stop_asked(flow->stop, now);
}

// Limits the call that this thread runs from here on to `wait`
// nanoseconds; 0 or less sets none. A limit that ends sooner stays.
// Returns what `nxrt_limit_leave` puts back.
int64_t nxrt_limit_enter(int64_t wait) {
    NxFlow *flow = here();
    int64_t before = flow->limit;
    if (wait > 0) {
        int64_t at = time_after(steady_nanos(), wait);
        if (before == 0 || at < before) flow->limit = at;
    }
    return before;
}

void nxrt_limit_leave(int64_t before) {
    here()->limit = before;
}

// Tells the group of this thread's task what wakes the task. False
// without memory for it.
static bool wake_known(int wake) {
    NxStop *stop = here()->stop;
    pthread_mutex_lock(&stop->mutex);
    if (stop->pipe_count == stop->pipe_room) {
        int room = stop->pipe_room == 0 ? 16 : stop->pipe_room * 2;
        int *grown = realloc(stop->pipes, (size_t)room * sizeof *grown);
        if (grown == NULL) {
            pthread_mutex_unlock(&stop->mutex);
            return false;
        }
        stop->pipes = grown;
        stop->pipe_room = room;
    }
    stop->pipes[stop->pipe_count++] = wake;
    pthread_mutex_unlock(&stop->mutex);
    return true;
}

static void wake_forgotten(NxStop *stop, int wake) {
    pthread_mutex_lock(&stop->mutex);
    for (int i = 0; i < stop->pipe_count; i++) {
        if (stop->pipes[i] == wake) {
            stop->pipes[i] = stop->pipes[--stop->pipe_count];
            break;
        }
    }
    pthread_mutex_unlock(&stop->mutex);
}

#ifdef NX_KQUEUE
// The `kqueue` this thread waits with: -1 until it is asked for, -2 if
// the system gave none. `poll` is not used where there is `kqueue`:
// on macOS each call of it costs time for every socket the program has
// open, and a server with 10,000 idle connections was measured to
// answer half as many requests through it.
static _Thread_local int thread_queue = -1;

static int queue_of_thread(void) {
    if (thread_queue != -1) return thread_queue;
    thread_queue = -2;
    int queue = kqueue();
    if (queue < 0) return -2;
    fcntl(queue, F_SETFD, FD_CLOEXEC);
    if (here()->stop != NULL) {
        // The event that a request to stop sets off. It tells of one
        // trigger once; the flag and the times are what stay.
        struct kevent wake;
        EV_SET(&wake, 1, EVFILT_USER, EV_ADD | EV_CLEAR, 0, 0, NULL);
        if (kevent(queue, &wake, 1, NULL, 0, NULL) < 0 || !wake_known(queue)) {
            close(queue);
            return -2;
        }
    }
    thread_queue = queue;
    return queue;
}
#endif

// What a group keeps for the writing end of a pipe.
static int pipe_kept(int end) {
#ifdef NX_KQUEUE
    return PIPE_WAKE(end);
#else
    return end;
#endif
}

// The number of a group, for `nxrt_purpose`.
int64_t nxrt_stop_number(void *handle) { return ((NxStop *)handle)->number; }

// The thread runs a task of this group from here on, or, with NULL,
// has run it: what wakes the task is taken from its group and closed.
// The group is alive at both calls; the task owns it.
void nxrt_stop_enter(void *handle) {
    NxFlow *flow = here();
    NxStop *old = flow->stop, *stop = handle;
    if (flow->task == NULL) {
#ifdef NX_KQUEUE
        if (thread_queue >= 0) {
            if (old != NULL) wake_forgotten(old, thread_queue);
            close(thread_queue);
        }
        thread_queue = -1;
#endif
        if (old != NULL && wake_read >= 0) {
            wake_forgotten(old, pipe_kept(wake_write));
            close(wake_read);
            close(wake_write);
        }
        wake_read = wake_write = -1;
    }
    flow->stop = stop;
    if (old != NULL) {
        pthread_mutex_lock(&old->mutex);
        *flow->group_link = flow->group_next;
        if (flow->group_next != NULL) flow->group_next->group_link = flow->group_link;
        pthread_mutex_unlock(&old->mutex);
    }
    // The thread goes on to another task, or to none.
    if (flow->labelled != 0) nxrt_label("", 0, "", 0);
    if (flow->frame != NULL) leave_all(flow);
    atomic_store_explicit(&flow->number, stop != NULL ? new_number() : 0, memory_order_relaxed);
    if (stop == NULL) return;
    atomic_store_explicit(&flow->begun, steady_nanos(), memory_order_relaxed);
    pthread_mutex_lock(&stop->mutex);
    flow->group_next = stop->tasks;
    if (stop->tasks != NULL) stop->tasks->group_link = &flow->group_next;
    flow->group_link = &stop->tasks;
    stop->tasks = flow;
    pthread_mutex_unlock(&stop->mutex);
}

// The end of this task's pipe to wait on, or -1 if there is none.
static int task_wake(void) {
    if (wake_read != -1) return wake_read < 0 ? -1 : wake_read;
    int ends[2];
    wake_read = -2;
    if (pipe(ends) < 0) return -1;
    for (int i = 0; i < 2; i++) {
        fcntl(ends[i], F_SETFD, FD_CLOEXEC);
        fcntl(ends[i], F_SETFL, fcntl(ends[i], F_GETFL) | O_NONBLOCK);
    }
    if (!wake_known(pipe_kept(ends[1]))) {
        close(ends[0]);
        close(ends[1]);
        return -1;
    }
    wake_read = ends[0];
    wake_write = ends[1];
    // A request made before the pipe was known wrote nothing to it;
    // the wait looks at the flag after this, and so misses nothing.
    return wake_read;
}

// True if this handle, or a group above it, was asked to stop.
int32_t nxrt_stop_asked(void *handle) {
    return stop_asked(handle, steady_nanos());
}

// True if the task that this thread runs was asked to stop, or the
// call it runs is over its limit.
int32_t nxrt_stopped(void) {
    return here_asked(steady_nanos());
}

void nxrt_shield_enter(void) { here()->shields++; }

void nxrt_shield_leave(void) { here()->shields--; }

// True if a wait of this thread is to be given up when asked: it runs a
// task, which can be asked to stop, or a call with a limit, and is not
// behind a shield.
int32_t nxrt_stoppable(void) {
    NxFlow *flow = here();
    return flow->shields == 0 && (flow->stop != NULL || flow->limit != 0);
}

// How long until the nearest time at which this thread's task is to
// stop, in nanoseconds, or -1 if there is no such time.
int64_t nxrt_stop_left(void) {
    int64_t now = steady_nanos();
    int64_t nearest = -1;
    NxFlow *flow = here();
    if (flow->limit != 0) nearest = flow->limit > now ? flow->limit - now : 0;
    for (NxStop *stop = flow->stop; stop != NULL; stop = stop->parent) {
        int64_t deadline = atomic_load(&stop->deadline);
        if (deadline != 0) {
            int64_t left = deadline > now ? deadline - now : 0;
            if (nearest < 0 || left < nearest) nearest = left;
        }
    }
    return nearest;
}

// How long one sleep in the system is at most, in nanoseconds: 1000
// seconds. A longer wait sleeps again. The system does not take every
// number that fits in 64 bits.
#define LONGEST_SLEEP 1000000000000

// How long from `now` until the wait is to look again: the caller's
// time, or the time at which the task is to stop or the
// call is over its limit, if that is sooner.
// -1 for no end.
static int64_t wait_left(int64_t wait, int64_t end, int64_t now) {
    int64_t left = wait < 0 ? -1 : end > now ? end - now : 0;
    NxFlow *flow = here();
    if (flow->limit != 0 && (left < 0 || flow->limit - now < left)) left = flow->limit > now ? flow->limit - now : 0;
    for (NxStop *stop = flow->stop; stop != NULL; stop = stop->parent) {
        int64_t deadline = atomic_load(&stop->deadline);
        if (deadline != 0 && (left < 0 || deadline - now < left)) left = deadline > now ? deadline - now : 0;
    }
    return left;
}

// The wait with `poll`.
static int32_t wait_with_poll(int32_t fd, int32_t events, int64_t wait) {
    int64_t start = steady_nanos();
    int64_t end = wait < 0 ? 0 : time_after(start, wait);
    struct pollfd set[2];
    int count = 0;
    // Where the pipe is in `set`, once it is there.
    int woken = -1;
    if (fd >= 0) set[count++] = (struct pollfd){fd, (short)events, 0};
    // Without the pipe in the wait, look again soon. That is so for
    // the first 10 milliseconds of a wait on a socket: most such waits
    // are over by then, and the pipe beside the socket was measured to
    // cost a server a tenth of its requests. A wait that lasts longer
    // has the pipe from then on and is woken at once.
    bool blind = here()->stop != NULL;
    for (;;) {
        if (blind && (fd < 0 || steady_nanos() - start >= 10000000)) {
            int wake = task_wake();
            if (wake >= 0) {
                woken = count;
                set[count++] = (struct pollfd){wake, POLLIN, 0};
                blind = false;
            } else if (fd < 0) {
                // No pipe to be had: 20 milliseconds at a time.
                start = INT64_MAX;
            }
        }
        int64_t now = steady_nanos();
        // After the pipe is known to the group, so that a request is
        // seen here or wakes the wait below.
        if (here_asked(now)) return 2;
        // A wait of no time still asks the system once.
        bool last = wait >= 0 && end <= now;
        int64_t left = wait_left(wait, end, now);
        int64_t slice = fd >= 0 && start != INT64_MAX && now - start < 10000000 ? 10000000 - (now - start) : 20000000;
        if (blind && (left < 0 || left > slice)) left = slice;
        // A long wait is taken in parts; and rounded up, so that a
        // short one is not a busy loop.
        if (left > LONGEST_SLEEP) left = LONGEST_SLEEP;
        int millis = left < 0 ? -1 : (int)((left + 999999) / 1000000);
        int ready = poll(set, (nfds_t)count, millis);
        if (ready < 0 && errno != EINTR) return -errno;
        if (ready > 0 && fd >= 0 && set[0].revents != 0) return 0;
        if (ready > 0 && woken >= 0 && set[woken].revents != 0) {
            // Empty it, or every wait from now on would end at once.
            char bytes[64];
            while (read(set[woken].fd, bytes, sizeof bytes) > 0) {
            }
        }
        if (last) return here_asked(steady_nanos()) ? 2 : 1;
    }
}

// Whether `fd` is ready now: 1, 0, or an error number negated.
static int32_t ready_now(int32_t fd, int32_t events) {
    struct pollfd set = {fd, (short)events, 0};
    int ready = poll(&set, 1, 0);
    // A task that has waited may be on another thread than before.
    if (ready < 0) return *nxrt_errno() == EINTR ? 0 : -*nxrt_errno();
    return ready > 0;
}

// The wait of a task: it is put down until there is something to see,
// and the worker goes on with others. Nothing of the thread is used,
// which the other tasks share.
static int32_t wait_in_task(int32_t fd, int32_t events, int64_t wait) {
    int64_t now = steady_nanos();
    int64_t end = wait < 0 ? 0 : time_after(now, wait);
    // The others have their turn also when this one does not wait: a
    // task that asks again and again would else keep its worker.
    if (wait == 0 || here_asked(now)) nxrt_task_yield();
    for (;;) {
        if (here_asked(now)) return 2;
        if (wait >= 0 && end <= now) {
            int32_t ready = fd >= 0 ? ready_now(fd, events) : 0;
            return ready > 0 ? 0 : ready < 0 ? ready : 1;
        }
        // It is put down also when there is something to see at once: a
        // socket that is always ready, as a listener is when no
        // descriptor is left to take its connections with, would else
        // never let its task give the worker up.
        int32_t came = nxrt_task_park(fd, events, wait_left(wait, end, now));
        if (came > 0) return 0;
        if (came < 0) {
            // What the system cannot watch, such as a file, is ready at
            // all times, or it is looked at every millisecond.
            nxrt_task_yield();
            int32_t ready = ready_now(fd, events);
            if (ready != 0) return ready > 0 ? 0 : ready;
            nxrt_task_park(-1, 0, 1000000);
        }
        now = steady_nanos();
    }
}

// Waits until `fd` is ready for `events` (as `poll` names them: POLLIN
// or POLLOUT), for at most `wait` nanoseconds; below zero waits without
// end. `fd` below zero waits for the time alone. Returns 0 when ready,
// 1 when the time is over, 2 when the task of this thread was asked to
// stop, or an error number negated (`nxrt_wait_fd`, below).
static int32_t wait_fd(int32_t fd, int32_t events, int64_t wait) {
    if (nxrt_task_self() != NULL) return wait_in_task(fd, events, wait);
#ifdef NX_KQUEUE
    int queue = queue_of_thread();
    if (queue < 0) return wait_with_poll(fd, events, wait);
    int64_t end = wait < 0 ? 0 : time_after(steady_nanos(), wait);
    int16_t filter = (events & POLLOUT) ? EVFILT_WRITE : EVFILT_READ;
    // Told of once and then out of the set by itself. Given at every
    // call: adding what is there changes nothing.
    struct kevent change;
    EV_SET(&change, fd, filter, EV_ADD | EV_ONESHOT, 0, 0, NULL);
    int32_t result;
    for (;;) {
        int64_t now = steady_nanos();
        if (here_asked(now)) {
            result = 2;
            break;
        }
        int64_t left = wait_left(wait, end, now);
        // A wait of no time still asks the system once.
        bool last = wait >= 0 && end <= now;
        if (left > LONGEST_SLEEP) left = LONGEST_SLEEP;
        struct timespec time = {(time_t)(left / 1000000000), (long)(left % 1000000000)};
        struct kevent event;
        int count = kevent(queue, &change, fd >= 0 ? 1 : 0, &event, 1, left < 0 ? NULL : &time);
        if (count < 0) {
            if (errno == EINTR) continue;
            return -errno;
        }
        if (count > 0 && fd >= 0 && (int32_t)event.ident == fd && event.filter == filter) {
            // An error here is one of adding the socket to the set.
            return (event.flags & EV_ERROR) && event.data != 0 ? -(int32_t)event.data : 0;
        }
        if (count > 0 && event.filter != EVFILT_USER) {
            // Left from a wait that ended another way: out with it.
            struct kevent old;
            EV_SET(&old, event.ident, event.filter, EV_DELETE, 0, 0, NULL);
            kevent(queue, &old, 1, NULL, 0, NULL);
        }
        if (count == 0 && last) {
            result = here_asked(steady_nanos()) ? 2 : 1;
            break;
        }
    }
    if (fd >= 0) {
        // The socket is not waited for any more.
        EV_SET(&change, fd, filter, EV_DELETE, 0, 0, NULL);
        kevent(queue, &change, 1, NULL, 0, NULL);
    }
    return result;
#else
    return wait_with_poll(fd, events, wait);
#endif
}

int32_t nxrt_wait_fd(int32_t fd, int32_t events, int64_t wait) {
    // A look at what is ready is no wait, and who connects has said so.
    if (wait == 0 || atomic_load_explicit(&here()->why, memory_order_relaxed) != 0) return wait_fd(fd, events, wait);
    nxrt_waits(fd < 0 ? WAITS_TIME : (events & POLLOUT) ? WAITS_WRITE : WAITS_READ, fd);
    int32_t result = wait_fd(fd, events, wait);
    nxrt_waits_no_more();
    return result;
}

// ---- a look at all tasks ----

int32_t nxrt_task_doing(void *task, int64_t *since);

// One task as it was when it was looked at.
typedef struct {
    int64_t number, maker, group, begun;
    // Which it is, for who waits for a lock that it had.
    int64_t self;
    // 0 if it runs, 1 if it waits, 2 if it could run and no thread has
    // come to it; and since when, on the steady clock, or 0 if that is not
    // known.
    int64_t doing, since;
    int64_t why, on;
    int64_t labelled;
    char label[LABEL];
    // The other side of the connection that it waits for.
    char peer[80];
    // The number of the trace it is in, or nothing.
    char trace[33];
} NxSeen;

typedef struct {
    int64_t now, started;
    // How many there were, and how many of them waited, or could run.
    int64_t all, waiting, ready;
    int64_t count, most;
    NxSeen *seen;
    // Tells the other side of a descriptor.
    int32_t (*peer)(int32_t fd, char *into, int32_t room);
} NxLook;

static bool younger(const NxSeen *a, const NxSeen *b) { return a->begun > b->begun; }

// `seen` is a heap with the youngest at the front: once there are `most`,
// an older one, as `one` then is, takes its place, and the oldest are left.
static void keep(NxLook *look, const NxSeen *one) {
    int64_t at;
    if (look->count < look->most) {
        at = look->count++;
        while (at > 0 && younger(one, &look->seen[(at - 1) / 2])) {
            look->seen[at] = look->seen[(at - 1) / 2];
            at = (at - 1) / 2;
        }
    } else {
        at = 0;
        for (;;) {
            int64_t below = 2 * at + 1;
            if (below >= look->count) break;
            if (below + 1 < look->count && younger(&look->seen[below + 1], &look->seen[below])) below++;
            if (!younger(&look->seen[below], one)) break;
            look->seen[at] = look->seen[below];
            at = below;
        }
    }
    look->seen[at] = *one;
}

static int older_first(const void *a, const void *b) {
    const NxSeen *one = a, *other = b;
    return one->begun < other->begun ? -1 : one->begun > other->begun ? 1 : one->number < other->number ? -1 : one->number > other->number;
}

// Not inside `look_through`, which may call itself often on a small stack.
__attribute__((noinline)) static void look_at(NxLook *look, NxFlow *flow, const NxStop *stop) {
    NxSeen one = {0};
    one.self = (int64_t)(intptr_t)flow;
    one.number = atomic_load_explicit(&flow->number, memory_order_relaxed);
    one.begun = atomic_load_explicit(&flow->begun, memory_order_relaxed);
    if (stop != NULL) {
        one.maker = stop->maker;
        one.group = stop->number;
    }
    one.why = atomic_load_explicit(&flow->why, memory_order_relaxed);
    if (flow->task != NULL) one.doing = nxrt_task_doing(flow->task, &one.since);
    else one.doing = one.why != 0;
    // The system is asked for a name with the thread, which waits there.
    if (one.why == WAITS_NAME) one.doing = 1;
    if (one.doing == 1 && one.why != 0) {
        one.on = atomic_load_explicit(&flow->on, memory_order_relaxed);
        one.since = atomic_load_explicit(&flow->since, memory_order_relaxed);
    }
    look->all++;
    if (one.doing == 1) look->waiting++;
    if (one.doing == 2) look->ready++;
    label_lock(flow);
    one.labelled = flow->labelled;
    memcpy(one.label, flow->label, sizeof one.label);
    if (one.why == WAITS_NAME || one.why == WAITS_CONNECT) memcpy(one.peer, flow->at, sizeof one.peer);
    uint64_t high = 0, low = 0;
    if (flow->frame != NULL && flow->frame->traced != NULL) {
        high = flow->frame->traced->high;
        low = flow->frame->traced->low;
    }
    label_unlock(flow);
    if (look->count == look->most && (look->most == 0 || !younger(&look->seen[0], &one))) return;
    if ((high | low) != 0) snprintf(one.trace, sizeof one.trace, "%016llx%016llx", (unsigned long long)high, (unsigned long long)low);
    if (one.doing == 1 && (one.why == WAITS_READ || one.why == WAITS_WRITE)) {
        int32_t length = look->peer((int32_t)one.on, one.peer, sizeof one.peer - 1);
        one.peer[length > 0 && length < (int32_t)sizeof one.peer ? length : 0] = 0;
    }
    keep(look, &one);
}

// The tasks of a group and of those below it. The lock of the group is
// held, so none of its tasks ends meanwhile.
static void look_through(NxLook *look, NxStop *stop) {
    pthread_mutex_lock(&stop->mutex);
    for (NxFlow *flow = stop->tasks; flow != NULL; flow = flow->group_next) look_at(look, flow, stop);
    for (NxStop *below = stop->below; below != NULL; below = below->next) look_through(look, below);
    pthread_mutex_unlock(&stop->mutex);
}

// Looks at the first thread and at every task that has begun, and keeps
// the `most` oldest. `nxrt_look_free` ends it.
void *nxrt_look(int64_t most, int32_t (*peer)(int32_t fd, char *into, int32_t room)) {
    NxLook *look = calloc(1, sizeof *look);
    if (look != NULL) look->seen = calloc((size_t)most + 1, sizeof *look->seen);
    if (look == NULL || look->seen == NULL) nxrt_die("out of memory", 0);
    look->most = most;
    look->peer = peer;
    look->started = started_at;
    look_at(look, flow_of_main, NULL);
    pthread_mutex_lock(&roots_lock);
    for (NxStop *stop = roots; stop != NULL; stop = stop->next) look_through(look, stop);
    pthread_mutex_unlock(&roots_lock);
    qsort(look->seen, (size_t)look->count, sizeof *look->seen, older_first);
    look->now = steady_nanos();
    return look;
}

// What `std/inspect` reads of a look, by number: of all of it, and of the
// task at `at`, the oldest first.
int64_t nxrt_look_number(void *handle, int32_t which) {
    NxLook *look = handle;
    int64_t numbers[] = {look->now, look->started, look->all, look->waiting, look->ready, look->count};
    return numbers[which];
}

int64_t nxrt_look_task(void *handle, int32_t at, int32_t which) {
    NxSeen *one = &((NxLook *)handle)->seen[at];
    int64_t numbers[] = {one->number, one->maker, one->group, one->begun, one->doing, one->since, one->why, one->on, one->labelled, one->self};
    return numbers[which];
}

const char *nxrt_look_text(void *handle, int32_t at, int32_t which) {
    NxSeen *one = &((NxLook *)handle)->seen[at];
    return which == 0 ? one->label : which == 1 ? one->peer : one->trace;
}

void nxrt_look_free(void *handle) {
    NxLook *look = handle;
    free(look->seen);
    free(look);
}
