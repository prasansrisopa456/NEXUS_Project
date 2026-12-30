// Tasks that cost little (docs/31-light-tasks.md): each has a stack of
// its own and is put down and taken up here, not by the system. With the
// environment variable NEXUS_TASKS set to 0 a task is a thread instead,
// as it is on a processor or system that this file does not know.
//
// There is a seat for each processor, with a queue of tasks that can
// run and a poller for the sockets of tasks that wait, and a worker at
// each: a thread that runs those tasks, one at a time. One that has
// nothing to do takes from the other queues. A task goes on until it
// waits, and every wait of the library ends in `nxrt_task_park`; it may
// go on on another worker than before. A task that computes, or that
// waits in a way of its own, as in an `extern` C function, keeps its
// worker, so one more thread watches: it gives the seat of such a
// worker to a new one.

#ifdef __linux__
// For `sched_getaffinity`.
#define _GNU_SOURCE
#endif
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#ifdef __linux__
#include <sys/epoll.h>
#include <sys/eventfd.h>
#include <sys/syscall.h>
#else
#include <sys/event.h>
#endif

_Noreturn void nxrt_die(const char *message, int32_t line);
void *nxrt_flow_new(void *task);
void nxrt_flow_use(void *flow);
void nxrt_flow_free(void *flow);

#if (defined(__aarch64__) || defined(__x86_64__)) && (defined(__APPLE__) || defined(__linux__))
#define NX_TASKS 1
#endif

#ifdef __has_feature
#if __has_feature(address_sanitizer)
#define NX_ASAN 1
#include <sanitizer/asan_interface.h>
#include <sanitizer/common_interface_defs.h>
#include <sanitizer/lsan_interface.h>
#endif
#if __has_feature(thread_sanitizer)
#define NX_TSAN 1
#include <sanitizer/tsan_interface.h>
#endif
#endif

// ---- the switch ----

// The registers that a function must give back as it found them, and
// where the stack is. The floating-point control words are not among
// them: a task that changes how numbers are rounded changes it for the
// others.
typedef struct {
    uint64_t at[21];
} Registers;

#ifdef NX_TASKS
// Keeps the registers in `from` and goes on with those of `to`.
void nxrt_switch(Registers *from, Registers *to);
// Where a new task begins: calls the function and the argument that
// `prepare` left in two registers. Unwinding stops here, since there is
// no caller.
void nxrt_task_begin(void);

#define NX_TEXT2(x) #x
#define NX_TEXT(x) NX_TEXT2(x)
#define NX_NAME(x) NX_TEXT(__USER_LABEL_PREFIX__) #x

#ifdef __aarch64__
__asm__(
    ".text\n"
    ".p2align 2\n"
    ".globl " NX_NAME(nxrt_switch) "\n"
    NX_NAME(nxrt_switch) ":\n"
    "    stp x19, x20, [x0, #0]\n"
    "    stp x21, x22, [x0, #16]\n"
    "    stp x23, x24, [x0, #32]\n"
    "    stp x25, x26, [x0, #48]\n"
    "    stp x27, x28, [x0, #64]\n"
    "    stp x29, x30, [x0, #80]\n"
    "    mov x9, sp\n"
    "    str x9, [x0, #96]\n"
    "    stp d8, d9, [x0, #104]\n"
    "    stp d10, d11, [x0, #120]\n"
    "    stp d12, d13, [x0, #136]\n"
    "    stp d14, d15, [x0, #152]\n"
    "    ldp x19, x20, [x1, #0]\n"
    "    ldp x21, x22, [x1, #16]\n"
    "    ldp x23, x24, [x1, #32]\n"
    "    ldp x25, x26, [x1, #48]\n"
    "    ldp x27, x28, [x1, #64]\n"
    "    ldp x29, x30, [x1, #80]\n"
    "    ldr x9, [x1, #96]\n"
    "    mov sp, x9\n"
    "    ldp d8, d9, [x1, #104]\n"
    "    ldp d10, d11, [x1, #120]\n"
    "    ldp d12, d13, [x1, #136]\n"
    "    ldp d14, d15, [x1, #152]\n"
    "    ret\n"
    ".p2align 2\n"
    ".globl " NX_NAME(nxrt_task_begin) "\n"
    NX_NAME(nxrt_task_begin) ":\n"
    "    .cfi_startproc\n"
    "    .cfi_undefined x30\n"
    "    mov x0, x20\n"
    "    blr x19\n"
    "    brk #1\n"
    "    .cfi_endproc\n");

static void prepare(Registers *registers, char *top, void (*function)(void *), void *argument) {
    memset(registers, 0, sizeof *registers);
    registers->at[0] = (uint64_t)function;          // x19
    registers->at[1] = (uint64_t)argument;          // x20
    registers->at[11] = (uint64_t)nxrt_task_begin;  // x30
    registers->at[12] = (uint64_t)top;              // sp
}
#else
__asm__(
    ".text\n"
    ".p2align 4\n"
    ".globl " NX_NAME(nxrt_switch) "\n"
    NX_NAME(nxrt_switch) ":\n"
    "    movq %rbx, 0(%rdi)\n"
    "    movq %rbp, 8(%rdi)\n"
    "    movq %r12, 16(%rdi)\n"
    "    movq %r13, 24(%rdi)\n"
    "    movq %r14, 32(%rdi)\n"
    "    movq %r15, 40(%rdi)\n"
    "    movq %rsp, 48(%rdi)\n"
    "    movq 0(%rsi), %rbx\n"
    "    movq 8(%rsi), %rbp\n"
    "    movq 16(%rsi), %r12\n"
    "    movq 24(%rsi), %r13\n"
    "    movq 32(%rsi), %r14\n"
    "    movq 40(%rsi), %r15\n"
    "    movq 48(%rsi), %rsp\n"
    "    ret\n"
    ".p2align 4\n"
    ".globl " NX_NAME(nxrt_task_begin) "\n"
    NX_NAME(nxrt_task_begin) ":\n"
    "    .cfi_startproc\n"
    "    .cfi_undefined rip\n"
    "    movq %r13, %rdi\n"
    "    callq *%r12\n"
    "    ud2\n"
    "    .cfi_endproc\n");

static void prepare(Registers *registers, char *top, void (*function)(void *), void *argument) {
    memset(registers, 0, sizeof *registers);
    // What the first `ret` takes. The stack is then at `top`, which is
    // a multiple of 16, as it must be before a call.
    ((uint64_t *)top)[-1] = (uint64_t)nxrt_task_begin;
    registers->at[2] = (uint64_t)function;  // r12
    registers->at[3] = (uint64_t)argument;  // r13
    registers->at[6] = (uint64_t)(top - 8);  // rsp
}
#endif
#else
static void nxrt_switch(Registers *from, Registers *to) { (void)from, (void)to; }
static void prepare(Registers *registers, char *top, void (*function)(void *), void *argument) {
    (void)registers, (void)top, (void)function, (void)argument;
}
#endif

// ---- tasks ----
//
// What the workers share, and who may touch it:
//
// - `Task.state`: anyone, and only by exchanging it. Who moves a task
//   from PARKED to READY has taken it up, and nobody else will: the
//   task is theirs until they put it into a queue or run it.
// - A queue: its lock. Its length can be read without.
// - `Seat.turn`: the worker that has the seat, but for the one exchange
//   with which a new worker takes the seat of one that is held.
// - `idle`: a worker sets the bit of its seat before it sleeps. Who
//   takes a bit away wakes that worker.
// - The heap of times, and the place of a task in it: `time_lock`.
// - The tasks that wait for a descriptor: one of `stripes`.
// - Which seats are open, and which workers there are: `crew_lock`.
// - The stacks kept for the next tasks: `stack_lock`.
// - Everything else of a task is its own while it runs, and otherwise
//   its worker's.
//
// Whoever wakes a task holds a lock under which the task cannot end:
// that of the heap or of the descriptor, which a task takes on its way
// out if it was there, or that of the group or the place it waits at.
//
// One lock is taken inside another only in this order: a lock of the
// library, a stripe or the heap, `crew_lock`; and that of a queue inside
// any.

enum {
    // In the queue, or taken up and on its way there.
    READY,
    // A worker runs it, or puts it down just now.
    RUNNING,
    // The same, and it was woken meanwhile: it is not to stay down.
    POKED,
    // Put down.
    PARKED,
};

// Later than any time that comes.
#define NEVER INT64_MAX

