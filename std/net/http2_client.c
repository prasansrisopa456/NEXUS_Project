// What std/net/http2.nx needs from nghttp2 for a client: one connection to
// a server, as bytes that go in and bytes that come out. As in `http2.c`,
// nothing here touches a socket or waits, and one task uses a connection.
//
// nghttp2 opens no stream here that the server has no place for: who asks
// looks at `nxh2c_may_ask` first, and keeps what has to wait.
#include "http2.h"

// The windows for what the server sends: of a stream, the most bytes of an
// answer that wait for whoever reads it, and of the connection, which is
// given back at once and so holds nobody up. Both as in the client of Go.
#define STREAM_WINDOW (4 << 20)
#define WINDOW (1 << 30)

// A request and its answer. Whoever asked has it until `nxh2c_end`.
struct call {
    int32_t id;
    // The number that who asked knows it by.
    int32_t number;
    struct call *before, *after, *next_news;
    bool has_news;
    // Name, zero byte, value, zero byte, for each header field before the
    // body and after it, and their size as RFC 9113 counts it.
    struct bytes head, trailer;
    int64_t head_size;
    int32_t status;
    struct bytes body;
    // The most bytes of the body if it is kept until it is whole, else -1.
    int64_t most;
    // What of the request nghttp2 has not taken yet starts at `out_at`; no
    // more will come; and nghttp2 has taken the end.
    struct bytes out;
    size_t out_at;
    bool out_ended, out_done;
    // The header fields of the answer are all here; all of the answer is.
    bool has_head, whole;
    // Longer than it may be, its header fields or its body.
    bool too_long;
    // The request has been sent, or a part of it; the stream has closed,
    // and by which code.
    bool sent, closed;
    uint32_t code;
    // Whoever asked has let go of it, and nghttp2 still names it.
    bool gone;
};

struct nxh2c {
    nghttp2_session *session;
    int64_t most_head;
    struct call *open;
    int32_t open_count;
    struct call *news, **news_end;
    // Everything that came, and what of it and of what was sent is of use
    // to someone. The connection ends when the server has sent more than 8
    // times as much as that and `overhead` together, as in `http2.c`.
    int64_t came, useful, overhead;
    // The head of the next frame as it comes, how many bytes come before
    // it, and the `CONTINUATION` frames in a row.
    uint8_t frame[FRAME_HEAD];
    size_t frame_has, frame_skip;
    int32_t continuations;
    bool too_much, ending;
    // The last frame, if it did not fit into what was given for it.
    struct bytes left;
    size_t left_at;
};

static struct call *call_of(nghttp2_session *session, int32_t id) {
    struct call *c = nghttp2_session_get_stream_user_data(session, id);
    return c == NULL || c->gone ? NULL : c;
}

// `nxh2c_next` is to give it out.
static void tell(struct nxh2c *h, struct call *c) {
    if (c->has_news) return;
    c->has_news = true;
    c->next_news = NULL;
    *h->news_end = c;
    h->news_end = &c->next_news;
}

static void end_with(struct nxh2c *h, uint32_t code) {
    if (h->ending) return;
    h->ending = true;
    nghttp2_session_terminate_session(h->session, code);
}

// ---- what nghttp2 calls ----

static int on_header(nghttp2_session *session, const nghttp2_frame *frame, const uint8_t *name, size_t name_length, const uint8_t *value, size_t value_length, uint8_t flags, void *user) {
    (void)flags;
    struct nxh2c *h = user;
    struct call *c = call_of(session, frame->hd.stream_id);
    if (c == NULL) return 0;
    h->useful += (int64_t)(name_length + value_length);
    // Those of `100 Continue` and its like count too, and those after the
    // body.
    c->head_size += (int64_t)(name_length + value_length) + 32;
    if (c->head_size > h->most_head) {
        if (c->head_size > HEAD_TOO_MUCH * h->most_head) h->too_much = true;
        c->too_long = true;
        drop(&c->head);
        drop(&c->trailer);
        return 0;
    }
    if (!c->has_head && is(name, name_length, ":status")) {
        // nghttp2 has seen that it is three digits.
        c->status = 0;
        for (size_t i = 0; i < value_length; i++) c->status = c->status * 10 + (value[i] - '0');
        return 0;
    }
    struct bytes *into = c->has_head ? &c->trailer : &c->head;
    if (!add(into, name, name_length) || !add(into, "", 1) || !add(into, value, value_length) || !add(into, "", 1)) return NGHTTP2_ERR_CALLBACK_FAILURE;
    return 0;
}

