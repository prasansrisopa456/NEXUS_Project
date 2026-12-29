// What std/net/http2.nx needs from nghttp2: one connection of a server,
// as bytes that go in and bytes that come out. Nothing here touches a
// socket, waits, or keeps anything outside the connection that it was
// given, and a connection is used by one turn at a time, so it does not
// matter on which thread or task that turn runs.
//
// nghttp2 reads and writes frames, HPACK, the states of the streams, and
// flow control. Here is what it leaves to its user: the header fields
// and the body of each request, what is still to be sent of each answer,
// and the limits on size, time, and work that `http2.Limits` names.
//
// The functions of nghttp2 with `ssize_t` are used, because those that
// replace them are newer than the library of some systems.
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <nghttp2/nghttp2.h>

#define FOREVER INT64_MAX
#define SECOND 1000000000

// The bytes that a client says first, and those of the head of a frame.
#define PREFACE 24
#define FRAME_HEAD 9
// The most bytes that a frame with its head has here: the largest
// payload that a peer takes unless it says more, which is never used,
// and a byte for the padding.
#define FRAME_MOST (FRAME_HEAD + 16384 + 1)

// Header fields that go on after this many times the limit on them end
// the connection, not only the request.
#define HEAD_TOO_MUCH 8

// How many of the streams that came last are remembered after they have
// closed.
#define KNOWN 128

// The most `CONTINUATION` frames that one block of header fields may
// have: as in nghttp2, whose versions before 1.61 have no limit.
#define CONTINUATIONS 8

// An answer that the client has not taken by its time gets as much time
// again if the connection took this many bytes meanwhile, whoever they
// were for: with the 30 seconds of `write_time`, 35 KB in a second.
#define TAKES_WELL (1 << 20)

// The window of the connection: the most that can still come once no more
// room is given.
#define WINDOW (1 << 20)

// Bytes that grow.
struct bytes {
    char *at;
    size_t length;
    size_t room;
};

