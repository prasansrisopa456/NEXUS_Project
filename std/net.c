// What std/net.nx needs from the system: sockets, name lookup, and a
// thread for every connection of a server.
//
// A result below zero is an error: the error number of the system
// negated, or -(10000 + n) for the error n of a name lookup.
#define _DEFAULT_SOURCE
#define _DARWIN_C_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

static int32_t lookup_error(int code) {
    return code == EAI_SYSTEM ? -errno : -(10000 + (code < 0 ? -code : code));
}

// The reason for an error code in words. Returns its length.
int32_t nxnet_reason(int32_t code, char *into, int32_t room) {
    const char *text = strerror(code);
    if (code >= 10000) {
        // The numbers of lookup errors are below zero on Linux and
        // above on macOS.
        const char *above = gai_strerror(code - 10000);
        const char *below = gai_strerror(-(code - 10000));
        text = above != NULL && strstr(above, "nknown error") == NULL ? above : below;
    }
    int32_t length = (int32_t)strlen(text);
    if (length > room) length = room;
    memcpy(into, text, (size_t)length);
    return length;
}

// The code of an operation that took longer than it was given.
int32_t nxnet_timeout_code(void) { return ETIMEDOUT; }

// Writing to a connection that the other side closed is an error to
// report, not a signal that ends the program.
static void no_pipe_signal(void) { signal(SIGPIPE, SIG_IGN); }

static int64_t now_nanos(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

// Waits until `fd` can be read (`events` POLLIN) or written (POLLOUT),
// for at most `wait` nanoseconds; below zero waits without end.
// Returns 0, or -ETIMEDOUT.
static int32_t wait_for(int fd, short events, int64_t wait) {
    int64_t end = wait < 0 ? 0 : now_nanos() + wait;
    for (;;) {
        int millis = -1;
        if (wait >= 0) {
            int64_t left = end - now_nanos();
            if (left <= 0) return -ETIMEDOUT;
            // Rounded up, so that a short wait is not a busy loop.
            millis = left > 2000000000000 ? 2000000000 : (int)((left + 999999) / 1000000);
        }
        struct pollfd one = {fd, events, 0};
        int ready = poll(&one, 1, millis);
        if (ready > 0) return 0;
        if (ready < 0 && errno != EINTR) return -errno;
    }
}

static struct addrinfo *addresses(const char *host, int32_t port, int type, int flags, int32_t *error) {
    char service[16];
    snprintf(service, sizeof service, "%d", port);
    struct addrinfo hints = {0};
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = type;
    hints.ai_flags = flags | AI_NUMERICSERV;
    struct addrinfo *found = NULL;
    int code = getaddrinfo(host[0] == 0 ? NULL : host, service, &hints, &found);
    if (code != 0) {
        *error = lookup_error(code);
        return NULL;
    }
    return found;
}

// A socket bound to `host` (an address of this machine, or empty for
// all of them) and `port` (0 lets the system pick). `type` is
// SOCK_STREAM, which then listens, or SOCK_DGRAM.
static int32_t bound(const char *host, int32_t port, int type) {
    no_pipe_signal();
    if (port < 0 || port > 65535) return -EINVAL;
    int32_t error = -EADDRNOTAVAIL;
    struct addrinfo *found = addresses(host, port, type, AI_PASSIVE, &error);
    for (struct addrinfo *at = found; at != NULL; at = at->ai_next) {
        int fd = socket(at->ai_family, at->ai_socktype, at->ai_protocol);
        if (fd < 0) {
            error = -errno;
            continue;
        }
        int on = 1;
        setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
        if (bind(fd, at->ai_addr, at->ai_addrlen) == 0 && (type == SOCK_DGRAM || listen(fd, 512) == 0)) {
            freeaddrinfo(found);
            return fd;
        }
        error = -errno;
        close(fd);
    }
    if (found != NULL) freeaddrinfo(found);
    return error;
}

int32_t nxnet_listen(const char *host, int32_t port) { return bound(host, port, SOCK_STREAM); }

int32_t nxnet_udp(const char *host, int32_t port) { return bound(host, port, SOCK_DGRAM); }

// The port that a socket has on this machine.
int32_t nxnet_port(int32_t fd) {
    struct sockaddr_storage address;
    socklen_t size = sizeof address;
    if (getsockname(fd, (struct sockaddr *)&address, &size) < 0) return 0;
    if (address.ss_family == AF_INET6) return ntohs(((struct sockaddr_in6 *)&address)->sin6_port);
    return ntohs(((struct sockaddr_in *)&address)->sin_port);
}

static void prepare(int fd) {
    // Small writes go out at once: a server writes an answer whole.
    int on = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &on, sizeof on);
}

