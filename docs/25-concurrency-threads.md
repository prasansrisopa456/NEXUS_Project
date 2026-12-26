# 25 — Concurrency, first stage: threads

Status: built. This is the design of milestone M4 of `24-production-plan.md` as far as it went, what was checked, and what is left. `05-concurrency.md` is the proposal it started from.

## 1. What this stage is, and what it is not

The second half of the thesis in `00-positioning.md` is that the ownership rules which make memory safe also keep threads from racing, without a second set of rules. This stage tests that claim with the simplest thing that can test it: threads of the system, and the smallest set of types that a server needs on them.

Built:

- a task is a function with state that runs on a thread, and belongs to a group that waits for it;
- a mutex that owns what it guards, an atomic number, a channel;
- the HTTP server, the rate limit, and the connection pool of the SQLite driver are NEXUS on these, where each had a part in C before.

Not built, and the plan named them for M4: a scheduler with non-blocking I/O (`kqueue`, `epoll`), cancellation and deadlines that reach into `std/net`, and a borrow that crosses into a scope of tasks. Section 8 says why each waits.

**How it started.** `24-production-plan.md` says M4 should not start before Go developers have tried the tutorial and the owner has confirmed the target user and the thesis. Neither had happened. The owner ordered M4 to start, and it did. The risk that section 3 of the plan names is still there: if the borrow rules have to change, this stage is redone with them.

## 2. The rule for what crosses to another thread

There is one rule, and the language had it before threads:

> A thread reaches a value only through the state of the bound function it runs. That state is owned, and the function gets it as `&State`.

What follows from it, with what the compiler already checked:

| What a task holds | Why two threads cannot race on it |
|---|---|
| A value moved into its state | One owner. The thread that made it no longer has it |
| A `Shared<T>` in its state | Every owner reads. An owner that writes gets a copy of its own first, so no other owner sees the write. The count is atomic |
| A `Bound<fn>` in its state | Its state is only read |
| A borrow | Cannot be put there: a borrow cannot be stored in a field, and the state of `bind` is a value |
| A `Ptr` | An address; using it needs `unsafe` |

So there is no `Send` and no `Sync`, no marker on a type that says whether it may cross. Every type may, because no type can be written through a `&` borrow by safe code. That last clause is the whole of the argument, and it has to be kept true by the runtime as well: a function of the runtime that writes through a shared borrow is a race. One was found in M3 (`string_cstr` wrote the 0 byte after the text) and removed.

To change a value that several threads hold, the value goes into a `sync.Mutex`, an `Atomic`, or a `Channel`. These are the only types whose functions write through a `&` borrow, and section 4 says what makes that right.

## 3. Tasks belong to a group

```nexus
{
    let group = task.group()
    task.start(&group, bind(state, work))
    task.start(&group, bind(other, work))
}   // the end of the group waits for both
```

`Group` has a `Drop` that waits until its count of running tasks is zero. So structure comes from ownership and needs no syntax of its own: the tasks of a group have ended when the block that holds the group ends, on every path out, a `?` included. A task takes itself off the count after its state has ended, so a group that has waited finds every file, connection, and `Shared` of its tasks released.

A task is `Bound<fn()>`: no arguments, no result. A result goes back on a channel or is left in a mutex. A generic `spawn` that gives back a `Task<T>` to join was not written, because it needs a generic function as a value, which the language does not have (section 8).

A failed `assert` in a task stops the program, as it does anywhere. Nothing can stop a task from outside.

## 4. What is unsafe, and why it is right

Three additions to the compiler, all refused outside `unsafe`:

| Addition | What it does | Used by |
|---|---|---|
| `mut_of(&place)` | As an argument for a `&mut` parameter: a `&mut` borrow of a place that the function only holds a `&` borrow of. The writer vouches that nothing else uses the value meanwhile | `std/sync`, seven places, each between the lock and the release |
| `bound_into_ptr(bound)` | Moves a bound function into an address. Safe by itself; taking it back is not | `std/task`, to hand a task to its thread |
| `ptr_into_bound(address)` | Takes that owner back, once | `std/task`, on the new thread |

`sync.with` is the whole of the argument for `mut_of`:

```nexus
pub fn with<T, A, R>(mutex: &Mutex<T>, with: A, work: fn(&mut T, A) -> R) -> R {
    unsafe { nxsync_acquire(mutex.lock.handle) }
    let result = unsafe { work(mut_of(&mutex.value), with) }
    unsafe { nxsync_release(mutex.lock.handle) }
    result
}
```

