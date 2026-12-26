// What `sync.nx` needs from the system: a lock with a way to wait for
// a change, and whole numbers that threads change without a lock.

#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdlib.h>
#include <time.h>

void nxrt_panic(const char *message, int32_t line);

struct lock {
    pthread_mutex_t mutex;
    pthread_cond_t changed;
    // Threads in `nxsync_wait`, counted under the mutex, so that a
    // release with nobody waiting wakes nobody.
    int32_t waiting;
};

void *nxsync_lock_new(void) {
    struct lock *lock = malloc(sizeof *lock);
    pthread_mutexattr_t how;
    if (lock == NULL || pthread_mutexattr_init(&how) != 0) {
        nxrt_panic("out of memory", 0);
    }
    // A thread that takes a lock it already holds is told, and is not
    // left waiting for itself for ever.
    pthread_mutexattr_settype(&how, PTHREAD_MUTEX_ERRORCHECK);
    if (pthread_mutex_init(&lock->mutex, &how) != 0 || pthread_cond_init(&lock->changed, NULL) != 0) {
        nxrt_panic("the system gave no lock", 0);
    }
    pthread_mutexattr_destroy(&how);
    lock->waiting = 0;
    return lock;
}

void nxsync_lock_free(void *handle) {
    struct lock *lock = handle;
    pthread_cond_destroy(&lock->changed);
    pthread_mutex_destroy(&lock->mutex);
    free(lock);
}

void nxsync_acquire(void *handle) {
    int code = pthread_mutex_lock(&((struct lock *)handle)->mutex);
    if (code == EDEADLK) {
        nxrt_panic("a function that holds a mutex asked for the same mutex again", 0);
    }
    if (code != 0) {
        nxrt_panic("the lock of a mutex failed", 0);
    }
}

// Lets go of the lock, and wakes the threads that wait for a change of
// what it guards: each looks again whether it can go on.
void nxsync_release(void *handle) {
    struct lock *lock = handle;
    if (lock->waiting > 0) {
        pthread_cond_broadcast(&lock->changed);
    }
    pthread_mutex_unlock(&lock->mutex);
}

// Called with the lock held: lets go of it, waits for a release by
// another thread, and holds the lock again when it returns. `until` is
// a time of `nxsync_clock` after which it gives up, or below zero for
// no end. False if it gave up.
int32_t nxsync_wait(void *handle, int64_t until) {
    struct lock *lock = handle;
    int code;
    lock->waiting++;
    if (until < 0) {
        code = pthread_cond_wait(&lock->changed, &lock->mutex);
    } else {
        struct timespec end = {until / 1000000000, until % 1000000000};
        code = pthread_cond_timedwait(&lock->changed, &lock->mutex, &end);
    }
    lock->waiting--;
    return code == 0;
}

// The clock that `nxsync_wait` measures against, in nanoseconds.
int64_t nxsync_clock(void) {
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

void *nxsync_atomic_new(int64_t value) {
    _Atomic int64_t *cell = malloc(sizeof *cell);
    if (cell == NULL) {
        nxrt_panic("out of memory", 0);
    }
    atomic_init(cell, value);
    return cell;
}

void nxsync_atomic_free(void *cell) {
    free(cell);
}

int64_t nxsync_atomic_load(void *cell) {
    return atomic_load((_Atomic int64_t *)cell);
}

void nxsync_atomic_store(void *cell, int64_t value) {
    atomic_store((_Atomic int64_t *)cell, value);
}

// The value after the addition. It wraps, as `+%` does.
int64_t nxsync_atomic_add(void *cell, int64_t by) {
    return (int64_t)((uint64_t)atomic_fetch_add((_Atomic int64_t *)cell, by) + (uint64_t)by);
}

int32_t nxsync_atomic_swap_if(void *cell, int64_t expected, int64_t value) {
    return atomic_compare_exchange_strong((_Atomic int64_t *)cell, &expected, value);
}
