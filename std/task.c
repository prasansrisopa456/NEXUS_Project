// What `task.nx` needs from the system: a thread.

#include <pthread.h>
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

void *nxrt_stop_new(void);
void nxrt_stop_retain(void *stop);
void nxrt_stop_release(void *stop);
void nxrt_stop_now(void *stop);
void nxrt_stop_by(void *stop, int64_t wait);
void nxrt_stop_enter(void *stop);
int32_t nxrt_stop_asked(void *stop);
int32_t nxrt_stopped(void);
int64_t nxrt_limit_enter(int64_t wait);
void nxrt_limit_leave(int64_t before);
int32_t nxrt_failing(void);
void nxrt_shield_enter(void);
void nxrt_shield_leave(void);
_Noreturn void nxrt_panic(const char *message, int32_t line);
int32_t nxrt_tasks(void);
void *nxrt_task_self(void);
int32_t nxrt_task_start(void (*entry)(void *), void *context);
void nxrt_task_yield(void);
void nxrt_purpose(int32_t why, int64_t on);
int64_t nxrt_stop_number(void *stop);
void *nxrt_traced(void);
void *nxrt_traced_retain(void *traced);
void nxrt_traced_release(void *traced);
void nxrt_traced_enter(void *traced);
void nxrt_label(const char *a, int32_t a_count, const char *b, int32_t b_count);
int32_t nxrt_labelled(void);
int32_t nxrt_watched(void);

// The request to stop is in the runtime, where every wait can see it;
// these hand it to `task.nx`.
void *nxtask_stop_new(void) { return nxrt_stop_new(); }
void nxtask_stop_retain(void *stop) { nxrt_stop_retain(stop); }
void nxtask_stop_release(void *stop) { nxrt_stop_release(stop); }
void nxtask_stop_now(void *stop) { nxrt_stop_now(stop); }
void nxtask_stop_by(void *stop, int64_t wait) { nxrt_stop_by(stop, wait); }
void nxtask_stop_enter(void *stop) { nxrt_stop_enter(stop); }
int32_t nxtask_stop_asked(void *stop) { return nxrt_stop_asked(stop); }
int32_t nxtask_stopped(void) { return nxrt_stopped(); }

// Says on stderr why something failed that goes on without ending the
// program: a task, a turn of a connection, a handler of a request.
void nxtask_report(const char *what, const char *message) {
    fflush(stdout);
    fprintf(stderr, "%s failed: %s\n", what, message);
}

// Fails the call that waited for a task that failed, with the reason of
// that task, which already names its line.
void nxtask_fail(const char *message) { nxrt_panic(message, 0); }

int32_t nxtask_failing(void) { return nxrt_failing(); }

// Around a wait that must not be given up when the task is asked to
// stop.
void nxtask_shield_enter(void) { nxrt_shield_enter(); }
void nxtask_shield_leave(void) { nxrt_shield_leave(); }

// What the waits for a change are for from here on, for who looks at the
// task (`WAITS_...` of the runtime): the end of a group, the result of a
// task, or, with 0, no more than a change.
void nxtask_for_group(void *stop) { nxrt_purpose(6, nxrt_stop_number(stop)); }
void nxtask_for_result(void) { nxrt_purpose(7, 0); }
void nxtask_for_nothing(void) { nxrt_purpose(0, 0); }

// What the task does from here on, for who looks at it.
void nxtask_label(const char *text, int32_t count) { nxrt_label(text, count, "", 0); }

// The same from a server, of a request: its method and path. Only if
// somebody looks, and if the task has said nothing itself. Whether it was
// said, and is to be taken back after the request.
int32_t nxtask_label_request(const char *method, int32_t method_count, const char *path, int32_t path_count) {
    if (!nxrt_watched() || nxrt_labelled()) return 0;
    nxrt_label(method, method_count, path, path_count);
    return 1;
}

// The trace that the caller is in (`std/trace`), or NULL: a task that it
// starts is in it too, and holds a share of it from the start on.
void *nxtask_traced(void) { return nxrt_traced_retain(nxrt_traced()); }
void nxtask_traced_enter(void *traced) {
    if (traced != NULL) nxrt_traced_enter(traced);
}
void nxtask_traced_release(void *traced) { nxrt_traced_release(traced); }

