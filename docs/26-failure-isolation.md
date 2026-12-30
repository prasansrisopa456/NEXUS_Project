# 26 — A failure that does not end the program (M8)

Status: written 2026-12-27; the owner has answered its two questions (section 7). All eight stages are done (sections 9 to 17): `task.attempt` works, a mutex held by a call that failed is marked, a task that fails ends alone, the HTTP server answers 500 for a handler that failed, `task.supervise` runs a failed task again, and what the review of stage 8 found is fixed or written down. A handler can be given a limit on its time (section 16). It is the design that `24-production-plan.md` asks for before M8 starts. What it says about the code as it stands was read from the code; what it says about cost is not measured.

## 1. What happens today

"Today" is the day before the stages below were built; sections 9 to 17 say what happens now.

Every check that fails ends in one function, `nxrt_panic` of `compiler/src/runtime.c`: it prints the reason and calls `exit(101)`. It is reached from the checks that the compiler writes into the program (`assert`, an index, arithmetic that overflows, a handle of an arena), from the runtime, and from the C of `std`. No destructor runs, in the failed function or in any other. A server with a thousand connections loses all of them for one bad request.

Three things in the language help.

- **The compiler knows what is held.** `own.rs` decides at every point of a function which values are held, and drops each exactly once on every path, with no flag at run time. What has to be released when a call fails is the same question, asked at one more point.
- **A task shares little.** Its state is its own or only read. What it shares with others and changes is in a `sync.Mutex`, an `Atomic`, or a `Channel` (`25-concurrency-threads.md`, section 2).
- **A borrow is a call argument.** Nothing that a failed call borrowed lives on after it.

## 2. What a failure should do

A **boundary** is a call that returns when what it ran has failed. Everything between the failure and the boundary is left by the way out that a `return` takes: each held value is dropped, innermost call first.

```nexus
// What `work` returned, or why it failed.
pub fn attempt<S, R>(state: &S, work: fn(&S) -> R) -> Result<R, Failure>
```

Every task has a boundary around it, and `task.attempt` makes one inside a task. `std/net/http` puts one around each call of a handler and answers 500. Outside every boundary, as in `main`, a failure ends the program as it does today.

A `Failure` is the text that `nxrt_panic` prints today, with the file and the line.

These still end the program, because no boundary can be trusted after them:

- out of memory, a string or a list that would be longer than 2147483647, a stack that overflows, and a system that gives no random bytes (`std/crypto/rand.c` calls `abort`);
- a failure inside a `Drop`, on the way out of another failure or not (stage 3 widened this: a value is never left half destroyed);
- a failure in NEXUS code that C called back, since the C in between cannot be left this way;
- a failure in `main`, outside `attempt`.

Ending a task from outside is not part of this (section 11 of the plan, answered 2026-12-27). So the limit on the time of a handler is what `task.stop_after` gives: every wait ends, and a handler that computes without waiting has to ask `task.stopped()`.

## 3. What has to change in `std`

A destructor runs on the way out. A statement after a call does not. So every place of `std` that calls a function of the program and then has something to do has to do it in a `Drop`.

| Place | What is after the call today | What a failure would leave |
|---|---|---|
| `sync.with`, `when`, `when_within` | the lock is let go | a mutex that stays locked |
| `net.serve`, `hand` | the count of connections | a connection counted for ever |
| `net.serve_turns`, `take_turn` | the count of busy threads | the same |
| `task`, `enter` | the task is taken off its group | a group that waits for ever |

The list is from reading `std/sync.nx`, `std/net.nx`, and `std/task.nx`. Making it complete, the packages and the functions of the runtime that call back into NEXUS included, is part of stage 3.

Three functions would be wrong, and not only leak:

- `task.join` waits for a result. A task that failed gives none, so the wait has no end.
- `task.map` leaves out a place that no call filled, so a failed call gives a **shorter list** with no error.
- `task.each` returns as if every element had been worked on.

