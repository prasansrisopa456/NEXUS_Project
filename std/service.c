// What `service.nx` needs from the system: the signals that end a program
// or have it replaced, and the start of the new program with the sockets
// of this one. The sockets themselves are in `net.c`.
#define _DEFAULT_SOURCE
#define _GNU_SOURCE
#define _DARWIN_C_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <spawn.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <unistd.h>

extern char **environ;

int32_t nxrt_wait_fd(int32_t fd, int32_t events, int64_t wait);
int32_t nxnet_ready_pipe(void);

// The first of the numbers that sockets get in the new program.
#define FIRST 3
#define SOCKETS_MOST 16

// How the program was started, as it was before `main`: a program that
// reads its settings into the environment is to read them again, and one
// that goes to another directory is to be found all the same.
static char **arguments;
static char **began_with;
static char *directory;

// The signals. They are blocked in every thread, and one thread waits for
// them: no call of the system in the others is broken off by one.
static sigset_t heard;
static bool hears_interrupt;
static atomic_bool opened;
static atomic_bool asked_stop, asked_replace;
static int rings[2] = {-1, -1};

static void *wait_for_signals(void *unused) {
    (void)unused;
    for (;;) {
        int number;
        if (sigwait(&heard, &number) != 0) continue;
        if (number == SIGUSR2) {
            // One that comes too early is kept for `open`.
            atomic_store(&asked_replace, true);
        } else if (!atomic_load(&opened) || atomic_exchange(&asked_stop, true)) {
            // Nobody listens, or it is the second: as without this module.
            sigset_t one;
            sigemptyset(&one);
            sigaddset(&one, number);
            signal(number, SIG_DFL);
            pthread_sigmask(SIG_UNBLOCK, &one, NULL);
            raise(number);
        }
        (void)!write(rings[1], "", 1);
    }
    return NULL;
}

// The directory as the one who started the program calls it: a link stays
// a link, and may lead to the new version by the time it is followed.
static char *directory_now(void) {
    const char *called = getenv("PWD");
    struct stat by_name, here;
    if (called != NULL && called[0] == '/' && stat(called, &by_name) == 0 && stat(".", &here) == 0 && by_name.st_dev == here.st_dev && by_name.st_ino == here.st_ino) return strdup(called);
    return getcwd(NULL, 0);
}

static bool is_named(const char *entry, const char *name) {
    size_t length = strlen(name);
    return strncmp(entry, name, length) == 0 && entry[length] == '=';
}

__attribute__((constructor)) static void keep(int argc, char **argv) {
    (void)argc;
    arguments = argv;
    directory = directory_now();
    size_t count = 0;
    while (environ[count] != NULL) count++;
    // One more place, for what the new program is told.
    began_with = calloc(count + 2, sizeof *began_with);
    size_t kept = 0;
    for (size_t i = 0; began_with != NULL && i < count; i++) {
        if (is_named(environ[i], "NEXUS_SERVICE") || is_named(environ[i], "LISTEN_PID") || is_named(environ[i], "LISTEN_FDS")) continue;
        began_with[kept] = strdup(environ[i]);
        if (began_with[kept] != NULL) kept++;
    }
    if (pipe(rings) < 0) return;
    for (int i = 0; i < 2; i++) {
        fcntl(rings[i], F_SETFD, FD_CLOEXEC);
        fcntl(rings[i], F_SETFL, O_NONBLOCK);
    }
    sigemptyset(&heard);
    sigaddset(&heard, SIGTERM);
    sigaddset(&heard, SIGUSR2);
    // A shell that starts a program behind its back has it not hear this.
    struct sigaction now;
    hears_interrupt = sigaction(SIGINT, NULL, &now) == 0 && now.sa_handler != SIG_IGN;
    if (hears_interrupt) sigaddset(&heard, SIGINT);
    pthread_sigmask(SIG_BLOCK, &heard, NULL);
    pthread_t thread;
    if (pthread_create(&thread, NULL, wait_for_signals, NULL) == 0) pthread_detach(thread);
    else pthread_sigmask(SIG_UNBLOCK, &heard, NULL);
}

