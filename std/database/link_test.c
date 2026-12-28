// For the tests of the drivers in std/database only: a layer on the socket of a
// client whose first read fails as a call in NEXUS does, so that a
// command has been sent and its answer has not been read. Nothing in the
// client itself is known to fail there.
#include <arpa/inet.h>
#include <errno.h>
#include <netinet/in.h>
#include <poll.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/socket.h>

#include "../net_layer.h"

_Noreturn void nxrt_panic(const char *message, int32_t line);

struct failing {
    struct nx_layer layer;
    int32_t fd;
    bool failed;
};

static int32_t failing_read(struct nx_layer *self, char *into, int32_t room, int64_t wait) {
    struct failing *layer = (struct failing *)self;
    if (!layer->failed) {
        layer->failed = true;
        nxrt_panic("the read of the test failed", 0);
    }
    // Reads after the first work, so that a connection that is used
    // again gives what the server sent.
    struct pollfd ready = {layer->fd, POLLIN, 0};
    if (poll(&ready, 1, (int)(wait / 1000000)) != 1) return -ETIMEDOUT;
    return (int32_t)recv(layer->fd, into, (size_t)room, 0);
}

static int32_t failing_write(struct nx_layer *self, const char *from, int32_t count, int64_t wait) {
    (void)wait;
    // A command of the test is short, and the socket takes it at once.
    return (int32_t)send(((struct failing *)self)->fd, from, (size_t)count, 0);
}

static void nothing(struct nx_layer *self) { (void)self; }

static int32_t no(struct nx_layer *self) {
    (void)self;
    return 0;
}

static void failing_close(struct nx_layer *self) { free(self); }

static const struct nx_layer_ops failing_ops = {failing_read, failing_write, failing_write, nothing, no, no, no, failing_close};

// Puts the layer on the one socket of this process that is connected to
// `port`. Returns 0, or -1 if there is none.
int32_t nxlink_test_fail_reads(int32_t port) {
    for (int32_t fd = 0; fd < 1024; fd++) {
        struct sockaddr_in peer;
        socklen_t size = sizeof peer;
        if (getpeername(fd, (struct sockaddr *)&peer, &size) != 0) continue;
        if (peer.sin_family != AF_INET || ntohs(peer.sin_port) != port) continue;
        struct failing *made = calloc(1, sizeof *made);
        if (made == NULL) return -1;
        made->layer.ops = &failing_ops;
        made->fd = fd;
        if (nxnet_set_layer(fd, &made->layer) == 0) return 0;
        free(made);
        return -1;
    }
    return -1;
}
