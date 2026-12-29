// What `sync.nx` needs from the system: a lock with a way to wait for
// a change, and whole numbers that threads change without a lock.

#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

void nxrt_panic(const char *message, int32_t line);
_Noreturn void nxrt_die(const char *message, int32_t line);
const char *nxrt_failure_reason(void);
int32_t nxrt_stoppable(void);
int32_t nxrt_stopped(void);
int64_t nxrt_stop_left(void);
int32_t nxrt_tasks(void);
void *nxrt_task_self(void);
void nxrt_task_yield(void);
const void *nxrt_flow_self(void);
void *nxrt_place_new(void);
void nxrt_place_free(void *place);
void nxrt_place_wait(void *place, pthread_mutex_t *guard, int64_t wait, uint64_t turn);
void nxrt_place_wake(void *place);
void nxrt_place_wake_turn(void *place, uint64_t turn);

struct lock {
    pthread_mutex_t mutex;
    pthread_cond_t changed;
    // Threads in `nxsync_wait`, counted under the mutex, so that a
    // release with nobody waiting wakes nobody.
    int32_t waiting;
    // Why the first call that failed while it held the lock failed, or
    // NULL. Read and written by the holder of the lock.
    char *failed;
    // With tasks that share a thread, a lock of pthread cannot be held
    // across a wait: the thread owns it, not the task. `mutex` is then
    // held for a few instructions only, and these say who holds the
    // lock, where those who want it wait, and where those in
    // `nxsync_wait` do. They take it in the order they asked in: each
    // takes a number, and `serving` is the number that has the lock or
    // has it next. A task goes on until it waits, so one that let go
    // and asked again would else have it for ever.
    const void *owner;
    uint64_t next, serving;
    void *freed, *moved;
};

void *nxsync_lock_new(void) {
    struct lock *lock = malloc(sizeof *lock);
    pthread_mutexattr_t how;
    if (lock == NULL || pthread_mutexattr_init(&how) != 0) {
        nxrt_die("out of memory", 0);
    }
    // A thread that takes a lock it already holds is told, and is not
    // left waiting for itself for ever.
    pthread_mutexattr_settype(&how, PTHREAD_MUTEX_ERRORCHECK);
    if (pthread_mutex_init(&lock->mutex, &how) != 0 || pthread_cond_init(&lock->changed, NULL) != 0) {
        nxrt_die("the system gave no lock", 0);
    }
    pthread_mutexattr_destroy(&how);
    lock->waiting = 0;
    lock->failed = NULL;
    lock->owner = NULL;
    lock->next = lock->serving = 0;
    lock->freed = nxrt_tasks() ? nxrt_place_new() : NULL;
    lock->moved = nxrt_tasks() ? nxrt_place_new() : NULL;
    return lock;
}

void nxsync_lock_free(void *handle) {
    struct lock *lock = handle;
    pthread_cond_destroy(&lock->changed);
    pthread_mutex_destroy(&lock->mutex);
    if (lock->freed != NULL) {
        nxrt_place_free(lock->freed);
        nxrt_place_free(lock->moved);
    }
    free(lock->failed);
    free(lock);
}

static _Noreturn void twice(void) {
    nxrt_panic("a function that holds a mutex asked for the same mutex again", 0);
    __builtin_unreachable();
}

// Called with `mutex` held: waits for the turn of the caller and takes
// the lock.
static void take_owner(struct lock *lock) {
    uint64_t mine = lock->next++;
    while (lock->serving != mine) {
        nxrt_place_wait(lock->freed, &lock->mutex, -1, mine);
    }
    lock->owner = nxrt_flow_self();
}

// Called with `mutex` held, by who has the lock.
static void pass_on(struct lock *lock) {
    lock->owner = NULL;
    lock->serving++;
    nxrt_place_wake_turn(lock->freed, lock->serving);
}

// Lets go of the lock that tasks use. With `changed`, those that wait
// for a change look again.
static void give_up(struct lock *lock, int changed) {
    pthread_mutex_lock(&lock->mutex);
    pass_on(lock);
    if (changed && lock->waiting > 0) {
        nxrt_place_wake(lock->moved);
    }
    pthread_mutex_unlock(&lock->mutex);
}

void nxsync_acquire(void *handle) {
    if (nxrt_tasks()) {
        struct lock *lock = handle;
        pthread_mutex_lock(&lock->mutex);
        if (lock->owner == nxrt_flow_self()) {
            pthread_mutex_unlock(&lock->mutex);
            twice();
        }
        take_owner(lock);
        pthread_mutex_unlock(&lock->mutex);
        return;
    }
    int code = pthread_mutex_lock(&((struct lock *)handle)->mutex);
    if (code == EDEADLK) {
        twice();
    }
    if (code != 0) {
        nxrt_die("the lock of a mutex failed", 0);
    }
}

