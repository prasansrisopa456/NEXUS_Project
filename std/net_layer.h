// A layer between a connection of `std/net` and its socket: what is
// written goes through it, and what is read comes out of it. TLS
// (`crypto/tls.c`) is one. `net.c` keeps the layer of each socket, so
// that only a program that imports a layer links what the layer needs.
#ifndef NX_NET_LAYER_H
#define NX_NET_LAYER_H

#include <errno.h>
#include <stdint.h>

// `errno`, for C that waits. A task that waited may go on on another
// thread, whose `errno` is another, and the headers of Linux let the
// compiler keep the address of the first.
int *nxrt_errno(void);
void nxrt_errno_set(int value);
#undef errno
#define errno (*nxrt_errno())

// The error code of a layer that says in words what went wrong, with
// `nxnet_set_reason` on the thread that got the error.
#define NX_LAYER_ERROR 20000

struct nx_layer;

// Every function takes its times and gives its results as the ones of
// `net.c` of the same name do.
struct nx_layer_ops {
    int32_t (*read)(struct nx_layer *self, char *into, int32_t room, int64_t wait);
    int32_t (*write)(struct nx_layer *self, const char *from, int32_t count, int64_t wait);
    int32_t (*write_some)(struct nx_layer *self, const char *from, int32_t count, int64_t wait);
    // Says to the other side that nothing more comes.
    void (*end_writing)(struct nx_layer *self);
    // Bytes that can be read now although the socket may show none.
    int32_t (*pending)(struct nx_layer *self);
    // Whether the layer has work of its own left before bytes can pass,
    // as the handshake of TLS, which is work for a processor.
    int32_t (*settling)(struct nx_layer *self);
    // Whether what the layer waits for is room to write.
    int32_t (*wants_write)(struct nx_layer *self);
    // Frees the layer. The socket is closed after.
    void (*close)(struct nx_layer *self);
};

// The first field of every layer.
struct nx_layer {
    const struct nx_layer_ops *ops;
};

// Puts a layer on a socket that has none, and owns it from then on.
// Returns 0, or an error number negated, and then the caller still owns
// the layer.
int32_t nxnet_set_layer(int32_t fd, struct nx_layer *layer);

// The layer of a socket, or NULL.
struct nx_layer *nxnet_layer(int32_t fd);

void nxnet_set_reason(const char *text);

#endif