// As in `http2.c`: an answer with a field that may not be is malformed,
// and is not given out without it.
static int on_invalid_header(nghttp2_session *session, const nghttp2_frame *frame, const uint8_t *name, size_t name_length, const uint8_t *value, size_t value_length, uint8_t flags, void *user) {
    (void)session, (void)frame, (void)name, (void)name_length, (void)value, (void)value_length, (void)flags, (void)user;
    return NGHTTP2_ERR_TEMPORAL_CALLBACK_FAILURE;
}

static int on_frame(nghttp2_session *session, const nghttp2_frame *frame, void *user) {
    struct nxh2c *h = user;
    if (frame->hd.type != NGHTTP2_HEADERS && frame->hd.type != NGHTTP2_DATA) return 0;
    struct call *c = call_of(session, frame->hd.stream_id);
    if (c == NULL) return 0;
    if (frame->hd.type == NGHTTP2_HEADERS && !c->has_head) {
        if (c->status < 200) {
            // `100 Continue` and its like come before the answer.
            drop(&c->head);
        } else {
            c->has_head = true;
            if (c->most < 0) tell(h, c);
        }
    }
    if ((frame->hd.flags & NGHTTP2_FLAG_END_STREAM) != 0) c->whole = true;
    if (c->whole || c->too_long) tell(h, c);
    return 0;
}

static int on_data(nghttp2_session *session, uint8_t flags, int32_t id, const uint8_t *data, size_t length, void *user) {
    (void)flags;
    struct nxh2c *h = user;
    struct call *c = call_of(session, id);
    nghttp2_session_consume_connection(session, length);
    if (c == NULL || c->too_long) return 0;
    h->useful += (int64_t)length;
    if (c->most >= 0) {
        if ((int64_t)(c->body.length + length) > c->most) {
            c->too_long = true;
            drop(&c->body);
            tell(h, c);
            return 0;
        }
        nghttp2_session_consume_stream(session, id, length);
    }
    if (!add(&c->body, data, length)) return NGHTTP2_ERR_CALLBACK_FAILURE;
    if (c->most < 0) tell(h, c);
    return 0;
}

static void end_call(struct nxh2c *h, struct call *c);

static int on_close(nghttp2_session *session, int32_t id, uint32_t code, void *user) {
    struct nxh2c *h = user;
    struct call *c = nghttp2_session_get_stream_user_data(session, id);
    if (c == NULL) return 0;
    nghttp2_session_set_stream_user_data(session, id, NULL);
    if (c->gone) {
        end_call(h, c);
        return 0;
    }
    c->closed = true;
    c->code = code;
    tell(h, c);
    return 0;
}

static int on_sent(nghttp2_session *session, const nghttp2_frame *frame, void *user) {
    struct nxh2c *h = user;
    if (frame->hd.type != NGHTTP2_DATA && frame->hd.type != NGHTTP2_HEADERS) return 0;
    h->useful += (int64_t)frame->hd.length;
    struct call *c = call_of(session, frame->hd.stream_id);
    if (c != NULL) c->sent = true;
    return 0;
}

static ssize_t on_read(nghttp2_session *session, int32_t id, uint8_t *into, size_t room, uint32_t *flags, nghttp2_data_source *source, void *user) {
    (void)source, (void)user;
    struct call *c = call_of(session, id);
    if (c == NULL) return NGHTTP2_ERR_TEMPORAL_CALLBACK_FAILURE;
    size_t count = c->out.length - c->out_at;
    if (count == 0 && !c->out_ended) return NGHTTP2_ERR_DEFERRED;
    if (count > room) count = room;
    if (count > 0) memcpy(into, c->out.at + c->out_at, count);
    c->out_at += count;
    if (c->out_at == c->out.length) {
        drop(&c->out);
        c->out_at = 0;
        if (c->out_ended) {
            *flags |= NGHTTP2_DATA_FLAG_EOF;
            c->out_done = true;
        }
    }
    return (ssize_t)count;
}

// ---- what http2.nx calls ----

static void end_call(struct nxh2c *h, struct call *c) {
    if (c->has_news) {
        for (struct call **at = &h->news; *at != NULL; at = &(*at)->next_news) {
            if (*at != c) continue;
            *at = c->next_news;
            if (h->news_end == &c->next_news) h->news_end = at;
            break;
        }
    }
    if (c->before != NULL) c->before->after = c->after;
    else h->open = c->after;
    if (c->after != NULL) c->after->before = c->before;
    if (!c->gone) h->open_count--;
    drop(&c->head);
    drop(&c->trailer);
    drop(&c->body);
    drop(&c->out);
    free(c);
}

void nxh2c_free(struct nxh2c *h) {
    if (h == NULL) return;
    // It calls nothing for the streams that are open.
    nghttp2_session_del(h->session);
    while (h->open != NULL) end_call(h, h->open);
    drop(&h->left);
    free(h);
}

