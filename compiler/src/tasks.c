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

_Noreturn void nxrt_die(const char *message, int32_t line);
void *nxrt_flow_new(void);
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
    // Its place among those that can run (`next` alone) or those that
    // are put down.
    struct Task *next, *before;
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
static Task *parked;
static Task *running;
// The worker sleeps in `poll`, and is woken by a byte in the pipe.
static bool asleep;
static int wake_read, wake_write;
static char *spare[SPARE_STACKS];
static int spare_count;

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

// Called with the lock held.
static void can_run(Task *task) {
    task->state = READY;
    task->next = NULL;
    if (last == NULL) first = task;
    else last->next = task;
    last = task;
}

// Called with the lock held.
static void take_from_parked(Task *task) {
    if (task->before != NULL) task->before->next = task->next;
    else parked = task->next;
    if (task->next != NULL) task->next->before = task->before;
    can_run(task);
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
        if (task->poked) {
            can_run(task);
        } else {
            task->state = PARKED;
            task->before = NULL;
            task->next = parked;
            if (parked != NULL) parked->before = task;
            parked = task;
        }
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

// What `poll` is asked: each descriptor once, however many tasks wait
// for it. The system refuses a longer list than the program may have
// open descriptors.
typedef struct {
    struct pollfd *set;
    size_t used, room;
    // For each descriptor, its place in `set`, or 0 for none.
    size_t *place;
    size_t places;
} Asked;

static void *larger(void *block, size_t bytes) {
    block = realloc(block, bytes);
    if (block == NULL) nxrt_die("out of memory", 0);
    return block;
}

static void ask(Asked *asked, int fd, short events) {
    if ((size_t)fd >= asked->places) {
        size_t places = (size_t)fd * 2 + 64;
        asked->place = larger(asked->place, places * sizeof *asked->place);
        memset(asked->place + asked->places, 0, (places - asked->places) * sizeof *asked->place);
        asked->places = places;
    }
    size_t at = asked->place[fd];
    if (at == 0) {
        if (asked->used == asked->room) {
            asked->room = asked->room * 2 + 16;
            asked->set = larger(asked->set, asked->room * sizeof *asked->set);
        }
        at = asked->place[fd] = asked->used++;
        asked->set[at] = (struct pollfd){fd, 0, 0};
    }
    asked->set[at].events |= events;
}

// Waits until a task that is put down can go on, or only looks if one
// can already. `poll` asks about every socket at every call; a poller
// of the system comes with the second stage of docs/31.
static void look_for_parked(Asked *asked) {
    pthread_mutex_lock(&lock);
    // The first place is the pipe that ends the sleep; no other
    // descriptor is it, so 0 can stand for "none" in `place`.
    if (asked->room == 0) {
        asked->room = 16;
        asked->set = larger(NULL, asked->room * sizeof *asked->set);
    }
    asked->set[0] = (struct pollfd){wake_read, POLLIN, 0};
    asked->used = 1;
    int64_t nearest = -1;
    for (Task *task = parked; task != NULL; task = task->next) {
        if (task->fd >= 0) ask(asked, task->fd, task->events);
        if (task->until >= 0 && (nearest < 0 || task->until < nearest)) nearest = task->until;
    }
    int millis = -1;
    if (first != NULL) {
        millis = 0;
    } else if (nearest >= 0) {
        // Rounded up, so that a short wait is not a busy loop, and no
        // longer than the system takes: it looks again.
        int64_t left = nearest - steady_nanos();
        millis = left <= 0 ? 0 : left > 1000000000000 ? 1000000 : (int)((left + 999999) / 1000000);
    }
    asleep = millis != 0;
    pthread_mutex_unlock(&lock);

    int ready = poll(asked->set, (nfds_t)asked->used, millis);
    // To go on would be to ask the same again for ever.
    if (ready < 0 && errno != EINTR && errno != EAGAIN) nxrt_die("the system cannot wait for the sockets of the tasks", 0);

    pthread_mutex_lock(&lock);
    asleep = false;
    if (ready > 0 && asked->set[0].revents != 0) {
        char bytes[64];
        while (read(wake_read, bytes, sizeof bytes) > 0) {
        }
    }
    int64_t now = steady_nanos();
    for (Task *task = parked, *next; task != NULL; task = next) {
        next = task->next;
        // One that was put down is in `asked`; those that were woken
        // meanwhile are not among the parked any more.
        bool seen = ready > 0 && task->fd >= 0 && (asked->set[asked->place[task->fd]].revents & (task->events | POLLERR | POLLHUP | POLLNVAL)) != 0;
        if (seen || (task->until >= 0 && now >= task->until)) take_from_parked(task);
    }
    pthread_mutex_unlock(&lock);
    for (size_t i = 1; i < asked->used; i++) asked->place[asked->set[i].fd] = 0;
}

static void *work(void *unused) {
    (void)unused;
#ifdef NX_TSAN
    worker_fiber = __tsan_get_current_fiber();
#endif
    Asked asked = {0};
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
        look_for_parked(&asked);
    }
    return NULL;
}

static pthread_once_t started = PTHREAD_ONCE_INIT;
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
    pthread_t thread;
    if (pthread_create(&thread, NULL, work, NULL) != 0) {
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
    pthread_once(&started, start_worker);
    if (!working) return 0;
    Task *task = calloc(1, sizeof *task);
    if (task == NULL) return 0;
    pthread_mutex_lock(&lock);
    task->stack = spare_count > 0 ? spare[--spare_count] : NULL;
    pthread_mutex_unlock(&lock);
    if (task->stack == NULL) task->stack = stack_new();
    task->flow = nxrt_flow_new();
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
        take_from_parked(task);
        rouse();
    } else {
        task->poked = true;
    }
}

// Wakes every task, to look again at what it waits for. A request to
// stop does this: which tasks it is for is not looked up.
void nxrt_tasks_wake(void) {
    if (!enabled) return;
    pthread_mutex_lock(&lock);
    while (parked != NULL) wake(parked);
    if (running != NULL) running->poked = true;
    pthread_mutex_unlock(&lock);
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
    Waiter *tasks;
} Place;

void *nxrt_place_new(void) {
    Place *place = calloc(1, sizeof *place);
    if (place == NULL || pthread_cond_init(&place->threads, NULL) != 0) nxrt_die("out of memory", 0);
    return place;
}

void nxrt_place_free(void *handle) {
    Place *place = handle;
    pthread_cond_destroy(&place->threads);
    free(place);
}

// Called with `guard` held: lets go of it, waits to be woken or for
// `wait` nanoseconds (below zero: no end), and holds it again. As with
// a condition, it may return for neither.
void nxrt_place_wait(void *handle, pthread_mutex_t *guard, int64_t wait) {
    Place *place = handle;
    Task *task = nxrt_task_self();
    if (task != NULL) {
        Waiter waiter = {task, place->tasks, &place->tasks};
        if (waiter.next != NULL) waiter.next->link = &waiter.next;
        place->tasks = &waiter;
        pthread_mutex_unlock(guard);
        nxrt_task_park(-1, 0, wait);
        pthread_mutex_lock(guard);
        if (waiter.link != NULL) {
            *waiter.link = waiter.next;
            if (waiter.next != NULL) waiter.next->link = waiter.link;
        }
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
        place->tasks = waiter->next;
        if (waiter->next != NULL) waiter->next->link = &place->tasks;
        waiter->link = NULL;
        pthread_mutex_lock(&lock);
        wake(waiter->task);
        pthread_mutex_unlock(&lock);
    }
}