Between the two calls this thread is the only one inside, so the `&mut` borrow is the only borrow of the value. `work` is a plain function, so it has no state to keep the borrow in; a borrow cannot be stored or sent; and `R` cannot be a borrow of the value that outlives the call. If any of these three turns out false, the mutex is unsound, and that is what the review in section 6 attacked first.

**Private fields.** One thing was missing for this to hold: every field of a struct could be read from any module, so `mutex.value` read the value with the lock not held. A field can now be declared `private name: T`, and then only the module of the struct names it: reading, writing, borrowing, and making the struct with a literal are refused elsewhere. The functions that the language writes for every type (`equal`, `hash`, `compare`, `to_string` and so `print`, `clone`, and the copy that a write through a `Shared` makes) read every field, so they are refused for a type that holds a struct with a private field. `Mutex.value`, `Atomic.cell`, `Channel.line`, `Group.running`, and `Pool.idle` are private, and so is every field that holds something of the system: the number of a file, a socket, or a listener, the handle of a database connection, and the handle of a cursor. A second owner of one of those could be written out as a literal before, in safe code.

The lock is a `pthread` mutex that reports a thread taking it twice, and the program stops with a message. Without that, `work` calling `with` on the same mutex would wait for itself for ever, or, with a lock that allows it, would hold two `&mut` borrows of one value.

## 5. What moved from C to NEXUS

| Before | Now |
|---|---|
| `net.c`: the loop that accepts, a thread for every connection, the count | `net.serve(listener, handler, most)` in `net.nx`, on a `task.Group`. `net.c` keeps the flag that `stop` sets and the count that `open_connections` gives, since NEXUS has no value outside a function |
| `net.serve` took two addresses, a function and its context | It takes a `Bound<fn(Conn)>`, which the compiler checks |
| `middleware.c`: the table of the rate limit, behind a lock, one for the program | A `sync.Mutex<List<Slot>>` in the state of each `rate_limit`. The C file is gone |
| `sqlite.c`: the connections that wait, behind a lock | `Pool` holds a `Shared<sync.Mutex<Idle>>`; a `Database` goes back by `Drop`; the idle ones close when the last owner of the pool ends |

The plan's test for M4 was: "the HTTP server has no thread in C, a connection pool is written in safe NEXUS, and the review finds no accepted race." The first two hold with one qualification each: the thread is started by 46 lines of C in `task.c` that know nothing of HTTP, and the pool has no `unsafe` of its own beyond the calls of SQLite that it had.

## 6. How it was checked

**Tests.** `std/sync_test.nx` (8) and `std/task_test.nx` (5): eight tasks adding to one value through a mutex, four senders and three receivers on a channel with room for two, `when` woken by another task, a group that waits at its end, tasks that start tasks. Every test file of `std` (128 tests) and of the two packages (13 and 23) runs under the address sanitizer with the leak check and under the thread sanitizer, without a report. `examples/service`, built with each sanitizer and asked by 16 clients that read and write, gives none either. 19 programs in `tests/errors` hold the misuses that the compiler refuses.

**A review that tried to break it.** An agent was given the claim "a program with no `unsafe` block of its own cannot have a data race or a memory error caused by threads", and was asked to write a program that the compiler accepts and a sanitizer reports. It did not get through the rules of the language: the forms its report lists as refused or clean add up to about ninety, among them a `work` that returns a borrow of the guarded value, a borrow as the argument of `with`, a borrow in the state of a task, 17 ways to the private fields of a mutex, 20 ways to write through a `Shared` that holds a mutex, 29 ways to write through the state of a bound function, and a stress test of 18 tasks on copy-on-write values, nested `Shared`, a channel of values with `Drop`, and one bound function shared by six tasks.

It broke the claim three times, each time in the library and not in the checker:

| Finding | Shown by | Cause | Fix |
|---|---|---|---|
| `os.set_env` on one thread and `os.env` on another | Address sanitizer: use after free. Without it, torn values | `getenv` hands out memory that `setenv` moves. Both were safe functions | One lock in `os.c` around both; the value is copied while it is held. A test fails without the lock |
| Two owners of one database connection | Address sanitizer: double free. Thread sanitizer: a race in SQLite, with two mutexes around one connection | `sqlite.Database.handle` was a public field, so `Database { handle: other.handle, .. }` compiled | The fields are private |
| A cursor used after its statement, or on another connection | A crash in `sqlite3_step` | `sql.Cursor.handle` was public, and a cursor could be cloned | The field is private, so a cursor cannot be cloned. Since a driver must be able to make one from an address, the driver also checks: `sqlite.c` looks for the address among the statements the connection has open, and never follows one it does not find. Two tests |