// A connection to a server, or NULL without memory. 0 or less for
// `overhead` is no limit.
struct nxh2c *nxh2c_new(int64_t most_head, int64_t overhead) {
    struct nxh2c *h = calloc(1, sizeof *h);
    if (h == NULL) return NULL;
    h->most_head = most_head;
    h->overhead = overhead;
    h->news_end = &h->news;

    nghttp2_session_callbacks *calls = NULL;
    if (nghttp2_session_callbacks_new(&calls) != 0) {
        free(h);
        return NULL;
    }
    nghttp2_session_callbacks_set_on_header_callback(calls, on_header);
    nghttp2_session_callbacks_set_on_invalid_header_callback(calls, on_invalid_header);
    nghttp2_session_callbacks_set_on_frame_recv_callback(calls, on_frame);
    nghttp2_session_callbacks_set_on_data_chunk_recv_callback(calls, on_data);
    nghttp2_session_callbacks_set_on_stream_close_callback(calls, on_close);
    nghttp2_session_callbacks_set_on_frame_send_callback(calls, on_sent);
    nghttp2_option *option = NULL;
    int code = nghttp2_option_new(&option);
    // Room is given for what has been read.
    if (code == 0) nghttp2_option_set_no_auto_window_update(option, 1);
    if (code == 0) code = nghttp2_session_client_new2(&h->session, calls, h, option);
    nghttp2_option_del(option);
    nghttp2_session_callbacks_del(calls);
    if (code != 0) {
        free(h);
        return NULL;
    }
    nghttp2_settings_entry settings[] = {
        {NGHTTP2_SETTINGS_ENABLE_PUSH, 0},
        {NGHTTP2_SETTINGS_INITIAL_WINDOW_SIZE, STREAM_WINDOW},
        {NGHTTP2_SETTINGS_MAX_HEADER_LIST_SIZE, (uint32_t)most_head},
    };
    if (nghttp2_submit_settings(h->session, NGHTTP2_FLAG_NONE, settings, sizeof settings / sizeof settings[0]) != 0 ||
        nghttp2_session_set_local_window_size(h->session, NGHTTP2_FLAG_NONE, 0, WINDOW) != 0) {
        nxh2c_free(h);
        return NULL;
    }
    return h;
}

// Counts the `CONTINUATION` frames of what came.
static void watch(struct nxh2c *h, const uint8_t *from, size_t count) {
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
        if (h->frame[3] != NGHTTP2_CONTINUATION) h->continuations = 0;
        else if (++h->continuations > CONTINUATIONS) h->too_much = true;
    }
}

// Takes in what came. False if the connection cannot go on, not even to
// say why.
int32_t nxh2c_take(struct nxh2c *h, const uint8_t *from, int32_t count) {
    if (h->ending) return 1;
    h->came += count;
    watch(h, from, (size_t)count);
    if (!h->too_much && nghttp2_session_mem_recv(h->session, from, (size_t)count) < 0) return 0;
    if (h->overhead > 0 && h->came / 8 > h->useful + h->overhead) h->too_much = true;
    if (h->too_much) end_with(h, NGHTTP2_ENHANCE_YOUR_CALM);
    return 1;
}

// Gives the bytes that are to be sent, as many as there are or fit.
// Below zero if the connection cannot go on. `room` is more than a frame.
int32_t nxh2c_give(struct nxh2c *h, char *into, int32_t room) { return give_frames(h->session, &h->left, &h->left_at, into, room); }

int32_t nxh2c_has_more(struct nxh2c *h) { return h->left.length > 0 || nghttp2_session_want_write(h->session); }

// Whether this side has ended the connection, because of what the server
// sent: 0 if not, 1 if that was not HTTP/2, and 2 if it was too much. What
// is still to be answered will not be.
int32_t nxh2c_broken(struct nxh2c *h) {
    if (h->too_much) return 2;
    return !h->ending && h->open_count > 0 && !nghttp2_session_want_read(h->session);
}

// Whether a request can be sent: 1 for now, 0 for once another has ended,
// because the server takes no more at once, and -1 for never again on this
// connection.
int32_t nxh2c_may_ask(struct nxh2c *h) {
    if (h->ending || !nghttp2_session_check_request_allowed(h->session)) return -1;
    return (uint32_t)h->open_count < nghttp2_session_get_remote_settings(h->session, NGHTTP2_SETTINGS_MAX_CONCURRENT_STREAMS);
}

