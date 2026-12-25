// Runtime support for programs built by the NEXUS bootstrap compiler.
// The compiler embeds this file and compiles it together with each program.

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

// Number of heap blocks currently owned by the program.
static int64_t live_blocks = 0;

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
    if (live_blocks != 0 && getenv("NEXUS_LEAK_CHECK") != NULL) {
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
    int64_t cap = s->cap < 8 ? 8 : s->cap * 2;
    if (cap < needed) {
        cap = needed;
    }
    char *data = realloc(s->data, (size_t)cap);
    if (data == NULL) {
        nxrt_panic("out of memory", 0);
    }
    if (s->data == NULL) {
        live_blocks++;
    }
    s->data = data;
    s->cap = cap;
}

static void append_bytes(NxString *s, const char *bytes, int64_t count) {
    if (count > 0) {
        reserve(s, count);
        memcpy(s->data + s->len, bytes, (size_t)count);
        s->len += count;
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

void nxrt_string_clone(NxString *out, const NxString *s) {
    nxrt_string_new(out);
    append_bytes(out, s->data, s->len);
}

// Releases the memory of a string. The compiler guarantees that this is
// called exactly once for every string value.
void nxrt_string_drop(NxString *s) {
    if (s->data != NULL) {
        free(s->data);
        live_blocks--;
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
typedef struct {
    char *data;
    int64_t len;
    int64_t cap;
} NxList;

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
            live_blocks++;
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
        live_blocks--;
    }
}
