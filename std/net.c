// What std/net.nx needs from the system: sockets, name lookup, and a
// thread for every connection of a server.
//
// A result below zero is an error: the error number of the system
// negated, or -(10000 + n) for the error n of a name lookup.
#define _DEFAULT_SOURCE
// For `struct ucred`.
#define _GNU_SOURCE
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
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <time.h>
#include <unistd.h>
#ifdef __linux__
#include <sys/epoll.h>
#include <sys/eventfd.h>
#else
#include <netinet/tcp_fsm.h>
#include <sys/event.h>
#endif

#include "net_layer.h"

static int32_t lookup_error(int code) {
    return code == EAI_SYSTEM ? -errno : -(10000 + (code < 0 ? -code : code));
}

// ---- layers ----

// The layer of each socket that has one, by the number of the socket:
// pages of 1024, made when first needed and kept. A socket has one
// owner, so a slot is written only by it; the pages are shared.
#define LAYER_PAGE 1024
#define LAYER_PAGES 4096
static _Atomic(_Atomic(struct nx_layer *) *) layer_pages[LAYER_PAGES];

static _Atomic(struct nx_layer *) *layer_slot(int32_t fd, bool make) {
    if (fd < 0 || fd / LAYER_PAGE >= LAYER_PAGES) return NULL;
    _Atomic(struct nx_layer *) *page = atomic_load(&layer_pages[fd / LAYER_PAGE]);
    if (page == NULL) {
        if (!make) return NULL;
        _Atomic(struct nx_layer *) *fresh = calloc(LAYER_PAGE, sizeof *fresh);
        if (fresh == NULL) return NULL;
        if (atomic_compare_exchange_strong(&layer_pages[fd / LAYER_PAGE], &page, fresh)) {
            page = fresh;
        } else {
            free(fresh);
        }
    }
    return &page[fd % LAYER_PAGE];
}

struct nx_layer *nxnet_layer(int32_t fd) {
    _Atomic(struct nx_layer *) *slot = layer_slot(fd, false);
    return slot == NULL ? NULL : atomic_load(slot);
}

int32_t nxnet_set_layer(int32_t fd, struct nx_layer *layer) {
    _Atomic(struct nx_layer *) *slot = layer_slot(fd, true);
    if (slot == NULL) return -ENOMEM;
    struct nx_layer *none = NULL;
    return atomic_compare_exchange_strong(slot, &none, layer) ? 0 : -EISCONN;
}

static _Thread_local char layer_reason[512];

void nxnet_set_reason(const char *text) { snprintf(layer_reason, sizeof layer_reason, "%s", text); }

// Whether a socket has bytes that a layer holds ready.
int32_t nxnet_pending(int32_t fd) {
    struct nx_layer *layer = nxnet_layer(fd);
    return layer == NULL ? 0 : layer->ops->pending(layer);
}

int32_t nxnet_layered(int32_t fd) { return nxnet_layer(fd) != NULL; }

int32_t nxnet_settling(int32_t fd) {
    struct nx_layer *layer = nxnet_layer(fd);
    return layer == NULL ? 0 : layer->ops->settling(layer);
}

int32_t nxnet_wants_write(int32_t fd) {
    struct nx_layer *layer = nxnet_layer(fd);
    return layer == NULL ? 0 : layer->ops->wants_write(layer);
}

// Whether the connection is open and has nothing to say: what a
// connection that was kept for later looks like if it is still good.
int32_t nxnet_quiet(int32_t fd) {
    if (nxnet_pending(fd) > 0) return 0;
    char byte;
    ssize_t count = recv(fd, &byte, 1, MSG_PEEK | MSG_DONTWAIT);
    return count < 0 && (errno == EAGAIN || errno == EWOULDBLOCK);
}

// How many bytes have come and were not read yet, without reading them:
// 0 also if the system does not say. Under a layer they are as it gets
// them, for TLS before they are decrypted.
int32_t nxnet_arrived(int32_t fd) {
    int count = 0;
    if (ioctl(fd, FIONREAD, &count) < 0) return 0;
    return count;
}

