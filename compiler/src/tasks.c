// Tasks that cost little (docs/31-light-tasks.md): each has a stack of
// its own and is put down and taken up here, not by the system. Off
// unless the environment variable NEXUS_TASKS is set.
//
// One worker thread runs the tasks, one at a time, in the order in
// which they became able to go on. A task goes on until it waits, and
// every wait of the library ends in `nxrt_task_park`. A wait that does
// not, such as one in an `extern` C function, holds the worker and all
// the tasks with it.

#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#ifdef __linux__
#include <sys/epoll.h>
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

enum { READY, RUNNING, PARKED };

typedef struct Task {
    Registers registers;
    // The mapping: a guard, then `STACK_BYTES` of stack.
    char *stack;
    void (*entry)(void *);
    void *context;
    // What the runtime keeps for each thread, for this task.
    void *flow;
    // Its place among those that can run.
    struct Task *next;
    // While it is put down, what takes it up again: its place in the
    // heap of times, counted from 1, or 0 without one; and its place
    // among those that wait for the same descriptor.
    size_t timer;
    struct Task *same_next, **same_link;
    int state;
    // Woken while it was not yet put down, so it is not to be.
    bool poked;
    bool done;
    // What ends the wait: the socket, or -1, and the time on the steady
    // clock, or -1.
    int fd;
    short events;
    int64_t until;
#ifdef NX_ASAN
    void *fake_stack;
#endif
#ifdef NX_TSAN
    void *fiber;
#endif
} Task;

// As much stack as the first thread of a program usually has, as a
// task that is a thread gets. The system gives the memory as it is
// used.
#define STACK_BYTES ((size_t)8 << 20)
// The stacks of tasks that ended, kept for the next ones. They keep
// the pages that were used.
#define SPARE_STACKS 64

// Guards everything below and the states and places of the tasks.
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static Task *first, *last;  // can run
static Task *running;
// The worker sleeps in the poller, and is woken by a byte in the pipe.
static bool asleep;
static int wake_read, wake_write;
static char *spare[SPARE_STACKS];
static int spare_count;

// The tasks that wait until a time, the soonest first: a binary heap.
static Task **times;
static size_t time_count, time_room;

// For each descriptor, the tasks that wait for it and what the poller
// was last asked about it.
typedef struct {
    Task *tasks;
    short events;
} Descriptor;
static Descriptor *descriptors;
static size_t descriptor_count;

// `kqueue` on macOS, `epoll` on Linux.
static int poller;

static bool enabled;

__attribute__((constructor)) static void read_choice(void) {
#ifdef NX_TASKS
    enabled = getenv("NEXUS_TASKS") != NULL;
#endif
}

int32_t nxrt_tasks(void) { return enabled; }

static Registers worker_registers;
static _Thread_local Task *mine;
#ifdef NX_ASAN
// The stack of the worker, learnt at the first switch from it.
static const void *worker_stack;
static size_t worker_stack_bytes;
#endif
#ifdef NX_TSAN
static void *worker_fiber;
#endif

// The task that asks, or NULL if a thread does. Never inlined: the
// answer is another after a wait.
__attribute__((noinline)) void *nxrt_task_self(void) {
    __asm__ volatile("" ::: "memory");
    return mine;
}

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

// Called without the lock.
static void stack_give_back(char *base) {
#ifdef NX_ASAN
    // The last frames of the task never returned.
    __asan_unpoison_memory_region(base + guard_bytes(), STACK_BYTES);
#endif
    pthread_mutex_lock(&lock);
    if (spare_count < SPARE_STACKS) {
        spare[spare_count++] = base;
        base = NULL;
    }
    pthread_mutex_unlock(&lock);
    if (base != NULL) {
#ifdef NX_ASAN
        __lsan_unregister_root_region(base + guard_bytes(), STACK_BYTES);
#endif
        munmap(base, guard_bytes() + STACK_BYTES);
    }
}

static void *larger(void *block, size_t bytes) {
    block = realloc(block, bytes);
    if (block == NULL) nxrt_die("out of memory", 0);
    return block;
}

