// What both sides of HTTP/2 need, the server in `http2.c` and the client
// in `http2_client.c`.
#ifndef NX_HTTP2_H
#define NX_HTTP2_H

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <nghttp2/nghttp2.h>

// The head of a frame, and the most bytes that one with its head has here:
// the largest payload that a peer takes unless it says more, which is
// never used, and a byte for the padding.
#define FRAME_HEAD 9
#define FRAME_MOST (FRAME_HEAD + 16384 + 1)

// Header fields that go on after this many times the limit on them end
// the connection, not only the request.
#define HEAD_TOO_MUCH 8

// The most `CONTINUATION` frames that one block of header fields may
// have: as in nghttp2, whose versions before 1.61 have no limit.
#define CONTINUATIONS 8

// Bytes that grow.
struct bytes {
    char *at;
    size_t length;
    size_t room;
};

static inline bool add(struct bytes *bytes, const void *from, size_t count) {
    if (count > bytes->room - bytes->length) {
        size_t room = bytes->room < 256 ? 256 : bytes->room;
        while (room - bytes->length < count) room *= 2;
        char *at = realloc(bytes->at, room);
        if (at == NULL) return false;
        bytes->at = at;
        bytes->room = room;
    }
    if (count > 0) memcpy(bytes->at + bytes->length, from, count);
    bytes->length += count;
    return true;
}

static inline void drop(struct bytes *bytes) {
    free(bytes->at);
    *bytes = (struct bytes){0};
}

// The header fields in `block`: name, zero byte, value, zero byte for
// each. NULL without memory; they point into the block.
static inline nghttp2_nv *fields_of(char *block, size_t length, size_t *count) {
    size_t zeros = 0;
    for (size_t i = 0; i < length; i++) zeros += block[i] == 0;
    *count = zeros / 2;
    nghttp2_nv *fields = calloc(*count, sizeof *fields);
    if (fields == NULL) return NULL;
    for (size_t i = 0; i < *count; i++) {
        fields[i].name = (uint8_t *)block;
        fields[i].namelen = strlen(block);
        block += fields[i].namelen + 1;
        fields[i].value = (uint8_t *)block;
        fields[i].valuelen = strlen(block);
        block += fields[i].valuelen + 1;
    }
    return fields;
}

static inline bool is(const uint8_t *name, size_t length, const char *expected) { return length == strlen(expected) && memcmp(name, expected, length) == 0; }

// The frames of a session that are to be sent, as many as fit into `room`,
// which is more than one of them. `left` keeps from `left_at` on the frame
// that did not fit. Below zero if the connection cannot go on.
static inline int32_t give_frames(nghttp2_session *session, struct bytes *left, size_t *left_at, char *into, int32_t room) {
    int32_t gave = 0;
    for (;;) {
        size_t rest = left->length - *left_at;
        if (rest > 0) {
            if (rest > (size_t)(room - gave)) rest = (size_t)(room - gave);
            memcpy(into + gave, left->at + *left_at, rest);
            *left_at += rest;
            gave += (int32_t)rest;
            if (*left_at < left->length) return gave;
            drop(left);
            *left_at = 0;
        }
        if (room - gave < FRAME_MOST) return gave;
        const uint8_t *frame;
        ssize_t count = nghttp2_session_mem_send(session, &frame);
        if (count < 0) return -1;
        if (count == 0) return gave;
        if (count <= room - gave) {
            memcpy(into + gave, frame, (size_t)count);
            gave += (int32_t)count;
        } else if (!add(left, frame, (size_t)count)) {
            return -1;
        }
    }
}

#endif