// Lets go of the lock, and wakes the threads that wait for a change of
// what it guards: each looks again whether it can go on.
void nxsync_release(void *handle) {
    struct lock *lock = handle;
    if (nxrt_tasks()) {
        give_up(lock, 1);
        return;
    }
    if (lock->waiting > 0) {
        pthread_cond_broadcast(&lock->changed);
    }
    pthread_mutex_unlock(&lock->mutex);
}

// The call that holds the lock is failing: what it was changing may be
// half changed.
void nxsync_mark(void *handle) {
    struct lock *lock = handle;
    if (lock->failed == NULL) {
        lock->failed = strdup(nxrt_failure_reason());
        if (lock->failed == NULL) {
            nxrt_die("out of memory", 0);
        }
    }
}

static _Noreturn void refuse(const char *first) {
    static _Thread_local char message[512];
    snprintf(message, sizeof message, "a call that held this mutex failed, so its value may be half changed: %s", first);
    nxrt_panic(message, 0);
    __builtin_unreachable();
}

// Fails if the lock is marked, so that nobody goes on with such a value
// without knowing.
void nxsync_sound(void *handle) {
    struct lock *lock = handle;
    if (lock->failed != NULL) refuse(lock->failed);
}

// `nxsync_acquire` and `nxsync_sound` in one, for the calls that lock. A
// marked lock is let go again before the failure.
void nxsync_take(void *handle) {
    struct lock *lock = handle;
    nxsync_acquire(handle);
    if (lock->failed != NULL) {
        // The reason is copied while the lock is held.
        static _Thread_local char first[512];
        snprintf(first, sizeof first, "%s", lock->failed);
        if (nxrt_tasks()) give_up(lock, 0);
        else pthread_mutex_unlock(&lock->mutex);
        refuse(first);
    }
}

int32_t nxsync_marked(void *handle) {
    return ((struct lock *)handle)->failed != NULL;
}

void nxsync_mend(void *handle) {
    struct lock *lock = handle;
    free(lock->failed);
    lock->failed = NULL;
}

static int64_t clock_nanos(void) {
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

// `nxsync_wait` for the lock that tasks use. A task is woken when it is
// asked to stop, so it does not look again by itself; a thread is not.
static int32_t wait_owned(struct lock *lock, int64_t until, int watch) {
    int64_t left = -1;
    if (until >= 0) {
        int64_t now = clock_nanos();
        left = until > now ? until - now : 0;
    }
    if (watch) {
        int64_t stop = nxrt_stop_left();
        if (stop >= 0 && (left < 0 || stop < left)) left = stop;
        if (nxrt_task_self() == NULL && (left < 0 || left > 20000000)) left = 20000000;
    }
    pthread_mutex_lock(&lock->mutex);
    lock->waiting++;
    pass_on(lock);
    nxrt_place_wait(lock->moved, &lock->mutex, left, 0);
    lock->waiting--;
    take_owner(lock);
    pthread_mutex_unlock(&lock->mutex);
    if (watch && nxrt_stopped()) return 0;
    return until < 0 || clock_nanos() < until;
}

// Called with the lock held: lets go of it, waits for a release by
// another thread, and holds the lock again when it returns. `until` is
// a time of `nxsync_clock` after which it gives up, or below zero for
// no end. False if it gave up.
//
// With `stoppable`, a wait in a task also gives up when the task is
// asked to stop. Nothing wakes a thread that waits here for that, so
// such a wait looks again every 20 milliseconds, or at the time the
// task is to stop if that is sooner.
int32_t nxsync_wait(void *handle, int64_t until, int32_t stoppable) {
    struct lock *lock = handle;
    int code = 0;
    int watch = stoppable && nxrt_stoppable();
    if (watch && nxrt_stopped()) {
        // A thread runs beside the others. A task that was asked to
        // stop and asks again and again would else hold the worker.
        if (nxrt_task_self() != NULL) nxrt_task_yield();
        return 0;
    }
    if (nxrt_tasks()) return wait_owned(lock, until, watch);
    lock->waiting++;
    if (!watch && until < 0) {
        code = pthread_cond_wait(&lock->changed, &lock->mutex);
    } else {
        int64_t end = until;
        if (watch) {
            int64_t now = clock_nanos();
            int64_t slice = 20000000;
            int64_t left = nxrt_stop_left();
            if (left >= 0 && left < slice) slice = left;
            if (end < 0 || end - now > slice) {
                // Not the end of the caller's time: it is told that
                // something may have changed, and looks.
                end = now + slice;
                code = -1;
            }
        }
        struct timespec at = {end / 1000000000, end % 1000000000};
        int waited = pthread_cond_timedwait(&lock->changed, &lock->mutex, &at);
        if (code == 0) code = waited;
        else code = nxrt_stopped() ? ETIMEDOUT : 0;
    }
    lock->waiting--;
    return code == 0;
}

// The clock that `nxsync_wait` measures against, in nanoseconds.
int64_t nxsync_clock(void) { return clock_nanos(); }

void *nxsync_atomic_new(int64_t value) {
    _Atomic int64_t *cell = malloc(sizeof *cell);
    if (cell == NULL) {
        nxrt_die("out of memory", 0);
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