// Called with the lock held.
static void can_run(Task *task) {
    task->state = READY;
    task->next = NULL;
    if (last == NULL) first = task;
    else last->next = task;
    last = task;
}

// ---- the times ----

static void time_put(size_t at, Task *task) {
    times[at] = task;
    task->timer = at + 1;
}

// Moves the task at `at` up or down until the heap is in order again.
static void time_settle(size_t at) {
    Task *task = times[at];
    while (at > 0 && task->until < times[(at - 1) / 2]->until) {
        time_put(at, times[(at - 1) / 2]);
        at = (at - 1) / 2;
    }
    for (;;) {
        size_t below = 2 * at + 1;
        if (below >= time_count) break;
        if (below + 1 < time_count && times[below + 1]->until < times[below]->until) below++;
        if (times[below]->until >= task->until) break;
        time_put(at, times[below]);
        at = below;
    }
    time_put(at, task);
}

static void time_add(Task *task) {
    if (time_count == time_room) {
        time_room = time_room * 2 + 64;
        times = larger(times, time_room * sizeof *times);
    }
    time_put(time_count++, task);
    time_settle(time_count - 1);
}

static void time_remove(Task *task) {
    size_t at = task->timer;
    if (at == 0) return;
    at--;
    task->timer = 0;
    if (at == --time_count) return;
    time_put(at, times[time_count]);
    time_settle(at);
}

// ---- the descriptors ----

// Asks the poller to tell once when `fd` is ready for `events`, as
// `poll` names them. Asked anew each time: a descriptor that was closed
// and opened again is not in the poller any more, and nothing here is
// told of that. False if the poller cannot watch it.
static bool arm(int fd, short events) {
#ifdef __linux__
    struct epoll_event event = {0};
    event.events = EPOLLONESHOT | ((events & POLLIN) ? EPOLLIN : 0) | ((events & POLLOUT) ? EPOLLOUT : 0);
    event.data.fd = fd;
    if (epoll_ctl(poller, EPOLL_CTL_MOD, fd, &event) == 0) return true;
    return errno == ENOENT && epoll_ctl(poller, EPOLL_CTL_ADD, fd, &event) == 0;
#else
    struct kevent changes[2];
    int count = 0;
    if (events & POLLIN) EV_SET(&changes[count++], fd, EVFILT_READ, EV_ADD | EV_ONESHOT, 0, 0, NULL);
    if (events & POLLOUT) EV_SET(&changes[count++], fd, EVFILT_WRITE, EV_ADD | EV_ONESHOT, 0, 0, NULL);
    return kevent(poller, changes, count, NULL, 0, NULL) == 0;
#endif
}

// Called with the lock held.
static void descriptor_remove(Task *task) {
    if (task->same_link == NULL) return;
    *task->same_link = task->same_next;
    if (task->same_next != NULL) task->same_next->same_link = task->same_link;
    task->same_link = NULL;
}

// Called with the lock held.
static void take_up(Task *task) {
    time_remove(task);
    descriptor_remove(task);
    can_run(task);
}

// Puts a task down with what takes it up again. Called with the lock
// held, on the worker.
static void put_down(Task *task) {
    task->state = PARKED;
    if (task->until >= 0) time_add(task);
    if (task->fd < 0) return;
    if ((size_t)task->fd >= descriptor_count) {
        size_t count = (size_t)task->fd * 2 + 64;
        // The lists point back into the table that moves.
        descriptors = larger(descriptors, count * sizeof *descriptors);
        memset(descriptors + descriptor_count, 0, (count - descriptor_count) * sizeof *descriptors);
        descriptor_count = count;
        for (size_t fd = 0; fd < count; fd++) {
            if (descriptors[fd].tasks != NULL) descriptors[fd].tasks->same_link = &descriptors[fd].tasks;
        }
    }
    Descriptor *at = &descriptors[task->fd];
    task->same_next = at->tasks;
    if (at->tasks != NULL) at->tasks->same_link = &task->same_next;
    task->same_link = &at->tasks;
    at->tasks = task;
    at->events |= task->events;
    // What the poller cannot watch is for the task to look at itself.
    if (!arm(task->fd, at->events)) take_up(task);
}

