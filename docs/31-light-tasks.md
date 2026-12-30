# 31 — Tasks that cost little

**Status:** built, all four stages of section 7 (2026-12-28 to 30), and the default: tasks share a few threads unless the environment variable `NEXUS_TASKS` is `0`, which gives each a thread of its own, as before. The kill criterion (section 8) was measured after stage 3 and is met. The design was written on the first of these days and rests on a prototype (section 2); what the stages are as built is in sections 7.1 to 7.4, and section 7.5 is the first tuning after them. Sections 1 to 7.3 were written while threads were the default; "with `NEXUS_TASKS`" means there what is the default now. This is the second item of milestone M11 of `24-production-plan.md`; the first, threads that are kept, is built (`25-concurrency-threads.md`, section 3).

## 1. What there is with threads

A task is a thread of the system, with 8 MB of stack reserved. A thread that has done its task is kept for a second for the next. A connection that waits for its client holds no thread (`net.serve_turns`), so a quiet server is cheap. A task that waits *inside* a function, for a database, another service, a lock, or a channel, holds its thread for as long.

What that costs:

- memory for each task that waits: 29 KB on Linux, the kernel's part included (section 2);
- time: starting a thread cost 18 microseconds and waking one 10, on Linux in Docker (M11, first item). A server that answers one request for each connection is behind Elixir for that reason in the main;
- a limit of the system. On a Mac with macOS 27.3 (Apple M4 Max) a C program with 10,000 threads made the kernel panic and the machine restart. This was the prototype of section 2, not a NEXUS program, but a NEXUS program that starts that many tasks which wait would ask the same of the system. `http.Limits` allows 1,024 connections unless a program says more.

Done when, as the plan has it: 100,000 tasks that each wait on a connection run in one program, and one that computes without waiting does not stop the others.

## 2. What was measured

A prototype in C and 40 lines of arm64 assembly: tasks with a stack of their own, switched without the system. It is thrown away; it has no scheduler, and its tasks wait for nothing but a switch.

**Memory and time for each task that waits**, Linux arm64 in Docker (kernel 7.0.14), 2 KB of stack used:

| | thread | task of the prototype |
|---|---:|---:|
| memory, the kernel's included | 29 KB (10,000 threads, 3 runs) | 5.2 KB (100,000 tasks) |
| made and run to its wait | 8 to 10 µs | 0.7 to 2 µs |
| there and back between two, without a scheduler | | 11 to 13 ns |

On macOS arm64 a waiting task holds 16.2 KB, which is one page there, and a switch there and back 11 to 15 ns. Tried there with 10,000 tasks and no more.

**A failure on such a stack.** The unwinding of `26-failure-isolation.md` returned to its boundary on a stack that the program made itself, twice in one task, on macOS and on Linux.

**Stacks of 100,000 tasks.** A guard page under each stack, made as usual, splits the mapping: 200,023 mappings. A Linux system allows 65,530 of them unless it is told otherwise (the Docker used here allows 262,144, which is why it worked). `MADV_GUARD_INSTALL`, of Linux 6.13 and later, guards a page without a mapping of its own: 100,000 stacks of 8 MB each, with their guards, in 19 mappings, and a write into a guard was a fault.

**Checks in the compiled code**, which is how a scheduler takes the processor from a task that computes. A copy of the compiler was changed to read a flag before every jump back in a loop, or to compare the stack on entry to every function, or both. Six programs of the benchmarks and a loop that adds up a list; macOS, 21 runs of each in random order, medians:

| Program | flag in loops | check on entry | both |
|---|---:|---:|---:|
| sum of a list | +421% | +0.8% | +435% |
| parse | +26% | -0.3% | +26% |
| hashmap | +10% | +14% | +29% |
| sort | +3.9% | +1.9% | +5.6% |
| alloc, graph, churn | -7% to +0.4% | -3.5% to +0.1% | -6.5% to +0.8% |

The sum loop was slowed five times over because a read that may change on the way keeps LLVM from adding several numbers at once. (The gain of `graph` is not explained; it is the size of a change in where code lands.)

## 3. The design

**Tasks with stacks of their own, not functions rebuilt into state machines.** A task is put down by saving its registers and taken up by restoring them, in the runtime, from any depth of calls. The compiler builds a function that waits as it builds any other, and C code called from a task may wait too. The plan expected that this milestone "changes how the compiler builds every function that waits"; with this choice it does not.