typedef struct Task {
    Registers registers;
    // The mapping: a guard, then `STACK_BYTES` of stack.
    char *stack;
    void (*entry)(void *);
    void *context;
    // What the runtime keeps for each thread, for this task.
    void *flow;
    // The next in the queue, or among those just taken up.
    struct Task *next;
    // Since when it is in the queue of the seat where its socket was found
    // ready, or FRESH until it is there. 0 if any worker may take it at
    // once, as one that was started.
    int64_t queued;
    _Atomic int state;
    // Why it gives the worker back, if not to be put down: it has
    // ended, or lets the others go first.
    _Atomic bool done, yields;
    // Whether it ever waited for a time.
    bool timed;
    // Since when it has the worker, for who looks.
    _Atomic int64_t taken;
    // The time that ends its wait, or NEVER. Written by the task.
    _Atomic int64_t until;
    // The time under which it is in the heap, or NEVER if it is not
    // there, and its place there, counted from 1.
    _Atomic int64_t key;
    size_t place;
    // Among those that wait for the same descriptor, for what, and
    // whether that came.
    struct Task *same_next, **same_link;
    short events;
    bool ready;
    // Its connection is to move to the seat where it waits next. Set by the
    // worker that takes it over, and cleared by the task.
    _Atomic bool moves;
#ifdef NX_ASAN
    void *fake_stack;
#endif
#ifdef NX_TSAN
    void *fiber;
#endif
} Task;

// Tasks that were taken up together, by `next`.
typedef struct {
    Task *first, *last;
    int count;
} Chain;

// As much stack as the first thread of a program usually has, as a
// task that is a thread gets. The system gives the memory as it is
// used.
#define STACK_BYTES ((size_t)8 << 20)
// What `queued` of a task is until it is in a queue.
#define FRESH INT64_MAX
// The stacks of tasks that ended, kept for the next ones. They keep
// the pages that were used.
#define SPARE_STACKS 64
// Never more threads than this run tasks, however many are held: well
// below the number that the system of a Mac did not survive.
#define MOST_WORKERS 256

typedef struct {
    pthread_mutex_t lock;
    // Those that waited for a lock go before the others: they were in the
    // middle of something, and may hold what others wait for.
    Chain first, tasks;
    // Of both.
    _Atomic int count;
    // How often in a row `first` went first.
    int ahead;
} Queue;

typedef struct {
    // What was woken by the tasks and the sockets of this seat.
    Queue queue;
    // `kqueue` on macOS, `epoll` on Linux: watches the sockets of tasks
    // that were put down here. One for all seats was measured first:
    // the workers spent a quarter of their time waiting for the lock
    // that the system has on it. -1 until the seat is open.
    int poller;
    // Counted up when its worker begins to run a task, and when that
    // gives the worker back: odd while one runs.
    _Alignas(64) _Atomic uint64_t turn;
    // When that was last.
    _Atomic int64_t begun;
    // How long its worker had nothing to do while there were tasks in the
    // queues of others, since it last took one for good.
    int64_t idled;
    // Its worker has asked the poller since the watching thread last
    // looked.
    _Atomic bool looked;
} Seat;

typedef struct {
    Registers registers;
    bool used;
    // NULL once another worker has the seat.
    Seat *seat;
    // When the task that it runs, or ran last, was taken up, and when it
    // last looked at the sockets of its seat and the queue of all.
    int64_t since, looked;
    // For a worker that is to take a seat from another: what `turn` is
    // if that one is still held.
    uint64_t taken_at;
#ifdef NX_ASAN
    // The stack of its thread, learnt at the first switch from it.
    const void *stack;
    size_t stack_bytes;
#endif
#ifdef NX_TSAN
    void *fiber;
#endif
} Worker;

static pthread_mutex_t crew_lock = PTHREAD_MUTEX_INITIALIZER;
static Worker crew[MOST_WORKERS];
static Seat seats[MOST_WORKERS];
// One for each processor, and how many of them are open yet. They are
// opened in order, as there is something to do.
static int wanted;
static _Atomic int open_seats;
// What was woken by others than the workers.
static Queue common = {.lock = PTHREAD_MUTEX_INITIALIZER};

// A bit for each seat whose worker sleeps, or is about to.
static _Atomic uint64_t idle[MOST_WORKERS / 64];
// One of those that sleep looks at the queues of the others now and then,
// for tasks that wait there for too long.
static _Atomic bool spotting;
// A worker was woken or started to look for tasks and has not begun
// yet. One at a time: it wakes the next if there is more than it takes.
static _Atomic bool waking;

// The tasks that wait until a time, the soonest first: a binary heap,
// and the first time in it. It may have a task under an earlier time
// than the one it waits for now. The heap finds that out when the time
// comes, and so a task that waits again and again, each time for a
// later one, as the reads of a connection do, touches it seldom.
static pthread_mutex_t time_lock = PTHREAD_MUTEX_INITIALIZER;
static Task **times;
static size_t time_count, time_room;
static _Atomic int64_t soonest = NEVER;
// The time until which one of the sleeping workers sleeps at most, or
// NEVER if none has an end to its sleep: one of them is enough.
static _Atomic int64_t covered = NEVER;

// For each descriptor, the tasks that wait for it, and how often the
// poller was asked about it: what it tells is good only for the last
// time. Before that, the number may have been another socket's.
typedef struct {
    Task *tasks;
    uint32_t asked;
    // The seat whose poller has it, counted from 1, or 0.
    int seat;
    // A connection, which its poller watches from the first wait to
    // `nxrt_descriptor_rest`, and tells of whatever is new: who waits has
    // always tried first, and asks nothing of the system. For what it is
    // watched, what was told while no task waited for it, and how often in
    // a row its task has waited on another seat.
    bool kept;
    short watched, news;
    int away;
} Descriptor;
#define DESCRIPTOR_PAGE 1024
#define DESCRIPTOR_PAGES 4096
static _Atomic(Descriptor *) descriptor_pages[DESCRIPTOR_PAGES];
#define STRIPES 64
static struct {
    _Alignas(64) pthread_mutex_t lock;
} stripes[STRIPES];

#ifdef __linux__
// Has something to read at all times: asking a poller about it wakes
// the worker that waits there.
static int bell = -1;
#endif

static pthread_mutex_t stack_lock = PTHREAD_MUTEX_INITIALIZER;
static char *spare[SPARE_STACKS];
static int spare_count;

static bool enabled;

__attribute__((constructor)) static void read_choice(void) {
#ifdef NX_TASKS
    const char *asked = getenv("NEXUS_TASKS");
    enabled = asked == NULL || strcmp(asked, "0") != 0;
#endif
    for (int i = 0; i < STRIPES; i++) pthread_mutex_init(&stripes[i].lock, NULL);
    for (int i = 0; i < MOST_WORKERS; i++) {
        pthread_mutex_init(&seats[i].queue.lock, NULL);
        seats[i].poller = -1;
    }
}

int32_t nxrt_tasks(void) { return enabled; }

// For those that read or write a variable of the thread, on a worker and
// on the tasks that it runs: ThreadSanitizer, which is told that the two
// are not in order (`leave`), would take them for two threads.
#if defined(__clang__)
#define OF_THREAD __attribute__((no_sanitize("thread")))
#else
#define OF_THREAD
#endif

static _Thread_local Task *mine;
static _Thread_local Worker *my_worker;

// The task that asks, or NULL if a thread does. Never inlined: a
// compiler may keep the address of a variable of the thread, and the
// thread is another after a wait.
OF_THREAD __attribute__((noinline)) void *nxrt_task_self(void) {
    __asm__ volatile("" ::: "memory");
    return mine;
}

OF_THREAD __attribute__((noinline)) static Worker *this_worker(void) {
    __asm__ volatile("" ::: "memory");
    return my_worker;
}

// The seat of the worker that asks, or on which the task that asks runs.
// NULL for any other thread, and for a worker that has lost its seat.
OF_THREAD static Seat *this_seat(void) {
    Worker *worker = this_worker();
    return worker != NULL ? worker->seat : NULL;
}

// Since when the task that asks has its worker.
OF_THREAD static int64_t taken_up_at(void) { return this_worker()->since; }

OF_THREAD static void set_mine(Task *task) { mine = task; }
OF_THREAD static void set_my_worker(Worker *worker) { my_worker = worker; }

// Where `errno` is now, for C that waits: the headers of Linux let the
// compiler keep its address across a wait.
__attribute__((noinline)) int *nxrt_errno(void) {
    __asm__ volatile("" ::: "memory");
    return &errno;
}

// `errno = value`, which two tasks do one after the other on one thread.
OF_THREAD void nxrt_errno_set(int value) { *nxrt_errno() = value; }

