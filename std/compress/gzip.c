// What std/compress/gzip.nx needs from zlib.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <zlib.h>

// The largest window, 32 KiB, and 16 more for gzip: with that, zlib
// takes and writes nothing but gzip.
#define GZIP (15 + 16)

// zlib fails here only for want of memory, and then the program stops,
// as it does wherever else there is none.
static void need(int code, const char *what) {
    if (code != Z_OK) {
        fprintf(stderr, "nexus: gzip: %s: %s\n", what, zError(code));
        abort();
    }
}

z_stream *nxgzip_begin(int32_t level) {
    z_stream *z = calloc(1, sizeof *z);
    need(z == NULL ? Z_MEM_ERROR : Z_OK, "no memory");
    need(deflateInit2(z, level, Z_DEFLATED, GZIP, 8, Z_DEFAULT_STRATEGY), "cannot compress");
    return z;
}

// The most bytes that `count` bytes can become.
int64_t nxgzip_room(z_stream *z, int32_t count) { return (int64_t)deflateBound(z, (uLong)count); }

// Compresses all of `from` into `into`, which has the room that
// `nxgzip_room` asked for, and ends. Returns the bytes written.
int32_t nxgzip_all(z_stream *z, const char *from, int32_t count, char *into, int32_t room) {
    z->next_in = (Bytef *)from;
    z->avail_in = (uInt)count;
    z->next_out = (Bytef *)into;
    z->avail_out = (uInt)room;
    int code = deflate(z, Z_FINISH);
    need(code == Z_STREAM_END ? Z_OK : code == Z_OK ? Z_BUF_ERROR : code, "cannot compress");
    int32_t wrote = room - (int32_t)z->avail_out;
    deflateEnd(z);
    free(z);
    return wrote;
}

// How far decompressing has come. gzip.nx has the same numbers.
enum { MORE = 0, DONE = 1, TRUNCATED = 2, CORRUPT = 3, TRAILING = 4 };

typedef struct {
    z_stream z;
    int32_t state;
} Inflater;

// Starts to decompress `from`, which must stay where it is until
// `nxgunzip_end`.
Inflater *nxgunzip_begin(const char *from, int32_t count) {
    Inflater *inflater = calloc(1, sizeof *inflater);
    need(inflater == NULL ? Z_MEM_ERROR : Z_OK, "no memory");
    z_stream *z = &inflater->z;
    z->next_in = (Bytef *)from;
    z->avail_in = (uInt)count;
    need(inflateInit2(z, GZIP), "cannot decompress");
    return inflater;
}

// Decompresses until `into` is full or there is nothing left to do.
// Returns how many bytes it wrote.
int32_t nxgunzip_some(Inflater *inflater, char *into, int32_t room) {
    z_stream *z = &inflater->z;
    z->next_out = (Bytef *)into;
    z->avail_out = (uInt)room;
    int32_t state = MORE;
    while (state == MORE && z->avail_out > 0) {
        int code = inflate(z, Z_NO_FLUSH);
        if (code == Z_STREAM_END) {
            // The end of a member, whose checksum and length were right.
            // Another one may follow (RFC 1952, 2.2), and nothing else.
            if (z->avail_in == 0) {
                state = DONE;
            } else if (z->next_in[0] != 0x1f || (z->avail_in > 1 && z->next_in[1] != 0x8b)) {
                state = TRAILING;
            } else {
                need(inflateReset(z), "cannot decompress");
            }
        } else if (code == Z_BUF_ERROR) {
            // There was room, so it is the input that ran out.
            state = TRUNCATED;
        } else if (code == Z_MEM_ERROR) {
            need(code, "cannot decompress");
        } else if (code != Z_OK) {
            state = CORRUPT;
        }
    }
    inflater->state = state;
    return room - (int32_t)z->avail_out;
}

int32_t nxgunzip_state(const Inflater *inflater) { return inflater->state; }

void nxgunzip_end(Inflater *inflater) {
    inflateEnd(&inflater->z);
    free(inflater);
}