Proposed: each of the three fails in the caller, after every call it started has ended. `join` could have returned a `Result` instead; the owner chose not to change its signature (section 7).

A group keeps the first failure of its tasks, and `task.failed(&group)` gives it. Each failure that goes on without ending the program also writes a line with its reason to stderr, `task failed:`, `turn failed:`, `handler failed:`, or `supervised task failed:`, so that one that nobody asks about is still seen (added when stages 5 and 6 were built). M10 added two: `socket failed:`, for a function of a WebSocket, which closes that socket, and `room failed:`, for a member of a room, which is taken out (`30-websocket-pubsub.md`). A supervisor is NEXUS code on that: it starts the task again, at most `n` times within a time.

A channel is left as it is. A receiver waits until the channel is closed or it is asked to stop, whether its sender failed or forgot.

## 4. A mutex that was held

A failure inside `sync.with` leaves a value that may be half changed. The mutex is marked, and the next `with`, `when`, or `when_within` fails in turn, naming the first failure. To go on, the owner of the program calls a function that is given the value to repair, and the mark goes. The mark does not stop a `Drop`: that of a value inside a marked mutex runs when the mutex ends, and sees the value as the failed call left it.

The other choice is to say nothing and hand out the value. It keeps a server answering, and it hands a half-changed cache or account to the next request, which nobody is told of. Not proposed.

## 5. How the code can do it

| Way | On the path with no failure | What it costs to build |
|---|---|---|
| **Unwinding by tables.** A call that can fail becomes `invoke`, with a landing block that drops what is held. It is what Rust does | no instructions added; fewer chances for the optimizer, and a larger binary | the landing blocks from `own.rs`; a way to end the unwinding at the boundary; unwind tables for the C that is in between |
| **A flag that every call checks.** A failed function returns, and each caller looks | a test after every call that can fail | the same drop lists, as ordinary blocks; nothing of the platform |
| **A jump to the boundary**, with a list kept at run time of what to release | work for every value that owns something | a second account, at run time, of what `own.rs` knows |
| **A process for each request** | none | no memory shared between requests, which the server and its pool are built on |

Proposed: unwinding by tables, if a prototype bears it out. The open points are how the unwinding ends at the boundary (a personality routine of our own, or a forced unwind with the one that C uses for `__attribute__((cleanup))`), and that it works the same from the textual LLVM IR on macOS and Linux. The third way is out. The fourth does not meet the plan.

## 6. Stages, each checked before the next

| Stage | What | Checked by |
|---|---|---|
| 1 | A prototype by hand of the first two ways, on the six programs of `benchmarks/` and the HTTP server | the numbers, against section 8 |
| 2 | `own.rs` gives for every call that can fail what is held there | tests on NIR: each held value once, moved values never |
| 3 | The code generator and the runtime; `task.attempt`; the guards of section 3 | programs that fail at each kind of check, under the address sanitizer with the leak check |
| 4 | The mark on a mutex | a failure inside `with`, then a second user, under the thread sanitizer |
| 5 | Groups, `join`, `map`, `each` | tests in which the failing call is the first, the last, and one of many |
| 6 | 500 from `std/net/http` | the "done when" of the plan: 10,000 failing requests leave no memory and no lock, and the requests beside them are answered |
| 7 | Supervisors | a task that fails more often than its limit |
| 8 | A review that tries to make a program leak, hang, or see a half-changed value | what it finds is written here |

## 7. Decided by the owner (2026-12-27)

1. A mutex held by a failed task is marked, and the next user fails, until the value is repaired (section 4).
2. `task.join` of a failed task fails the caller; its signature stays.

## 8. Kill criterion

The way chosen in stage 1 is given up if, on macOS or Linux, it makes any of the six programs or the HTTP server slower by more than 5% and by more than the difference between two runs. If both of the first two ways do, M8 goes back to the owner with what was measured: isolation is then bought with speed, or a supervisor restarts the whole process and that is what NEXUS offers.