**What a task holds:** its stack, its saved registers, its place in a queue, and what the runtime now keeps for each thread: the boundary of a failure and whether one is on its way, the queue of values that wait to be ended, what asks it to stop, its limit of time, and its shields. There are about ten such variables, in `runtime.c`.

**The scheduler:** as many worker threads as there are processors, one queue of tasks that can run, one poller (`kqueue` or `epoll`) that puts a task back into the queue when its socket is ready or its time has come. Work stealing and a queue for each worker were not to be in the first version; stage 3 has both, and a poller for each worker (section 7.3). `main` stays on the first thread of the program.

**What each wait becomes:**

| A task waits for | Today | Then |
|---|---|---|
| a socket (`std/net`, TLS) | the thread sleeps in `kevent` or `poll` | the task is put down; the poller wakes it |
| time (`time.sleep`, a limit) | the same | the same, with a timer |
| `sync.Mutex` | a lock of pthread | a lock that a task owns. A lock of pthread must be released by the thread that took it, and a task may go on on another |
| `sync.when`, a channel, the end of a group, `join` | a condition of pthread | a list of the tasks that wait |
| name lookup, files, SQLite, `extern` C that blocks | the thread blocks | the worker blocks; see section 4 |

## 4. A task that computes

No check is put into the code; section 2 shows what one costs. Instead, one thread watches the workers. If a worker has run the same task for 10 milliseconds while others are ready, another worker is started, and the system divides the processors between them, as it does between threads today. When the long task ends, the extra worker ends too. The same covers a C call that blocks.

What this gives up: there is a most number of workers (256 is proposed, well below what the Mac did not survive). With that many tasks that compute or block in C, the rest wait. A computing task still cannot be stopped, as today.

## 5. The stack

8 MB of addresses for each task, as a thread has now, so that what runs in `main` runs in a task. The system gives memory only for the pages a task has used. The guard is `MADV_GUARD_INSTALL` where the system has it and a protected page where it has not; on Linux before 6.13 with the usual limit on mappings that allows about 30,000 tasks. A function whose frame is larger than a page can step over a guard of one page, which is so for threads today as well: the generated code and the C code are compiled with stack probes, as they already were for threads. A stack that was used deep keeps its pages until it is given back with `madvise`, which is not built: at most 64 stacks of tasks that ended are kept, with their pages.

On Linux with `vm.overcommit_memory` set to 2 the reservations count as used, and far fewer tasks fit.

## 6. What can go wrong

- **A variable of a thread, read across a switch.** A C compiler may keep the address of a `_Thread_local` variable, or of `errno`, from before a call that moved the task to another thread. Every such read in the runtime goes through a function that is not inlined.
- **`extern` C that expects one thread.** A library that keeps something for each thread sees a task change threads between two waits. Such a library is used without a wait between, or from `main`.
- **The sanitizers** must be told of each switch (`__sanitizer_start_switch_fiber`, `__tsan_switch_to_fiber`), or they report faults that are not there.
- **A deadlock in C.** If every worker blocks in C and waits for what a queued task would do, and no more workers may be started, nothing moves.
- **The x86-64 switch** is a second piece of assembly. It was not written for the prototype.

## 7. Stages

Each ends with the whole suite, the address and thread sanitizers, and on both Linux and macOS.

1. **Built.** The switch for arm64 and x86-64, stacks with guards, what a thread keeps moved into a task, one worker, and every wait of the library putting its task down: sockets, time, locks, conditions, groups, channels. Threads stay the default; an environment variable runs the tests with tasks. The first form of this section had the waits in stage 2. With one worker, a task that waits for what a queued task is to do would then never go on, and the tests could not have been run with tasks.
2. **Built.** What the waits cost with many tasks: the poller of the system (`kqueue` or `epoll`) in place of `poll`, times that are not searched one by one, and waking only the tasks that a request to stop or a change is for.
3. **Built.** Several workers and the thread that watches them. The measurement of section 8 was made after it.
4. **Built**, but for the loop, which was measured and stays where it was (section 7.4). Tasks become the default, and `serve_turns` uses them for its loop too. The measurement of HTTP/2 (`33-http2.md`, section 8) speaks for it: with threads, a server on 4 processors let some of 1,000 connections that opened together wait for 1.5 s, and with tasks for no more than 7 ms; and a gRPC server with 512 open calls answers 3 to 5 times as much with tasks. Against it: with small requests on 4 processors, tasks answered 13 to 27% fewer in most cases.

