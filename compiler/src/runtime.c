// Runtime support for programs built by the NEXUS bootstrap compiler.
// The compiler embeds this file and compiles it together with each program.

#include <errno.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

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

_Noreturn void nxrt_panic(const char *message, int32_t line) {
    fflush(NULL);
    int32_t file = line / 1000000;
    if (file > 0) {
        dprintf(2, "panic: %s (%s, line %d)\n", message, nxrt_files[file], line % 1000000);
    } else {
        dprintf(2, "panic: %s (line %d)\n", message, line);
    }
    exit(101);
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
    char *data = realloc(s->data, (size_t)size);
    if (data == NULL) {
        nxrt_panic("out of memory", 0);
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
        memcpy(s->data + s->len, bytes, (size_t)count);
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
        nxrt_panic("out of memory", 0);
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
        errno = 0;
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
            nxrt_panic("out of memory", 0);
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
            nxrt_panic("out of memory", 0);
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
        int64_t cap = list->cap < 4 ? 4 : list->cap * 2;
        // At least one byte, so that a list of empty values still has a block.
        char *data = realloc(list->data, (size_t)(cap * size) + 1);
        if (data == NULL) {
            nxrt_panic("out of memory", 0);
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
                nxrt_panic("arena is full", 0);
            }
            int32_t cap = arena->cap < 4 ? 4 : arena->cap * 2;
            char *data = arena_block(arena->data, (size_t)(arena->cap * stride(size)), (size_t)(cap * stride(size)));
            if (data == NULL) {
                nxrt_panic("out of memory", 0);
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
        nxrt_panic("out of memory", 0);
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
        nxrt_panic("out of memory", 0);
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
    typedef struct {
        NxShared *block;
        void (*drop)(void *);
    } Waiting;
    static _Thread_local Waiting *waiting = NULL;
    static _Thread_local int64_t count = 0, cap = 0;
    static _Thread_local bool running = false;
    if (running) {
        if (count == cap) {
            cap = cap < 16 ? 16 : cap * 2;
            waiting = realloc(waiting, (size_t)cap * sizeof *waiting);
            if (waiting == NULL) {
                nxrt_panic("out of memory", 0);
            }
        }
        waiting[count++] = (Waiting){block, drop};
        return;
    }
    running = true;
    for (;;) {
        if (drop != NULL) {
            drop(block + 1);
        }
        free(block);
        block_gone();
        if (count == 0) {
            break;
        }
        count--;
        block = waiting[count].block;
        drop = waiting[count].drop;
    }
    running = false;
    free(waiting);
    waiting = NULL;
    cap = 0;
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
        nxrt_panic("out of memory", 0);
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