All three have one shape: a value that stands for something outside NEXUS (a table of the C library, a handle) and that safe code could copy or reach around. None needed a marker on types, so the kill criterion below is not triggered. But the lesson is not small: **the rule of section 2 is only as good as every `unsafe` block behind a safe function**, and the three were found by a reviewer, not by the compiler. Every `pub struct` in `std` and the packages that holds an address or a number of the system was looked at after, and has private fields now.

The review also found, and these are fixed: a task had the 512 KB stack of a thread on macOS where `main` has 8 MB, so a function that ran in `main` stopped the program in a task (a task has 8 MB now); a wait in `when_within` long enough to overflow the clock became a wait without end.

Found and not fixed:

- **A program with no `unsafe` block can still bring C code.** An `extern "mine.c" fn ...` that is never called needs no `unsafe`, and its file is compiled and linked, constructors included. The claim is for a program with no `unsafe` and no `extern`; `nexus get` reports both for a package.
- **`strerror`** is called by `std/fs` and `std/net` and is not required to be safe between threads. 200,000 calls from two threads gave no wrong message on macOS; another C library may differ.
- **A C library that reads the environment by itself**, as the lookup of a name may, does not take the lock of `os.c`.
- **Not run:** this stage on Linux (CI runs the suite there at the next push), and `nexus test` with tests that leave tasks running.

## 7. Kill criterion

The plan asked for one. For this stage:

> If safe code (no `unsafe` block and no `extern` of its own) that imports `std` can be made to race, and closing the hole needs a marker on types for what may cross threads (`Send`/`Sync` in Rust), or a lifetime in the source, then the claim "one set of rules" is false for threads, and the model in section 2 is replaced, not patched.

A hole that is closed by making a runtime function stop writing through a shared borrow, or by a private field, does not trigger it: that is the rule of section 2 being enforced. A hole that needs the type system to tell types apart does.

A second, softer criterion: if a server written this way is slower than the one with threads in C by more than the run-to-run difference, the abstraction costs too much. Measured after the move (Apple M4 Max, medians of 5): the HTTP server answers 145,268 requests a second on kept connections, against 144,994 before; the service reads a row 127,831 times a second, against 124,025. Both are inside the run-to-run difference.

## 8. What is left, and why it waits

- **A scheduler with non-blocking I/O.** A task is a thread, about 12 microseconds to start and wait for, and a server holds one for every connection. That is what Go and Rust's `std` server of the benchmark do too, and the numbers above are with it. Ten thousand idle connections want `kqueue` and `epoll` and tasks that are not threads, and that changes what a wait is in `std/net`. It is its own stage.
- **Cancellation and deadlines.** A task ends when its function returns. A wait can have a time (`receive_within`, `when_within`, `read_within`), and that is all. Stopping a task from outside needs every wait to know about it, which belongs with the scheduler.
- **A borrow that crosses into a scope.** `task.start` takes owned state. Two tasks that each work on a half of one list, which is borrowed and not moved, cannot be written. It needs the checker to know that a group ends before a borrow does, and it is the first place where the rule of section 2 would have to grow.
- **A generic function as a value.** `with` takes `work: fn(&mut T, A) -> R`, and a function with type parameters cannot be passed there, so `Channel<T>` does by hand what `when` does, and there is no `spawn<T>` that returns a `Task<T>`, and no `start_with` that moves a value into a task (the state of a bound function is only read; a value that must be owned by the task goes through a channel, or crosses as a number, as a connection does in `net.serve`).
- **Closures.** `work` gets what it needs from outside as one argument, moved in. Three values need a struct. This is the cost of having no closures, and it is paid at every `with`.
- **Deadlock.** Two mutexes taken in two orders wait for ever, and nothing checks it. Go and Rust do not either.
- **A panic in a task ends the program**, and no destructor runs. This was true before threads.
- **A listener from a socket that the parent program made** (`net.listener_of`) is gone. It made an owner from a number in safe code, and with `net.conn_of`, which is private now, it could make two owners of one socket. A program that is handed its socket by a supervisor needs it back, as a function that asks the system whether the number is a listener.