### 7.1 Stage 1 as built

`compiler/src/tasks.c` has the switch, the stacks, the worker, and a place where tasks and threads wait for a change. `runtime.c` keeps what was a variable of each thread in one structure for each thread and each task. The compiler compiles both files with every program and builds the program as before; nothing is recompiled to change from one to the other.

- **Waits.** A task that waits on a socket or for time is put down in `nxrt_wait_fd`, where every such wait of the library already ended. A `sync.Mutex` of a program with tasks is a field that says who holds it, not a lock of pthread, so that a task can wait while it holds one; `when`, channels, `join`, and the end of a group wait through it. It is taken in the order it was asked for: a task goes on until it waits, so one that let go of a lock and asked again would else have it for ever. (Stage 3 changed this.) `serve_turns` waits for its set of sockets as for one socket.
- **Turns.** A wait lets the tasks that can run go first, also when what it waits for is there already, so that a listener that can never be emptied does not keep the worker.
- **A request to stop** wakes every task, and each looks again at what it waits for. (Stage 2 changed this.)
- **What holds the worker, and every task with it** until stage 3: a task that computes without waiting; one that reads a connection that never runs dry, or writes to one that never fills, since neither waits; a name lookup; reading a file or a pipe; `extern` C that blocks, among it the wait of SQLite for a locked database. A program whose task computes until another task has done something does not end.
- **One test of the library was changed**: it had a task that was to be slow compute for 100 ms; it now sleeps for them.
- **Tried**: a test of the suite runs a program that waits in every way with tasks and with threads and compares what they print, and counts the threads of 500 tasks that sleep, which are 2. A second program is run with tasks only, with 64 descriptors allowed: a lock that is taken again at once is handed on, 100 tasks on one socket all receive, and a task whose socket always has something lets another run. CI runs the suite a second time with `NEXUS_TASKS` set.

**Measured**, Linux arm64 in Docker (kernel 7.0.14, 16 processors), the same program with and without `NEXUS_TASKS`, medians of 5 runs:

| | threads | tasks of stage 1 |
|---|---:|---:|
| memory for each of 10,000 tasks that sleep, the kernel's included | 40 KB | 9 KB |
| to start and end those 10,000, beyond the time they sleep | 138 ms | 1,199 ms |
| there and back between two tasks over channels | 10.2 µs | 0.93 µs |

The second row is worse, and grows with the square of the number of tasks: 65 ms for 2,500, 232 ms for 5,000, 1.2 s for 10,000, and 6.8 s for 20,000 (medians of 3 runs). The worker looked through every task that was put down in every round. Stage 2 ended that.

### 7.2 Stage 2 as built

The worker no longer keeps one list of the tasks that are put down and looks through it.

- **Sockets** are watched by the poller of the system, `epoll` on Linux and `kqueue` on macOS, which tells which of them are ready. It is asked about a socket anew for each wait, since a socket that was closed and whose number was given out again is not the one it knew.
- **Times** are in a binary heap: the soonest is at the top, and a task is put in and taken out in as many steps as the heap is deep.
- **A change** to a lock, a channel, or a group is told to the tasks that wait at that place, not to all. A lock that is let go of wakes the one task whose turn it is. (Stage 3 changed this.)
- **A request to stop** wakes the tasks of the group that is asked to, and of the groups inside it.
- **One change to the library** that is not about tasks: a UDP socket no longer asks to share its address. On Linux that let two sockets have one port, also two that each asked for any free one, and one of the two then received nothing. The measurement below found it, with threads as with tasks.

**Measured** as in 7.1, medians of 5 runs:

| | threads | tasks of stage 2 |
|---|---:|---:|
| memory for each of 10,000 tasks that sleep, the kernel's included | 40 KB | 9 KB |
| to start and end those 10,000, beyond the time they sleep | 134 ms | 82 ms |
| there and back between two tasks over channels | 9.5 µs | 0.71 µs |

