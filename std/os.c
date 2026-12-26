// What std/os.nx needs from the system.
#define _DEFAULT_SOURCE
#include <errno.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

// The arguments of the program, kept before `main` starts: the loader
// of macOS and of glibc gives them to every function that runs then.
static int count = 0;
static char **values = NULL;

__attribute__((constructor)) static void keep(int argc, char **argv) {
    count = argc;
    values = argv;
}

int32_t nxos_arg_count(void) { return count; }

const char *nxos_arg(int32_t index) { return index >= 0 && index < count ? values[index] : ""; }

// The environment is one table for the whole program, and `setenv`
// may move a value that `getenv` has just handed out. So the two are
// behind one lock here, and a value is copied while it is held.
static pthread_mutex_t environment = PTHREAD_MUTEX_INITIALIZER;

// A copy of the value of a variable, which the caller gives to `free`,
// or NULL if it is not set.
char *nxos_get(const char *name) {
    pthread_mutex_lock(&environment);
    const char *found = getenv(name);
    char *copy = found == NULL ? NULL : strdup(found);
    pthread_mutex_unlock(&environment);
    return copy;
}

// Sets a variable of the environment. With `replace` 0 a variable that
// is set keeps its value. Returns 0, or the error number negated.
int32_t nxos_set(const char *name, const char *value, int32_t replace) {
    pthread_mutex_lock(&environment);
    int32_t code = setenv(name, value, replace) < 0 ? -errno : 0;
    pthread_mutex_unlock(&environment);
    return code;
}

// Writes all `count` bytes to standard output (1) or standard error
// (2), after what `print` has written so far.
int32_t nxos_write(int32_t fd, const char *from, int32_t count) {
    fflush(stdout);
    int32_t done = 0;
    while (done < count) {
        ssize_t wrote = write(fd, from + done, (size_t)(count - done));
        if (wrote < 0) {
            if (errno == EINTR) continue;
            return -errno;
        }
        done += (int32_t)wrote;
    }
    return done;
}

void nxos_exit(int32_t code) {
    fflush(NULL);
    exit(code);
}