// Sends a request: `head` is name, zero byte, value, zero byte for each
// header field, those that start with `:` first. With `with_body`,
// `nxh2c_add` gives the body. `most` is for the body of the answer, or
// below zero if it is taken as it comes. NULL if it cannot be sent.
struct call *nxh2c_ask(struct nxh2c *h, char *head, int32_t length, int32_t with_body, int64_t most, int32_t number) {
    struct call *c = calloc(1, sizeof *c);
    if (c == NULL) return NULL;
    size_t count;
    nghttp2_nv *fields = fields_of(head, (size_t)length, &count);
    if (fields != NULL) {
        nghttp2_data_provider body = {.read_callback = on_read};
        c->id = nghttp2_submit_request(h->session, NULL, fields, count, with_body ? &body : NULL, c);
        free(fields);
    }
    if (fields == NULL || c->id < 0) {
        free(c);
        return NULL;
    }
    c->number = number;
    c->most = most;
    c->out_ended = c->out_done = !with_body;
    c->after = h->open;
    if (h->open != NULL) h->open->before = c;
    h->open = c;
    h->open_count++;
    return c;
}

// The next call of which there is something new, or NULL.
struct call *nxh2c_next(struct nxh2c *h) {
    struct call *c = h->news;
    if (c == NULL) return NULL;
    h->news = c->next_news;
    if (h->news == NULL) h->news_end = &h->news;
    c->has_news = false;
    return c;
}

int32_t nxh2c_number(struct call *c) { return c->number; }

// The status of the answer, or 0 while it has not come.
int32_t nxh2c_status(struct call *c) { return c->has_head ? c->status : 0; }

int32_t nxh2c_whole(struct call *c) { return c->whole; }

int32_t nxh2c_too_long(struct call *c) { return c->too_long; }

int32_t nxh2c_closed(struct call *c) { return c->closed; }

// Whether the server has done nothing with the request, by its own word or
// because it was never sent.
int32_t nxh2c_untouched(struct call *c) { return !c->sent || (c->closed && c->code == NGHTTP2_REFUSED_STREAM); }

// The name of the code that the stream was closed by.
int32_t nxh2c_reason(struct call *c, char *into, int32_t room) {
    const char *name = nghttp2_http2_strerror(c->code);
    int32_t length = (int32_t)strlen(name);
    if (length > room) length = room;
    memcpy(into, name, (size_t)length);
    return length;
}

static struct bytes *part(struct call *c, int32_t which) { return which == 0 ? &c->head : which == 1 ? &c->body : &c->trailer; }

// What has come: 0 the header fields, 1 the body, 2 the header fields
// after it. How many bytes, and then a copy of them, after which they are
// here no more.
int32_t nxh2c_length(struct call *c, int32_t which) { return (int32_t)part(c, which)->length; }

void nxh2c_part(struct call *c, int32_t which, char *into) {
    struct bytes *bytes = part(c, which);
    if (bytes->length == 0) return;
    memcpy(into, bytes->at, bytes->length);
    drop(bytes);
}

// So much more of the answer has been read.
void nxh2c_used(struct nxh2c *h, struct call *c, int64_t bytes) {
    if (!c->closed && !c->whole && bytes > 0) nghttp2_session_consume_stream(h->session, c->id, (size_t)bytes);
}

// More of the body of the request, and whether it is the last. False
// without memory.
int32_t nxh2c_add(struct nxh2c *h, struct call *c, const char *from, int32_t count, int32_t last) {
    if (c->closed || c->out_ended) return 1;
    if (!add(&c->out, from, (size_t)count)) return 0;
    c->out_ended = last;
    // It fails if nghttp2 has not come to this stream yet, and will.
    nghttp2_session_resume_data(h->session, c->id);
    return 1;
}

// Whether nghttp2 has taken all of the body that it was given.
int32_t nxh2c_taken(struct call *c) { return c->out.length == 0; }

// The end of a call. If either side has not said its last, the server is
// told that no more is wanted.
void nxh2c_end(struct nxh2c *h, struct call *c) {
    if (c->closed) {
        end_call(h, c);
        return;
    }
    if (!c->whole || !c->out_done) nghttp2_submit_rst_stream(h->session, NGHTTP2_FLAG_NONE, c->id, NGHTTP2_CANCEL);
    // Older versions of nghttp2 cannot forget the call of a stream that
    // waits to be opened: it stays until that is closed.
    c->gone = true;
    h->open_count--;
    drop(&c->out);
}

// Asks the server for a sign of life.
void nxh2c_ping(struct nxh2c *h) { nghttp2_submit_ping(h->session, NGHTTP2_FLAG_NONE, NULL); }

// Says goodbye.
void nxh2c_leave(struct nxh2c *h) { end_with(h, NGHTTP2_NO_ERROR); }
