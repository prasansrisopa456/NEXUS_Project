// The C side of `net.nx`: sockets and threads.
//
// A connection is a file descriptor. `net_serve` accepts connections and
// starts a thread for each, which calls a function of the program with
// the descriptor and closes it when the function returns.

#include <arpa/inet.h>
#include <errno.h>
#include <netinet/in.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

// Seconds a connection may stay silent before it is closed.
enum { IDLE_SECONDS = 5 };

static atomic_bool stopping = false;
static atomic_int threads = 0;

// A socket that listens on `port` of this machine only; 0 lets the
// system pick a port. Returns the descriptor, or -errno.
int32_t net_listen(int32_t port) {
    // Writing to a connection that the other side closed is an error to
    // report, not a signal that ends the program.
    signal(SIGPIPE, SIG_IGN);
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return -errno;
    int on = 1;
    setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
    struct sockaddr_in address = {0};
    address.sin_family = AF_INET;
    address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    address.sin_port = htons((uint16_t)port);
    if (bind(fd, (struct sockaddr *)&address, sizeof address) < 0 || listen(fd, 128) < 0) {
        int code = errno;
        close(fd);
        return -code;
    }
    return fd;
}

// The port that a listening socket has.
int32_t net_port(int32_t fd) {
    struct sockaddr_in address;
    socklen_t size = sizeof address;
    if (getsockname(fd, (struct sockaddr *)&address, &size) < 0) return 0;
    return ntohs(address.sin_port);
}

struct start {
    int fd;
    void (*entry)(int32_t, void *);
    void *context;
};

static void *run(void *argument) {
    struct start start = *(struct start *)argument;
    free(argument);
    start.entry(start.fd, start.context);
    close(start.fd);
    atomic_fetch_sub(&threads, 1);
    return NULL;
}

// Accepts connections until `net_stop` is called, and calls `entry` for
// each in a thread of its own, with `context` as it was given here.
// Returns when every thread has ended.
void net_serve(int32_t listener, void (*entry)(int32_t, void *), void *context) {
    while (!atomic_load(&stopping)) {
        struct pollfd wait = {listener, POLLIN, 0};
        if (poll(&wait, 1, 50) <= 0) continue;
        int fd = accept(listener, NULL, NULL);
        if (fd < 0) continue;
        struct timeval idle = {IDLE_SECONDS, 0};
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &idle, sizeof idle);
        setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &idle, sizeof idle);
        struct start *start = malloc(sizeof *start);
        pthread_t thread;
        if (start == NULL) {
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
    close(listener);
    while (atomic_load(&threads) > 0) {
        usleep(1000);
    }
}

void net_stop(void) { atomic_store(&stopping, true); }

// Reads up to `room` bytes. Returns how many, 0 if the other side closed
// the connection, or -1 for an error or a connection that stayed silent.
int32_t net_read(int32_t fd, char *out, int32_t room) {
    for (;;) {
        ssize_t count = recv(fd, out, (size_t)room, 0);
        if (count >= 0) return (int32_t)count;
        if (errno != EINTR) return -1;
    }
}

// Writes all `len` bytes. Returns 0, or -1 if that was not possible.
int32_t net_write(int32_t fd, const char *data, int32_t len) {
    while (len > 0) {
        ssize_t count = send(fd, data, (size_t)len, 0);
        if (count < 0) {
            if (errno == EINTR) continue;
            return -1;
        }
        data += count;
        len -= (int32_t)count;
    }
    return 0;
}

// The time now as HTTP writes it, such as `Sun, 06 Nov 1994 08:49:37 GMT`.
// Returns the number of bytes written.
int32_t net_date(char *out, int32_t room) {
    time_t now = time(NULL);
    struct tm parts;
    gmtime_r(&now, &parts);
    return (int32_t)strftime(out, (size_t)room, "%a, %d %b %Y %H:%M:%S GMT", &parts);
}