int32_t nxnet_accept(int32_t listener, int64_t wait) {
    for (;;) {
        int32_t ready = wait_for(listener, POLLIN, wait);
        if (ready < 0) return ready;
        int fd = accept(listener, NULL, NULL);
        if (fd >= 0) {
            prepare(fd);
            return fd;
        }
        if (errno != EINTR && errno != EAGAIN && errno != EWOULDBLOCK && errno != ECONNABORTED) return -errno;
    }
}

// A connection to `host`, a name or an address, tried at each address
// the name has until one answers. `wait` is for each address.
int32_t nxnet_connect(const char *host, int32_t port, int64_t wait) {
    no_pipe_signal();
    if (port < 1 || port > 65535 || host[0] == 0) return -EINVAL;
    int32_t error = -EHOSTUNREACH;
    struct addrinfo *found = addresses(host, port, SOCK_STREAM, 0, &error);
    for (struct addrinfo *at = found; at != NULL; at = at->ai_next) {
        int fd = socket(at->ai_family, at->ai_socktype, at->ai_protocol);
        if (fd < 0) {
            error = -errno;
            continue;
        }
        // The connection is started without waiting, so that the wait
        // can have an end.
        int flags = fcntl(fd, F_GETFL, 0);
        fcntl(fd, F_SETFL, flags | O_NONBLOCK);
        int code = connect(fd, at->ai_addr, at->ai_addrlen);
        if (code < 0 && errno == EINPROGRESS) {
            int32_t ready = wait_for(fd, POLLOUT, wait);
            int failed = 0;
            socklen_t size = sizeof failed;
            getsockopt(fd, SOL_SOCKET, SO_ERROR, &failed, &size);
            code = ready < 0 ? -1 : failed != 0 ? -1 : 0;
            errno = ready < 0 ? -ready : failed;
        }
        if (code == 0) {
            fcntl(fd, F_SETFL, flags);
            prepare(fd);
            freeaddrinfo(found);
            return fd;
        }
        error = -errno;
        close(fd);
    }
    if (found != NULL) freeaddrinfo(found);
    return error;
}

// Reads up to `room` bytes: how many, or 0 if the other side closed
// the connection.
int32_t nxnet_read(int32_t fd, char *into, int32_t room, int64_t wait) {
    for (;;) {
        // What is there already is taken without asking the system to
        // wait first.
        ssize_t count = recv(fd, into, (size_t)room, MSG_DONTWAIT);
        if (count >= 0) return (int32_t)count;
        if (errno == EINTR) continue;
        if (errno != EAGAIN && errno != EWOULDBLOCK) return -errno;
        int32_t ready = wait_for(fd, POLLIN, wait);
        if (ready < 0) return ready;
    }
}

// Writes all `count` bytes, or fails. `wait` is for all of them.
int32_t nxnet_write(int32_t fd, const char *from, int32_t count, int64_t wait) {
    int64_t end = wait < 0 ? 0 : now_nanos() + wait;
    int32_t done = 0;
    while (done < count) {
        ssize_t wrote = send(fd, from + done, (size_t)(count - done), MSG_DONTWAIT);
        if (wrote >= 0) {
            done += (int32_t)wrote;
            continue;
        }
        if (errno == EINTR) continue;
        if (errno != EAGAIN && errno != EWOULDBLOCK) return -errno;
        int64_t left = wait < 0 ? -1 : end - now_nanos();
        if (wait >= 0 && left <= 0) return -ETIMEDOUT;
        int32_t ready = wait_for(fd, POLLOUT, left);
        if (ready < 0) return ready;
    }
    return done;
}

// Says that nothing more will be written, so that the other side
// reads the end; what it sends can still be read.
int32_t nxnet_end_writing(int32_t fd) { return shutdown(fd, SHUT_WR) < 0 ? -errno : 0; }

int32_t nxnet_close(int32_t fd) { return close(fd) < 0 ? -errno : 0; }

// An address as text, then a space, then the port. Returns the length.
static int32_t address_text(const struct sockaddr *address, char *into, int32_t room) {
    char host[INET6_ADDRSTRLEN] = "";
    int port = 0;
    if (address->sa_family == AF_INET6) {
        const struct sockaddr_in6 *six = (const struct sockaddr_in6 *)address;
        // An address of version 4 that came in on a socket of version 6
        // is written as one of version 4.
        if (IN6_IS_ADDR_V4MAPPED(&six->sin6_addr)) {
            inet_ntop(AF_INET, &six->sin6_addr.s6_addr[12], host, sizeof host);
        } else {
            inet_ntop(AF_INET6, &six->sin6_addr, host, sizeof host);
        }
        port = ntohs(six->sin6_port);
    } else if (address->sa_family == AF_INET) {
        const struct sockaddr_in *four = (const struct sockaddr_in *)address;
        inet_ntop(AF_INET, &four->sin_addr, host, sizeof host);
        port = ntohs(four->sin_port);
    }
    int length = snprintf(into, (size_t)room, "%s %d", host, port);
    return length < room ? length : room - 1;
}

