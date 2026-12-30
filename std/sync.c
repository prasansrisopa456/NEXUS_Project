// What `sync.nx` needs from the system: a lock with a way to wait for
// a change, and whole numbers that threads change without a lock.

#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdbool.h>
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
void nxrt_place_wait(void *place, pthread_mutex_t *guard, int64_t wait);
void nxrt_place_wake(void *place);
int32_t nxrt_task_park(int32_t fd, int32_t events, int64_t wait);
void nxrt_waits(int32_t why, int64_t on);
void nxrt_waits_change(int32_t why, bool again);
void nxrt_waits_no_more(void);
bool nxrt_task_wake_begin(void *task);
void nxrt_task_wake_end(void *task);

// Who stands in line for a lock that tasks use, on its own stack.
struct stander {
    // The task, or NULL if it is a thread.
    void *task;
    // It was taken out of the line, to look at the lock again, or, if
    // `handed`, because the lock is its own now. `failed`: it was woken
    // before, and somebody else had the lock again.
    bool woken, handed, failed;
    // Since when, on the steady clock.
    int64_t since;
    struct stander *next;
};

// Two of the reasons to wait that the runtime knows (`WAITS_...`).
enum {
    WAITS_LOCK = 4,
    WAITS_CHANGE = 5,
};

// What `held` of a lock is made of: somebody has it, and somebody is in
// the line.
enum {
    HELD = 1,
    LINE = 2,
};

struct lock {
    pthread_mutex_t mutex;
    pthread_cond_t changed;
    // Threads in `nxsync_wait`, counted under the mutex, so that a
    // release with nobody waiting wakes nobody.
    _Atomic int32_t waiting;
    // Why the first call that failed while it held the lock failed, or
    // NULL. Read and written by the holder of the lock.
    char *failed;
    // With tasks of their own stacks, a lock of pthread cannot be held
    // across a wait: the thread owns it, not the task. The lock is then
    // `held`, and `owner` says by whom. `mutex` is held for a few
    // instructions only, and guards the line of those who want the
    // lock, and the bit that says there is one. Threads in the line wait
    // for `freed`, and those in `nxsync_wait`, of either kind, at
    // `moved`.
    //
    // Who comes just when the lock is free takes it, also before those
    // in line, who first have to wake: to hand it to them each time
    // was measured to make every call of a busy lock wait for a task to
    // be woken. But one that was woken, found it taken again, and has
    // waited for a millisecond is handed the lock, once in a millisecond
    // at most, so nobody waits for ever.
    //
    // Each time it is let go of, one more in the line is woken, whether
    // or not those woken before have had it. Most locks are held for
    // less time than it takes to wake a task. With one at a time on its
    // way, a line that had once formed went on for ever: a thousand
    // connections stood in it, and had a tenth of the requests.
    _Atomic int held;
    _Atomic(const void *) owner;
    struct stander *line, **line_end;
    // When it was last handed to one in the line.
    int64_t handed_at;
    pthread_cond_t freed;
    void *moved;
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
    if (pthread_mutex_init(&lock->mutex, &how) != 0 || pthread_cond_init(&lock->changed, NULL) != 0 || pthread_cond_init(&lock->freed, NULL) != 0) {
        nxrt_die("the system gave no lock", 0);
    }
    pthread_mutexattr_destroy(&how);
    atomic_init(&lock->waiting, 0);
    lock->failed = NULL;
    atomic_init(&lock->held, 0);
    atomic_init(&lock->owner, NULL);
    lock->line = NULL;
    lock->line_end = &lock->line;
    lock->handed_at = 0;
    lock->moved = nxrt_tasks() ? nxrt_place_new() : NULL;
    return lock;
}

void nxsync_lock_free(void *handle) {
    struct lock *lock = handle;
    pthread_cond_destroy(&lock->changed);
    pthread_cond_destroy(&lock->freed);
    pthread_mutex_destroy(&lock->mutex);
    if (lock->moved != NULL) nxrt_place_free(lock->moved);
    free(lock->failed);
    free(lock);
}

static _Noreturn void twice(void) {
    nxrt_panic("a function that holds a mutex asked for the same mutex again", 0);
    __builtin_unreachable();
}

