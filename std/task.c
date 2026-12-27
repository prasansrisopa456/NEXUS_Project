// What `task.nx` needs from the system: a thread.

#include <pthread.h>
#include <sched.h>
#include <stdint.h>
#include <stdlib.h>

void *nxrt_stop_new(void);
void nxrt_stop_retain(void *stop);
void nxrt_stop_release(void *stop);
void nxrt_stop_now(void *stop);
void nxrt_stop_by(void *stop, int64_t wait);
void nxrt_stop_enter(void *stop);
int32_t nxrt_stop_asked(void *stop);
int32_t nxrt_stopped(void);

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

// Lets another thread run, for a wait that is over in a few instructions
// of that thread.
void nxtask_yield(void) { sched_yield(); }

struct start {
    void (*entry)(void *);
    void *context;
};

static void *run(void *argument) {
    struct start start = *(struct start *)argument;
    free(argument);
    start.entry(start.context);
    return NULL;
}

// Calls `entry(context)` on a new thread that nobody waits for through
// the system; `task.nx` counts the threads of a group itself. False if
// the system gave no thread, and then `entry` is not called.
int32_t nxtask_start(void (*entry)(void *), void *context) {
    struct start *start = malloc(sizeof *start);
    pthread_t thread;
    if (start == NULL) {
        return 0;
    }
    *start = (struct start){entry, context};
    // As much stack as the first thread of a program usually has, so a
    // function that runs in `main` runs in a task. The system gives
    // the memory as it is used.
    pthread_attr_t how;
    if (pthread_attr_init(&how) != 0) {
        free(start);
        return 0;
    }
    pthread_attr_setstacksize(&how, 8u << 20);
    pthread_attr_setdetachstate(&how, PTHREAD_CREATE_DETACHED);
    int code = pthread_create(&thread, &how, run, start);
    pthread_attr_destroy(&how);
    if (code != 0) {
        free(start);
        return 0;
    }
    return 1;
}