// The address and port of the other side of a connection.
int32_t nxnet_peer(int32_t fd, char *into, int32_t room) {
    struct sockaddr_storage address;
    socklen_t size = sizeof address;
    if (getpeername(fd, (struct sockaddr *)&address, &size) < 0) return 0;
    return address_text((struct sockaddr *)&address, into, room);
}

// The addresses of a name as text, each followed by a zero byte, as
// far as `room` goes. Returns the bytes they all need.
int32_t nxnet_lookup(const char *name, char *into, int32_t room) {
    int32_t error = 0;
    struct addrinfo *found = addresses(name, 0, SOCK_STREAM, 0, &error);
    if (found == NULL) return error;
    int32_t need = 0;
    for (struct addrinfo *at = found; at != NULL; at = at->ai_next) {
        char text[INET6_ADDRSTRLEN + 8];
        int32_t length = address_text(at->ai_addr, text, sizeof text);
        // Without the port.
        char *space = memchr(text, ' ', (size_t)length);
        if (space == NULL) continue;
        *space = 0;
        int32_t size = (int32_t)(space - text) + 1;
        if (need + size <= room) memcpy(into + need, text, (size_t)size);
        need += size;
    }
    freeaddrinfo(found);
    return need;
}

// Sends one packet to `host` and `port`.
int32_t nxnet_send_to(int32_t fd, const char *from, int32_t count, const char *host, int32_t port) {
    if (port < 1 || port > 65535 || host[0] == 0) return -EINVAL;
    int32_t error = -EHOSTUNREACH;
    struct addrinfo *found = addresses(host, port, SOCK_DGRAM, 0, &error);
    for (struct addrinfo *at = found; at != NULL; at = at->ai_next) {
        ssize_t sent = sendto(fd, from, (size_t)count, 0, at->ai_addr, at->ai_addrlen);
        if (sent >= 0) {
            freeaddrinfo(found);
            return (int32_t)sent;
        }
        error = -errno;
    }
    if (found != NULL) freeaddrinfo(found);
    return error;
}

// Takes one packet: its bytes to `into`, and where it came from to
// `from` as `address_text` writes it, ended by a zero byte.
int32_t nxnet_receive(int32_t fd, char *into, int32_t room, int64_t wait, char *from, int32_t from_room) {
    for (;;) {
        int32_t ready = wait_for(fd, POLLIN, wait);
        if (ready < 0) return ready;
        struct sockaddr_storage address;
        socklen_t size = sizeof address;
        ssize_t count = recvfrom(fd, into, (size_t)room, MSG_DONTWAIT, (struct sockaddr *)&address, &size);
        if (count >= 0) {
            from[address_text((struct sockaddr *)&address, from, from_room)] = 0;
            return (int32_t)count;
        }
        if (errno != EINTR && errno != EAGAIN && errno != EWOULDBLOCK) return -errno;
    }
}

// ---- a thread for every connection ----

static atomic_bool stopping = false;
static atomic_int threads = 0;

struct start {
    int fd;
    void (*entry)(int32_t, void *);
    void *context;
};

static void *run(void *argument) {
    struct start start = *(struct start *)argument;
    free(argument);
    // The function owns the connection and closes it.
    start.entry(start.fd, start.context);
    atomic_fetch_sub(&threads, 1);
    return NULL;
}

// Accepts connections until `nxnet_stop` is called, and calls `entry`
// for each in a thread of its own, with `context` as it was given
// here. With `most` connections open, one more is closed at once.
// Returns when every thread has ended.
void nxnet_serve(int32_t listener, void (*entry)(int32_t, void *), void *context, int32_t most) {
    while (!atomic_load(&stopping)) {
        int fd = nxnet_accept(listener, 50000000);
        if (fd < 0) continue;
        struct start *start = malloc(sizeof *start);
        pthread_t thread;
        if (start == NULL || atomic_load(&threads) >= most) {
            free(start);
            close(fd);
            continue;
        }
        *start = (struct start){fd, entry, context};
        atomic_fetch_add(&threads, 1);
        if (pthread_create(&thread, NULL, run, start) != 0) {
            atomic_fetch_sub(&threads, 1);
            free(start);
            close(fd);
            continue;
        }
        pthread_detach(thread);
    }
    while (atomic_load(&threads) > 0) {
        usleep(1000);
    }
    atomic_store(&stopping, false);
}

void nxnet_stop(void) { atomic_store(&stopping, true); }

// How many connections have a thread now.
int32_t nxnet_open(void) { return atomic_load(&threads); }