Starting and ending now grows with the number of tasks and not with its square: 36 ms for 2,500, 81 ms for 10,000, 134 ms for 20,000, 218 ms for 40,000, and 515 ms for 100,000 (medians of 3 runs). With a UDP socket for each task, each waiting for one packet, the program took 206 ms beyond its sleep with 10,000 tasks and 367 ms with 20,000; with threads it took 2.7 s with 10,000 (medians of 3 runs).

**A review that tried to break it** found that stage 2 had made one case slow: after a request to stop, tasks that waited for a lock went to the end of the line, and letting go of the lock then searched all of it each time, 2 s for 8,000 tasks against about 50 ms. They keep their places now. It found three hangs as well, which stage 1 had already: a task that was asked to stop and went on calling `receive`, and one that read again and again with no time to wait, never gave the worker up; and a worker that could not be started once, for want of a descriptor, was never tried again. A test holds each of the four.

What stage 2 leaves: a change to a channel wakes every task that waits for that channel, so many that receive from one channel are all woken by each value.

### 7.3 Stage 3 as built

- **Workers.** One for each processor that the program may use, or as many as `NEXUS_TASK_WORKERS` says. They are started as there is work for them. Each has a *seat*: a queue of the tasks that can run and a poller for the sockets of the tasks that were put down there. One poller for all was measured first; the workers spent a quarter of their time waiting for the lock that the system has on it. One more queue takes the tasks that no worker has woken, such as those that `main` starts.
- **Sharing.** A worker with nothing to do takes from that queue, then half of what another worker has, and then sleeps at its poller. Who puts a task into a queue wakes one worker that sleeps, and that one wakes the next if there is more than it takes. A worker with work at all times looks at its sockets, the times, and the common queue after 64 tasks or a millisecond.
- **A task that computes, or blocks in C.** One thread looks at the workers every 5 ms. The tasks behind one that has not changed its task since the last look go to the others, and after 10 to 15 ms its seat goes to a new worker, up to 256 threads. The old worker ends with its task. The thread that looks sleeps while nothing runs. A worker that the system stops between two tasks loses its queue to the others in the same way, and keeps its seat; until 2026-12-30 it kept the queue too. With one worker held for 0.9 seconds there on purpose, a client waited 1,010 ms for its first answer before that, 156 ms after it, and 170 ms with nobody held.
- **A task may go on on another thread** after every wait. Each variable of the thread in the runtime and in the C of `std` is read through a function that is not inlined, `errno` among them.
- **A lock** (`sync.Mutex`) goes to whoever asks when it is free, also before those that wait in line. One that waited and was woken for nothing for more than a millisecond is handed it. So the order in which it was asked for no longer holds, except with one worker and no wait inside the lock. Each time it is let go of, the next in line is woken, and goes before the other tasks that wait for a worker.

**What the measurement named.** At first some of 1,000 connections waited for one or two seconds, and 32 requests at once on each gave 1.2 million answers a second against 3.3 with threads. The cause was the lock, in four steps, each of which made a line that had once formed go on for ever: it was handed to those in line, who first had to wake; only one of them was on its way at a time; the lock beside it, which guards the line, was held while a worker was woken, which is a call of the system; and it had to be had before the lock could be let go of. While the line lasted, requests took more than a millisecond, for which `serve_turns` took their connections away from their tasks and served them itself, one after the other. In numbers, of 1,000 connections with one request each: 80,000 tasks stood in line in half a second, and now 4,000.

**Measured**, Linux arm64 in Docker (kernel 7.0.14, 16 processors, shared with the clients and an ordinary desktop), stage 2 and threads beside it, `examples/http` and `examples/http2`, `h2load` for 1.5 seconds, medians of 3 runs, thousands of requests a second:

| | threads | stage 2 | stage 3 |
|---|---:|---:|---:|
| HTTP/1.1, 16 connections | 384 | 191 | 487 |
| HTTP/1.1, 1,000 connections | 970 | 154 | 1,016 |
| HTTP/2, 16 connections | 331 | 133 | 389 |
| HTTP/2, 64 connections | 831 | 139 | 673 |
| HTTP/2, 1,000 connections | 683 | 100 | 696 |
| HTTP/2, 16 connections, 32 requests at once on each | 2,762 | 441 | 2,953 |
| HTTP/2, 64 connections, 32 at once | 3,993 | 444 | 3,579 |
| HTTP/2, 1,000 connections, 32 at once | 3,007 | 410 | 3,402 |