// `fd` is ready for `events`: those that wait for that are taken up,
// and the poller is asked again for the others. Called with the lock
// held.
static void ready(int fd, short events) {
    if ((size_t)fd >= descriptor_count) return;
    Descriptor *at = &descriptors[fd];
    short rest = 0;
    for (Task *task = at->tasks, *next; task != NULL; task = next) {
        next = task->same_next;
        if (task->events & events) take_up(task);
        else rest |= task->events;
    }
    at->events = rest;
    if (rest != 0 && !arm(fd, rest)) {
        while (at->tasks != NULL) take_up(at->tasks);
        at->events = 0;
    }
}

// Called with the lock held.
static void rouse(void) {
    if (!asleep) return;
    asleep = false;
    // The pipe does not block, and one that is full wakes already.
    (void)!write(wake_write, "", 1);
}

// Gives the processor back to the worker, from the task that runs. It
// returns when the task is taken up again; a task that is done is not.
static void leave(Task *task) {
#ifdef NX_ASAN
    __sanitizer_start_switch_fiber(task->done ? NULL : &task->fake_stack, worker_stack, worker_stack_bytes);
#endif
#ifdef NX_TSAN
    __tsan_switch_to_fiber(worker_fiber, 0);
#endif
    nxrt_switch(&task->registers, &worker_registers);
#ifdef NX_ASAN
    __sanitizer_finish_switch_fiber(task->fake_stack, &worker_stack, &worker_stack_bytes);
#endif
}

static void task_main(void *argument) {
    Task *task = argument;
#ifdef NX_ASAN
    __sanitizer_finish_switch_fiber(NULL, &worker_stack, &worker_stack_bytes);
#endif
    task->entry(task->context);
    task->done = true;
    leave(task);
}

// On the worker: the task goes on until it waits or ends.
static void run(Task *task) {
    pthread_mutex_lock(&lock);
    task->state = RUNNING;
    task->poked = false;
    running = task;
    pthread_mutex_unlock(&lock);
    mine = task;
    nxrt_flow_use(task->flow);
#ifdef NX_ASAN
    void *fake_stack = NULL;
    __sanitizer_start_switch_fiber(&fake_stack, task->stack + guard_bytes(), STACK_BYTES);
#endif
#ifdef NX_TSAN
    __tsan_switch_to_fiber(task->fiber, 0);
#endif
    nxrt_switch(&worker_registers, &task->registers);
#ifdef NX_ASAN
    __sanitizer_finish_switch_fiber(fake_stack, NULL, NULL);
#endif
    nxrt_flow_use(NULL);
    mine = NULL;
    pthread_mutex_lock(&lock);
    running = NULL;
    if (!task->done) {
        if (task->poked) can_run(task);
        else put_down(task);
        pthread_mutex_unlock(&lock);
        return;
    }
    pthread_mutex_unlock(&lock);
#ifdef NX_TSAN
    __tsan_destroy_fiber(task->fiber);
#endif
    stack_give_back(task->stack);
    nxrt_flow_free(task->flow);
    free(task);
}

// How many sockets one look of the worker takes up at most; the others
// are there at the next.
#define AT_ONCE 256