// The reason for an error code in words. Returns its length.
int32_t nxnet_reason(int32_t code, char *into, int32_t room) {
    const char *text = strerror(code);
    if (code >= NX_LAYER_ERROR) {
        text = layer_reason;
    } else if (code >= 10000) {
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

int32_t nxnet_stopped_code(void) { return ECANCELED; }

// Of a body whose client has gone.
int32_t nxnet_reset_code(void) { return ECONNRESET; }

// How many processors the machine has, at least 1.
int32_t nxnet_processors(void) {
    long count = sysconf(_SC_NPROCESSORS_ONLN);
    return count < 1 ? 1 : (int32_t)count;
}

// Writing to a connection that the other side closed is an error to
// report, not a signal that ends the program.
static void no_pipe_signal(void) { signal(SIGPIPE, SIG_IGN); }

static int64_t now_nanos(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

int32_t nxrt_wait_fd(int32_t fd, int32_t events, int64_t wait);
void *nxrt_task_self(void);
int32_t nxrt_task_park(int32_t fd, int32_t events, int64_t wait);
int32_t nxrt_tasks(void);
bool nxrt_task_wake_begin(void *task);
void nxrt_task_wake_behind(void *task);
void nxrt_descriptor_keep(int32_t fd);
void nxrt_descriptor_rest(int32_t fd);
void nxrt_descriptor_drop(int32_t fd);
void nxrt_task_share(void);
void nxrt_waits(int32_t why, int64_t on);
void nxrt_waits_at(int32_t why, const char *at);
void nxrt_waits_no_more(void);

// Of the reasons to wait that the runtime knows (`WAITS_...`).
enum { WAITS_NAME = 10, WAITS_CONNECT = 11, WAITS_SOCKETS = 12 };

static int32_t address_text(const struct sockaddr *address, char *into, int32_t room);

// Waits until `fd` can be read (`events` POLLIN) or written (POLLOUT),
// for at most `wait` nanoseconds; below zero waits without end.
// Returns 0, -ETIMEDOUT, or -ECANCELED if the task of this thread was
// asked to stop, which the runtime's wait watches for.
static int32_t wait_for(int fd, short events, int64_t wait) {
    int32_t ready = nxrt_wait_fd(fd, events, wait);
    return ready == 1 ? -ETIMEDOUT : ready == 2 ? -ECANCELED : ready;
}

static struct addrinfo *addresses(const char *host, int32_t port, int type, int flags, int32_t *error) {
    char service[16];
    snprintf(service, sizeof service, "%d", port);
    struct addrinfo hints = {0};
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = type;
    hints.ai_flags = flags | AI_NUMERICSERV;
    struct addrinfo *found = NULL;
    // The system waits for the answer on this thread.
    nxrt_waits_at(WAITS_NAME, host);
    int code = getaddrinfo(host[0] == 0 ? NULL : host, service, &hints, &found);
    nxrt_waits_no_more();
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
        // So that a server can listen again right after it stopped. Not
        // for UDP, where Linux would then give one port to two sockets,
        // also when asked for any free one.
        if (type == SOCK_STREAM) setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
        // Another program that this one starts has no part in it, unless it
        // is handed on (`std/service`).
        fcntl(fd, F_SETFD, FD_CLOEXEC);
        // Another may take the connection that `accept` was told of, and
        // it is not to be held until the next one comes.
        if (type == SOCK_STREAM) fcntl(fd, F_SETFL, fcntl(fd, F_GETFL, 0) | O_NONBLOCK);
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

// ---- a socket that is a file ----

static int32_t local_address(const char *path, struct sockaddr_un *into) {
    memset(into, 0, sizeof *into);
    into->sun_family = AF_UNIX;
    if (path[0] == 0) return -EINVAL;
    // Linux has room for four more: the same path works everywhere.
    if (strlen(path) > 103) return -ENAMETOOLONG;
    strcpy(into->sun_path, path);
    return 0;
}

int32_t nxnet_connect_local(const char *path) {
    no_pipe_signal();
    struct sockaddr_un address;
    int32_t error = local_address(path, &address);
    if (error < 0) return error;
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0) return -errno;
    fcntl(fd, F_SETFD, FD_CLOEXEC);
    // It is there or not: this does not wait for the other side.
    fcntl(fd, F_SETFL, fcntl(fd, F_GETFL, 0) | O_NONBLOCK);
    if (connect(fd, (struct sockaddr *)&address, sizeof address) == 0) return fd;
    error = -errno;
    close(fd);
    return error;
}

static pid_t before;

// The process that listens at the other end of a local connection.
static pid_t listens_there(int fd) {
#ifdef __linux__
    struct ucred other;
    socklen_t size = sizeof other;
    return getsockopt(fd, SOL_SOCKET, SO_PEERCRED, &other, &size) == 0 ? other.pid : -1;
#else
    pid_t other = -1;
    socklen_t size = sizeof other;
    return getsockopt(fd, SOL_LOCAL, LOCAL_PEERPID, &other, &size) == 0 ? other : -1;
#endif
}

// Listens at a path. A socket that a program has left there, and that
// nobody listens on, is taken away first. Only the user of the program can
// connect: nobody can before `listen`, and by then the file says so.
int32_t nxnet_listen_local(const char *path) {
    no_pipe_signal();
    struct sockaddr_un address;
    int32_t error = local_address(path, &address);
    if (error < 0) return error;
    struct stat there;
    if (lstat(path, &there) == 0) {
        if (!S_ISSOCK(there.st_mode)) return -EEXIST;
        int32_t other = nxnet_connect_local(path);
        // The program that this one replaces gives its file up.
        bool gives_up = other >= 0 && before >= 0 && listens_there(other) == before;
        if (other >= 0) close(other);
        if (other != -ECONNREFUSED && !gives_up) return other >= 0 || other == -EAGAIN ? -EADDRINUSE : other;
        if (unlink(path) < 0 && errno != ENOENT) return -errno;
    }
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0) return -errno;
    fcntl(fd, F_SETFD, FD_CLOEXEC);
    fcntl(fd, F_SETFL, fcntl(fd, F_GETFL, 0) | O_NONBLOCK);
    if (bind(fd, (struct sockaddr *)&address, sizeof address) < 0) {
        error = -errno;
        close(fd);
        return error;
    }
    if (chmod(path, S_IRUSR | S_IWUSR) < 0 || listen(fd, 64) < 0) {
        error = -errno;
        unlink(path);
        close(fd);
        return error;
    }
    return fd;
}

// Which file is at a path, and the end of it if it is still that one: by
// then another program may have its own there.
int64_t nxnet_local_file(const char *path) {
    struct stat there;
    return lstat(path, &there) == 0 && S_ISSOCK(there.st_mode) ? (int64_t)there.st_ino : -1;
}

void nxnet_local_end(const char *path, int64_t file) {
    if (file >= 0 && nxnet_local_file(path) == file) unlink(path);
}

// ---- a socket that the parent passed on ----

static bool tcp_listening(int fd) {
    struct sockaddr_storage address;
    socklen_t size = sizeof address;
    if (getsockname(fd, (struct sockaddr *)&address, &size) < 0) return false;
    if (address.ss_family != AF_INET && address.ss_family != AF_INET6) return false;
    int type = 0;
    socklen_t length = sizeof type;
    if (getsockopt(fd, SOL_SOCKET, SO_TYPE, &type, &length) < 0 || type != SOCK_STREAM) return false;
#ifdef __linux__
    int listening = 0;
    length = sizeof listening;
    return getsockopt(fd, SOL_SOCKET, SO_ACCEPTCONN, &listening, &length) == 0 && listening != 0;
#else
    // macOS has no answer to `SO_ACCEPTCONN`; the state of TCP tells.
    struct tcp_connection_info info;
    length = sizeof info;
    return getsockopt(fd, IPPROTO_TCP, TCP_CONNECTION_INFO, &info, &length) == 0 && info.tcpi_state == TCPS_LISTEN;
#endif
}

// The passed sockets that are TCP and listen, in the order of their
// numbers, and which of them have been taken.
#define PASSED_MOST 16
static int passed[PASSED_MOST];
static int passed_count;
static atomic_bool taken[PASSED_MOST];

// What a program that this one replaces has handed on (`std/service`): its
// sockets with what they were asked for as, a pipe into which this one
// writes when it is ready, and its number.
static int handed[PASSED_MOST];
static char *handed_as[PASSED_MOST];
static atomic_bool handed_taken[PASSED_MOST];
static int handed_count;
static int ready_pipe = -1;
static pid_t before = -1;

// A line for each socket. They have the numbers from 3, and the pipe the
// one behind them.
static void find_handed(void) {
    const char *told = getenv("NEXUS_SERVICE");
    if (told == NULL) return;
    int fd = 3;
    while (*told != 0) {
        const char *end = strchr(told, '\n');
        if (end == NULL) break;
        if (handed_count < PASSED_MOST && tcp_listening(fd)) {
            fcntl(fd, F_SETFD, FD_CLOEXEC);
            handed[handed_count] = fd;
            handed_as[handed_count++] = strndup(told, (size_t)(end - told));
        }
        fd++;
        told = end + 1;
    }
    struct stat there;
    if (fstat(fd, &there) == 0 && S_ISFIFO(there.st_mode)) {
        fcntl(fd, F_SETFD, FD_CLOEXEC);
        ready_pipe = fd;
        before = getppid();
    }
    // It is for this program and for none that it starts.
    unsetenv("NEXUS_SERVICE");
}

// The sockets that a parent passes are numbered from 3, and
// `LISTEN_PID` says for whom. They are looked at before `main`: nothing
// that the program opens can have such a number while it is in use, so
// what is found there is the parent's, and only the one `Listener` made
// of each closes it.
__attribute__((constructor)) static void find_passed(void) {
    find_handed();
    const char *pid = getenv("LISTEN_PID");
    const char *sockets = getenv("LISTEN_FDS");
    if (pid == NULL || sockets == NULL) return;
    if (strtol(pid, NULL, 10) != (long)getpid()) return;
    long count = strtol(sockets, NULL, 10);
    for (int i = 0; i < count && i < PASSED_MOST; i++) {
        if (tcp_listening(3 + i)) passed[passed_count++] = 3 + i;
    }
}

static int32_t take_over(int fd) {
    no_pipe_signal();
    fcntl(fd, F_SETFD, FD_CLOEXEC);
    // Another process may wait on the same socket, as while one takes
    // over from the other: `accept` is not to hold the one that comes
    // second to a connection.
    fcntl(fd, F_SETFL, fcntl(fd, F_GETFL, 0) | O_NONBLOCK);
    return fd;
}

int32_t nxnet_port(int32_t fd);

// The next that nobody has, or, with `port` not 0, the next on that port.
int32_t nxnet_inherited(int32_t port) {
    for (int i = 0; i < passed_count; i++) {
        if (port != 0 && !atomic_load(&taken[i]) && nxnet_port(passed[i]) != port) continue;
        if (!atomic_exchange(&taken[i], true)) return take_over(passed[i]);
    }
    return -1;
}

// The socket that the program before had under this name.
int32_t nxnet_handed(const char *name) {
    for (int i = 0; i < handed_count; i++) {
        if (strcmp(handed_as[i], name) == 0 && !atomic_exchange(&handed_taken[i], true)) return take_over(handed[i]);
    }
    return -1;
}

// Closes those that this program has not asked for.
void nxnet_handed_rest(void) {
    for (int i = 0; i < handed_count; i++) {
        if (!atomic_exchange(&handed_taken[i], true)) close(handed[i]);
    }
}

int32_t nxnet_replaces(void) { return before >= 0; }

// Given out once.
int32_t nxnet_ready_pipe(void) {
    int fd = ready_pipe;
    ready_pipe = -1;
    return fd;
}

// The port that a socket has on this machine.
int32_t nxnet_port(int32_t fd) {
    struct sockaddr_storage address;
    socklen_t size = sizeof address;
    if (getsockname(fd, (struct sockaddr *)&address, &size) < 0) return 0;
    if (address.ss_family == AF_INET6) return ntohs(((struct sockaddr_in6 *)&address)->sin6_port);
    if (address.ss_family != AF_INET) return 0;
    return ntohs(((struct sockaddr_in *)&address)->sin_port);
}

static void prepare(int fd) {
    // Held by a program that this one starts, it would not end for the
    // other side when it is closed here.
    fcntl(fd, F_SETFD, FD_CLOEXEC);
    // Small writes go out at once: a server writes an answer whole.
    int on = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &on, sizeof on);
    // Every wait is in `wait_for`, which has an end and can be stopped.
    // `MSG_DONTWAIT` alone is not enough: macOS follows it in `recv`
    // and not in `send`, which then stays until the other side reads.
    fcntl(fd, F_SETFL, fcntl(fd, F_GETFL, 0) | O_NONBLOCK);
    // From here on every read and write is tried before it is waited for,
    // here and in the layers, and `nxnet_close` closes it.
    nxrt_descriptor_keep(fd);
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
            char where[80] = {0};
            address_text(at->ai_addr, where, sizeof where - 1);
            nxrt_waits_at(WAITS_CONNECT, where);
            int32_t ready = wait_for(fd, POLLOUT, wait);
            nxrt_waits_no_more();
            int failed = 0;
            socklen_t size = sizeof failed;
            getsockopt(fd, SOL_SOCKET, SO_ERROR, &failed, &size);
            code = ready < 0 ? -1 : failed != 0 ? -1 : 0;
            nxrt_errno_set(ready < 0 ? -ready : failed);
        }
        if (code == 0) {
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

// An answer of "nothing" that was given without a wait. A task lets
// the others run now and then: one that asks again and again would else
// hold its worker, with what it asks for never written.
static int32_t nothing_yet(int32_t answer) {
    if (nxrt_task_self() != NULL) nxrt_task_share();
    return answer;
}

// Lets the other tasks run, when they share their thread with the one
// that asks and it has had it for a while. Threads need no such help.
void nxnet_let_others(void) {
    if (nxrt_task_self() != NULL) nxrt_task_share();
}

// Reads up to `room` bytes: how many, or 0 if the other side closed
// the connection.
int32_t nxnet_read(int32_t fd, char *into, int32_t room, int64_t wait) {
    struct nx_layer *layer = nxnet_layer(fd);
    if (layer != NULL) {
        int32_t got = layer->ops->read(layer, into, room, wait);
        return wait == 0 && got == -ETIMEDOUT ? nothing_yet(got) : got;
    }
    for (;;) {
        // What is there already is taken without asking the system to
        // wait first.
        ssize_t count = recv(fd, into, (size_t)room, MSG_DONTWAIT);
        if (count >= 0) return (int32_t)count;
        if (errno == EINTR) continue;
        if (errno != EAGAIN && errno != EWOULDBLOCK) return -errno;
        // With no time to wait, `recv` has given the answer: the system
        // is not asked a second time, as in `nxnet_write_some`.
        if (wait == 0) return nothing_yet(-ETIMEDOUT);
        int32_t ready = wait_for(fd, POLLIN, wait);
        if (ready < 0) return ready;
    }
}

// Writes all `count` bytes, or fails. `wait` is for all of them.
int32_t nxnet_write(int32_t fd, const char *from, int32_t count, int64_t wait) {
    struct nx_layer *layer = nxnet_layer(fd);
    if (layer != NULL) return layer->ops->write(layer, from, count, wait);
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

// Writes what the socket takes of `count` bytes, after waiting at most
// `wait` nanoseconds for it to take any: how many, or 0 if it took
// none. With a `wait` of 0 it never waits.
int32_t nxnet_write_some(int32_t fd, const char *from, int32_t count, int64_t wait) {
    struct nx_layer *layer = nxnet_layer(fd);
    if (layer != NULL) {
        int32_t took = layer->ops->write_some(layer, from, count, wait);
        return wait <= 0 && took == 0 ? nothing_yet(took) : took;
    }
    int64_t end = 0;
    for (;;) {
        ssize_t wrote = send(fd, from, (size_t)count, MSG_DONTWAIT);
        if (wrote >= 0) return (int32_t)wrote;
        if (errno == EINTR) continue;
        if (errno != EAGAIN && errno != EWOULDBLOCK) return -errno;
        if (wait <= 0) return nothing_yet(0);
        if (end == 0) {
            int64_t now = now_nanos();
            end = wait > INT64_MAX - now ? INT64_MAX : now + wait;
        }
        int64_t left = end - now_nanos();
        if (left <= 0) return 0;
        int32_t ready = wait_for(fd, POLLOUT, left);
        if (ready == -ETIMEDOUT) return 0;
        if (ready < 0) return ready;
    }
}

// Says that nothing more will be written, so that the other side
// reads the end; what it sends can still be read.
int32_t nxnet_end_writing(int32_t fd) {
    struct nx_layer *layer = nxnet_layer(fd);
    if (layer != NULL) layer->ops->end_writing(layer);
    return shutdown(fd, SHUT_WR) < 0 ? -errno : 0;
}

// Every socket is closed here, so that its layer goes with it, before
// the number can be given to another socket.
int32_t nxnet_close(int32_t fd) {
    _Atomic(struct nx_layer *) *slot = layer_slot(fd, false);
    if (slot != NULL) {
        struct nx_layer *layer = atomic_exchange(slot, NULL);
        if (layer != NULL) layer->ops->close(layer);
    }
    nxrt_descriptor_drop(fd);
    return close(fd) < 0 ? -errno : 0;
}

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
    if (address.ss_family != AF_INET && address.ss_family != AF_INET6) return 0;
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

// ---- many sockets watched by one thread ----
//
// `kqueue` on macOS and the BSDs, `epoll` on Linux: the system keeps a
// set of sockets and says which of them can be read, or written, so a
// connection that only waits costs no thread. Sockets can be added from
// any thread while another waits.

// A new set: its number, or an error.
int32_t nxnet_poller_new(void) {
#ifdef __linux__
    int poller = epoll_create1(EPOLL_CLOEXEC);
#else
    int poller = kqueue();
    if (poller >= 0) fcntl(poller, F_SETFD, FD_CLOEXEC);
#endif
    return poller < 0 ? -errno : poller;
}

// Watches `fd` for something to read, or with `writing` for room to
// write in. With `once`, it is told of one time only and then has to be
// added again; a socket that is closed leaves the set by itself.
int32_t nxnet_poller_add(int32_t poller, int32_t fd, int32_t once, int32_t writing) {
    nxrt_descriptor_rest(fd);
#ifdef __linux__
    struct epoll_event event = {0};
    event.events = (writing ? EPOLLOUT : EPOLLIN) | (once ? EPOLLONESHOT : 0);
    event.data.fd = fd;
    if (epoll_ctl(poller, EPOLL_CTL_ADD, fd, &event) == 0) return 0;
    // Told of once already, it is still in the set, switched off.
    if (errno == EEXIST && epoll_ctl(poller, EPOLL_CTL_MOD, fd, &event) == 0) return 0;
    return -errno;
#else
    struct kevent change;
    EV_SET(&change, fd, writing ? EVFILT_WRITE : EVFILT_READ, EV_ADD | (once ? EV_ONESHOT : 0), 0, 0, NULL);
    return kevent(poller, &change, 1, NULL, 0, NULL) < 0 ? -errno : 0;
#endif
}

// Watches `fd` for both, once: whichever comes first is told, and the
// other may be told of later.
int32_t nxnet_poller_add_both(int32_t poller, int32_t fd) {
    nxrt_descriptor_rest(fd);
#ifdef __linux__
    struct epoll_event event = {0};
    event.events = EPOLLIN | EPOLLOUT | EPOLLONESHOT;
    event.data.fd = fd;
    if (epoll_ctl(poller, EPOLL_CTL_ADD, fd, &event) == 0) return 0;
    if (errno == EEXIST && epoll_ctl(poller, EPOLL_CTL_MOD, fd, &event) == 0) return 0;
    return -errno;
#else
    struct kevent changes[2];
    EV_SET(&changes[0], fd, EVFILT_READ, EV_ADD | EV_ONESHOT, 0, 0, NULL);
    EV_SET(&changes[1], fd, EVFILT_WRITE, EV_ADD | EV_ONESHOT, 0, 0, NULL);
    return kevent(poller, changes, 2, NULL, 0, NULL) < 0 ? -errno : 0;
#endif
}

// Stops watching `fd` for something to read, while it stays open. Closing
// it would not do on Linux while another process holds it too.
void nxnet_poller_remove(int32_t poller, int32_t fd) {
#ifdef __linux__
    struct epoll_event event = {0};
    epoll_ctl(poller, EPOLL_CTL_DEL, fd, &event);
#else
    struct kevent change;
    EV_SET(&change, fd, EVFILT_READ, EV_DELETE, 0, 0, NULL);
    kevent(poller, &change, 1, NULL, 0, NULL);
#endif
}

// What `nxnet_poller_next` gives after `nxnet_wake`: below any error.
#define NX_WOKEN (-30000)

int32_t nxnet_woken_code(void) { return NX_WOKEN; }

#ifdef __linux__
// Marks the descriptor of a waker in the upper half of what the set
// gives back, which is zero for a socket.
#define WAKE_MARK ((uint64_t)1 << 32)
#endif

// Lets another thread end a wait on the set: gives the number to do it
// by, or an error. `nxnet_waker_free` gives it back, after which it
// must not be used: on macOS it is the set itself.
int32_t nxnet_waker_new(int32_t poller) {
#ifdef __linux__
    int waker = eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC);
    if (waker < 0) return -errno;
    struct epoll_event event = {0};
    event.events = EPOLLIN;
    event.data.u64 = WAKE_MARK | (uint32_t)waker;
    if (epoll_ctl(poller, EPOLL_CTL_ADD, waker, &event) != 0) {
        int error = errno;
        close(waker);
        return -error;
    }
    return waker;
#else
    struct kevent change;
    EV_SET(&change, 0, EVFILT_USER, EV_ADD | EV_CLEAR, 0, 0, NULL);
    return kevent(poller, &change, 1, NULL, 0, NULL) < 0 ? -errno : poller;
#endif
}

void nxnet_wake(int32_t waker) {
#ifdef __linux__
    uint64_t one = 1;
    // It does not block, and one that is full wakes already.
    (void)!write(waker, &one, sizeof one);
#else
    struct kevent change;
    EV_SET(&change, 0, EVFILT_USER, 0, NOTE_TRIGGER, 0, NULL);
    kevent(waker, &change, 1, NULL, 0, NULL);
#endif
}

void nxnet_waker_free(int32_t waker) {
#ifdef __linux__
    close(waker);
#else
    (void)waker;
#endif
}

static int32_t poller_take(int32_t poller, int64_t wait) {
    for (;;) {
#ifdef __linux__
        struct epoll_event event;
        int count = epoll_wait(poller, &event, 1, (int)((wait + 999999) / 1000000));
        if (count > 0 && (event.data.u64 >> 32) != 0) {
            uint64_t wakes;
            (void)!read((int)(uint32_t)event.data.u64, &wakes, sizeof wakes);
            return NX_WOKEN;
        }
        if (count > 0) return event.data.fd;
#else
        struct kevent event;
        struct timespec time = {(time_t)(wait / 1000000000), (long)(wait % 1000000000)};
        int count = kevent(poller, NULL, 0, &event, 1, &time);
        if (count > 0) return event.filter == EVFILT_USER ? NX_WOKEN : (int32_t)event.ident;
#endif
        if (count == 0) return -ETIMEDOUT;
        if (errno != EINTR) return -errno;
    }
}

// A socket of the set that is ready, after waiting at most `wait`
// nanoseconds for one; -ETIMEDOUT if none was, NX_WOKEN if the wait was
// ended by `nxnet_wake`.
int32_t nxnet_poller_next(int32_t poller, int64_t wait) {
    if (nxrt_task_self() == NULL) {
        nxrt_waits(WAITS_SOCKETS, 0);
        int32_t taken = poller_take(poller, wait);
        nxrt_waits_no_more();
        return taken;
    }
    // The set can itself be waited for, so a task leaves the thread to
    // others until one of its sockets is ready. They have their turn now
    // and then also when one always is.
    nxrt_task_share();
    int64_t end = now_nanos() + wait;
    for (;;) {
        int32_t found = poller_take(poller, 0);
        int64_t left = end - now_nanos();
        if (found != -ETIMEDOUT || left <= 0) return found;
        nxrt_waits(WAITS_SOCKETS, 0);
        nxrt_task_park(poller, POLLIN, left);
        nxrt_waits_no_more();
    }
}

// ---- a task that waits for its connection and for its mail ----

// The task that asks, or NULL for a thread, which cannot be woken so.
void *nxnet_task(void) { return nxrt_task_self(); }

// Whether those that serve connections are tasks, and can wait so.
int32_t nxnet_lingers(void) { return nxrt_tasks(); }

// Puts the task that asks down until its connection has something to
// read, `wait` nanoseconds have passed, or it is woken. Whether there is
// something to read; one that cannot be watched is left to the loop.
int32_t nxnet_linger(int32_t fd, int64_t wait) {
    nxrt_waits(WAITS_SOCKETS, 0);
    int32_t came = nxrt_task_park(fd, POLLIN, wait);
    nxrt_waits_no_more();
    return came > 0;
}

// Wakes it, in two steps: the first with the lock held under which the task
// says that it can be woken, the second, if the first says so, without.
int32_t nxnet_rouse_begin(void *task) { return nxrt_task_wake_begin(task); }

void nxnet_rouse_end(void *task) { nxrt_task_wake_behind(task); }

// ---- what `serve` keeps for the whole program ----

// NEXUS has no values that live outside a function, so the request to
// stop and the count that `open_connections` gives are here. The loop
// that accepts and the threads are in `net.nx`.
static atomic_bool stopping = false;
// Servers that run now, and whether another program accepts from their
// listeners from now on.
static atomic_int servers = 0;
static atomic_bool handed_on = false;
static atomic_int threads = 0;
// Of those, the ones that have a thread now, under `serve_turns`.
static atomic_int busy = 0;

void nxnet_busy(int32_t by) { atomic_fetch_add(&busy, by); }

int32_t nxnet_busy_now(void) { return atomic_load(&busy); }

// Requests that wait in the queues of servers of HTTP/2 for a handler.
static atomic_int queued = 0;

void nxnet_queue(int32_t by) { atomic_fetch_add_explicit(&queued, by, memory_order_relaxed); }

int32_t nxnet_queued(void) { return atomic_load_explicit(&queued, memory_order_relaxed); }

int32_t nxnet_stopping(void) { return atomic_load(&stopping); }

// A server begins. A `stop` from before it is for it, if there was no
// other server that it could be for.
void nxnet_serving(void) { atomic_fetch_add(&servers, 1); }

// A server has returned. With the last one the `stop` is done: the next
// server runs until it is stopped itself.
void nxnet_served(void) {
    if (atomic_fetch_sub(&servers, 1) == 1) atomic_store(&stopping, false);
}

void nxnet_hand_on(void) { atomic_store(&handed_on, true); }

int32_t nxnet_handed_on(void) { return atomic_load(&handed_on); }

void nxnet_count(int32_t by) { atomic_fetch_add(&threads, by); }

void nxnet_stop(void) { atomic_store(&stopping, true); }

// How many connections have a thread now.
int32_t nxnet_open(void) { return atomic_load(&threads); }