// False if the program listens to its signals already.
int32_t nxservice_open(void) {
    if (rings[0] < 0) return 0;
    if (atomic_exchange(&opened, true)) return 0;
    atomic_store(&asked_stop, false);
    return 1;
}

void nxservice_close(void) { atomic_store(&opened, false); }

// What was asked for: 1 to stop, 2 to be replaced. 0 if nothing was in
// `wait` nanoseconds, -1 if the caller was asked to stop.
int32_t nxservice_asked(int64_t wait) {
    if (atomic_load(&asked_stop)) return 1;
    if (atomic_exchange(&asked_replace, false)) return 2;
    int32_t ready = nxrt_wait_fd(rings[0], POLLIN, wait);
    char bytes[16];
    while (read(rings[0], bytes, sizeof bytes) > 0) {
    }
    if (ready == 2) return -1;
    if (atomic_load(&asked_stop)) return 1;
    return atomic_exchange(&asked_replace, false) ? 2 : 0;
}

// ---- the new program ----

static int ready_now = -1;
static pid_t child;

// Every descriptor of this program that the new one has not been given
// is closed there. Where the system cannot be told so, those that are
// open now are marked; `net.c` marks its own when it makes them.
__attribute__((unused)) static void mark_open(void) {
#if defined __linux__
    long most = sysconf(_SC_OPEN_MAX);
    if (most < 0 || most > 65536) most = 65536;
    for (int fd = FIRST; fd < most; fd++) {
        int flags = fcntl(fd, F_GETFD);
        if (flags >= 0 && (flags & FD_CLOEXEC) == 0) fcntl(fd, F_SETFD, flags | FD_CLOEXEC);
    }
#endif
}

// Starts the program that is now where this one was started from, with the
// same arguments and environment. It gets `sockets`, as numbers from 3,
// what `told` says of them, and behind them a pipe into which it writes
// when it is ready. Returns 0, or the error number negated.
int32_t nxservice_start(const int32_t *sockets, int32_t count, const char *told) {
    if (began_with == NULL || arguments == NULL || arguments[0] == NULL || count > SOCKETS_MOST) return -EINVAL;
    char *program = NULL;
    if (arguments[0][0] == '/' || strchr(arguments[0], '/') == NULL) program = strdup(arguments[0]);
    else if (directory != NULL && asprintf(&program, "%s/%s", directory, arguments[0]) < 0) program = NULL;
    char *entry = NULL;
    if (program == NULL || asprintf(&entry, "NEXUS_SERVICE=%s", told) < 0) {
        free(program);
        return -ENOMEM;
    }
    int ready[2];
    if (pipe(ready) < 0) {
        int error = errno;
        free(program);
        free(entry);
        return -error;
    }
    fcntl(ready[0], F_SETFD, FD_CLOEXEC);
    fcntl(ready[0], F_SETFL, O_NONBLOCK);
    fcntl(ready[1], F_SETFD, FD_CLOEXEC);

    posix_spawn_file_actions_t files;
    posix_spawnattr_t how;
    posix_spawn_file_actions_init(&files);
    posix_spawnattr_init(&how);
    // Copies out of the way of the numbers that they are to have.
    int copies[SOCKETS_MOST + 1];
    int code = 0, copied = 0;
    for (int i = 0; i <= count && code == 0; i++) {
        copies[i] = fcntl(i < count ? sockets[i] : ready[1], F_DUPFD_CLOEXEC, FIRST + SOCKETS_MOST + 1);
        if (copies[i] < 0) {
            code = errno;
            break;
        }
        copied++;
        code = posix_spawn_file_actions_adddup2(&files, copies[i], FIRST + i);
    }
    short flags = POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK;
#ifdef __APPLE__
    flags |= POSIX_SPAWN_CLOEXEC_DEFAULT;
    for (int fd = 0; fd < FIRST; fd++) {
        if (fcntl(fd, F_GETFD) >= 0) posix_spawn_file_actions_addinherit_np(&files, fd);
    }
#elif defined __GLIBC__ && __GLIBC_PREREQ(2, 34)
    posix_spawn_file_actions_addclosefrom_np(&files, FIRST + count + 1);
#else
    mark_open();
#endif
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    if (directory != NULL) posix_spawn_file_actions_addchdir_np(&files, directory);
#pragma clang diagnostic pop
    sigset_t none, usual;
    sigemptyset(&none);
    sigemptyset(&usual);
    sigaddset(&usual, SIGPIPE);
    sigaddset(&usual, SIGTERM);
    sigaddset(&usual, SIGUSR2);
    if (hears_interrupt) sigaddset(&usual, SIGINT);
    posix_spawnattr_setsigmask(&how, &none);
    posix_spawnattr_setsigdefault(&how, &usual);
    posix_spawnattr_setflags(&how, flags);

    size_t at = 0;
    while (began_with[at] != NULL) at++;
    began_with[at] = entry;
    if (code == 0) code = posix_spawnp(&child, program, &files, &how, arguments, began_with);
    began_with[at] = NULL;

    posix_spawn_file_actions_destroy(&files);
    posix_spawnattr_destroy(&how);
    for (int i = 0; i < copied; i++) close(copies[i]);
    close(ready[1]);
    free(program);
    free(entry);
    if (code != 0) {
        close(ready[0]);
        return -code;
    }
    ready_now = ready[0];
    return 0;
}