// The limit on the time of one call, which the runtime keeps.
int64_t nxtask_limit_enter(int64_t wait) { return nxrt_limit_enter(wait); }
void nxtask_limit_leave(int64_t before) { nxrt_limit_leave(before); }

// Lets another thread or task run, for a wait that is over in a few
// instructions of that one.
void nxtask_yield(void) {
    if (nxrt_task_self() != NULL) nxrt_task_yield();
    else sched_yield();
}

// A thread that has done its task is kept for the next one: starting a
// thread costs about twice what waking one does, and a server starts a
// task for every connection that has work.
//
// A task never waits for a thread. One is taken from those kept, or
// started if there is none, so a task that waits for another cannot be
// kept from running by it.
#define KEPT_MOST 64
#define KEPT_SECONDS 1

struct worker {
    // NULL while the thread has nothing to do.
    void (*entry)(void *);
    void *context;
    pthread_cond_t given;
    struct worker *next;
};

// Those that wait, the last to come first, so that the ones that are not
// needed are the ones that wait out their time.
static pthread_mutex_t kept_lock = PTHREAD_MUTEX_INITIALIZER;
static struct worker *kept = NULL;
static int kept_count = 0;

// Called with the lock held. Returns false if the thread is to end: there
// are enough kept, or no task came in its time.
static int wait_for_task(struct worker *worker) {
    if (kept_count >= KEPT_MOST) {
        return 0;
    }
    struct timespec until;
    clock_gettime(CLOCK_REALTIME, &until);
    until.tv_sec += KEPT_SECONDS;
    worker->entry = NULL;
    worker->next = kept;
    kept = worker;
    kept_count++;
    while (worker->entry == NULL) {
        if (pthread_cond_timedwait(&worker->given, &kept_lock, &until) != 0 && worker->entry == NULL) {
            struct worker **at = &kept;
            while (*at != worker) {
                at = &(*at)->next;
            }
            *at = worker->next;
            kept_count--;
            return 0;
        }
    }
    // Who gave the task has taken the thread from those that wait.
    return 1;
}

static void *run(void *argument) {
    struct worker *worker = argument;
    int more = 1;
    while (more) {
        worker->entry(worker->context);
        pthread_mutex_lock(&kept_lock);
        more = wait_for_task(worker);
        pthread_mutex_unlock(&kept_lock);
    }
    pthread_cond_destroy(&worker->given);
    free(worker);
    return NULL;
}

// Calls `entry(context)` on a thread other than this one, or as a task
// of its own stack (`tasks.c`), that nobody waits for through the
// system; `task.nx` counts the tasks of a group itself. False if the
// system gave neither, and then `entry` is not called.
int32_t nxtask_start(void (*entry)(void *), void *context) {
    if (nxrt_tasks()) return nxrt_task_start(entry, context);
    pthread_mutex_lock(&kept_lock);
    struct worker *worker = kept;
    if (worker != NULL) {
        kept = worker->next;
        kept_count--;
        worker->entry = entry;
        worker->context = context;
        pthread_cond_signal(&worker->given);
        pthread_mutex_unlock(&kept_lock);
        return 1;
    }
    pthread_mutex_unlock(&kept_lock);

    worker = malloc(sizeof *worker);
    pthread_t thread;
    if (worker == NULL || pthread_cond_init(&worker->given, NULL) != 0) {
        free(worker);
        return 0;
    }
    worker->entry = entry;
    worker->context = context;
    // As much stack as the first thread of a program usually has, so a
    // function that runs in `main` runs in a task. The system gives
    // the memory as it is used.
    pthread_attr_t how;
    int code = pthread_attr_init(&how);
    if (code == 0) {
        pthread_attr_setstacksize(&how, 8u << 20);
        pthread_attr_setdetachstate(&how, PTHREAD_CREATE_DETACHED);
        code = pthread_create(&thread, &how, run, worker);
        pthread_attr_destroy(&how);
    }
    if (code != 0) {
        pthread_cond_destroy(&worker->given);
        free(worker);
        return 0;
    }
    return 1;
}