The longest wait of a request among 1,000 connections was 15 ms with one request at a time (stage 2: 1.5 s, threads: 25 ms) and 88 ms with 32 (stage 2: 2 s, threads: 121 ms). **With 64 and 256 connections tasks are 2 to 20% behind threads**, over HTTP/1.1 as over HTTP/2 (the table in section 8 of `33-http2.md`); the cause was not looked for then (section 7.5).

Between two tasks over channels, there and back takes 1.02 µs (stage 2: 0.70, threads: 8.9). To start and end 10,000 tasks takes 107 ms beyond their sleep (stage 2: 79).

**Checked:** the whole suite with threads and with tasks on macOS arm64, Debian 13, and Ubuntu 26.04 (Linux arm64); the tests of `sync`, `task`, `net`, HTTP, HTTP/2, and HTTPS, and three programs that wait in every way, compute, and fight for one lock, with tasks under AddressSanitizer and ThreadSanitizer on Linux arm64, with as many workers as processors, with 2, and the programs with 1. On x86-64 the same tests and programs ran without the sanitizers, under emulation. One test of HTTP/2 fails there with threads, in this version and in the one before it, which passes on a real x86-64 in CI.

ThreadSanitizer reports one thing, in about one of five runs of the tests of HTTP/2 over TLS, with threads (6 of 36 runs) as with tasks (7 of 36): two threads make a TLS context at the same time, and one reads in OpenSSL what the other has written there. OpenSSL is not built with the sanitizer, so its locks are not seen. With what OpenSSL itself does left out (`ignore_noninstrumented_modules=1`), 36 runs reported nothing.

ThreadSanitizer is told that a worker and its tasks are not in order with each other, so that it sees where two tasks need a lock. The variables of the thread, which they share for that reason alone, are left out of its checks (`OF_THREAD`).

**What stage 3 leaves:** a change to a channel still wakes every task that waits for it; a name lookup, a file, and SQLite hold a worker for as long as they take, and get the others another after 10 ms; the loop of `serve_turns` is a thread of its own if `main` calls it. A program that starts more tasks that compute than there are processors gets as many threads, up to 256.

### 7.4 Stage 4 as built

- **The default.** A program uses tasks when `NEXUS_TASKS` is unset or anything but `0`. With `0` each task is a thread, by the code that was there before stage 1. On a system or a processor other than macOS and Linux on arm64 and x86-64, tasks are threads whatever the variable says.
- **What a program may notice.** After a wait a task may be on another thread, so a C library that keeps something for each thread must not be left in the middle by a wait. `main` stays on the first thread. This is in `std/README.md`, with the way back.
- **The checks have changed sides.** `cargo test` runs with tasks, and CI runs it a second time with `NEXUS_TASKS=0`. The scripts for h2spec and gRPC run both ways too.

**The loop of `serve_turns` stays on the thread that calls it.** The plan was to put it on a task. Measured on Linux arm64 in Docker, `examples/http` and `examples/http2`, `h2load`, one request at a time on each connection, 3 runs, thousands of requests a second:

| | threads | tasks, loop on `main` | tasks, loop on a task |
|---|---:|---:|---:|
| 4 processors, HTTP/2, 16 connections | 342 to 348 | 250 | 246 to 255 |
| 4 processors, HTTP/2, 256 connections | 323 | 282 | 282 |
| 4 processors, HTTP/2, 1,000 connections | 325 | 283 | 283 |
| the same, the longest wait | 1,067 to 1,246 ms | 6 to 7 ms | 36 to 46 ms |
| 4 processors, HTTP/1.1, 256 connections | 452 | 442 | 430 |
| 16 processors, HTTP/2, 16 connections | 281 to 310 | 344 to 364 | 329 to 355 |
| 16 processors, HTTP/2, 256 connections | 705 | 612 | 608 |

On a task it answers no more, and among 1,000 connections the longest wait is six times as long.

**What the new default costs.** Small requests over HTTP/2 on few processors: up to 28% fewer than with threads (first row; 15.2 µs of processor time for each against 11.5). The cause was not looked for then; section 7.5 has it, and the numbers since.