## 9. Stage 1: unwinding by tables is taken

Measured 2026-12-27 with a throwaway rewrite of the LLVM IR of NEXUS functions, in a copy of the repository. **Unwinding:** a call that can fail became `invoke`, with a landing block that hands each owning slot of the function to an opaque C function. **Flag:** a thread-local flag is read after each call of a NEXUS function. The six programs, a seventh that is mostly calls, and the HTTP server, ten rounds in turns; the change in time against the same compiler without the rewrite, the median over the rounds:

| Program | Unwinding, macOS | Unwinding, Linux | Flag, macOS | Flag, Linux |
|---|---:|---:|---:|---:|
| parse | +2.5% | +1.6% | +1.9% | +0.1% |
| sort | +0.5% | +0.1% | +0.7% | +0.5% |
| hashmap | -0.4% | -2.7% | +14.2% | +4.8% |
| alloc | +0.5% | -1.9% | +0.1% | +0.2% |
| graph | -0.3% | -0.8% | -1.1% | -1.7% |
| churn | -0.4% | +1.5% | +0.5% | -1.5% |
| calls | +2.0% | +0.5% | +14.6% | +12.3% |
| HTTP server | +0.9% | +0.6% | +1.0% | +1.0% |

macOS is Apple Silicon, Linux is arm64 in Docker. Runs of the same build differ by 2 to 24%, and one run of `parse` on Linux by 64%, so the small numbers say "no difference seen" and not a size. Unwinding is inside section 8; the flag is not. A flag that is returned in a register could cost less than one in thread-local storage; it was not measured, since the other way passes.

**How the unwinding ends at a boundary** (the open point of section 5) was shown to work: the failure starts a forced unwind (`_Unwind_ForcedUnwind`), the landing blocks use the personality routine of C (`__gcc_personality_v0`), and the function that stops the unwind jumps back to the frame of the boundary. A program that failed three calls deep 10,000 times in a row came back each time, ran 40,000 cleanups, four for each failure, and went on, on macOS and on Linux, both arm64.

What the prototype does not show: the landing blocks release nothing, so no leak check says anything yet; they name every owning slot and not what `own.rs` knows to be held; functions of the runtime that call back into NEXUS were not rewritten; the sanitizers were not run; x86-64 was not tried. The server came out 3% smaller with unwinding and 6% larger with the flag.

## 10. Stage 2: what is held is written down

