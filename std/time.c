// The clocks of the system, for std/time.nx.
#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <stdint.h>
#include <time.h>

// Nanoseconds since the start of 1970 (UTC), by the clock that can be
// set.
int64_t nxtime_wall(void) {
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

// Nanoseconds by a clock that only goes forward. Its zero has no
// meaning.
int64_t nxtime_steady(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

// Waits for `nanos` nanoseconds, also when a signal comes in between.
int32_t nxrt_stoppable(void);
int32_t nxrt_wait_fd(int32_t fd, int32_t events, int64_t wait);
void *nxrt_task_self(void);

// In a task, the wait is the runtime's, which ends early when the task
// is asked to stop, and lets the thread go on with other tasks.
void nxtime_sleep(int64_t nanos) {
    if (nanos <= 0) return;
    if (nxrt_stoppable() || nxrt_task_self() != NULL) {
        nxrt_wait_fd(-1, 0, nanos);
        return;
    }
    struct timespec left = {(time_t)(nanos / 1000000000), (long)(nanos % 1000000000)};
    while (nanosleep(&left, &left) < 0 && errno == EINTR) {
    }
}