static int64_t steady_nanos(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

// How long one stands in line before the lock is handed to it, and how
// long it is from one such time to the next.
#define LINE_MOST 1000000

// How often a lock that is held is looked at before the task stands in
// line for it: about a microsecond. Most are held for less.
#define LOOKS 20

static void short_pause(void) {
    for (int i = 0; i < 16; i++) {
#ifdef __aarch64__
        __asm__ volatile("isb");
#elif defined(__x86_64__)
        __asm__ volatile("pause");
#endif
    }
}

static bool take_free(struct lock *lock) {
    int was = atomic_load(&lock->held);
    return !(was & HELD) && atomic_compare_exchange_strong(&lock->held, &was, was | HELD);
}

static void take_in_line(struct lock *lock) {
    // Who had it when this one came; it may be another's before its turn.
    nxrt_waits(WAITS_LOCK, (int64_t)(intptr_t)atomic_load(&lock->owner));
    pthread_mutex_lock(&lock->mutex);
    struct stander own = {.task = nxrt_task_self(), .since = steady_nanos()};
    // Said with each look, so that who holds the lock sees that somebody
    // waits when it lets go.
    while (!own.handed && atomic_fetch_or(&lock->held, HELD | LINE) & HELD) {
        // One that was woken for nothing is the first again.
        struct stander **at = own.woken ? &lock->line : lock->line_end;
        own.next = *at;
        *at = &own;
        if (own.next == NULL) lock->line_end = &own.next;
        own.failed = own.woken;
        own.woken = false;
        while (!own.woken) {
            if (own.task == NULL) {
                pthread_cond_wait(&lock->freed, &lock->mutex);
            } else {
                pthread_mutex_unlock(&lock->mutex);
                nxrt_task_park(-1, 0, -1);
                pthread_mutex_lock(&lock->mutex);
            }
        }
    }
    if (lock->line == NULL) atomic_store(&lock->held, HELD);
    pthread_mutex_unlock(&lock->mutex);
    nxrt_waits_no_more();
}

static void take_owned(struct lock *lock) {
    bool taken = take_free(lock);
    for (int i = 0; !taken && i < LOOKS; i++) {
        short_pause();
        taken = take_free(lock);
    }
    if (!taken) take_in_line(lock);
    atomic_store(&lock->owner, nxrt_flow_self());
}

// Lets go of the lock, before anything is done for those in the line:
// `mutex` may have to be waited for, and when that was done with the lock
// held, those that came meanwhile all found it taken, and the line never
// ended. Whether there is a line.
static bool let_go(struct lock *lock) {
    atomic_store(&lock->owner, NULL);
    return atomic_fetch_and(&lock->held, ~HELD) & LINE;
}

// Called with `mutex` held: takes the first out of the line, if there is
// one, to look at the lock. Gives the task that is to be woken, by
// `nxrt_task_wake_end`, or NULL. That takes longer than all else here, so
// it is best done without `mutex`.
static void *call_first(struct lock *lock) {
    struct stander *first = lock->line;
    if (first == NULL) return NULL;
    lock->line = first->next;
    if (first->next == NULL) {
        lock->line_end = &lock->line;
        atomic_fetch_and(&lock->held, ~LINE);
    }
    if (first->failed) {
        int64_t now = steady_nanos();
        if (now - first->since > LINE_MOST && now - lock->handed_at > LINE_MOST && !(atomic_fetch_or(&lock->held, HELD) & HELD)) {
            first->handed = true;
            lock->handed_at = now;
        }
    }
    first->woken = true;
    if (first->task != NULL) return nxrt_task_wake_begin(first->task) ? first->task : NULL;
    pthread_cond_broadcast(&lock->freed);
    return NULL;
}

// Lets go of the lock that tasks use. With `changed`, those that wait
// for a change look again.
static void give_up(struct lock *lock, bool changed) {
    // One that waits for a change has said so before it let go of the
    // lock.
    changed = changed && atomic_load(&lock->waiting) > 0;
    if (!let_go(lock) && !changed) return;
    pthread_mutex_lock(&lock->mutex);
    if (changed) nxrt_place_wake(lock->moved);
    void *woken = call_first(lock);
    pthread_mutex_unlock(&lock->mutex);
    if (woken != NULL) nxrt_task_wake_end(woken);
}

void nxsync_acquire(void *handle) {
    if (nxrt_tasks()) {
        struct lock *lock = handle;
        if (atomic_load(&lock->owner) == nxrt_flow_self()) twice();
        take_owned(lock);
        return;
    }
    pthread_mutex_t *mutex = &((struct lock *)handle)->mutex;
    int code = pthread_mutex_trylock(mutex);
    if (code == EBUSY) {
        nxrt_waits(WAITS_LOCK, 0);
        code = pthread_mutex_lock(mutex);
        nxrt_waits_no_more();
    }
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
        give_up(lock, true);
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
    char message[512];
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
        char first[512];
        snprintf(first, sizeof first, "%s", lock->failed);
        if (nxrt_tasks()) give_up(lock, false);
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
static int32_t wait_owned(struct lock *lock, int64_t until, int watch, int32_t why, int32_t again) {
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
    void *woken = let_go(lock) ? call_first(lock) : NULL;
    if (woken != NULL) nxrt_task_wake_end(woken);
    nxrt_waits_change(why, again);
    nxrt_place_wait(lock->moved, &lock->mutex, left);
    nxrt_waits_no_more();
    lock->waiting--;
    pthread_mutex_unlock(&lock->mutex);
    take_owned(lock);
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
//
// `why` is the reason that who looks at the task is told, 0 for a change,
// and `again` that this goes on with the wait before.
int32_t nxsync_wait(void *handle, int64_t until, int32_t stoppable, int32_t why, int32_t again) {
    struct lock *lock = handle;
    if (why == 0) why = WAITS_CHANGE;
    int code = 0;
    int watch = stoppable && nxrt_stoppable();
    if (watch && nxrt_stopped()) {
        // A thread runs beside the others. A task that was asked to
        // stop and asks again and again would else hold the worker.
        if (nxrt_task_self() != NULL) nxrt_task_yield();
        return 0;
    }
    if (nxrt_tasks()) return wait_owned(lock, until, watch, why, again);
    lock->waiting++;
    nxrt_waits_change(why, again);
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
    nxrt_waits_no_more();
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