**What it gives**, beside the table and the gRPC numbers of `33-http2.md`: to start a task from another and wait for it takes 1.2 µs on macOS (Apple M4 Max; threads 5.6), and from `main` 6.0 to 6.4 (threads 5.6 to 5.8). `task.map` over 2,000 times 4 short tasks took 48.6 ms on Linux (threads 54.6 to 66), and computing in it is as fast as before. The HTTP server and the service with SQLite of `benchmarks/http.py` and `service.py`, asked from 16 connections on macOS, answer as many requests as with threads, within 4% on connections kept open (2 runs each way, in turns).

**Checked**, with the default and with `NEXUS_TASKS=0`: the whole suite on macOS arm64, Debian 13, and Ubuntu 26.04 (Linux arm64); h2spec and gRPC, with the results of before; the tests of the packages `jwt` and `sqlite`. With the default: the tests against PostgreSQL, MySQL, Redis, and a stand-in for AWS, and the service of `examples/service` while its database restarts. The tests of `task`, `sync`, `net`, HTTP, HTTP/2, WebSocket, and publish and subscribe under AddressSanitizer and ThreadSanitizer, both ways: nothing but the report from inside OpenSSL that section 7.3 describes. With threads it now comes in most runs of the tests of HTTP/2 over TLS (9 of 12, and 8 of 12 before stage 4), and never with what OpenSSL itself does left out (0 of 12).

### 7.5 Tuning: a task stays with its worker

The first tuning of speed, begun 2026-12-30, after the milestones. It started from what stage 4 had cost: small requests on 4 processors, up to 28% fewer than with threads.

**The cause**, counted for each request of HTTP/2 with 16 connections: threads made 3.5 calls of the system and tasks 5.6. Of those, 1.55 were `epoll_ctl` and 0.62 `futex`. The first is the question to the poller, asked anew for each wait, and more than one because the task had moved to another worker, whose poller had to take the socket over. The second is `malloc` and `free` waiting for each other: what one thread has allocated another one freed. Both come from tasks that move. As soon as two sockets were ready at once, a second worker was woken for one of them.

**What changed**, all in `compiler/src/tasks.c`:

- **A connection is watched once**, from its first wait to its end, and the poller tells of whatever is new (`EPOLLET`, `EV_CLEAR`). This is right only because every read and write of a connection, also under TLS, is tried before it waits. A listener and a UDP socket wait first, and are asked about each time as before. While `serve_turns` watches a quiet connection, the poller of the tasks does not.
- **A task whose socket is ready stays in the queue where it was found.** Another worker takes it only once it has waited for 0.1 ms. A task that was started, or woken by a lock or a channel, can be taken at once, as before (section 7.6 changed this for channels), so a program that computes in many tasks spreads as fast as it did.
- **One idle worker looks at the queues of the others** every 0.1 ms, as long as there is something in them.
- **A worker that was idle for 0.1 ms in all, while others had tasks waiting, takes over a connection for good.** Without this, 16 connections on 16 workers stayed as they had fallen, two or three on some and none on others, and there were 30% fewer requests than before the change.
- **A worker whose task goes on for more than a millisecond** does not come to its sockets. Another one that is at work looks at them, and the thread that watches the workers does so every millisecond instead of every five.

**Measured**, Linux arm64 in Docker, `examples/http` and `examples/http2`, `h2load` for a second, medians of 5 runs that take turns, thousands of requests a second:

| | threads | tasks before | tasks now |
|---|---:|---:|---:|
| 4 processors, HTTP/2, 16 connections | 344 | 248 | 349 |
| 4 processors, HTTP/2, 256 | 324 | 272 | 380 |
| 4 processors, HTTP/2, 1,000 | 315 | 268 | 352 |
| 4 processors, HTTP/2, 16, 32 at once on each | 1,584 | 1,367 | 1,605 |
| 4 processors, HTTP/1.1, 16 | 445 | 363 | 511 |
| 4 processors, HTTP/1.1, 256 | 444 | 434 | 631 |
| 4 processors, HTTP/1.1, 1,000 | 422 | 437 | 625 |
| 16 processors, HTTP/2, 1 | 59 | 60 | 59 |
| 16 processors, HTTP/2, 16 | 316 | 380 | 432 |
| 16 processors, HTTP/2, 64 | 812 | 661 | 773 |
| 16 processors, HTTP/2, 256 | 756 | 633 | 964 |
| 16 processors, HTTP/2, 1,000 | 690 | 677 | 928 |
| 16 processors, HTTP/2, 16, 32 at once | 3,003 | 2,945 | 2,910 |
| 16 processors, HTTP/2, 256, 32 at once | 3,768 | 3,634 | 3,750 |
| 16 processors, HTTP/1.1, 16 | 421 | 518 | 502 |
| 16 processors, HTTP/1.1, 64 | 1,201 | 964 | 1,105 |
| 16 processors, HTTP/1.1, 256 | 1,146 | 1,008 | 1,399 |
| 16 processors, HTTP/1.1, 1,000 | 987 | 1,048 | 1,514 |

