// The one thing the middleware of std/net/http needs that NEXUS cannot
// hold yet: a count that the threads of a server change together.
//
// A table of counters by key, behind a lock. Each key has a window of
// time and how often it was seen in it. The table has a fixed size: a
// key that finds its place taken by another key whose window is over
// takes the place; while all places near it are in use by others, the
// key is counted with one of them, which can only refuse more.
#include <pthread.h>
#include <stdint.h>
#include <string.h>

enum { SLOTS = 8192, PROBES = 8 };

struct slot {
    uint64_t key;
    int64_t start;
    int32_t count;
};

static struct slot slots[SLOTS];
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;

// Counts one more for `key` at the time `now`, in windows of `window`.
// Returns 0 if that is within `most` for the window, else how long is
// left of the window, which is above 0. Times are in nanoseconds.
int64_t nxhttp_count(uint64_t key, int64_t now, int64_t window, int32_t most) {
    // A key of 0 marks an empty place.
    if (key == 0) key = 1;
    pthread_mutex_lock(&lock);
    struct slot *found = NULL;
    struct slot *over = NULL;
    for (int i = 0; i < PROBES; i++) {
        struct slot *slot = &slots[(key + (uint64_t)i) % SLOTS];
        if (slot->key == key) {
            found = slot;
            break;
        }
        if (over == NULL && (slot->key == 0 || now - slot->start >= window)) over = slot;
    }
    if (found == NULL) {
        found = over != NULL ? over : &slots[key % SLOTS];
        if (over != NULL) {
            found->key = key;
            found->start = now;
            found->count = 0;
        }
    }
    if (now - found->start >= window) {
        found->start = now;
        found->count = 0;
    }
    int64_t left = 0;
    if (found->count >= most) {
        left = window - (now - found->start);
        if (left <= 0) left = 1;
    } else {
        found->count++;
    }
    pthread_mutex_unlock(&lock);
    return left;
}

// Forgets every count: for tests.
void nxhttp_forget(void) {
    pthread_mutex_lock(&lock);
    memset(slots, 0, sizeof slots);
    pthread_mutex_unlock(&lock);
}