// Waits until a task that is put down can go on, or only looks if one
// can already.
static void look_for_parked(void) {
    pthread_mutex_lock(&lock);
    // Nanoseconds until the soonest time, or -1 without one.
    int64_t left = -1;
    if (first != NULL) {
        left = 0;
    } else if (time_count > 0) {
        left = times[0]->until - steady_nanos();
        if (left < 0) left = 0;
        // The system does not take every number that fits: it looks again.
        if (left > 1000000000000) left = 1000000000000;
    }
    asleep = left != 0;
    pthread_mutex_unlock(&lock);

#ifdef __linux__
    struct epoll_event events[AT_ONCE];
    // Rounded up, so that a short wait is not a busy loop.
    int count = epoll_wait(poller, events, AT_ONCE, left < 0 ? -1 : (int)((left + 999999) / 1000000));
#else
    struct kevent events[AT_ONCE];
    struct timespec time = {(time_t)(left / 1000000000), (long)(left % 1000000000)};
    int count = kevent(poller, NULL, 0, events, AT_ONCE, left < 0 ? NULL : &time);
#endif
    // To go on would be to ask the same again for ever.
    if (count < 0 && errno != EINTR) nxrt_die("the system cannot wait for the sockets of the tasks", 0);

    pthread_mutex_lock(&lock);
    asleep = false;
    for (int i = 0; i < count; i++) {
#ifdef __linux__
        int fd = events[i].data.fd;
        // A fault or a close is for whoever waits, for either.
        short what = (events[i].events & (EPOLLERR | EPOLLHUP)) ? POLLIN | POLLOUT
            : ((events[i].events & EPOLLIN) ? POLLIN : 0) | ((events[i].events & EPOLLOUT) ? POLLOUT : 0);
#else
        int fd = (int)events[i].ident;
        short what = events[i].flags & EV_ERROR ? POLLIN | POLLOUT : events[i].filter == EVFILT_WRITE ? POLLOUT : POLLIN;
#endif
        if (fd == wake_read) {
            char bytes[64];
            while (read(wake_read, bytes, sizeof bytes) > 0) {
            }
        } else {
            ready(fd, what);
        }
    }
    int64_t now = steady_nanos();
    while (time_count > 0 && times[0]->until <= now) take_up(times[0]);
    pthread_mutex_unlock(&lock);
}

static void *work(void *unused) {
    (void)unused;
#ifdef NX_TSAN
    worker_fiber = __tsan_get_current_fiber();
#endif
    for (;;) {
        // Those that can run now; what becomes able meanwhile is for
        // the next round, so that sockets and times are looked at also
        // when some task is always able to run.
        pthread_mutex_lock(&lock);
        Task *batch = first;
        first = last = NULL;
        pthread_mutex_unlock(&lock);
        while (batch != NULL) {
            Task *task = batch;
            batch = task->next;
            run(task);
        }
        look_for_parked();
    }
    return NULL;
}

static pthread_mutex_t starting = PTHREAD_MUTEX_INITIALIZER;
static bool working;

static void start_worker(void) {
    int ends[2];
    if (pipe(ends) != 0) return;
    for (int i = 0; i < 2; i++) {
        fcntl(ends[i], F_SETFD, FD_CLOEXEC);
        fcntl(ends[i], F_SETFL, fcntl(ends[i], F_GETFL) | O_NONBLOCK);
    }
    wake_read = ends[0];
    wake_write = ends[1];
    // The pipe stays in the poller: it is told of as long as it has
    // something to read.
#ifdef __linux__
    poller = epoll_create1(EPOLL_CLOEXEC);
    struct epoll_event event = {0};
    event.events = EPOLLIN;
    event.data.fd = wake_read;
    bool watching = poller >= 0 && epoll_ctl(poller, EPOLL_CTL_ADD, wake_read, &event) == 0;
#else
    poller = kqueue();
    if (poller >= 0) fcntl(poller, F_SETFD, FD_CLOEXEC);
    struct kevent change;
    EV_SET(&change, wake_read, EVFILT_READ, EV_ADD, 0, 0, NULL);
    bool watching = poller >= 0 && kevent(poller, &change, 1, NULL, 0, NULL) == 0;
#endif
    pthread_t thread;
    if (!watching || pthread_create(&thread, NULL, work, NULL) != 0) {
        if (poller >= 0) close(poller);
        close(ends[0]);
        close(ends[1]);
        return;
    }
    pthread_detach(thread);
    working = true;
}