Done 2026-12-27. After it has placed the drops, `own.rs` records for every statement what is held while its operands are worked out (an index, a handle, or arithmetic can fail there), and what is held while what it calls runs (a value moved into the call is the callee's). The sets are in `Cleanups` of `nir.rs`, in the order they are dropped. Sets with the same end share it: a set is one value and the set that follows it, so that stage 3 can make one landing block for each and jump from one to the next.

A value that a part was taken or dropped out of is left out of the sets until it is whole again or gone, so that no part is dropped twice.

Checked by tests on NIR in `own.rs`; by `verify.rs`, on every program that is compiled, which refuses a set that names a value twice or a thing with nothing to drop; and on every test file and example of the repository, where no function may still hold anything at a `return`. Compiling `examples/service` takes 213 ms instead of 207 without the `clang` step. A function with 10,000 values that own memory takes 2.1 s instead of 0.17, since each statement is compared with each value.

Left for stage 3, and closed there by ending the program on a failure inside a `Drop`:

- An assignment destroys the old value and then stores the new one. If the `Drop` of the old one fails while the value around it belongs to a caller, through `&mut`, the caller would destroy it a second time. Storing first and destroying after closes this.
- The functions that destroy a list, an arena or a struct must go on with the rest when one `Drop` fails, or what is left leaks.
- `arena_add` to a full arena (2^30 values) loses the value that it was given; it should end the program, as out of memory does.

## 11. Stage 3: a failure returns to `task.attempt`

Done 2026-12-27.

- A call that has something to drop on the way out is an `invoke`, with a landing block for each set of stage 2. A call with nothing held stays a call, and a function with none of them is as it was.
- `nxrt_panic` inside a boundary starts a forced unwind that stops there (`nxrt_attempt` in `runtime.c`). Outside every boundary it prints and exits with 101, as before. The reason is the text that was printed, without `panic: `.
- A failure inside a `Drop` of the program, or in a function that C called, ends the program: the call of each is wrapped in a landing block that does. Out of memory and a full arena end it too.
- `task.attempt` is NEXUS on a built-in that only `std` can call. `sync.with`, `when`, and `when_within` let go of the lock with a `Drop`.

Checked by four programs in `tests/run`, with the leak check: each kind of check, boundaries inside boundaries, a lock, 1,000 failures in a row, failures while tasks run (the way out waits for them), and the three cases that end the program. The tests pass on macOS arm64 and Linux arm64, under the address sanitizer and under the thread sanitizer on both, and the four programs give the same output built for x86-64 Linux and run in an emulator. CI runs x86-64 natively when this is pushed.

Not guarded yet, and reached only above any boundary a program can set: the counts of `net.serve` and `net.serve_turns`, and the count of a group. They get theirs with the boundary of a task (stage 5, section 13).

**The cost, measured on the compiler itself** (section 8), against the compiler before stage 2, ten rounds in turns, the median change in time. `mutex` is 20 million calls of `sync.with`, which now goes through a guard with a `Drop`.

| Program | macOS | Linux |
|---|---:|---:|
| parse | -0.5% | +0.3% |
| sort | +0.2% | +0.3% |
| hashmap | -0.9% | -3.4% |
| alloc | +0.8% | -1.0% |
| graph | -1.5% | -0.8% |
| churn | +1.0% | +3.5% |
| mutex | +1.4% | -12.3% |
| HTTP server | -0.5% | +0.6% |

Runs of the same build differ by 4 to 18%. None is beyond section 8. The HTTP server is 5% larger on macOS and 2% on Linux.

## 12. Stage 4: the mark on a mutex

Done 2026-12-27.

- A failure while `work` runs marks the mutex with its reason, the first one only. The guard of `with`, `when`, and `when_within` does it, while it still holds the lock. A failure in `ready`, which only reads the value, marks nothing.
- A marked mutex refuses `with`, `when`, `when_within`, and `into_value`. A thread that waited in `when` is woken by the release, looks at the mark before it looks at the value, and fails.
- `sync.repair(&mutex, argument, work)` is the function of section 4. It calls `work` only on a marked mutex and gives `Option.None` otherwise, so it can be called whenever the program likes. A `work` that fails in it leaves the mark and the first reason.
- A reason from the C of `std` no longer ends in `(line 0)`.

Checked by `tests/run/failure_marks_mutex.nx`, with the leak check, the address sanitizer, and the thread sanitizer on macOS and Linux, and 50 runs in a row under the thread sanitizer, with a thread waiting in `when` while another fails. The case where a function asks for a mutex that it holds is in it, which also unwinds through a frame of C.

Against the commit before, ten rounds in turns: the six programs and the HTTP server differ by at most 2.2%, and 20 million calls of `sync.with` take 2.8% longer on macOS and 3.6% on Linux. The first version, which looked at the mark in a call of its own, took 12% longer on macOS.

The mutexes that `std` keeps for itself are marked the same way. A failure there would be a defect of `std`, and nothing repairs it.

## 13. Stage 5: a task that fails ends alone

Done 2026-12-27.

- Every task runs inside a boundary, the same as that of `task.attempt`. Its group counts it off as for one that returned.
- The group keeps the first failure, and `task.failed(&group)` gives it. Each failure of a task also writes the line of section 3 to stderr: a group that nobody asks would otherwise lose a failure without a word, where until now the whole program ended with one.
- `join` of a failed task fails the caller with the reason of the task.
- `map` and `each` fail in the caller after every call that was started has ended. Once a call has failed, no thread takes another value, as none does on one thread. A borrowed list of `each` is not the caller's again before that.
- `net.serve` and a turn of `net.serve_turns` on a thread of its own close the connection of a failed call, take it off the count of open connections and the thread off the count of busy ones, and go on.

Not covered, then: a turn on `On.Loop` (closed in section 14). A wait that counts on a task that failed, a receive on a channel or a `when`, waits on (section 3).

Checked by three programs in `tests/run`, with the leak check: a failing task and its group, `join`, and a task that joins one; `map` and `each` with the first, the last, and one of many values failing, on one thread and on four, and with the failure on other threads than the caller's; and both servers with a connection that fails.

**The cost**, against the commit before, ten rounds in turns, the median change in time. `tasks` is 100,000 times `spawn` and `join`, `maps` is 2,000 times `map` of 1,000 values on 4 threads, and `new` has a connection for every request.

| Program | macOS | Linux |
|---|---:|---:|
| parse | +0.8% | -1.2% |
| sort | -0.3% | +0.2% |
| hashmap | +0.6% | +0.2% |
| alloc | +1.3% | +0.3% |
| graph | -0.4% | -0.7% |
| churn | +0.2% | -0.2% |
| mutex | -0.5% | +0.3% |
| tasks | +0.9% | +1.3% |
| maps | +2.2% | +1.3% |
| HTTP server | +0.2% | +0.5% |
| HTTP server, new | -0.4% | -1.2% |

None is beyond section 8. The first version looked, before it took each value, whether a call had failed, and `maps` was 9% slower on macOS. Now the call that fails takes the values that are left out of the pile, and the other threads find it empty.

Also checked: the tests pass on macOS arm64 and Linux arm64. Under the address and the thread sanitizer there is no report on macOS, and none from the thread sanitizer on Linux; the undefined-behaviour sanitizer on Linux reports the same five programs as before this stage.

## 14. Stage 6: 500 from the HTTP server, and what stage 5 left

Done 2026-12-27.

- `std/net/http` calls the handler inside a boundary. A handler that fails is answered with 500, without the reason, which goes to stderr. The connection goes on to the next request, since the request had been read whole.
- A turn of `net.serve_turns` on `On.Loop`, and the `fresh` that it calls for a new connection, run inside a boundary as well. One that fails closes its connection, and the thread that serves goes on.
- Both need to call a function that changes what it is given, which `task.attempt` does not allow. A second built-in, `catch_call_with`, does it, and only `std` can call it: what was changed is thrown away with the connection or the request.
- `net.serve` counted the threads that were running against `most`, so a connection that came just after one was closed could be refused while the thread of the old one was on its way out. It now counts connections that are not closed, and takes one off before the other side can see it closed. While `most` calls of the handler run although fewer connections are open, the next one waits, so there are never more than `most` threads.

Checked by `tests/run/failure_in_handler.nx`: 10,000 requests that fail, on four connections, with 400 that do not among them, `HEAD`, a `POST` with a body, and a mutex held by a failing handler, with the leak check. `tests/run/failure_in_connection.nx` has a turn on the loop that fails, a `fresh` that fails, the connection past the most, and 20 connections each made while the call of the one before goes on: the library before this served 1 of the 20.

Not done, although the plan names it under M8: a limit on the time of a handler. `task.stop_after` sets one on a group (section 2), and the server makes no group for a request, so nothing sets it for a handler. (Built the same day in another way, section 16.)

**The cost**, measured as in section 13 against the commit of stage 5:

| Program | macOS | Linux |
|---|---:|---:|
| parse | +1.5% | -1.6% |
| sort | +0.1% | +0.7% |
| hashmap | +1.2% | +0.4% |
| alloc | +1.2% | +1.2% |
| graph | -0.4% | -1.3% |
| churn | +1.0% | +0.9% |
| mutex | -0.9% | +1.7% |
| tasks | -1.3% | +1.5% |
| maps | +0.0% | +1.2% |
| HTTP server | +0.0% | -1.2% |
| HTTP server, new | -1.5% | +3.0% |

None is beyond section 8. Runs of the same build differ by 3 to 22% on macOS and by 8 to 150% on Linux, where other work shared the machine. The HTTP server is 7% larger on macOS and 1% on Linux.

The tests pass on macOS arm64 and Linux arm64, with the reports of the sanitizers as in section 13.

## 15. Stage 7: a task that is run again

Done 2026-12-27.

- `task.supervise(&group, work, most, within)` is `start` for work that is run again when it fails: on the same thread, from its beginning and the same state, until a run returns. What a failed run held, the groups of its own tasks included, has ended before the next begins.
- It is given up after more than `most` failures within `within` nanoseconds, or at all when `within` is 0 or less, and when the group was asked to stop. The task then fails as one of `start` does, and the group keeps the last reason. A failure that another run follows is written to stderr and not kept.
- It is NEXUS in `std/task` on the boundary of `task.attempt`, as section 3 asked, with no change to the compiler or the runtime.

Two choices that section 3 did not make. A task that is given up does not stop the others of its group: a program that wants that asks `task.failed` while they run and calls `task.stop`, which the guide says and the test does. And there is no wait before another run: the limit is what ends a task that fails at once.

Not built: starting several tasks again together when one of them fails, and a supervisor of supervisors other than by calling `supervise` on a group inside a supervised task.

Checked by `tests/run/failure_supervised.nx`, with the leak check: work that succeeds at its fourth run, work that never does, a limit of none, failures spread out beyond the time the limit looks back, a stop, a mutex that the failed run held, and a group that stops its other tasks when one is given up. It ran 30 times each as built, under the address sanitizer, and under the thread sanitizer on macOS, with the same output every time.

**The cost**, measured as in section 13 against the commit of stage 6, the server and the programs compiled by the same compiler with the two libraries: the largest change is +1.2% on macOS and +0.9% on Linux, and no path that was there before has changed. The tests pass on macOS arm64 and Linux arm64. The sanitizers report nothing on macOS and, on Linux, only the five programs of section 13.

## 16. A limit on the time of a handler

Done 2026-12-27. `middleware.time_limit(next, most)` of `std/net/http/middleware` limits one call. Section 2 does not let a task be ended from outside, so this does not end a handler: it makes the waits of the handler give up.

- The runtime keeps for each thread the time at which the waits of the call it runs give up. Every wait that looks for a request to stop looks at it too (`25-concurrency-threads.md`, section 6), and a group made under it takes it as its own, so tasks that the handler starts see it.
- The middleware sets the time in a value whose `Drop` puts back the one before, so it is taken away when the handler returns and when it fails, and of two limits the one that ends first holds.
- The server sends what the handler answers. It does not answer 503 in its place: the handler may have changed something, and a client told otherwise would ask again.

What it does not reach: a handler that computes without asking `task.stopped()`, `sync.when` (reached since M9, `29-waiting-connections.md`, section 14) and `task.join`, and C that waits on its own, as SQLite does for a lock. After the limit every wait of the handler gives up, those of its cleaning up too.

Checked by `tests/run/handler_time_limit.nx`, with the leak check: a sleep, a channel, a read of a connection, a task started by the handler, a handler that fails under a limit, two limits in both orders, no limit, and requests after each on the same connection that are not limited. The test fails with the limit taken out. It ran 10 times each under the address and the thread sanitizer on macOS with no report, and in the suite on macOS arm64 and Linux arm64.

## 17. Stage 8: the review

Done 2026-12-27. Two reviewers that had not written the code, each another session of the model that did, tried to make a program leak, hang, or see a half-changed value. Nobody outside the project has reviewed it.

**What held.** A copy of the compiler that can fail before every statement of NIR was run over the programs of `tests/run` and over tests of `std`, with 21,032 failures under the leak check and 12,929 under the address sanitizer: no leak and no report. The reviewer found no leak, double release, or use after free in the code generator, the runtime, `std/task`, or `std/sync`.

**What was found, and fixed.** All but the last two were cases that section 3 did not list: a function that calls the program's code, or sends something, and has work left to do after it.

| Found | What a program saw | Fix |
|---|---|---|
| a `row` of `sql.each` that failed left its statement open | SQLite locked against every other writer, also after the pool had ended | `each` ends the statement before the failure goes on; a pool closes what its last user left open |
| work of `sql.transaction` that failed was not undone | a connection kept in a mutex and repaired wrote everything after into a transaction that was never committed | `transaction` rolls back before the failure goes on |
| a failure between a Redis command and its answer (an overflow in `pop_front_wait` with a very long wait) | the next user of the pool got the answer to that command | a connection that owes an answer is not put back; the overflow is gone |
| a failure while a pool opened a connection | the place in the pool was lost | the place is given back by a `Drop`, in the Redis, MySQL, and PostgreSQL pools |
| a call that failed while it owned tasks that waited for it | the group waited for ever and the reason was never printed; a few such requests stopped the HTTP server | a group that ends because of a failure asks its tasks to stop |
| the 500 of a failed handler did not pass the middleware | no line in the access log, and none of the headers | the router has a boundary of its own around each route |
| `catch_call_with` in `sql.transaction` made a name of more than 200 characters | a program with a package of a long path did not compile | the limit that stops instantiation without end is 2,000 characters |

**What is written down and not changed.**

- A `Drop` inside a marked mutex sees the value half changed (section 4).
- A task that waits with `sync.when` does not hear that its group asks it to stop, so a call that fails while it owns one still waits for ever. `receive`, `send`, and `when_within` hear it. (Closed by M9, `29-waiting-connections.md`, section 14: `when` hears it too.)
- A value behind a `Shared` is ended after the `Drop` of the value that holds it has returned (the runtime releases one inside another by a queue, so that a long chain does not run out of stack). A `Drop` that waits for what such a value would do waits for ever. This is not about failures.

**What was left, and was done on 2026-12-28.** The fault injection had run on macOS only, and without the tests that need a network. It was done again on Linux arm64 (Debian 13, OpenSSL 3.5, in Docker), with those tests: the HTTP, HTTPS, WebSocket, and stream servers and clients, the drivers against servers that the tests play, and the drivers over TLS against a real Redis, PostgreSQL, and MySQL. Each place a run reaches failed at its first, its middle, and its last pass, one failure in each process.

| Run | Failures |
|---|---|
| `tests/run`, `tests/modules`, and the tests of `std` and `packages`, under the address sanitizer with its leak check | 298,124 |
| the Redis, PostgreSQL, and MySQL tests against real servers, under the same | 36,586 |
| the AWS clients against a stand-in for AWS, one place in 15, under the same | 1,412 |
| the network, driver, and package tests and the programs named `failure_` and `handler_`, with the runtime's own leak check and a count of the open file descriptors | 153,305 |
| the Redis, MySQL, TLS, and key tests again, with the fixes below | 20,748 |

About four in five of these fail at a statement that cannot fail in a program, such as a move. At a statement that can fail by itself they showed two faults, both in the table below: the end of the program inside OpenSSL, and the descriptor that `net.serve_turns` left open. All other reports are at places where a program has no failure, unless it is out of memory:

- between a call in C that returns a handle and the struct with a `Drop` that takes it, where there are only moves, the test for null, and an `assert` that holds. `tls.client`, `tls.server`, the keys of `pkey`, `task.group`, `sync.mutex`, `sync.atomic`, `os.env`, the other descriptors of `std/net`, and the pool of `packages/sqlite` are built like this. A check, a call of the program's code, or anything else that can fail must not be added there;
- between the release of an old value and the store of the new one, which is one assignment, and whose index was checked before the release;
- in `tests/run/ffi_memory.nx`, `ffi_header.nx`, and `tests/modules/ffi_c_structs`, which hold memory of C by hand.

Runs that did not end, looked at by the function that failed and, for one of each kind, in a debugger, were of three kinds: a task or a handler failed that another waits for without a limit (section 3); the failure was put between the count of a new task and its start, or between `accept` and the boundary of the connection; or it was put inside the code of `std/task` that hands the failure on. The last two have no statement that can fail by itself.

`std/crypto/tls.nx` and `pkey.nx` were read as a whole. No failure is possible while one of their handles is a bare `Ptr`, and they were not changed.

**What this found, and fixed.**

| Found | What a program saw | Fix |
|---|---|---|
| a failure that ends the program while tasks are inside OpenSSL | OpenSSL cleaned up at `exit` while the tasks still used it: on Linux the program ended by signal 11 and not with 101, in 66 of 100 runs with 8 tasks that make keys and in 97 of 100 with 32 | OpenSSL is told not to clean up at the end (`tls.c`, `pkey.c`): 0 of 100 and 0 of 100 |
| a call that failed between a Redis command and its answer, on a connection that the program keeps in a mutex and repairs | the next command took the answer to the one before | a connection that owes an answer refuses the next command, and is broken |
| a call that failed between MySQL's request to prepare a statement and its answer | the connection went back to the pool with an answer on its way | it is not given back until that answer is read |
| a root certificate that OpenSSL refused, which happens only without memory | the certificate was released twice | it is released once |
| `net.serve_turns` in a program with one file descriptor left, on Linux | it failed, as it must, and left the set of sockets that it watches open | the set has its owner before the waker is made (`net.nx`) |

**The tests.** Each fix but that of the limit of instantiation, that of the root certificate, and that of `net.serve_turns` has a test that fails without it: `tests/run/failure_owner_of_tasks.nx`, `failure_through_middleware.nx`, `failure_beside_openssl.nx` (it fails on Linux, and not on macOS, where all of 60 runs ended with 101 before the fix too), and tests in `packages/sqlite/lib_test.nx`, `packages/postgres/lib_test.nx`, `std/database/redis_test.nx`, and `std/database/mysql_test.nx`. No failure is known that a program can cause between a command and its answer, so the tests of the drivers make one: `std/database/link_test.c` puts a layer on the socket of the client, as TLS does, whose first read fails as a call in NEXUS does.

**Not covered.** The fault injection has not run on Linux x86-64. A failure inside a `Drop` or in a call from C ends the program and was not injected, nor were two failures in one run, nor a failure inside C code. Of the places in the AWS clients one in 15 was tried. The real servers and AWS were not part of the run that counts file descriptors. The end of a program still runs what a C library registered for `exit` while tasks run: that is closed for OpenSSL only, and a library that a program brings itself can crash there.

**What the fixes cost (section 8).** The first fix of `sql.each` set a boundary around each row, and 20,000,000 rows read from SQLite in memory took 0.96 s where they had taken 0.51 s. With the list that each row allocated taken out of the loop it was 0.59 s against 0.48 s. `each` now sets one boundary around all the rows, through a built-in that only `std` can call, `catch_call_both`, which takes two things to change, the connection and the caller's state: 0.48 s against 0.48 s (medians of 20 runs on macOS). The six programs compile to the same code as before, but for the path of the file. The HTTP server with kept connections, which now has a boundary around each route, answered 0.4% more requests a second on macOS, within the 1% between two runs; this was not measured on Linux.