static bool add(struct bytes *bytes, const void *from, size_t count) {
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

static void drop(struct bytes *bytes) {
    free(bytes->at);
    *bytes = (struct bytes){0};
}

struct stream {
    int32_t id;
    // Among the streams that are open, and among those whose request is
    // to be answered.
    struct stream *before, *after, *next_ready;
    // Name, zero byte, value, zero byte, for each header field, and their
    // size as RFC 9113 counts it (6.5.2).
    struct bytes head;
    int64_t head_size;
    struct bytes body;
    // What of the answer nghttp2 has not taken yet starts at `out_at`.
    struct bytes out;
    size_t out_at;
    bool out_ended;
    // The header fields that go after the body, as those in `head`.
    struct bytes trailer;
    // The status of an answer that no handler gives, such as 413.
    int32_t wrong;
    // The header fields are all here; the request is; it was given out,
    // or waits to be.
    bool has_head, whole, given;
    bool expects;
    // In the list of those that are ready.
    bool queued;
    // `http2.nx` is to say whether the handler gets the request before its
    // body; it does; and nobody reads that body any more.
    bool asks, early, left;
    // `content-length` is more than a body may have.
    bool too_long;
    // The bytes of such a body that are in the server, and those that came
    // while it was asked about, for which no room was given yet.
    int64_t unread, held;
    // By when the body must be here, and what is to be sent be sent: 0
    // while there is no such time.
    int64_t body_by, sent_by;
    // `gave` of the connection when `sent_by` was set.
    int64_t gave;
};

struct nxh2 {
    nghttp2_session *session;
    // From `http2.Limits`.
    int64_t most_head, most_body, most_bodies;
    int64_t head_time, body_time, idle_time, write_time;
    int64_t overhead;
    int32_t resets, resets_second;

    int64_t now;
    struct stream *open;
    int32_t open_count;
    struct stream *ready, **ready_end;
    // The numbers of streams that have closed, for `nxh2_closed`.
    struct bytes closed;
    size_t closed_at;
    // The bytes of the bodies that are here, and that handlers have.
    int64_t bodies;
    // Whether requests are asked about, and for how many bytes of their
    // bodies the client has not been given room on the connection again.
    bool asks;
    int64_t owed;
    // Everything that came, and what of it and of what was sent is of use
    // to someone: header fields and bodies.
    int64_t came, useful;
    // The bytes that were given out to be sent.
    int64_t gave;
    // How many streams may still be reset, and since when that is so.
    int64_t resets_left, resets_since;
    // By when what has started must be here, 0 if nothing has: the start
    // of the connection, and the header fields of a request.
    int64_t start_by, head_by;
    int64_t idle_since;
    // The head of the next frame as it comes, and how many bytes come
    // before it.
    uint8_t frame[FRAME_HEAD];
    size_t frame_has, frame_skip;
    int32_t continuations;
    // The last stream that the client has opened, and those before it, by
    // half their number: below zero once the client has said its last on
    // it.
    int32_t last_id;
    int32_t known[KNOWN];
    // Asks for more than a client may: the connection ends.
    bool too_much;
    // Told to end, and by which code.
    bool ending;
    // The server stops, and nghttp2 has not sent the `GOAWAY` that says
    // so yet: until then it takes new streams.
    bool telling;
    // It was told to stop: no answer gets more time.
    bool stopping;
    // The last frame, if it did not fit into what was given for it.
    struct bytes left;
    size_t left_at;
};

// ---- streams ----

static struct stream *stream_of(struct nxh2 *h, int32_t id) { return nghttp2_session_get_stream_user_data(h->session, id); }

// `nxh2_ready` is to give it out.
static void queue(struct nxh2 *h, struct stream *s) {
    if (s->queued) return;
    s->queued = true;
    s->next_ready = NULL;
    *h->ready_end = s;
    h->ready_end = &s->next_ready;
}

// The body is one that is kept until it is whole: `most_body` and
// `most_bodies` limit those, not their windows.
static void not_early(struct nxh2 *h, struct stream *s) {
    s->asks = false;
    if (s->held > 0) nghttp2_session_consume(h->session, s->id, (size_t)s->held);
    s->held = 0;
}

// The request can be given to its handler, or has a `wrong` to answer.
static void make_ready(struct nxh2 *h, struct stream *s) {
    if (s->given) return;
    s->given = true;
    not_early(h, s);
    s->body_by = 0;
    queue(h, s);
}

static void not_ready(struct nxh2 *h, struct stream *s) {
    if (!s->queued) return;
    s->queued = false;
    for (struct stream **at = &h->ready; *at != NULL; at = &(*at)->next_ready) {
        if (*at != s) continue;
        *at = s->next_ready;
        if (h->ready_end == &s->next_ready) h->ready_end = at;
        return;
    }
}

static void drop_body(struct nxh2 *h, struct stream *s) {
    h->bodies -= (int64_t)s->body.length;
    drop(&s->body);
}

static void refuse(struct nxh2 *h, struct stream *s, int32_t status) {
    s->wrong = status;
    drop_body(h, s);
    make_ready(h, s);
}

// Gives the client room on the connection again for bytes of bodies that
// are read as they come: at once while there is place for all that may
// still come, else only for what has left.
static void pay(struct nxh2 *h, int64_t left) {
    int64_t count = h->bodies <= h->most_bodies - WINDOW || h->owed < left ? h->owed : left;
    if (count <= 0) return;
    h->owed -= count;
    nghttp2_session_consume_connection(h->session, (size_t)count);
}

static void end_stream(struct nxh2 *h, struct stream *s) {
    not_ready(h, s);
    if (s->early) {
        h->bodies -= s->unread;
        drop(&s->body);
    } else {
        drop_body(h, s);
    }
    drop(&s->head);
    drop(&s->out);
    drop(&s->trailer);
    if (s->before != NULL) s->before->after = s->after;
    else h->open = s->after;
    if (s->after != NULL) s->after->before = s->before;
    h->open_count--;
    if (h->open_count == 0) h->idle_since = h->now;
    free(s);
}

static int64_t after(int64_t now, int64_t length) { return length <= 0 || length > FOREVER - now ? FOREVER : now + length; }

static void sooner(int64_t *next, int64_t by) {
    if (by != 0 && by < *next) *next = by;
}

// Ends the connection with `GOAWAY` and an error code.
static void end_with(struct nxh2 *h, uint32_t code) {
    if (h->ending) return;
    h->ending = true;
    nghttp2_session_terminate_session(h->session, code);
}

// ---- what nghttp2 calls ----

static int on_begin_headers(nghttp2_session *session, const nghttp2_frame *frame, void *user) {
    struct nxh2 *h = user;
    if (frame->hd.type != NGHTTP2_HEADERS) return 0;
    h->head_by = after(h->now, h->head_time);
    if (frame->headers.cat != NGHTTP2_HCAT_REQUEST) return 0;
    struct stream *s = calloc(1, sizeof *s);
    if (s == NULL) return NGHTTP2_ERR_CALLBACK_FAILURE;
    s->id = frame->hd.stream_id;
    s->after = h->open;
    if (h->open != NULL) h->open->before = s;
    h->open = s;
    h->open_count++;
    nghttp2_session_set_stream_user_data(session, s->id, s);
    return 0;
}

static bool is(const uint8_t *name, size_t length, const char *expected) { return length == strlen(expected) && memcmp(name, expected, length) == 0; }

static int on_header(nghttp2_session *session, const nghttp2_frame *frame, const uint8_t *name, size_t name_length, const uint8_t *value, size_t value_length, uint8_t flags, void *user) {
    (void)flags;
    struct nxh2 *h = user;
    struct stream *s = nghttp2_session_get_stream_user_data(session, frame->hd.stream_id);
    if (s == NULL) return 0;
    h->useful += (int64_t)(name_length + value_length);
    // Those after the body count too, and are not kept.
    s->head_size += (int64_t)(name_length + value_length) + 32;
    if (s->head_size > h->most_head) {
        // A few bytes can stand for a long field that was sent before.
        if (s->head_size > HEAD_TOO_MUCH * h->most_head) h->too_much = true;
        if (!s->given) s->wrong = 431;
        drop(&s->head);
        return 0;
    }
    if (s->has_head) return 0;
    if (is(name, name_length, "content-length")) {
        // nghttp2 has seen that it is one number.
        int64_t length = 0;
        for (size_t i = 0; i < value_length && length <= h->most_body; i++) length = length * 10 + (value[i] - '0');
        if (length > h->most_body) s->too_long = true;
    }
    if (is(name, name_length, "expect") && is(value, value_length, "100-continue")) s->expects = true;
    if (!add(&s->head, name, name_length) || !add(&s->head, "", 1) || !add(&s->head, value, value_length) || !add(&s->head, "", 1)) return NGHTTP2_ERR_CALLBACK_FAILURE;
    return 0;
}

// Without this, nghttp2 leaves out a field that has bytes a field may not
// have. The request is malformed, and RFC 9113 (8.1.1) ends its stream.
static int on_invalid_header(nghttp2_session *session, const nghttp2_frame *frame, const uint8_t *name, size_t name_length, const uint8_t *value, size_t value_length, uint8_t flags, void *user) {
    (void)session, (void)frame, (void)name, (void)name_length, (void)value, (void)value_length, (void)flags, (void)user;
    return NGHTTP2_ERR_TEMPORAL_CALLBACK_FAILURE;
}

static int on_invalid_frame(nghttp2_session *session, const nghttp2_frame *frame, int code, void *user) {
    (void)session, (void)code;
    struct nxh2 *h = user;
    if (frame->hd.type == NGHTTP2_HEADERS) h->head_by = 0;
    return 0;
}

// A stream was reset, by whichever side: a client can also make the
// server do so.
static void count_reset(struct nxh2 *h) {
    if (h->resets <= 0) return;
    int64_t seconds = (h->now - h->resets_since) / SECOND;
    if (seconds > 0) {
        h->resets_since += seconds * SECOND;
        if (seconds > h->resets) seconds = h->resets;
        if (h->resets_second > 0) h->resets_left += seconds * h->resets_second;
        if (h->resets_left > h->resets) h->resets_left = h->resets;
    }
    if (h->resets_left-- <= 0) h->too_much = true;
}

// The body of the request is wanted.
static void go_on(struct nxh2 *h, struct stream *s) {
    if (!s->expects) return;
    nghttp2_nv status = {(uint8_t *)":status", (uint8_t *)"100", 7, 3, NGHTTP2_NV_FLAG_NONE};
    nghttp2_submit_headers(h->session, NGHTTP2_FLAG_NONE, s->id, NULL, &status, 1, NULL);
}

// The request goes to its handler once it is whole.
static void wait_for_body(struct nxh2 *h, struct stream *s) {
    not_early(h, s);
    if (s->too_long || (int64_t)s->body.length > h->most_body) refuse(h, s, 413);
    else go_on(h, s);
}

static int on_frame(nghttp2_session *session, const nghttp2_frame *frame, void *user) {
    struct nxh2 *h = user;
    if (frame->hd.type == NGHTTP2_RST_STREAM) {
        // `on_close` counts the others, and does not see this one: a
        // stream that has ended well closes with the same code.
        if (frame->rst_stream.error_code == NGHTTP2_NO_ERROR && stream_of(h, frame->hd.stream_id) != NULL) count_reset(h);
        return 0;
    }
    if (frame->hd.type == NGHTTP2_SETTINGS) {
        h->start_by = 0;
        return 0;
    }
    if (frame->hd.type == NGHTTP2_HEADERS) h->head_by = 0;
    else if (frame->hd.type != NGHTTP2_DATA) return 0;
    struct stream *s = nghttp2_session_get_stream_user_data(session, frame->hd.stream_id);
    if (s == NULL) return 0;
    if (frame->hd.type == NGHTTP2_HEADERS && !s->has_head) {
        s->has_head = true;
        // Every stream gets its share of the connection in turn, whatever
        // priority its client gives it.
        nghttp2_extpri share = {NGHTTP2_EXTPRI_DEFAULT_URGENCY, 1};
        nghttp2_session_change_extpri_stream_priority(session, s->id, &share, 1);
    }
    s->whole = (frame->hd.flags & NGHTTP2_FLAG_END_STREAM) != 0;
    if (s->early) {
        // The end of its body is news too.
        if (s->whole) queue(h, s);
    } else if (s->wrong != 0) {
        refuse(h, s, s->wrong);
    } else if (s->whole) {
        make_ready(h, s);
    } else if (s->body_by == 0 && !s->given) {
        s->body_by = after(h->now, h->body_time);
        s->asks = h->asks;
        if (s->asks) queue(h, s);
        else wait_for_body(h, s);
    }
    return 0;
}

static int on_data(nghttp2_session *session, uint8_t flags, int32_t id, const uint8_t *data, size_t length, void *user) {
    (void)flags;
    struct nxh2 *h = user;
    struct stream *s = nghttp2_session_get_stream_user_data(session, id);
    if (s != NULL && s->early) {
        if (s->left) {
            nghttp2_session_consume_connection(session, length);
            return 0;
        }
        h->useful += (int64_t)length;
        if (!add(&s->body, data, length)) return NGHTTP2_ERR_CALLBACK_FAILURE;
        s->unread += (int64_t)length;
        h->bodies += (int64_t)length;
        h->owed += (int64_t)length;
        pay(h, 0);
        queue(h, s);
        return 0;
    }
    if (s != NULL && s->asks) s->held += (int64_t)length;
    else nghttp2_session_consume(session, id, length);
    // What still comes for a request that was refused is for nobody.
    if (s == NULL || s->given) return 0;
    h->useful += (int64_t)length;
    if (!s->asks && (int64_t)(s->body.length + length) > h->most_body) {
        refuse(h, s, 413);
    } else if (h->bodies + (int64_t)length > h->most_bodies) {
        // The client may send it again: nothing was done with it.
        drop_body(h, s);
        not_early(h, s);
        not_ready(h, s);
        s->given = true;
        s->body_by = 0;
        nghttp2_submit_rst_stream(session, NGHTTP2_FLAG_NONE, id, NGHTTP2_REFUSED_STREAM);
    } else {
        if (!add(&s->body, data, length)) return NGHTTP2_ERR_CALLBACK_FAILURE;
        h->bodies += (int64_t)length;
    }
    return 0;
}

static int on_close(nghttp2_session *session, int32_t id, uint32_t code, void *user) {
    struct nxh2 *h = user;
    if (code != NGHTTP2_NO_ERROR) count_reset(h);
    struct stream *s = nghttp2_session_get_stream_user_data(session, id);
    if (s == NULL) return 0;
    nghttp2_session_set_stream_user_data(session, id, NULL);
    not_early(h, s);
    int64_t unread = s->unread;
    end_stream(h, s);
    pay(h, unread);
    return add(&h->closed, &id, sizeof id) ? 0 : NGHTTP2_ERR_CALLBACK_FAILURE;
}

static int on_sent(nghttp2_session *session, const nghttp2_frame *frame, void *user) {
    struct nxh2 *h = user;
    if (frame->hd.type == NGHTTP2_GOAWAY) h->telling = false;
    if (frame->hd.type != NGHTTP2_DATA && frame->hd.type != NGHTTP2_HEADERS) return 0;
    h->useful += (int64_t)frame->hd.length;
    if ((frame->hd.flags & NGHTTP2_FLAG_END_STREAM) == 0) return 0;
    struct stream *s = nghttp2_session_get_stream_user_data(session, frame->hd.stream_id);
    // The answer is whole and the request is not: the rest of it is not
    // wanted (RFC 9113, 8.1).
    if (s != NULL && !s->whole) nghttp2_submit_rst_stream(session, NGHTTP2_FLAG_NONE, s->id, NGHTTP2_NO_ERROR);
    return 0;
}

static int on_not_sent(nghttp2_session *session, const nghttp2_frame *frame, int code, void *user) {
    (void)code, (void)user;
    // Such as an answer whose header fields are longer than nghttp2 sends.
    if (frame->hd.type == NGHTTP2_HEADERS && nghttp2_session_get_stream_user_data(session, frame->hd.stream_id) != NULL) {
        nghttp2_submit_rst_stream(session, NGHTTP2_FLAG_NONE, frame->hd.stream_id, NGHTTP2_INTERNAL_ERROR);
    }
    return 0;
}

// The header fields in `block`: name, zero byte, value, zero byte for
// each. NULL without memory; they point into the block.
static nghttp2_nv *fields_of(char *block, size_t length, size_t *count) {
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

static bool send_trailer(nghttp2_session *session, struct stream *s) {
    size_t count;
    nghttp2_nv *fields = fields_of(s->trailer.at, s->trailer.length, &count);
    if (fields == NULL) return false;
    int code = nghttp2_submit_trailer(session, s->id, fields, count);
    free(fields);
    return code == 0;
}

static ssize_t on_read(nghttp2_session *session, int32_t id, uint8_t *into, size_t room, uint32_t *flags, nghttp2_data_source *source, void *user) {
    (void)source, (void)user;
    struct stream *s = nghttp2_session_get_stream_user_data(session, id);
    if (s == NULL) return NGHTTP2_ERR_TEMPORAL_CALLBACK_FAILURE;
    size_t count = s->out.length - s->out_at;
    if (count == 0 && !s->out_ended) return NGHTTP2_ERR_DEFERRED;
    if (count > room) count = room;
    if (count > 0) memcpy(into, s->out.at + s->out_at, count);
    s->out_at += count;
    if (s->out_at == s->out.length) {
        drop(&s->out);
        s->out_at = 0;
        s->sent_by = 0;
        if (s->out_ended) {
            *flags |= NGHTTP2_DATA_FLAG_EOF;
            if (s->trailer.length > 0) {
                *flags |= NGHTTP2_DATA_FLAG_NO_END_STREAM;
                if (!send_trailer(session, s)) return NGHTTP2_ERR_TEMPORAL_CALLBACK_FAILURE;
            }
        }
    }
    return (ssize_t)count;
}

// ---- what http2.nx calls ----

void nxh2_free(struct nxh2 *h) {
    if (h == NULL) return;
    // It calls nothing for the streams that are open.
    nghttp2_session_del(h->session);
    while (h->open != NULL) end_stream(h, h->open);
    drop(&h->closed);
    drop(&h->left);
    free(h);
}

// A connection that has just come, or NULL without memory. Times are in
// nanoseconds, and 0 or less is no limit. With `asks`, `nxh2_ready` gives
// out requests before their body has come (`nxh2_news`).
struct nxh2 *nxh2_new(int64_t now, int32_t streams, int64_t most_head, int64_t most_body, int64_t most_bodies, int64_t head_time, int64_t body_time, int64_t idle_time, int64_t write_time, int64_t overhead, int32_t resets, int32_t resets_second, bool asks) {
    struct nxh2 *h = calloc(1, sizeof *h);
    if (h == NULL) return NULL;
    h->now = now;
    h->most_head = most_head;
    h->most_body = most_body;
    h->most_bodies = most_bodies;
    h->head_time = head_time;
    h->body_time = body_time;
    h->idle_time = idle_time;
    h->write_time = write_time;
    h->overhead = overhead;
    h->asks = asks;
    h->resets = resets;
    h->resets_second = resets_second;
    h->resets_left = resets;
    h->resets_since = now;
    h->idle_since = now;
    h->start_by = after(now, head_time);
    h->ready_end = &h->ready;
    h->frame_skip = PREFACE;

    nghttp2_session_callbacks *calls = NULL;
    if (nghttp2_session_callbacks_new(&calls) != 0) {
        free(h);
        return NULL;
    }
    nghttp2_session_callbacks_set_on_begin_headers_callback(calls, on_begin_headers);
    nghttp2_session_callbacks_set_on_header_callback(calls, on_header);
    nghttp2_session_callbacks_set_on_invalid_header_callback(calls, on_invalid_header);
    nghttp2_session_callbacks_set_on_invalid_frame_recv_callback(calls, on_invalid_frame);
    nghttp2_session_callbacks_set_on_frame_recv_callback(calls, on_frame);
    nghttp2_session_callbacks_set_on_data_chunk_recv_callback(calls, on_data);
    nghttp2_session_callbacks_set_on_stream_close_callback(calls, on_close);
    nghttp2_session_callbacks_set_on_frame_send_callback(calls, on_sent);
    nghttp2_session_callbacks_set_on_frame_not_send_callback(calls, on_not_sent);
    nghttp2_option *option = NULL;
    int code = nghttp2_option_new(&option);
    // Room is given for what has been read.
    if (code == 0) nghttp2_option_set_no_auto_window_update(option, 1);
#if NGHTTP2_VERSION_NUM >= 0x013900
    // nghttp2 has a limit of its own on the resets of a client, 1000 and
    // 33 a second, which ends the connection as if the server had failed.
    // `resets` is the one that holds here.
    if (code == 0) nghttp2_option_set_stream_reset_rate_limit(option, UINT64_MAX, UINT64_MAX);
#endif
    if (code == 0) code = nghttp2_session_server_new2(&h->session, calls, h, option);
    nghttp2_option_del(option);
    nghttp2_session_callbacks_del(calls);
    if (code != 0) {
        free(h);
        return NULL;
    }
    // The window of a stream is as large as a body may be, up to 1 MiB,
    // and that of the connection 1 MiB. They do not limit the memory:
    // `most_bodies` does.
    uint32_t window = most_body < NGHTTP2_INITIAL_WINDOW_SIZE ? NGHTTP2_INITIAL_WINDOW_SIZE : most_body > 1 << 20 ? 1 << 20 : (uint32_t)most_body;
    nghttp2_settings_entry settings[] = {
        {NGHTTP2_SETTINGS_MAX_CONCURRENT_STREAMS, (uint32_t)streams},
        {NGHTTP2_SETTINGS_INITIAL_WINDOW_SIZE, window},
        {NGHTTP2_SETTINGS_MAX_HEADER_LIST_SIZE, (uint32_t)most_head},
        {NGHTTP2_SETTINGS_NO_RFC7540_PRIORITIES, 1},
    };
    if (nghttp2_submit_settings(h->session, NGHTTP2_FLAG_NONE, settings, sizeof settings / sizeof settings[0]) != 0 ||
        nghttp2_session_set_local_window_size(h->session, NGHTTP2_FLAG_NONE, 0, WINDOW) != 0) {
        nxh2_free(h);
        return NULL;
    }
    return h;
}

// nghttp2 lets pass what comes for a stream that has closed, since it
// does not keep who closed it. A client that goes on after its own end
// breaks the protocol (RFC 9113, 5.1), and so does one that uses a stream
// that it has passed over (5.1.1); one that has not yet seen the server's
// end of a stream does not. The error code for a frame, or 0.
static uint32_t frame_error(struct nxh2 *h) {
    int type = h->frame[3];
    int32_t id = (int32_t)(h->frame[5] & 0x7f) << 24 | h->frame[6] << 16 | h->frame[7] << 8 | h->frame[8];
    if (type != NGHTTP2_CONTINUATION) h->continuations = 0;
    else if (++h->continuations > CONTINUATIONS) return NGHTTP2_ENHANCE_YOUR_CALM;
    if (type == NGHTTP2_PRIORITY && id == 0) return NGHTTP2_PROTOCOL_ERROR;
    if (id % 2 == 0) return 0;
    int32_t *known = &h->known[id / 2 % KNOWN];
    if (type == NGHTTP2_RST_STREAM) {
        if (*known == id) *known = -id;
        return 0;
    }
    if (type != NGHTTP2_HEADERS && type != NGHTTP2_DATA) return 0;
    if (id > h->last_id) {
        // nghttp2 refuses `DATA` for a stream that is not open yet.
        if (type == NGHTTP2_DATA) return 0;
        h->last_id = id;
        *known = id;
    } else if (*known == -id) {
        return NGHTTP2_STREAM_CLOSED;
    } else if (*known != id) {
        // Passed over, or too long ago to tell.
        return h->last_id - id < 2 * KNOWN ? NGHTTP2_PROTOCOL_ERROR : 0;
    }
    if ((h->frame[4] & NGHTTP2_FLAG_END_STREAM) != 0) *known = -id;
    return 0;
}

// Looks at the heads of the frames in what came. How many bytes are right
// so far, and the error of the frame that follows them.
static size_t watch(struct nxh2 *h, const uint8_t *from, size_t count, uint32_t *error) {
    size_t at = 0;
    while (at < count) {
        if (h->frame_skip > 0) {
            size_t skip = h->frame_skip < count - at ? h->frame_skip : count - at;
            h->frame_skip -= skip;
            at += skip;
            continue;
        }
        h->frame[h->frame_has++] = from[at++];
        if (h->frame_has < FRAME_HEAD) continue;
        h->frame_has = 0;
        h->frame_skip = (size_t)h->frame[0] << 16 | (size_t)h->frame[1] << 8 | h->frame[2];
        *error = frame_error(h);
        // Without the last byte of its head, nghttp2 does not act on it.
        if (*error != 0) return at - 1;
    }
    return count;
}

// Takes in what came. False if the connection cannot go on, not even to
// say why.
int32_t nxh2_take(struct nxh2 *h, int64_t now, const uint8_t *from, int32_t count) {
    h->now = now;
    if (h->ending) return 1;
    h->came += count;
    uint32_t error = 0;
    size_t right = watch(h, from, (size_t)count, &error);
    ssize_t took = nghttp2_session_mem_recv(h->session, from, right);
    if (took == NGHTTP2_ERR_BAD_CLIENT_MAGIC) {
        end_with(h, NGHTTP2_PROTOCOL_ERROR);
        return 1;
    }
    // First, because nghttp2 may give up on the same frame, and says it to
    // nobody.
    if (error != 0) {
        end_with(h, error);
        return 1;
    }
    if (took < 0) return 0;
    // The rule of nginx against the floods of frames that ask for
    // nothing: `PING`, `SETTINGS`, `PRIORITY`, empty `DATA`.
    if (h->overhead > 0 && h->came / 8 > h->useful + h->overhead) h->too_much = true;
    if (h->too_much) end_with(h, NGHTTP2_ENHANCE_YOUR_CALM);
    return 1;
}

static int32_t give(struct nxh2 *h, char *into, int32_t room) {
    int32_t gave = 0;
    for (;;) {
        size_t rest = h->left.length - h->left_at;
        if (rest > 0) {
            if (rest > (size_t)(room - gave)) rest = (size_t)(room - gave);
            memcpy(into + gave, h->left.at + h->left_at, rest);
            h->left_at += rest;
            gave += (int32_t)rest;
            if (h->left_at < h->left.length) return gave;
            drop(&h->left);
            h->left_at = 0;
        }
        if (room - gave < FRAME_MOST) return gave;
        const uint8_t *frame;
        ssize_t count = nghttp2_session_mem_send(h->session, &frame);
        if (count < 0) return -1;
        if (count == 0) return gave;
        if (count <= room - gave) {
            memcpy(into + gave, frame, (size_t)count);
            gave += (int32_t)count;
        } else if (!add(&h->left, frame, (size_t)count)) {
            return -1;
        }
    }
}

// Gives the bytes that are to be sent, as many as there are or fit.
// Below zero if the connection cannot go on. `room` is more than a frame.
int32_t nxh2_give(struct nxh2 *h, int64_t now, char *into, int32_t room) {
    h->now = now;
    int32_t gave = give(h, into, room);
    if (gave > 0) h->gave += gave;
    return gave;
}

// Whether there may be something to send.
int32_t nxh2_has_more(struct nxh2 *h) { return h->left.length > 0 || nghttp2_session_want_write(h->session); }

// Whether both sides are done with the connection.
int32_t nxh2_finished(struct nxh2 *h) { return !nghttp2_session_want_read(h->session) && !nghttp2_session_want_write(h->session) && h->left.length == 0; }

// Acts on the times that have passed. The time of the next one, or 0 if
// there is something to answer or to send because of one.
int64_t nxh2_look(struct nxh2 *h, int64_t now) {
    h->now = now;
    if (h->ending) return FOREVER;
    if (h->too_much) {
        end_with(h, NGHTTP2_ENHANCE_YOUR_CALM);
        return 0;
    }
    if ((h->start_by != 0 && now >= h->start_by) || (h->head_by != 0 && now >= h->head_by)) {
        end_with(h, NGHTTP2_NO_ERROR);
        return 0;
    }
    int64_t next = FOREVER;
    bool cut = false;
    sooner(&next, h->start_by);
    sooner(&next, h->head_by);
    for (struct stream *s = h->open; s != NULL; s = s->after) {
        if (s->body_by != 0 && now >= s->body_by) refuse(h, s, 408);
        sooner(&next, s->body_by);
        if (s->out.length == 0) continue;
        // nghttp2 was asked for all it can send, so what is left waits
        // for the client.
        bool well = !h->stopping && h->gave - s->gave >= TAKES_WELL;
        if (s->sent_by == 0 || (now >= s->sent_by && s->sent_by != FOREVER && well)) {
            s->sent_by = after(now, h->write_time);
            s->gave = h->gave;
        }
        if (now >= s->sent_by) {
            nghttp2_submit_rst_stream(h->session, NGHTTP2_FLAG_NONE, s->id, NGHTTP2_CANCEL);
            s->sent_by = FOREVER;
            cut = true;
        }
        sooner(&next, s->sent_by);
    }
    if (h->open_count == 0 && h->idle_time > 0) {
        int64_t by = after(h->idle_since, h->idle_time);
        if (now >= by) {
            end_with(h, NGHTTP2_NO_ERROR);
            return 0;
        }
        sooner(&next, by);
    }
    return cut || h->ready != NULL ? 0 : next;
}

// The server stops: the client is told which of its requests are being
// answered, and those that have not come whole are refused, which lets it
// send them to another.
void nxh2_stop(struct nxh2 *h) {
    h->stopping = true;
    // One that is ending has its `GOAWAY`, and hears nothing.
    if (!h->ending) h->telling = nghttp2_submit_goaway(h->session, NGHTTP2_FLAG_NONE, nghttp2_session_get_last_proc_stream_id(h->session), NGHTTP2_NO_ERROR, NULL, 0) == 0;
    for (struct stream *s = h->open; s != NULL; s = s->after) {
        if (s->early && !s->whole) nghttp2_submit_rst_stream(h->session, NGHTTP2_FLAG_NONE, s->id, NGHTTP2_CANCEL);
        if (s->given) continue;
        not_ready(h, s);
        s->given = true;
        s->body_by = 0;
        drop_body(h, s);
        nghttp2_submit_rst_stream(h->session, NGHTTP2_FLAG_NONE, s->id, NGHTTP2_REFUSED_STREAM);
    }
}

// Whether what comes may be taken in. Not while a `GOAWAY` waits to be
// sent: nghttp2 would take requests that are after the last one it names.
int32_t nxh2_hears(struct nxh2 *h) { return !h->telling; }

// Whether the body of a request is on its way.
int32_t nxh2_has_part(struct nxh2 *h) {
    for (struct stream *s = h->open; s != NULL; s = s->after) {
        if (s->body_by != 0 || (s->early && !s->whole)) return 1;
    }
    return 0;
}

// The next request to answer, by the number of its stream, or 0. Its
// parts are taken before anything else is done with the connection.
int32_t nxh2_ready(struct nxh2 *h) {
    struct stream *s = h->ready;
    if (s == NULL) return 0;
    h->ready = s->next_ready;
    if (h->ready == NULL) h->ready_end = &h->ready;
    s->queued = false;
    return s->id;
}

// What `nxh2_ready` gave it out for: 0 for a request that is whole or has
// a `wrong`, 1 for one whose header fields are here, to be followed by
// `nxh2_early` or `nxh2_late`, 2 for more of the body of an early one.
int32_t nxh2_news(struct nxh2 *h, int32_t id) {
    struct stream *s = stream_of(h, id);
    return s == NULL ? 0 : s->early ? 2 : s->asks ? 1 : 0;
}

// Its handler gets the request now, and the body by `nxh2_take_body`
// whenever there is news of it.
void nxh2_early(struct nxh2 *h, int32_t id) {
    struct stream *s = stream_of(h, id);
    if (s == NULL) return;
    s->early = s->given = true;
    s->asks = false;
    s->body_by = 0;
    // Counted already.
    s->unread = s->held;
    h->owed += s->held;
    s->held = 0;
    pay(h, 0);
    go_on(h, s);
}

void nxh2_late(struct nxh2 *h, int32_t id) {
    struct stream *s = stream_of(h, id);
    if (s != NULL) wait_for_body(h, s);
}

int32_t nxh2_whole(struct nxh2 *h, int32_t id) {
    struct stream *s = stream_of(h, id);
    return s != NULL && s->whole;
}

// Of an early request, `bytes` more were read or are not wanted; with
// `left`, no more of them is.
void nxh2_used(struct nxh2 *h, int32_t id, int64_t bytes, int32_t left) {
    struct stream *s = stream_of(h, id);
    if (s == NULL || !s->early) return;
    if (left) s->left = true;
    if (bytes > s->unread) bytes = s->unread;
    if (bytes <= 0) return;
    s->unread -= bytes;
    h->bodies -= bytes;
    // One that nobody reads gets no more room.
    if (!s->whole && !s->left) nghttp2_session_consume_stream(h->session, id, (size_t)bytes);
    pay(h, bytes);
}

// Whether the client waits for room until some of the bodies is read.
int32_t nxh2_tight(struct nxh2 *h) { return h->owed > 0; }

// The status that such a request is answered with by the server itself,
// or 0.
int32_t nxh2_wrong(struct nxh2 *h, int32_t id) {
    struct stream *s = stream_of(h, id);
    return s == NULL ? 400 : s->wrong;
}

int32_t nxh2_head_length(struct nxh2 *h, int32_t id) {
    struct stream *s = stream_of(h, id);
    return s == NULL ? 0 : (int32_t)s->head.length;
}

int32_t nxh2_body_length(struct nxh2 *h, int32_t id) {
    struct stream *s = stream_of(h, id);
    return s == NULL ? 0 : (int32_t)s->body.length;
}

// Copies the header fields out, and lets go of them.
void nxh2_take_head(struct nxh2 *h, int32_t id, char *into) {
    struct stream *s = stream_of(h, id);
    if (s == NULL || s->head.length == 0) return;
    memcpy(into, s->head.at, s->head.length);
    // They are asked for again if the body is waited for.
    if (!s->asks) drop(&s->head);
}

// The same for the body, whose bytes count until `nxh2_let_go`.
void nxh2_take_body(struct nxh2 *h, int32_t id, char *into) {
    struct stream *s = stream_of(h, id);
    if (s == NULL || s->body.length == 0) return;
    memcpy(into, s->body.at, s->body.length);
    drop(&s->body);
}

void nxh2_let_go(struct nxh2 *h, int32_t bytes) { h->bodies -= bytes; }

// The next stream that has closed since it was last asked, or 0.
int32_t nxh2_closed(struct nxh2 *h) {
    if (h->closed_at == h->closed.length) {
        h->closed.length = 0;
        h->closed_at = 0;
        return 0;
    }
    int32_t id;
    memcpy(&id, h->closed.at + h->closed_at, sizeof id);
    h->closed_at += sizeof id;
    return id;
}

// Ends a stream with an error code of HTTP/2.
void nxh2_reset(struct nxh2 *h, int32_t id, int32_t code) {
    if (stream_of(h, id) != NULL) nghttp2_submit_rst_stream(h->session, NGHTTP2_FLAG_NONE, id, (uint32_t)code);
}

// More of the body of an answer, and whether it is the last.
void nxh2_add(struct nxh2 *h, int32_t id, const char *from, int32_t count, int32_t last) {
    struct stream *s = stream_of(h, id);
    if (s == NULL || s->out_ended) return;
    if (!add(&s->out, from, (size_t)count)) {
        nghttp2_submit_rst_stream(h->session, NGHTTP2_FLAG_NONE, id, NGHTTP2_INTERNAL_ERROR);
        return;
    }
    s->out_ended = last;
    // It fails if nghttp2 has not come to this stream yet, and will.
    nghttp2_session_resume_data(h->session, id);
}

// The header fields after the body of an answer, before `nxh2_add` gives
// the last of the body: as `head` of `nxh2_answer`.
void nxh2_trailer(struct nxh2 *h, int32_t id, const char *from, int32_t length) {
    struct stream *s = stream_of(h, id);
    if (s == NULL || s->out_ended) return;
    if (!add(&s->trailer, from, (size_t)length)) nghttp2_submit_rst_stream(h->session, NGHTTP2_FLAG_NONE, id, NGHTTP2_INTERNAL_ERROR);
}

// How many bytes of the answer nghttp2 has not taken yet; -1 if the
// stream has closed.
int32_t nxh2_waiting(struct nxh2 *h, int32_t id) {
    struct stream *s = stream_of(h, id);
    if (s == NULL) return -1;
    size_t count = s->out.length - s->out_at;
    return count > INT32_MAX ? INT32_MAX : (int32_t)count;
}

// Starts an answer: `head` is name, zero byte, value, zero byte for each
// header field, `:status` first. With `with_body`, `nxh2_add` gives the
// body.
void nxh2_answer(struct nxh2 *h, int32_t id, char *head, int32_t length, int32_t with_body) {
    if (stream_of(h, id) == NULL) return;
    size_t count;
    nghttp2_nv *fields = fields_of(head, (size_t)length, &count);
    int code = NGHTTP2_ERR_NOMEM;
    if (fields != NULL) {
        nghttp2_data_provider body = {.read_callback = on_read};
        code = nghttp2_submit_response(h->session, id, fields, count, with_body ? &body : NULL);
        free(fields);
    }
    if (code != 0) nghttp2_submit_rst_stream(h->session, NGHTTP2_FLAG_NONE, id, NGHTTP2_INTERNAL_ERROR);
}