// Runs `entry(context)` as a task. False without memory for one, and
// then `entry` is not called.
int32_t nxrt_task_start(void (*entry)(void *), void *context) {
    // A worker that could not be started, for want of a descriptor or
    // a thread, is tried again with the next task.
    pthread_mutex_lock(&starting);
    if (!working) start_worker();
    bool ready_to_run = working;
    pthread_mutex_unlock(&starting);
    if (!ready_to_run) return 0;
    Task *task = calloc(1, sizeof *task);
    if (task == NULL) return 0;
    pthread_mutex_lock(&lock);
    task->stack = spare_count > 0 ? spare[--spare_count] : NULL;
    pthread_mutex_unlock(&lock);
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
    task->fd = -1;
    task->until = -1;
    prepare(&task->registers, task->stack + guard_bytes() + STACK_BYTES, task_main, task);
#ifdef NX_TSAN
    task->fiber = __tsan_create_fiber(0);
#endif
    pthread_mutex_lock(&lock);
    can_run(task);
    rouse();
    pthread_mutex_unlock(&lock);
    return 1;
}

// Puts the task that asks down until `fd` (or -1 for none) is ready
// for `events`, `wait` nanoseconds have passed (below zero: no end), or
// somebody wakes it. It may return for none of these: the caller looks
// at what it waits for, and asks again.
void nxrt_task_park(int32_t fd, int32_t events, int64_t wait) {
    Task *task = nxrt_task_self();
    task->fd = fd;
    task->events = (short)events;
    int64_t now = steady_nanos();
    task->until = wait < 0 ? -1 : wait > INT64_MAX - now ? INT64_MAX : now + wait;
    leave(task);
}

// Lets the tasks that can run go first.
void nxrt_task_yield(void) {
    Task *task = nxrt_task_self();
    pthread_mutex_lock(&lock);
    task->poked = true;
    pthread_mutex_unlock(&lock);
    task->fd = -1;
    task->until = -1;
    leave(task);
}

// Called with the lock held.
static void wake(Task *task) {
    if (task->state == PARKED) {
        take_up(task);
        rouse();
    } else {
        task->poked = true;
    }
}

// Has one task look again at what it waits for: a request to stop does
// this for each task of its group.
void nxrt_task_wake(void *task) {
    pthread_mutex_lock(&lock);
    wake(task);
    pthread_mutex_unlock(&lock);
}

// ---- a place to wait for a change ----

// Like a condition of pthread, for tasks and threads both.
typedef struct Waiter {
    Task *task;
    // What the task waits for there, for `nxrt_place_wake_turn`.
    uint64_t turn;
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
void nxrt_place_wait(void *handle, pthread_mutex_t *guard, int64_t wait, uint64_t turn) {
    Place *place = handle;
    Task *task = nxrt_task_self();
    if (task != NULL) {
        Waiter waiter = {task, turn, NULL, place->end};
        *place->end = &waiter;
        place->end = &waiter.next;
        pthread_mutex_unlock(guard);
        for (;;) {
            nxrt_task_park(-1, 0, wait);
            pthread_mutex_lock(guard);
            // A turn is not given up. Woken without one, as by a request
            // to stop, the task keeps its place in the line: asking again
            // from the end would leave the line out of order, and
            // `nxrt_place_wake_turn` to search all of it each time. (No
            // turn waited for is 0: who asks first has it at once.)
            if (turn == 0 || waiter.link == NULL) break;
            pthread_mutex_unlock(guard);
        }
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

static void wake_waiter(Place *place, Waiter *waiter) {
    Task *task = waiter->task;
    take_out(place, waiter);
    pthread_mutex_lock(&lock);
    wake(task);
    pthread_mutex_unlock(&lock);
}

// Wakes all that wait at the place. Called with the guard held.
void nxrt_place_wake(void *handle) {
    Place *place = handle;
    pthread_cond_broadcast(&place->threads);
    while (place->tasks != NULL) wake_waiter(place, place->tasks);
}

// Wakes the task that waits for `turn`, of which there is at most one,
// and every thread: the threads look for themselves whose turn it is.
// Called with the guard held.
void nxrt_place_wake_turn(void *handle, uint64_t turn) {
    Place *place = handle;
    pthread_cond_broadcast(&place->threads);
    // Turns are asked for in order, so it is at or near the front.
    for (Waiter *waiter = place->tasks; waiter != NULL; waiter = waiter->next) {
        if (waiter->turn == turn) {
            wake_waiter(place, waiter);
            return;
        }
    }
}