With 4 processors the server had them to itself; with 16 it shared them with `h2load`. The rows that are 1 to 3% lower are within the spread of the runs. The longest wait among 1,000 connections stayed between 5 and 13 ms; with threads and 4 processors it is over a second. 1,000 connections that ask 20 times a second each cost 5 to 8% less processor time. Quick requests beside three connections whose handlers compute for 2 or 20 ms: the slowest 1% took 1.8 and 1.4 ms, against 2.2 and 3.3 before. `task.map` over 64 pieces of 2 µs to 1 ms takes as long as it did.

**What it leaves:** 64 connections on 16 processors are 5 to 8% behind threads. gRPC did not change (section 7.6).

**Checked:** the whole suite both ways on macOS arm64, Debian 13, and Ubuntu 26.04; a new test for the numbers of closed connections, which fails if a close is not told to the poller; the tests of tasks and of the network under AddressSanitizer and ThreadSanitizer. ThreadSanitizer found one flag of a task that two sides wrote; it is atomic now, and 56 runs of the test that showed it reported nothing.

### 7.6 Tuning: a task waits for its connection and its mail

The second tuning, 2026-12-30, for what section 7.5 left: messages in gRPC calls that stay open. With 512 of them on 8 connections the server answered 0.46 times as many as Go.

**The cause.** A message comes on the connection, goes to the task of its call, and the answer comes back as mail for the connection (`29-waiting-connections.md`). Only the loop of `serve_turns` could wait for both the socket and the mail, so its one thread read and wrote for every connection with open calls. It was busy 96% of the time, and the other processors waited for it.

**What changed:**

- **A task that has a connection with mail keeps it** (`std/net.nx`). After its turn it waits itself, for the socket and for mail, for up to 5 ms, and only then gives the connection to the loop. Who posts wakes the task and not the loop. A connection without mail goes to the loop at once, as before, and so does every connection with `NEXUS_TASKS=0`: a thread cannot wait for both.
- **The loop hands parts of bodies over too** (`std/net/http2.nx`), from 256 bytes on, as it did with requests. It read them itself before, since a task would have given the connection back at once.
- **A task that a channel or a change under a lock wakes goes behind those that can run on the same worker** (`compiler/src/tasks.c`). Another worker takes it only once it has waited for 0.1 ms. Who sends mostly waits soon for the answer, and then the two pass one processor to each other in place of waking a second one.

**Measured**, Linux arm64 in Docker with 16 processors, `examples/http2/grpc.nx` asked by the gRPC library of Go, medians of 4 runs of a second that take turns:

| | before | now | Go |
|---|---:|---:|---:|
| messages in 512 open calls on 8 connections, thousands a second | 650 | 1,462 | 1,394 |
| the 99th of 100 (ms) | 3.9 | 0.8 | 2.4 |
| messages in 64 open calls on 1 connection, thousands a second | 508 | 540 | 583 |
| processor time of the server for each (µs) | 3.8 | 1.4 | 2.1 |
| calls, 512 at once on 8, thousands a second | 426 | 434 | 298 |
| calls, 64 at once on 1, thousands a second | 132 | 131 | 128 |

Two tasks that send a value to and fro over two channels take 0.46 µs for the way there and back, and took 1.1. What has no mail did not change: HTTP/1.1 and HTTP/2 with 16 to 256 connections, on 4 and on 16 processors, are within 3% of before, and so is a message to 10,000 streams or WebSockets, within 5%.

