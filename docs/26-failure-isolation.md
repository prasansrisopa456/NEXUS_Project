# 26 — A failure that does not end the program (M8)

Status: written 2026-12-27; the owner has answered its two questions (section 7). Nothing of it is built into the compiler. It is the design that `24-production-plan.md` asks for before M8 starts. What it says about the code as it stands was read from the code; what it says about cost is not measured.

## 1. What happens today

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

- out of memory, a stack that overflows, and a system that gives no random bytes (`std/crypto/rand.c` calls `abort`);
- a failure inside a `Drop` that runs because of a failure;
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

A group keeps the first failure of its tasks, and `task.failed(&group)` gives it. A supervisor is NEXUS code on that: it starts the task again, at most `n` times within a time.

A channel is left as it is. A receiver waits until the channel is closed or it is asked to stop, whether its sender failed or forgot.

## 4. A mutex that was held

A failure inside `sync.with` leaves a value that may be half changed. The mutex is marked, and the next `with`, `when`, or `when_within` fails in turn, naming the first failure. To go on, the owner of the program calls a function that is given the value to repair, and the mark goes.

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