static int64_t steady_nanos(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

static size_t guard_bytes(void) { return (size_t)sysconf(_SC_PAGESIZE); }

// A stack with a guard below it: a task that runs past the end of its
// stack is a fault and not a change to what another holds. NULL if the
// system gave none.
static char *stack_new(void) {
    size_t guard = guard_bytes();
    char *base = mmap(NULL, guard + STACK_BYTES, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON | MAP_NORESERVE, -1, 0);
    if (base == MAP_FAILED) return NULL;
    bool guarded = false;
#ifdef __linux__
    // A stack is used a few pages at a time, not two megabytes.
    (void)madvise(base, guard + STACK_BYTES, MADV_NOHUGEPAGE);
    // MADV_GUARD_INSTALL, of Linux 6.13, which the headers may not
    // name. It guards without splitting the mapping in two, of which
    // the system allows a program only so many.
    guarded = madvise(base, guard, 102) == 0;
#endif
    if (!guarded && mprotect(base, guard, PROT_NONE) != 0) {
        munmap(base, guard + STACK_BYTES);
        return NULL;
    }
#ifdef NX_ASAN
    __lsan_register_root_region(base + guard, STACK_BYTES);
#endif
    return base;
}

static char *stack_kept(void) {
    pthread_mutex_lock(&stack_lock);
    char *base = spare_count > 0 ? spare[--spare_count] : NULL;
    pthread_mutex_unlock(&stack_lock);
    return base;
}

static void stack_give_back(char *base) {
#ifdef NX_ASAN
    // The last frames of the task never returned.
    __asan_unpoison_memory_region(base + guard_bytes(), STACK_BYTES);
#endif
    pthread_mutex_lock(&stack_lock);
    if (spare_count < SPARE_STACKS) {
        spare[spare_count++] = base;
        base = NULL;
    }
    pthread_mutex_unlock(&stack_lock);
    if (base != NULL) {
#ifdef NX_ASAN
        __lsan_unregister_root_region(base + guard_bytes(), STACK_BYTES);
#endif
        munmap(base, guard_bytes() + STACK_BYTES);
    }
}

// ---- those that can run ----

static void add(Chain *chain, Task *task) {
    task->next = NULL;
    if (chain->last == NULL) chain->first = task;
    else chain->last->next = task;
    chain->last = task;
    chain->count++;
}

// Takes the first `count` out of a chain that has as many.
static Chain take_first(Chain *chain, int count) {
    Chain taken = *chain;
    if (count < chain->count) {
        Task *last = chain->first;
        for (int i = 1; i < count; i++) last = last->next;
        chain->first = last->next;
        chain->count -= count;
        last->next = NULL;
        taken.last = last;
        taken.count = count;
    } else {
        *chain = (Chain){0};
    }
    return taken;
}

// To the end of a chain.
static void join(Chain *chain, Chain *more) {
    if (more->count == 0) return;
    if (chain->last == NULL) chain->first = more->first;
    else chain->last->next = more->first;
    chain->last = more->last;
    chain->count += more->count;
    *more = (Chain){0};
}

// To the end of the queue, or, with `first`, of those that go first.
static void put(Queue *queue, Chain *chain, bool first) {
    if (chain->count == 0) return;
    int64_t now = 0;
    for (Task *task = chain->first; task != NULL; task = task->next) {
        if (task->queued != FRESH) continue;
        if (now == 0) now = steady_nanos();
        task->queued = now;
    }
    pthread_mutex_lock(&queue->lock);
    join(first ? &queue->first : &queue->tasks, chain);
    atomic_store(&queue->count, queue->first.count + queue->tasks.count);
    pthread_mutex_unlock(&queue->lock);
}

static void append(Queue *queue, Chain *chain) { put(queue, chain, false); }

// So often in a row those that go first do. Tasks that pass a lock to
// each other without an end would else keep the others from running.
#define AHEAD_MOST 16

// At most `most` from the front of the queue.
static Chain take(Queue *queue, int most) {
    if (atomic_load(&queue->count) == 0) return (Chain){0};
    pthread_mutex_lock(&queue->lock);
    Chain taken = {0};
    if (queue->first.count > 0 && (queue->tasks.count == 0 || queue->ahead < AHEAD_MOST)) {
        queue->ahead++;
        taken = take_first(&queue->first, most);
    } else {
        queue->ahead = 0;
    }
    if (taken.count < most && queue->tasks.count > 0) {
        Chain more = take_first(&queue->tasks, most - taken.count);
        join(&taken, &more);
    }
    atomic_store(&queue->count, queue->first.count + queue->tasks.count);
    pthread_mutex_unlock(&queue->lock);
    return taken;
}

// The task whose socket is ready stays with the worker that found it: its
// memory is in the caches there and in the part of `malloc` that this
// thread has, and most turns take some microseconds. Another worker that
// has nothing to do takes it only when it has waited this long, because
// the one before it takes its time. Without this, two sockets that were
// ready at once woke a worker for one of them, every time, and requests
// took up to a third longer.
#define LATE 100000
// So many are looked at for one that is late.
#define LATE_AMONG 64

// Takes at most `most` that any worker may take by now.
static Chain take_late(Queue *queue, int most) {
    Chain taken = {0};
    if (atomic_load(&queue->count) == 0) return taken;
    int64_t since = steady_nanos() - LATE;
    pthread_mutex_lock(&queue->lock);
    Chain *chains[2] = {&queue->first, &queue->tasks};
    for (int i = 0; i < 2; i++) {
        Task *before = NULL, *task = chains[i]->first;
        for (int seen = 0; task != NULL && seen < LATE_AMONG && taken.count < most; seen++) {
            Task *next = task->next;
            if (task->queued <= since) {
                if (before == NULL) chains[i]->first = next;
                else before->next = next;
                if (next == NULL) chains[i]->last = before;
                chains[i]->count--;
                add(&taken, task);
            } else {
                before = task;
            }
            task = next;
        }
    }
    atomic_store(&queue->count, queue->first.count + queue->tasks.count);
    pthread_mutex_unlock(&queue->lock);
    return taken;
}

static bool any_queued(void) {
    if (atomic_load(&common.count) > 0) return true;
    for (int i = atomic_load(&open_seats) - 1; i >= 0; i--) {
        if (atomic_load(&seats[i].queue.count) > 0) return true;
    }
    return false;
}

static bool any_idle(void) {
    for (int i = 0; i < MOST_WORKERS / 64; i++) {
        if (atomic_load(&idle[i]) != 0) return true;
    }
    return false;
}

// Takes away the bit of a seat. Whether it was there.
static bool not_idle(int seat) {
    uint64_t bit = (uint64_t)1 << seat % 64;
    return atomic_fetch_and(&idle[seat / 64], ~bit) & bit;
}

// Wakes the worker that waits at the poller of a seat.
static void ring(Seat *seat) {
#ifdef __linux__
    struct epoll_event event = {0};
    event.events = EPOLLIN | EPOLLONESHOT;
    event.data.u64 = (uint32_t)bell;
    epoll_ctl(seat->poller, EPOLL_CTL_MOD, bell, &event);
#else
    struct kevent change;
    EV_SET(&change, 0, EVFILT_USER, 0, NOTE_TRIGGER, 0, NULL);
    kevent(seat->poller, &change, 1, NULL, 0, NULL);
#endif
}

static bool seat_open(void);

// There is something to do that nobody is about to see: wakes one
// worker that sleeps, or opens one more seat if all are busy. A worker
// looks at the queues after it has said that it sleeps, so either it
// sees what was put there or it is seen here.
static void rouse(void) {
    // Again if there was nobody to wake and that has changed: others
    // that came meanwhile have left it to this one.
    do {
        if (atomic_load(&waking)) return;
        if (!any_idle() && atomic_load(&open_seats) >= wanted) return;
        if (atomic_exchange(&waking, true)) return;
        for (int i = 0; i < MOST_WORKERS / 64; i++) {
            uint64_t bits;
            while ((bits = atomic_load(&idle[i])) != 0) {
                int seat = i * 64 + __builtin_ctzll(bits);
                if (!not_idle(seat)) continue;
                ring(&seats[seat]);
                return;
            }
        }
        if (seat_open()) return;
        atomic_store(&waking, false);
    } while (any_idle() && any_queued());
}

// There are tasks in the queue of a seat that its worker comes to: one
// that sleeps is to look after them.
static void offer(void) {
    if (!atomic_load(&spotting)) rouse();
}

// The queue of the worker that asks, or, for any other thread, the one
// of all.
static Queue *near_queue(void) {
    Seat *seat = this_seat();
    return seat != NULL ? &seat->queue : &common;
}

static void push(Chain *chain) {
    if (chain->count == 0) return;
    append(near_queue(), chain);
    rouse();
}

static void push_one(Task *task) {
    Chain one = {0};
    add(&one, task);
    push(&one);
}

// Whether the task was put down and is the caller's now, who puts it
// into the queue. Otherwise it runs or will run, and looks again at
// what it waits for before it stays down. The state is exchanged also
// when it stays what it is: whoever runs the task then sees all that
// was done before it was woken.
static bool take_up(Task *task) {
    int was = atomic_load(&task->state), now;
    do {
        now = was == PARKED ? READY : was == RUNNING ? POKED : was;
    } while (!atomic_compare_exchange_weak(&task->state, &was, now));
    return was == PARKED;
}

static void *larger(void *block, size_t bytes) {
    block = realloc(block, bytes);
    if (block == NULL) nxrt_die("out of memory", 0);
    return block;
}

// ---- the times ----
//
// All of this with `time_lock` held.

static int64_t key_of(size_t at) { return atomic_load_explicit(&times[at]->key, memory_order_relaxed); }

static void time_put(size_t at, Task *task) {
    times[at] = task;
    task->place = at + 1;
}

// Moves the task at `at` up or down until the heap is in order again.
static void time_settle(size_t at) {
    Task *task = times[at];
    int64_t key = key_of(at);
    while (at > 0 && key < key_of((at - 1) / 2)) {
        time_put(at, times[(at - 1) / 2]);
        at = (at - 1) / 2;
    }
    for (;;) {
        size_t below = 2 * at + 1;
        if (below >= time_count) break;
        if (below + 1 < time_count && key_of(below + 1) < key_of(below)) below++;
        if (key_of(below) >= key) break;
        time_put(at, times[below]);
        at = below;
    }
    time_put(at, task);
}

static void time_remove(Task *task) {
    size_t at = task->place;
    if (at == 0) return;
    at--;
    task->place = 0;
    atomic_store(&task->key, NEVER);
    if (at == --time_count) return;
    time_put(at, times[time_count]);
    time_settle(at);
}

static void time_told(void) { atomic_store(&soonest, time_count > 0 ? key_of(0) : NEVER); }

// Has the task that asks taken up at `until`. It says until when it
// waits before it looks under which time the heap has it, and `due`
// does it the other way around, so one of the two sees the other.
static void wake_at(Task *task, int64_t until) {
    atomic_store(&task->until, until);
    if (until == NEVER || atomic_load(&task->key) <= until) return;
    task->timed = true;
    pthread_mutex_lock(&time_lock);
    if (atomic_load(&task->key) > until) {
        atomic_store(&task->key, until);
        if (task->place == 0) {
            if (time_count == time_room) {
                time_room = time_room * 2 + 64;
                times = larger(times, time_room * sizeof *times);
            }
            time_put(time_count++, task);
        }
        time_settle(task->place - 1);
        time_told();
    }
    pthread_mutex_unlock(&time_lock);
}

// How many of those whose time has come are taken up in one go: the
// lock is not to be held for long.
#define DUE_AT_ONCE 64

static void due(Chain *woken) {
    int64_t now = steady_nanos();
    if (atomic_load(&soonest) > now) return;
    pthread_mutex_lock(&time_lock);
    for (int i = 0; i < DUE_AT_ONCE && time_count > 0 && key_of(0) <= now; i++) {
        Task *task = times[0];
        atomic_store(&task->key, NEVER);
        int64_t until = atomic_load(&task->until);
        if (until != NEVER && until > now) {
            // It waits for a later time by now.
            atomic_store(&task->key, until);
            time_settle(0);
            continue;
        }
        time_remove(task);
        if (until != NEVER && take_up(task)) add(woken, task);
    }
    time_told();
    pthread_mutex_unlock(&time_lock);
}

// ---- the descriptors ----

// NULL for a number that no descriptor has here.
static Descriptor *descriptor(int fd) {
    if (fd < 0 || fd / DESCRIPTOR_PAGE >= DESCRIPTOR_PAGES) return NULL;
    Descriptor *page = atomic_load(&descriptor_pages[fd / DESCRIPTOR_PAGE]);
    if (page == NULL) {
        Descriptor *fresh = calloc(DESCRIPTOR_PAGE, sizeof *fresh);
        if (fresh == NULL) nxrt_die("out of memory", 0);
        if (atomic_compare_exchange_strong(&descriptor_pages[fd / DESCRIPTOR_PAGE], &page, fresh)) page = fresh;
        else free(fresh);
    }
    return &page[fd % DESCRIPTOR_PAGE];
}

static pthread_mutex_t *stripe(int fd) { return &stripes[(unsigned)fd % STRIPES].lock; }

// Asks the poller to tell once when `fd` is ready for what its tasks
// wait for. Asked anew each time: a descriptor that was closed and
// opened again is not in the poller any more, and nothing here is told
// of that. False if the poller cannot watch it. Called with the stripe
// held.
static bool arm(int fd, Descriptor *at, Seat *seat) {
    int poller = seat->poller, number = (int)(seat - seats) + 1;
    short events = 0;
    for (Task *task = at->tasks; task != NULL; task = task->same_next) events |= task->events;
    at->asked++;
#ifdef __linux__
    struct epoll_event event = {0};
    event.events = EPOLLONESHOT | ((events & POLLIN) ? EPOLLIN : 0) | ((events & POLLOUT) ? EPOLLOUT : 0);
    event.data.u64 = (uint64_t)at->asked << 32 | (uint32_t)fd;
    if (at->seat == number) {
        if (epoll_ctl(poller, EPOLL_CTL_MOD, fd, &event) == 0) return true;
        return errno == ENOENT && epoll_ctl(poller, EPOLL_CTL_ADD, fd, &event) == 0;
    }
    // One poller has it at a time.
    if (at->seat != 0) epoll_ctl(seats[at->seat - 1].poller, EPOLL_CTL_DEL, fd, &event);
    at->seat = number;
    if (epoll_ctl(poller, EPOLL_CTL_ADD, fd, &event) == 0) return true;
    return errno == EEXIST && epoll_ctl(poller, EPOLL_CTL_MOD, fd, &event) == 0;
#else
    struct kevent changes[2];
    int count = 0;
    void *asked = (void *)(uintptr_t)at->asked;
    // What another poller still has of it tells of an older question.
    at->seat = number;
    if (events & POLLIN) EV_SET(&changes[count++], fd, EVFILT_READ, EV_ADD | EV_ONESHOT, 0, 0, asked);
    if (events & POLLOUT) EV_SET(&changes[count++], fd, EVFILT_WRITE, EV_ADD | EV_ONESHOT, 0, 0, asked);
    return kevent(poller, changes, count, NULL, 0, NULL) == 0;
#endif
}

// So often in a row the task of a connection waits on another seat before
// the connection moves there. It is not to follow a task that another
// worker has taken once.
#define AWAY_MOST 8

// `arm` for a connection: nothing to do if it is watched for this
// already. A poller that begins to watch tells what is there now.
static bool keep_watching(int fd, Descriptor *at, Seat *seat, short events, bool moves) {
    int number = (int)(seat - seats) + 1;
    if (at->watched != 0) {
        at->away = at->seat == number ? 0 : at->away + 1;
        if (at->away < AWAY_MOST && !moves) {
            if ((at->watched & events) == events) return true;
            seat = &seats[at->seat - 1];
            number = at->seat;
        }
    }
    short all = at->watched | events;
    at->asked++;
    at->away = 0;
#ifdef __linux__
    struct epoll_event event = {0};
    event.events = EPOLLET | EPOLLRDHUP | ((all & POLLIN) ? EPOLLIN : 0) | ((all & POLLOUT) ? EPOLLOUT : 0);
    event.data.u64 = (uint64_t)at->asked << 32 | (uint32_t)fd;
    if (at->seat != 0 && at->seat != number) epoll_ctl(seats[at->seat - 1].poller, EPOLL_CTL_DEL, fd, &event);
    bool done = epoll_ctl(seat->poller, EPOLL_CTL_ADD, fd, &event) == 0
        || (errno == EEXIST && epoll_ctl(seat->poller, EPOLL_CTL_MOD, fd, &event) == 0);
#else
    struct kevent changes[2];
    int count = 0;
    void *asked = (void *)(uintptr_t)at->asked;
    if (at->watched != 0 && at->seat != number) {
        if (at->watched & POLLIN) EV_SET(&changes[count++], fd, EVFILT_READ, EV_DELETE, 0, 0, NULL);
        if (at->watched & POLLOUT) EV_SET(&changes[count++], fd, EVFILT_WRITE, EV_DELETE, 0, 0, NULL);
        kevent(seats[at->seat - 1].poller, changes, count, NULL, 0, NULL);
        count = 0;
    }
    if (all & POLLIN) EV_SET(&changes[count++], fd, EVFILT_READ, EV_ADD | EV_CLEAR, 0, 0, asked);
    if (all & POLLOUT) EV_SET(&changes[count++], fd, EVFILT_WRITE, EV_ADD | EV_CLEAR, 0, 0, asked);
    bool done = kevent(seat->poller, changes, count, NULL, 0, NULL) == 0;
#endif
    at->seat = done ? number : 0;
    at->watched = done ? all : 0;
    return done;
}

// `fd` is a connection: whoever waits for it has tried first, and it is
// closed only after `nxrt_descriptor_drop`.
void nxrt_descriptor_keep(int32_t fd) {
    Descriptor *at = enabled ? descriptor(fd) : NULL;
    if (at == NULL) return;
    pthread_mutex_lock(stripe(fd));
    at->kept = true;
    at->watched = at->news = 0;
    at->away = 0;
    pthread_mutex_unlock(stripe(fd));
}

// Its poller lets go of it. With the lock held.
static void unwatch(int fd, Descriptor *at) {
    if (at->watched != 0) {
#ifdef __linux__
        struct epoll_event event = {0};
        epoll_ctl(seats[at->seat - 1].poller, EPOLL_CTL_DEL, fd, &event);
#else
        struct kevent changes[2];
        int count = 0;
        if (at->watched & POLLIN) EV_SET(&changes[count++], fd, EVFILT_READ, EV_DELETE, 0, 0, NULL);
        if (at->watched & POLLOUT) EV_SET(&changes[count++], fd, EVFILT_WRITE, EV_DELETE, 0, 0, NULL);
        kevent(seats[at->seat - 1].poller, changes, count, NULL, 0, NULL);
#endif
        at->seat = 0;
    }
    at->watched = at->news = 0;
    at->asked++;
}

// No task waits for the connection for now: another set watches it, and
// what comes is not to wake a worker as well.
void nxrt_descriptor_rest(int32_t fd) {
    Descriptor *at = enabled ? descriptor(fd) : NULL;
    if (at == NULL) return;
    pthread_mutex_lock(stripe(fd));
    if (at->kept && at->tasks == NULL) unwatch(fd, at);
    pthread_mutex_unlock(stripe(fd));
}

// The connection is about to be closed, and its number may be another's
// then.
void nxrt_descriptor_drop(int32_t fd) {
    Descriptor *at = enabled ? descriptor(fd) : NULL;
    if (at == NULL) return;
    pthread_mutex_lock(stripe(fd));
    if (at->kept) unwatch(fd, at);
    at->kept = false;
    pthread_mutex_unlock(stripe(fd));
}

static void unlink_same(Task *task) {
    *task->same_link = task->same_next;
    if (task->same_next != NULL) task->same_next->same_link = task->same_link;
    task->same_link = NULL;
}

// The task that asks is to be taken up when `fd` is ready: 1, or 0 if
// it is by now and there is nothing to wait for. -1 if the poller cannot
// tell.
static int await(Task *task, int fd, short events) {
    Descriptor *at = descriptor(fd);
    if (at == NULL) return -1;
    pthread_mutex_lock(stripe(fd));
    if (at->news & events) {
        // It came after the task had tried, or before, and then the task
        // finds nothing and asks again.
        at->news &= ~events;
        pthread_mutex_unlock(stripe(fd));
        return 0;
    }
    task->events = events;
    task->ready = false;
    task->same_next = at->tasks;
    if (at->tasks != NULL) at->tasks->same_link = &task->same_next;
    task->same_link = &at->tasks;
    at->tasks = task;
    bool watched = at->kept ? keep_watching(fd, at, this_seat(), events, atomic_load_explicit(&task->moves, memory_order_relaxed)) : arm(fd, at, this_seat());
    atomic_store_explicit(&task->moves, false, memory_order_relaxed);
    if (!watched) unlink_same(task);
    pthread_mutex_unlock(stripe(fd));
    return watched ? 1 : -1;
}

// The wait is over, whatever ended it. Whether the descriptor did.
static bool await_end(Task *task, int fd) {
    pthread_mutex_lock(stripe(fd));
    if (task->same_link != NULL) unlink_same(task);
    bool ready = task->ready;
    pthread_mutex_unlock(stripe(fd));
    return ready;
}

// `fd` is ready for `events`: those that wait for that are taken up,
// and the poller is asked again for the others.
static void ready(Seat *seat, int fd, short events, uint32_t asked, Chain *woken) {
    Descriptor *at = descriptor(fd);
    pthread_mutex_lock(stripe(fd));
    if (at->asked == asked) {
        short news = events;
        for (Task *task = at->tasks, *next; task != NULL; task = next) {
            next = task->same_next;
            if (!(task->events & events)) continue;
            news &= ~task->events;
            unlink_same(task);
            task->ready = true;
            if (!take_up(task)) continue;
            task->queued = FRESH;
            add(woken, task);
        }
        if (at->kept) {
            // It is told of once: for who waits next.
            at->news |= news;
        } else if (at->tasks != NULL && !arm(fd, at, seat)) {
            // They look for themselves, and are told that it cannot be
            // watched when they ask again.
            while (at->tasks != NULL) {
                Task *task = at->tasks;
                unlink_same(task);
                if (take_up(task)) add(woken, task);
            }
        }
    }
    pthread_mutex_unlock(stripe(fd));
}

// How many descriptors one look takes at most.
#define AT_ONCE 32

#ifdef __linux__
// `epoll_wait` with a time in nanoseconds: it counts in milliseconds, and
// the call that does not is of Linux 5.11.
static int wait_at(int poller, struct epoll_event *events, int64_t left) {
#ifdef SYS_epoll_pwait2
    static _Atomic bool missing;
    if (left > 0 && !atomic_load_explicit(&missing, memory_order_relaxed)) {
        struct { int64_t seconds, nanos; } time = {left / 1000000000, left % 1000000000};
        int count = (int)syscall(SYS_epoll_pwait2, poller, events, AT_ONCE, &time, NULL, 0);
        if (count >= 0 || (errno != ENOSYS && errno != EPERM)) return count;
        atomic_store(&missing, true);
    }
#endif
    // Rounded up, so that a short wait is not a busy loop.
    return epoll_wait(poller, events, AT_ONCE, left < 0 ? -1 : (int)((left + 999999) / 1000000));
}
#endif

// Takes up those whose descriptors are ready at a seat, after waiting at
// most `left` nanoseconds for one (below zero: no end).
static void look(Seat *seat, int64_t left, Chain *woken) {
    // The system does not take every number that fits: it looks again.
    if (left > 1000000000000) left = 1000000000000;
#ifdef __linux__
    struct epoll_event events[AT_ONCE];
    int count = wait_at(seat->poller, events, left);
#else
    struct kevent events[AT_ONCE];
    struct timespec time = {(time_t)(left / 1000000000), (long)(left % 1000000000)};
    int count = kevent(seat->poller, NULL, 0, events, AT_ONCE, left < 0 ? NULL : &time);
#endif
    // To go on would be to ask the same again for ever.
    if (count < 0 && errno != EINTR) nxrt_die("the system cannot wait for the sockets of the tasks", 0);
    for (int i = 0; i < count; i++) {
#ifdef __linux__
        int fd = (int)(uint32_t)events[i].data.u64;
        uint32_t asked = (uint32_t)(events[i].data.u64 >> 32);
        if (fd == bell) continue;
        // A fault or a close is for whoever waits, for either.
        short what = (events[i].events & (EPOLLERR | EPOLLHUP)) ? POLLIN | POLLOUT
            : ((events[i].events & (EPOLLIN | EPOLLRDHUP)) ? POLLIN : 0) | ((events[i].events & EPOLLOUT) ? POLLOUT : 0);
#else
        int fd = (int)events[i].ident;
        uint32_t asked = (uint32_t)(uintptr_t)events[i].udata;
        if (events[i].filter == EVFILT_USER) continue;
        short what = events[i].flags & EV_ERROR ? POLLIN | POLLOUT : events[i].filter == EVFILT_WRITE ? POLLOUT : POLLIN;
#endif
        ready(seat, fd, what, asked, woken);
    }
}

// ---- the workers ----

// Gives the processor back to the worker, from the task that runs. It
// returns when the task is taken up again, maybe by another worker; a
// task that is done does not.
//
// ThreadSanitizer is told what happens before what by hand: the way of
// one task from worker to worker is in order, and the tasks that one
// worker runs one after the other are not.
static void leave(Task *task) {
    Worker *worker = this_worker();
#ifdef NX_ASAN
    __sanitizer_start_switch_fiber(task->done ? NULL : &task->fake_stack, worker->stack, worker->stack_bytes);
#endif
#ifdef NX_TSAN
    __tsan_release(task);
    // For the end of the worker, after which its place is another's: the
    // last that is read of it is before this.
    void *fiber = worker->fiber;
    __tsan_release(worker);
    __tsan_switch_to_fiber(fiber, __tsan_switch_to_fiber_no_sync);
#endif
    nxrt_switch(&task->registers, &worker->registers);
#ifdef NX_ASAN
    worker = this_worker();
    __sanitizer_finish_switch_fiber(task->fake_stack, &worker->stack, &worker->stack_bytes);
#endif
#ifdef NX_TSAN
    __tsan_acquire(task);
#endif
}

static void task_main(void *argument) {
    Task *task = argument;
#ifdef NX_ASAN
    Worker *worker = this_worker();
    __sanitizer_finish_switch_fiber(NULL, &worker->stack, &worker->stack_bytes);
#endif
#ifdef NX_TSAN
    __tsan_acquire(task);
#endif
    task->entry(task->context);
    task->done = true;
    leave(task);
}

static void task_free(Task *task) {
    if (task->timed) {
        pthread_mutex_lock(&time_lock);
        time_remove(task);
        time_told();
        pthread_mutex_unlock(&time_lock);
    }
#ifdef NX_TSAN
    __tsan_destroy_fiber(task->fiber);
#endif
    stack_give_back(task->stack);
    nxrt_flow_free(task->flow);
    free(task);
}

static void watcher_wake(void);
static _Atomic bool resting;

// On a worker: the task goes on until it waits or ends. False if the
// worker has lost its seat meanwhile, and is to end.
static bool run(Worker *worker, Task *task) {
    Seat *seat = worker->seat;
    // What was woken until here, the task sees from here on.
    atomic_exchange(&task->state, RUNNING);
    task->queued = 0;
    uint64_t turn = atomic_fetch_add(&seat->turn, 1) + 1;
    if (atomic_load(&resting)) watcher_wake();
    set_mine(task);
    worker->since = steady_nanos();
    atomic_store_explicit(&task->taken, worker->since, memory_order_relaxed);
    atomic_store_explicit(&seat->begun, worker->since, memory_order_relaxed);
    nxrt_flow_use(task->flow);
#ifdef NX_ASAN
    void *fake_stack = NULL;
    __sanitizer_start_switch_fiber(&fake_stack, task->stack + guard_bytes(), STACK_BYTES);
#endif
#ifdef NX_TSAN
    __tsan_release(task);
    __tsan_switch_to_fiber(task->fiber, __tsan_switch_to_fiber_no_sync);
#endif
    nxrt_switch(&worker->registers, &task->registers);
#ifdef NX_ASAN
    __sanitizer_finish_switch_fiber(fake_stack, NULL, NULL);
#endif
    nxrt_flow_use(NULL);
    set_mine(NULL);
    bool stays = atomic_compare_exchange_strong(&seat->turn, &turn, turn + 1);
    if (!stays) worker->seat = NULL;
    if (task->done) {
#ifdef NX_TSAN
        __tsan_acquire(task);
#endif
        task_free(task);
        return stays;
    }
    Chain woken = {0};
    if (task->yields) {
        task->yields = false;
        // What is ready goes before it, also what the system has not
        // been asked about yet.
        if (stays) look(seat, 0, &woken);
        atomic_exchange(&task->state, READY);
        if (stays && woken.count == 0 && atomic_load(&seat->queue.count) == 0) {
            add(&woken, task);
        } else {
            // Behind what waits anywhere: the queue of a seat whose
            // tasks take long is not a line to be in again and again.
            Chain back = {0};
            add(&back, task);
            append(&common, &back);
            if (any_idle()) rouse();
        }
    } else {
        // From the exchange on the task may run elsewhere, and end.
        int was = RUNNING;
        if (atomic_compare_exchange_strong(&task->state, &was, PARKED)) return stays;
        atomic_store(&task->state, READY);
        add(&woken, task);
    }
    // A worker that stays looks there next, and wakes no other for it.
    if (stays) append(&seat->queue, &woken);
    else push(&woken);
    return stays;
}

// The first of those taken; the others go into the queue of the seat, and
// if they have waited already, another worker is to come for them at once.
static Task *first_of(Seat *seat, Chain *chain, bool waited) {
    Task *task = chain->first;
    if (task == NULL) return NULL;
    Chain one = take_first(chain, 1);
    append(&seat->queue, chain);
    if (atomic_load(&seat->queue.count) > 0) {
        if (waited) rouse();
        else offer();
    }
    return one.first;
}

// How many are taken from the queue of all, or from another worker's, at
// once: a fair part and not more than this.
#define TAKEN_MOST 32

static Chain take_part_of_common(void) {
    int part = atomic_load(&common.count) / wanted + 1;
    return take(&common, part < TAKEN_MOST ? part : TAKEN_MOST);
}

static Task *from_common(Seat *seat) {
    Chain taken = take_part_of_common();
    return first_of(seat, &taken, true);
}

static Task *from_others(Seat *seat) {
    int count = atomic_load(&open_seats), own = (int)(seat - seats);
    for (int i = 1; i < count; i++) {
        Queue *queue = &seats[(own + i) % count].queue;
        int half = (atomic_load(&queue->count) + 1) / 2;
        if (half == 0) continue;
        Chain taken = take_late(queue, half < TAKEN_MOST ? half : TAKEN_MOST);
        if (taken.first != NULL) return first_of(seat, &taken, true);
    }
    return NULL;
}

// A task that has its worker for this long keeps it from its sockets. The
// turn of a connection with many requests at once takes a tenth of that,
// and is no reason to take what is next.
#define KEEPS_LONG 1000000

// When the workers next look after those that are held.
static _Atomic int64_t rescue_at;

// A worker with a task that computes does not come to its sockets, and
// the others, if they have enough to do, not to its queue. So one of them
// looks there now and then, and takes what is ready.
static void rescue(Seat *seat, int64_t now) {
    int64_t at = atomic_load_explicit(&rescue_at, memory_order_relaxed);
    if (now < at || !atomic_compare_exchange_strong(&rescue_at, &at, now + LATE)) return;
    Chain woken = {0};
    for (int i = atomic_load(&open_seats) - 1; i >= 0; i--) {
        Seat *other = &seats[i];
        if (other == seat || atomic_load(&other->turn) % 2 == 0) continue;
        if (atomic_load_explicit(&other->begun, memory_order_relaxed) > now - KEEPS_LONG) continue;
        look(other, 0, &woken);
        atomic_store(&other->looked, true);
        Chain left = take_late(&other->queue, TAKEN_MOST);
        join(&woken, &left);
    }
    append(&seat->queue, &woken);
}

// A worker that had nothing to do for this long, all in all, while others
// had tasks in their queues, takes a connection from one of them for good:
// the sockets are spread unevenly.
#define IDLED_MOST LATE

static void take_over(Seat *seat, Chain *woken) {
    Queue *longest = NULL;
    int most = 0;
    for (int i = atomic_load(&open_seats) - 1; i >= 0; i--) {
        int count = atomic_load(&seats[i].queue.count);
        if (&seats[i] == seat || count <= most) continue;
        longest = &seats[i].queue;
        most = count;
    }
    if (longest == NULL) return;
    Chain taken = take(longest, 1);
    if (taken.first == NULL) return;
    atomic_store_explicit(&taken.first->moves, true, memory_order_relaxed);
    seat->idled = 0;
    join(woken, &taken);
}

// There is nothing to run: waits at the poller of the seat, and gives a
// task that can run. NULL if there may be one in a queue.
static Task *wait_for_one(Seat *seat) {
    int number = (int)(seat - seats);
    atomic_fetch_or(&idle[number / 64], (uint64_t)1 << number % 64);
    int64_t until = NEVER, left = 0;
    bool covers = false, spots = false;
    int64_t began = 0;
    if (atomic_load(&common.count) == 0 && any_queued()) {
        spots = !atomic_exchange(&spotting, true);
        began = steady_nanos();
    }
    if (spots) {
        left = LATE;
    } else if (atomic_load(&common.count) == 0) {
        // One of those that sleep looks at the clock, for all.
        until = atomic_load(&soonest);
        int64_t others = atomic_load(&covered);
        while (until < others && !covers) covers = atomic_compare_exchange_weak(&covered, &others, until);
        left = -1;
        if (covers) {
            left = until - steady_nanos();
            if (left < 0) left = 0;
        }
    }
    Chain woken = {0};
    look(seat, left, &woken);
    if (spots) atomic_store(&spotting, false);
    if (began != 0) {
        int64_t idled = steady_nanos() - began;
        seat->idled += idled < IDLED_MOST ? idled : IDLED_MOST;
        if (seat->idled >= IDLED_MOST) take_over(seat, &woken);
    }
    atomic_store(&seat->looked, true);
    // Who has taken the bit away has woken this worker, which now looks
    // at the queues, or lets another do it.
    bool rung = !not_idle(number);
    if (rung) atomic_store(&waking, false);
    if (covers) atomic_compare_exchange_strong(&covered, &until, NEVER);
    if (atomic_load(&soonest) != NEVER) due(&woken);
    Task *task = first_of(seat, &woken, false);
    if (task != NULL && (rung || spots) && any_queued()) offer();
    return task;
}

// A worker that never runs out of tasks looks at its sockets, the times,
// and the queue of all after so many rounds, or once this much time has
// passed: a round may be a handler of some milliseconds.
#define ROUNDS_LOOK 64
#define SHARE 1000000

static Task *next_task(Worker *worker, unsigned round) {
    Seat *seat = worker->seat;
    rescue(seat, worker->since);
    if (round % ROUNDS_LOOK == 0 || worker->since - worker->looked > SHARE) {
        worker->looked = worker->since;
        Chain woken = {0};
        if (atomic_load(&soonest) != NEVER) due(&woken);
        look(seat, 0, &woken);
        atomic_store(&seat->looked, true);
        append(&seat->queue, &woken);
        // Behind those that are there: they came first.
        Chain taken = take_part_of_common();
        append(&seat->queue, &taken);
    }
    Chain own = take(&seat->queue, 1);
    if (own.first != NULL) {
        if (atomic_load(&seat->queue.count) > 0) offer();
        return own.first;
    }
    Task *task = from_common(seat);
    if (task == NULL && any_queued()) {
        // Its own sockets go before what others have.
        Chain woken = {0};
        look(seat, 0, &woken);
        atomic_store(&seat->looked, true);
        task = first_of(seat, &woken, false);
        if (task == NULL) task = from_others(seat);
    }
    if (task == NULL) return wait_for_one(seat);
    if (any_queued()) offer();
    return task;
}

static void *work(void *argument) {
    Worker *worker = argument;
    Seat *seat = worker->seat;
    bool stays = true;
    if (worker->taken_at != 0) {
        // The one that was held may be done by now, and then it stays.
        stays = atomic_compare_exchange_strong(&seat->turn, &worker->taken_at, worker->taken_at + 1);
    } else {
        // Who opened the seat takes this worker for one that was woken.
        atomic_store(&waking, false);
    }
    set_my_worker(worker);
#ifdef NX_TSAN
    worker->fiber = __tsan_get_current_fiber();
#endif
    for (unsigned round = 1; stays; round++) {
        Task *task = next_task(worker, round);
        if (task != NULL) stays = run(worker, task);
    }
#ifdef NX_TSAN
    __tsan_acquire(worker);
#endif
    pthread_mutex_lock(&crew_lock);
    worker->used = false;
    pthread_mutex_unlock(&crew_lock);
    return NULL;
}

// Starts a worker for a seat, which another has if `taken_at` is not 0.
// Called with `crew_lock` held.
static bool worker_start(Seat *seat, uint64_t taken_at) {
    int at = 0;
    while (at < MOST_WORKERS && crew[at].used) at++;
    if (at == MOST_WORKERS) return false;
    crew[at] = (Worker){.used = true, .seat = seat, .taken_at = taken_at};
    pthread_t thread;
    crew[at].used = pthread_create(&thread, NULL, work, &crew[at]) == 0;
    if (crew[at].used) pthread_detach(thread);
    return crew[at].used;
}

// Opens one more seat, with its poller and its worker. False if the
// system gave no descriptor or no thread, or all are open.
static bool seat_open(void) {
    pthread_mutex_lock(&crew_lock);
    int at = atomic_load(&open_seats);
    bool opened = false;
    if (at < wanted) {
        int poller;
#ifdef __linux__
        poller = epoll_create1(EPOLL_CLOEXEC);
        struct epoll_event event = {0};
        event.events = EPOLLONESHOT;
        event.data.u64 = (uint32_t)bell;
        opened = poller >= 0 && epoll_ctl(poller, EPOLL_CTL_ADD, bell, &event) == 0;
#else
        poller = kqueue();
        if (poller >= 0) fcntl(poller, F_SETFD, FD_CLOEXEC);
        struct kevent change;
        EV_SET(&change, 0, EVFILT_USER, EV_ADD | EV_CLEAR, 0, 0, NULL);
        opened = poller >= 0 && kevent(poller, &change, 1, NULL, 0, NULL) == 0;
#endif
        seats[at].poller = poller;
        // Counted before its worker runs: it looks at the seats that
        // are open.
        if (opened) atomic_store(&open_seats, at + 1);
        if (opened && !worker_start(&seats[at], 0)) {
            opened = false;
            atomic_store(&open_seats, at);
        }
        if (!opened && poller >= 0) {
            close(poller);
            seats[at].poller = -1;
        }
    }
    pthread_mutex_unlock(&crew_lock);
    return opened;
}

// ---- the thread that watches the workers ----

// How often it looks at the sockets of workers that do not, and at the
// clock; at which of these looks it looks at the workers too, and how many
// of those in a row see one with the same task before it counts as held:
// after 10 to 15 milliseconds.
#define LOOK_EVERY 1000000
#define LOOKS_WHOLE 5
#define LOOKS_HELD 2
// It rests after this many looks at which nothing ran.
#define LOOKS_IDLE 100

static pthread_mutex_t rest_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t rest_over = PTHREAD_COND_INITIALIZER;

static void watcher_wake(void) {
    pthread_mutex_lock(&rest_lock);
    atomic_store(&resting, false);
    pthread_cond_signal(&rest_over);
    pthread_mutex_unlock(&rest_lock);
}

// Until a worker runs a task. A worker says that it does before it looks
// whether this thread rests.
static void rest(void) {
    pthread_mutex_lock(&rest_lock);
    atomic_store(&resting, true);
    bool busy = any_queued();
    for (int i = atomic_load(&open_seats) - 1; i >= 0; i--) busy |= atomic_load(&seats[i].turn) % 2 != 0;
    if (busy) atomic_store(&resting, false);
    while (atomic_load(&resting)) pthread_cond_wait(&rest_over, &rest_lock);
    pthread_mutex_unlock(&rest_lock);
}

static void *watch(void *unused) {
    (void)unused;
    static struct {
        uint64_t turn;
        int looks;
    } seen[MOST_WORKERS];
    int quiet = 0;
    for (unsigned count = 1;; count++) {
        struct timespec pause = {0, LOOK_EVERY};
        nanosleep(&pause, NULL);
        bool busy = false;
        Chain woken = {0};
        for (int i = atomic_load(&open_seats) - 1; i >= 0; i--) {
            uint64_t turn = atomic_load(&seats[i].turn);
            if (turn % 2 != 0) busy = true;
            // One that has tasks enough may not ask for long.
            if (!atomic_exchange(&seats[i].looked, false) && turn % 2 != 0) look(&seats[i], 0, &woken);
            if (count % LOOKS_WHOLE != 0) continue;
            if (turn != seen[i].turn) {
                seen[i].turn = turn;
                seen[i].looks = 0;
                continue;
            }
            // Its worker is with one task since the last look, or the
            // system has let it do nothing between two, as on a machine
            // with more to do than processors: a worker that sleeps
            // leaves no queue. What waits for the worker is for the
            // others, who take from it only when they have nothing else.
            // If it goes on with a task, the seat gets a new worker.
            Chain left = take(&seats[i].queue, INT32_MAX);
            append(&common, &left);
            if (turn % 2 != 0 && ++seen[i].looks >= LOOKS_HELD) {
                pthread_mutex_lock(&crew_lock);
                worker_start(&seats[i], turn);
                pthread_mutex_unlock(&crew_lock);
            }
        }
        bool uncovered = atomic_load(&soonest) < atomic_load(&covered);
        // Who looked at the clock for those that sleep runs a task, or
        // nobody sleeps.
        if (uncovered) due(&woken);
        append(&common, &woken);
        if (uncovered || any_queued()) rouse();
        if (busy || uncovered) quiet = 0;
        else if (++quiet >= LOOKS_IDLE) rest();
    }
    return NULL;
}

static int processors(void) {
    // For tests, and for a program that shares its machine.
    const char *asked = getenv("NEXUS_TASK_WORKERS");
    long count = asked != NULL ? strtol(asked, NULL, 10) : 0;
#ifdef __linux__
    cpu_set_t set;
    if (count < 1 && sched_getaffinity(0, sizeof set, &set) == 0) count = CPU_COUNT(&set);
#endif
    if (count < 1) count = sysconf(_SC_NPROCESSORS_ONLN);
    return count < 1 ? 1 : count > MOST_WORKERS ? MOST_WORKERS : (int)count;
}

static pthread_mutex_t starting = PTHREAD_MUTEX_INITIALIZER;
static _Atomic bool working;

// The thread that watches, and the first seat. What could not be had,
// for want of a descriptor or a thread, is tried again with the next
// task.
static bool start_work(void) {
    static bool watched;
    wanted = processors();
#ifdef __linux__
    if (bell < 0) bell = eventfd(1, EFD_NONBLOCK | EFD_CLOEXEC);
    if (bell < 0) return false;
#endif
    if (!watched) {
        pthread_t thread;
        if (pthread_create(&thread, NULL, watch, NULL) != 0) return false;
        pthread_detach(thread);
        watched = true;
    }
    return seat_open();
}

// Runs `entry(context)` as a task. False without memory for one, and
// then `entry` is not called.
int32_t nxrt_task_start(void (*entry)(void *), void *context) {
    if (!atomic_load(&working)) {
        pthread_mutex_lock(&starting);
        if (!atomic_load(&working)) atomic_store(&working, start_work());
        pthread_mutex_unlock(&starting);
        if (!atomic_load(&working)) return 0;
    }
    Task *task = calloc(1, sizeof *task);
    if (task == NULL) return 0;
    task->stack = stack_kept();
    if (task->stack == NULL) task->stack = stack_new();
    task->flow = nxrt_flow_new(task);
    if (task->stack == NULL || task->flow == NULL) {
        if (task->stack != NULL) stack_give_back(task->stack);
        nxrt_flow_free(task->flow);
        free(task);
        return 0;
    }
    task->entry = entry;
    task->context = context;
    atomic_init(&task->state, READY);
    atomic_init(&task->until, NEVER);
    atomic_init(&task->key, NEVER);
    prepare(&task->registers, task->stack + guard_bytes() + STACK_BYTES, task_main, task);
#ifdef NX_TSAN
    task->fiber = __tsan_create_fiber(0);
#endif
    push_one(task);
    return 1;
}

// Puts the task that asks down until `fd` (or -1 for none) is ready
// for `events`, `wait` nanoseconds have passed (below zero: no end), or
// somebody wakes it. 1 if the descriptor was ready; 0 if it may be for
// any reason or none, and the caller looks at what it waits for and
// asks again; -1, without a wait, if the system cannot watch the
// descriptor.
int32_t nxrt_task_park(int32_t fd, int32_t events, int64_t wait) {
    Task *task = nxrt_task_self();
    if (wait >= 0) {
        int64_t now = steady_nanos();
        wake_at(task, wait >= NEVER - now ? NEVER - 1 : now + wait);
    }
    if (fd >= 0) {
        int waits = await(task, fd, (short)events);
        if (waits <= 0) {
            atomic_store(&task->until, NEVER);
            return waits < 0 ? -1 : 1;
        }
    }
    leave(task);
    atomic_store(&task->until, NEVER);
    return fd >= 0 && await_end(task, fd);
}

// Lets the tasks that can run go first.
void nxrt_task_yield(void) {
    Task *task = nxrt_task_self();
    task->yields = true;
    leave(task);
}

// The same for a task that has something to do and may go on having it
// for ever: only once it has had its worker for a while.
void nxrt_task_share(void) {
    if (steady_nanos() - taken_up_at() > SHARE) nxrt_task_yield();
}

// Has one task look again at what it waits for: a request to stop does
// this for each task of its group.
void nxrt_task_wake(void *task) {
    if (take_up(task)) push_one(task);
}

// The same in two steps, for who holds a lock that the task needs next:
// the first is to be done with the lock held, since the task may end once
// it can have it, and the second, which may take a call of the system,
// after it was let go of. The task then goes before those that wait for
// a worker. False if there is no second step to do.
bool nxrt_task_wake_begin(void *task) { return take_up(task); }

void nxrt_task_wake_end(void *task) {
    Chain one = {0};
    add(&one, task);
    put(near_queue(), &one, true);
    rouse();
}

// The second step for a task that is in no hurry: it goes behind those
// that can run here, and has what each of them leaves for it when its turn
// comes. Another worker takes it only if that is late.
void nxrt_task_wake_behind(void *handle) {
    Task *task = handle;
    task->queued = FRESH;
    Chain one = {0};
    add(&one, task);
    append(near_queue(), &one);
    if (this_seat() != NULL) offer();
    else rouse();
}

// ---- for who looks (`std/inspect`) ----

// 0 if the task runs, and since when; 1 if it waits; 2 if it can run and
// is in a queue. The caller sees to it that the task does not end.
int32_t nxrt_task_doing(void *handle, int64_t *since) {
    Task *task = handle;
    int state = atomic_load(&task->state);
    if (state == PARKED) return 1;
    if (state == READY) return 2;
    *since = atomic_load_explicit(&task->taken, memory_order_relaxed);
    return 0;
}

// How many processors the tasks share, how many threads run them, how
// many of those run one now, and how many tasks are in the queues. All 0
// before the first task, and if tasks are threads.
void nxrt_task_crew(int64_t *into) {
    int open = atomic_load(&open_seats);
    int64_t threads = 0, running = 0, queued = atomic_load(&common.count);
    for (int i = 0; i < open; i++) {
        running += atomic_load(&seats[i].turn) % 2 != 0;
        queued += atomic_load(&seats[i].queue.count);
    }
    pthread_mutex_lock(&crew_lock);
    for (int i = 0; i < MOST_WORKERS; i++) threads += crew[i].used;
    into[0] = open > 0 ? wanted : 0;
    pthread_mutex_unlock(&crew_lock);
    // One whose seat went to another still runs its task.
    into[1] = threads;
    into[2] = running + (threads > open ? threads - open : 0);
    into[3] = queued;
}

// ---- a place to wait for a change ----

// Like a condition of pthread, for tasks and threads both.
typedef struct Waiter {
    Task *task;
    // `link` points at what points here, and is NULL once taken out.
    struct Waiter *next, **link;
} Waiter;

typedef struct {
    pthread_cond_t threads;
    // The tasks that wait, the first to come first; `end` is where the
    // next is put.
    Waiter *tasks, **end;
} Place;

void *nxrt_place_new(void) {
    Place *place = calloc(1, sizeof *place);
    if (place == NULL || pthread_cond_init(&place->threads, NULL) != 0) nxrt_die("out of memory", 0);
    place->end = &place->tasks;
    return place;
}

void nxrt_place_free(void *handle) {
    Place *place = handle;
    pthread_cond_destroy(&place->threads);
    free(place);
}

// Called with the guard held.
static void take_out(Place *place, Waiter *waiter) {
    *waiter->link = waiter->next;
    if (waiter->next != NULL) waiter->next->link = waiter->link;
    else place->end = waiter->link;
    waiter->link = NULL;
}

// Called with `guard` held: lets go of it, waits to be woken or for
// `wait` nanoseconds (below zero: no end), and holds it again. As with
// a condition, it may return for neither.
void nxrt_place_wait(void *handle, pthread_mutex_t *guard, int64_t wait) {
    Place *place = handle;
    Task *task = nxrt_task_self();
    if (task != NULL) {
        Waiter waiter = {task, NULL, place->end};
        *place->end = &waiter;
        place->end = &waiter.next;
        pthread_mutex_unlock(guard);
        nxrt_task_park(-1, 0, wait);
        pthread_mutex_lock(guard);
        if (waiter.link != NULL) take_out(place, &waiter);
    } else if (wait < 0) {
        pthread_cond_wait(&place->threads, guard);
    } else {
        struct timespec at;
        clock_gettime(CLOCK_REALTIME, &at);
        int64_t nanos = at.tv_nsec + wait % 1000000000;
        at.tv_sec += wait / 1000000000 + nanos / 1000000000;
        at.tv_nsec = nanos % 1000000000;
        pthread_cond_timedwait(&place->threads, guard, &at);
    }
}

// Wakes all that wait at the place. Called with the guard held.
void nxrt_place_wake(void *handle) {
    Place *place = handle;
    pthread_cond_broadcast(&place->threads);
    while (place->tasks != NULL) {
        Waiter *waiter = place->tasks;
        Task *task = waiter->task;
        take_out(place, waiter);
        // Who wakes it mostly waits soon, for its answer or for the next
        // piece of work, and then the two pass one processor to each other.
        if (take_up(task)) nxrt_task_wake_behind(task);
    }
}