In the whole benchmark (`33-http2.md`, section 8), which ran after it, the first row is 1,400 against 1,360 of Go.

**What it leaves:** 64 open calls on one connection are 7 to 9% behind Go. The client of `std/net/http2` with 64 open calls on one connection sends 10% fewer messages than in the benchmark before the tuning (488,000 a second against 545,000), for half the processor time (1.6 µs against 3.4): the task that reads and the tasks of the calls now share one processor. A task that keeps its connection holds its stack for up to 5 ms after the last message.

**Checked:** the whole suite both ways on Debian 13, Ubuntu 26.04, and macOS arm64; h2spec and gRPC, both ways; the tests of tasks and of the network under AddressSanitizer and ThreadSanitizer, 96 runs without a report. Two new tests in `std/net_test.nx`: one posts and writes about when the task gives its connection to the loop, and one ends 60 connections while 180 tasks go on posting to them. The first fails if the task never keeps its connection, and if it is not forgotten when it lets go.

## 8. When to give it up

Decided before stage 1, measured after stage 3 on Linux arm64 in Docker, against the threads of the same build:

- 100,000 tasks, each waiting on a connection of its own, in one program, in at most 16 KB each with the kernel's memory;
- the server of the HTTP benchmark answers at least 10% more requests a second with a connection for each, and no more than 5% fewer with kept connections;
- the six programs are no more than 2% slower;
- with one computing task for each processor, a task that was waiting answers within 50 ms;
- the suite and the sanitizers report nothing.

If one of these is not met after one round of work on what the measurement names, the tasks are taken out and threads stay. The pool of kept threads remains the result of M11.

**Measured 2026-12-30**, after stage 3 and one round of work on the lock (section 7.3), Linux arm64 in Docker, kernel 7.0.14, 16 processors:

| | Asked for | Measured | Met |
|---|---|---|---|
| 100,000 tasks, each on a TCP connection of its own | at most 16 KB each | 13.1 KB each, of which 8 KB the kernel's; 7 threads; each received what was sent to it | yes |
| HTTP benchmark, a connection for each request | at least 10% more | 78,000 against 59,000 a second, 32% more (7 runs) | yes |
| HTTP benchmark, kept connections | at most 5% fewer | 167,000 against 161,000, 4% more (7 runs) | yes |
| the six programs | at most 2% slower | at most 1.0% slower than before M11 (15 runs); `alloc` 6% faster | yes |
| a waiting task beside 16 that compute | within 50 ms | 5.9 ms at worst, in 20 runs of 300 waits | yes |
| the suite and the sanitizers | nothing | the suite: nothing. AddressSanitizer: nothing. ThreadSanitizer: nothing but one report from inside OpenSSL, which comes as often with threads (section 7.3) | yes |

The memory is that of the container of the server; the clients were in another. The 16 KB are for tasks that do no more than read: a handler that uses more of its stack holds more.

## 9. What the owner decided

On 2026-12-28:

1. **Build it**, and not stop at kept threads, which are simpler, one kind of task, and 29 KB and a thread for each task that waits.
2. **No checks in the code** (section 4), against the design that Go has, for the numbers of section 2.
3. **Linux before 6.13:** about 30,000 tasks and no more.
4. **Stage 1, then look again** before the others.

On 2026-12-30, with the measurements of sections 7.3 and 8 at hand: **stage 4**, tasks as the default.

## 10. Beside it: a borrow that the tasks of a group hold

M4 left open that `task.start` takes owned values only (`25-concurrency-threads.md`, section 10). This does not need light tasks and is not part of the stages above.

A sketch, for which the borrow checker was not read and which no review has seen: a call such as `task.lend(&group, &value, work)` that takes a loan on `value` which lasts as long as `group`. The end of a group waits for its tasks, so the value outlives them. The checker would need a rule it does not have: a value that holds a loan, and may therefore not be moved out of the scope of what it has lent. Reading only (`&`) could come first, since no value can be written through a `&` borrow and nothing new can race.

## 11. Not measured

A real handler on a task, and how much stack it uses: the 5.2 KB are for 2 KB of stack. The memory of a task with more stack in use than a read needs. More than 10,000 tasks on macOS, and there none of the speeds of section 7.3. A Linux before 6.13. The speed on a real x86-64, and on a machine with more than 16 processors. A service with a database or another service behind it.
