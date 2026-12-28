# 31 — Tasks that cost little

**Status:** a design, written 2026-12-28. Nothing of it is built. It rests on a prototype, measured the same day (section 2), and waits for the decisions of section 9. This is the second item of milestone M11 of `24-production-plan.md`; the first, threads that are kept, is built (`25-concurrency-threads.md`, section 3).

## 1. What there is now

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

**The scheduler:** as many worker threads as there are processors, one queue of tasks that can run, one poller (`kqueue` or `epoll`) that puts a task back into the queue when its socket is ready or its time has come. Work stealing and a queue for each worker are not in the first version. `main` stays on the first thread of the program.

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

8 MB of addresses for each task, as a thread has now, so that what runs in `main` runs in a task. The system gives memory only for the pages a task has used. The guard is `MADV_GUARD_INSTALL` where the system has it and a protected page where it has not; on Linux before 6.13 with the usual limit on mappings that allows about 30,000 tasks. A function whose frame is larger than a page can step over a guard of one page, which is so for threads today as well: the generated code and the C code are to be compiled with stack probes. A stack that was used deep keeps its pages until it is given back with `madvise`.

On Linux with `vm.overcommit_memory` set to 2 the reservations count as used, and far fewer tasks fit.

## 6. What can go wrong

- **A variable of a thread, read across a switch.** A C compiler may keep the address of a `_Thread_local` variable, or of `errno`, from before a call that moved the task to another thread. Every such read in the runtime goes through a function that is not inlined.
- **`extern` C that expects one thread.** A library that keeps something for each thread sees a task change threads between two waits. Such a library is used without a wait between, or from `main`.
- **The sanitizers** must be told of each switch (`__sanitizer_start_switch_fiber`, `__tsan_switch_to_fiber`), or they report faults that are not there.
- **A deadlock in C.** If every worker blocks in C and waits for what a queued task would do, and no more workers may be started, nothing moves.
- **The x86-64 switch** is a second piece of assembly. It was not written for the prototype.

## 7. Stages

Each ends with the whole suite, the address and thread sanitizers, and on both Linux and macOS.

1. The switch for arm64 and x86-64, stacks with guards, what a thread keeps moved into a task, and one worker. Threads stay the default; an environment variable runs the tests with tasks.
2. The waits of section 3: sockets and timers on one poller, locks, conditions, groups, channels.
3. Several workers and the thread that watches them.
4. Tasks become the default, `serve_turns` uses them, and the measurement of section 8 is made.

## 8. When to give it up

Decided before stage 1, measured after stage 3 on Linux arm64 in Docker, against the threads of the same build:

- 100,000 tasks, each waiting on a connection of its own, in one program, in at most 16 KB each with the kernel's memory;
- the server of the HTTP benchmark answers at least 10% more requests a second with a connection for each, and no more than 5% fewer with kept connections;
- the six programs are no more than 2% slower;
- with one computing task for each processor, a task that was waiting answers within 50 ms;
- the suite and the sanitizers report nothing.

If one of these is not met after one round of work on what the measurement names, the tasks are taken out and threads stay. The pool of kept threads remains the result of M11.

## 9. Decisions for the owner

1. **Build it?** The other choice is to stop at kept threads: simpler, one kind of task, and 29 KB and a thread for each task that waits.
2. **No checks in the code** (section 4), against the design that Go has: recommended, for the numbers of section 2.
3. **Linux before 6.13:** about 30,000 tasks and no more (recommended), or ask the user to raise `vm.max_map_count`.
4. **Stage 1 only, then look again** (recommended), or all four.

## 10. Beside it: a borrow that the tasks of a group hold

M4 left open that `task.start` takes owned values only (`25-concurrency-threads.md`, section 10). This does not need light tasks and is not part of the stages above.

A sketch, for which the borrow checker was not read and which no review has seen: a call such as `task.lend(&group, &value, work)` that takes a loan on `value` which lasts as long as `group`. The end of a group waits for its tasks, so the value outlives them. The checker would need a rule it does not have: a value that holds a loan, and may therefore not be moved out of the scope of what it has lent. Reading only (`&`) could come first, since no value can be written through a `&` borrow and nothing new can race.

## 11. Not measured

A real handler on a task, and how much stack it uses: the 5.2 KB are for 2 KB of stack. A scheduler, its queue with several workers, and its poller. x86-64. More than 10,000 tasks on macOS. A Linux before 6.13. What the stack probes cost.
