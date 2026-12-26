// For std/net_test.nx: a thread that runs a function of the test, so
// that one test can be the server and the client.
#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>

struct start {
    void (*entry)(int32_t, void *);
    int32_t number;
    void *context;
};

static pthread_t thread;

static void *run(void *argument) {
    struct start start = *(struct start *)argument;
    free(argument);
    start.entry(start.number, start.context);
    return NULL;
}

// Runs `entry(number, context)` in a thread. One at a time.
void nxtest_start(void (*entry)(int32_t, void *), int32_t number, void *context) {
    struct start *start = malloc(sizeof *start);
    *start = (struct start){entry, number, context};
    pthread_create(&thread, NULL, run, start);
}

// Waits for the thread to end.
void nxtest_join(void) { pthread_join(thread, NULL); }