int64_t nxservice_child(void) { return (int64_t)child; }

// Whether the new program has said that it is ready: 1, 0 for not yet, or
// -1 if it has ended without.
int32_t nxservice_is_ready(void) {
    char byte;
    ssize_t count = read(ready_now, &byte, 1);
    if (count < 0 && (errno == EAGAIN || errno == EINTR)) return 0;
    close(ready_now);
    ready_now = -1;
    return count == 1 ? 1 : -1;
}

// Ends the new program, which is not to be waited for, or has ended. How
// it did: what it returned, or 1000 and the number of the signal.
int32_t nxservice_give_up(int32_t gently) {
    if (ready_now >= 0) {
        close(ready_now);
        ready_now = -1;
        kill(child, gently ? SIGTERM : SIGKILL);
    }
    if (gently) return 0;
    int status = 0;
    while (waitpid(child, &status, 0) < 0 && errno == EINTR) {
    }
    return WIFSIGNALED(status) ? 1000 + WTERMSIG(status) : WEXITSTATUS(status);
}

// ---- those who wait for this program ----

// A line for systemd, if it started the program and wants to be told
// (`Type=notify`). Whether it was sent does not matter to the program.
static void tell_system(const char *line) {
    const char *path = getenv("NOTIFY_SOCKET");
    struct sockaddr_un to = {0};
    if (path == NULL || (path[0] != '/' && path[0] != '@') || strlen(path) >= sizeof to.sun_path) return;
    int fd = socket(AF_UNIX, SOCK_DGRAM, 0);
    if (fd < 0) return;
    fcntl(fd, F_SETFD, FD_CLOEXEC);
    to.sun_family = AF_UNIX;
    strcpy(to.sun_path, path);
    // A name that is no file begins with a zero byte.
    if (path[0] == '@') to.sun_path[0] = 0;
    socklen_t length = (socklen_t)(offsetof(struct sockaddr_un, sun_path) + strlen(path) + (path[0] == '@' ? 0 : 1));
    (void)!sendto(fd, line, strlen(line), 0, (struct sockaddr *)&to, length);
    close(fd);
}

// The program serves from now on.
void nxservice_ready(void) {
    char line[64];
    snprintf(line, sizeof line, "READY=1\nMAINPID=%ld", (long)getpid());
    tell_system(line);
    int fd = nxnet_ready_pipe();
    if (fd < 0) return;
    (void)!write(fd, "", 1);
    close(fd);
}

void nxservice_stopping(void) { tell_system("STOPPING=1"); }

// Ends the program where it stands.
_Noreturn void nxservice_cut(void) { _exit(1); }
