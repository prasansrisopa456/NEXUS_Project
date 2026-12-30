# 25 — Concurrency: threads, stopping, and connections without a thread

Status: built in three stages. Since 2026-12-30 a task is no longer a thread unless `NEXUS_TASKS=0` is set (`31-light-tasks.md`); what this document says of threads is how it was built and measured, and the rules for what crosses from one to another are the same for tasks. This is the design of milestone M4 of `24-production-plan.md` as far as it went, what was checked, and what is left. `05-concurrency.md` is the proposal it started from.

## 1. What this stage is, and what it is not

The second half of the thesis in `00-positioning.md` is that the ownership rules which make memory safe also keep threads from racing, without a second set of rules. The first stage (sections 1 to 5) tests that claim with the simplest thing that can test it: threads of the system, and the smallest set of types that a server needs on them.

Built:

- a task is a function with state that runs on a thread, and belongs to a group that waits for it;
- a mutex that owns what it guards, an atomic number, a channel;
- the HTTP server, the rate limit, and the connection pool of the SQLite driver are NEXUS on these, where each had a part in C before.

The second stage (sections 6 and 7) added what stops a task and what keeps a quiet connection from holding a thread. The third (sections 3 and 7) added `task.each`, which lends the elements of a list to several threads, and keeps a connection that reads or sends slowly from costing a thread or much of a processor.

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

`Group` has a `Drop` that waits until its count of running tasks is zero. So structure comes from ownership and needs no syntax of its own: the tasks of a group have ended when the block that holds the group ends, on every path out, a `?` included. A task takes itself off the count after its state has ended, so a group that has waited finds every file, connection, and `Shared` of its tasks released. A group that ends also waits until every task has let go of its share of the group itself.

What runs is a `Bound<fn()>`: no arguments, no result. Three functions are built on it in NEXUS, with no `unsafe` of their own:

- `start_with(group, value, work)` moves `value` into the task, which owns it. The state of a bound function is only read, so the value goes in a list behind a mutex and the task takes it out.
- `spawn(group, value, work)` gives a `Task<R>`, and `join` waits for the result of `work`.
- `map(items, tasks, state, work)` calls `work(&state, item)` for every item of a list on up to `tasks` threads and gives the results in order. The items are moved into the calls; `state` is what all of them read.

A fourth was added in the third stage:

- `each(&mut items, tasks, state, work)` is `map` for a list that stays where it is: `work(&state, &mut item)` is called for every element, on up to `tasks` threads, and may change it. The list is borrowed, not moved, which `start` and `map` cannot do.

```nexus
let mut prices: List<i64> = list_new()
// ...
task.each(&mut prices, 8, rate, raise)   // `prices` is the caller's again here
```

The first three needed one change to the language: **a generic function is a value where its type arguments are known**, from the function type that is wanted there (`let work: fn(i64) -> i64 = same`), from the parameters that the arguments before it decide (`sync.when(&mutex, has_one, 0, pop_one)`), or from the state given to `bind`. Before, it could not be passed at all, and `Channel<T>` did by hand what `when_within` does. It does not any more, and the hand-written `unsafe` blocks of `send`, `receive`, and `close` are gone.

A failed `assert` in a task ends the task and not the program: what it held is released, and its group, or who waits for its result, is told (`26-failure-isolation.md`, section 13).

**Threads are kept** (added with the first item of M11). A thread that has done its task waits one second for another, and at most 64 wait. A task never waits for a thread: it takes one of those, or a new one is started, so tasks that wait for one another cannot hold each other up. What a task was asked (`task.stop`) is cleared with it; two tests hold both. What C code of a program keeps in a variable of the thread stays for the next task on that thread. Before this, every task started a thread. Measured on Linux arm64 in Docker, ten rounds in turns: 54,298 requests a second with a connection each against 50,266 before, 44.9 microseconds of processor for each against 57.1, and no difference on connections that stay open beyond the difference between runs. Two other things were tried and not taken: waiting awake for 30 microseconds before sleeping was slower and used more processor, and `accept4` in place of `accept` and two `fcntl` gave about 4% more, which is inside the spread of the runs.

## 4. What is unsafe, and why it is right

Five additions to the compiler, all but `bound_into_ptr` refused outside `unsafe`, and the last two outside `std` as well:

| Addition | What it does | Used by |
|---|---|---|
| `mut_of(&place)` | As an argument for a `&mut` parameter: a `&mut` borrow of a place that the function only holds a `&` borrow of. The writer vouches that nothing else uses the value meanwhile | `std/sync`, three places (`with`, the wait that `when` and `when_within` share, and `repair`), each between the lock and the release |
| `bound_into_ptr(bound)` | Moves a bound function into an address. Safe by itself; taking it back is not | `std/task`, to hand a task to its thread |
| `ptr_into_bound(address)` | Takes that owner back, once | `std/task`, on the new thread |
| `list_data(&mut list)` | The address of the elements of a list of any type | `std/task`, in `each` |
| `list_lend(address, index, &work)` | Calls a function with a `&mut` borrow of the element at that index | `std/task`, in `each` |

`sync.with` is the whole of the argument for `mut_of`:

```nexus
pub fn with<T, A, R>(mutex: &Mutex<T>, with: A, work: fn(&mut T, A) -> R) -> R {
    unsafe { nxsync_acquire(mutex.lock.handle) }
    let result = unsafe { work(mut_of(&mutex.value), with) }
    unsafe { nxsync_release(mutex.lock.handle) }
    result
}
```

This is the code as it was built. Since M8 a value whose `Drop` lets go of the lock stands for the second call, so that a failure inside `work` releases the lock and marks the mutex (`26-failure-isolation.md`, section 4). The argument is the same.

Between the two calls this thread is the only one inside, so the `&mut` borrow is the only borrow of the value. `work` is a plain function, so it has no state to keep the borrow in; a borrow cannot be stored or sent; and `R` cannot be a borrow of the value that outlives the call. If any of these three turns out false, the mutex is unsound, and that is what the review in section 8 attacked first.

**`each`.** The second stage left this out, because a form that turned an address into a borrow would have put the proof on every writer of an `unsafe` block. The form that was built keeps the proof in one place: the two functions can be called from `std` only, and `each` is their one caller. What it rests on:

- `each` holds the `&mut` borrow of the list for the whole call, so the checker lets nothing else reach the list meanwhile;
- it does not return before every call has: it waits for its group, a wait that a request to stop does not end, and the group would wait again as it is dropped;
- an index is taken under a mutex, so two calls never have the same element;
- `work` is a plain function, which has nowhere to keep the borrow, and `state` is only read.

Trying to get at the list by another way is refused or harmless: moving it into `state` is an error, borrowing an element of it across the call is an error, and another owner of a `Shared` that holds it sees a copy, since the write makes the borrowed one unique first. Three programs in `tests/errors` and `std` tests under both sanitizers hold this.

**Private fields.** One thing was missing for this to hold: every field of a struct could be read from any module, so `mutex.value` read the value with the lock not held. A field can now be declared `private name: T`, and then only the module of the struct names it: reading, writing, borrowing, and making the struct with a literal are refused elsewhere. The functions that the language writes for every type (`equal`, `hash`, `compare`, `to_string` and so `print`, `clone`, and the copy that a write through a `Shared` makes) read every field, so they are refused for a type that holds a struct with a private field. `Mutex.value`, `Atomic.cell`, `Channel.line`, `Group.core`, and `Pool.idle` are private, and so is every field that holds something of the system: the number of a file, a socket, or a listener, the handle of a database connection, and the handle of a cursor. A second owner of one of those could be written out as a literal before, in safe code.

A call that fails inside `task.attempt` while it holds a mutex marks it, and the next to lock it fails until the value is repaired (`26-failure-isolation.md`, section 4).

The lock is a `pthread` mutex that reports a thread taking it twice, and the call fails with a message. (Before M8 that stopped the program; it still does outside every boundary.) Without that, `work` calling `with` on the same mutex would wait for itself for ever, or, with a lock that allows it, would hold two `&mut` borrows of one value.

## 5. What moved from C to NEXUS

| Before | Now |
|---|---|
| `net.c`: the loop that accepts, a thread for every connection, the count | `net.serve(listener, handler, most)` in `net.nx`, on a `task.Group`. `net.c` keeps the flag that `stop` sets and the count that `open_connections` gives, since NEXUS has no value outside a function |
| `net.serve` took two addresses, a function and its context | It takes a `Bound<fn(Conn)>`, which the compiler checks |
| `middleware.c`: the table of the rate limit, behind a lock, one for the program | A `sync.Mutex<List<Slot>>` in the state of each `rate_limit`. The C file is gone |
| `sqlite.c`: the connections that wait, behind a lock | `Pool` holds a `Shared<sync.Mutex<Idle>>`; a `Database` goes back by `Drop`; the idle ones close when the last owner of the pool ends |

The plan's test for M4 was: "the HTTP server has no thread in C, a connection pool is written in safe NEXUS, and the review finds no accepted race." The first two hold with one qualification each: the thread is started by a C file, `task.c` (46 lines then, 171 today with the calls for stopping and for waiting and the threads that are kept), that knows nothing of HTTP, and the pool has no `unsafe` of its own beyond the calls of SQLite that it had.

## 6. Asking a task to stop

A task is asked to stop, never made to. Ending a thread from outside would leave its values unended and its locks held, so nothing does it. Instead every group has a flag, and every wait that can answer "nothing" looks at it:

| The wait | What it answers when the task was asked to stop |
|---|---|
| a read or a write of a connection, `connect` | an error for which `net.stopped` is true |
| `accept`, and the loop of `serve` | an error; the loop ends |
| `sync.receive`, `receive_within`, `when`, `when_within`, `task.join_or_stopped` | nothing, unless what was waited for is there |
| `sync.send` to a full channel | false |
| `time.sleep` | returns early |
| `task.wait`, `task.join`, the end of a group | they wait on: what they wait for has to happen |

So a task leaves by the ways out it already has, and `Drop` runs as always. `stop(&group)` and `stop_after(&group, time)` reach the tasks of the group and of every group made inside those tasks. The flag is never cleared. A request to stop is therefore as strong as the loop that looks at it: a task that computes without waiting goes on until it asks `task.stopped()`.

The same waits look at a second thing, a time that belongs to the thread and not to a group: the limit of one call, which `middleware.time_limit` sets around a handler and takes away when the call ends (`26-failure-isolation.md`, section 16). A group made under it has the time as its own.

**How a wait hears it.** Each thread that waits on a socket in a task has a queue of its own (`kqueue` on macOS, with a user event that `stop` triggers) or a pipe of its own (elsewhere, joined to the `poll` after the first 10 milliseconds of a wait). A wait on a condition of `std/sync` is cut into slices of 20 milliseconds instead, which is the bound on how late it notices. `stop_after` wakes the waiting tasks too: a task that already sleeps has to learn the new time.

The first design gave a group one pipe that all its tasks polled. The benchmark fell from 145,000 requests a second on kept connections to 128,000; with a pipe for each task it was 132,000, and with the pipe joined only after 10 milliseconds 142,000.

## 7. Connections that wait without a thread

`net.serve` gives a connection a thread for as long as it is open. `net.serve_turns` gives it one only while there is work for it. The server keeps for each connection a value of its own, and the handler is called for a turn with both, and with where the turn runs.

- **`On.Loop`** is the thread that accepts and watches all the sockets, in one `kqueue` or `epoll` set. A turn there follows bytes that came, room to write, or a time of the connection. It reads what is there or writes what fits, never waits, and runs nothing of the program. (Since M9, when many connections have mail at once their turns on `On.Loop` run on a few threads beside the loop: `29-waiting-connections.md`, section 13.)
- **`On.Thread`** is a task of its own. A new connection gets one at once, and a turn on the loop asks for one (`Turn.Thread`) when there is work.

A turn says what is to become of the connection: `Wait`, `WaitUntil(time)`, `WaitToWrite(time)`, `Thread`, or `Close`. One that waits is put into a table behind a mutex and its socket into the set, for one event. Ten times a second the loop closes those that waited longer than the time allowed, and gives a turn to those whose own time has come.

`std/net/http` is built on it, and its turn is one function for both places. A connection that sends nothing for `park_after` (5 milliseconds) after an answer is set aside. A request that has come in part is set aside at once, with the head that was read, how far the chunks have been taken, and the time by which the rest must be here. The loop reads what arrives for such a request, once for each arrival, and gives it a thread only when it is whole, for the handler; or when 4,096 bytes came with more behind them, so that a large upload is not the loop's work. An answer that the socket does not take is kept with the connection and sent as room appears, under `write_time`; the handler's thread waits for room `park_after` at a time first. So a client that sends or reads slowly holds no thread, and a byte now and then does not begin its time again.

**With a layer such as TLS (M5).** A connection whose handshake is not done gets its turn on a thread and not on the loop, because the steps of a handshake are work, and the handshake must be done within `head_time`. A layer can hold bytes that it has already taken from the socket, and the set does not wake for those, so after a turn that says to wait the loop gives another while the layer still has bytes and each turn takes some. A layer can also have to write before it can read; the socket is then watched for room as well.

**Since M9 and M10.** A message posted to the mailbox of a connection also gives it a turn, and HTTP can send an answer in parts without a thread (`29-waiting-connections.md`). HTTP can hand a connection to another protocol, such as WebSocket. A connection that the loop closes, for its time or for `net.stop`, is dropped on a thread, and after `net.stop` one that comes to wait to read is closed (`30-websocket-pubsub.md`, sections 3 and 5). HTTP and WebSocket do not leave it at that since stage 3 of M12: they answer what was asked before they close (`34-running-it.md`, section 7).

This is not a scheduler of green threads, which came later (`31-light-tasks.md`). In this stage a handler that waits, for a database or another server, holds its thread while it does. What is taken away is the cost of the connections that say nothing, or say or take it slowly.

**What the first shape cost, and what changed.** In the second stage the loop did nothing but start a task for every arrival, and a thread wrote its answer until the client had taken it. Measured on an Apple M4 Max, one run each:

| | Second stage | Third stage | A thread for every connection |
|---|---:|---:|---:|
| CPU in 5 seconds, 1,000 clients sending 1 byte ten times a second | 6.6 s | 0.31 s | 0.73 s, 1,001 threads |
| Threads with 200 clients that do not read a 900 KB answer | 201 | 1 | 201 |

**A send that did not return.** macOS follows `MSG_DONTWAIT` in `recv` and not in `send`. A `send` on a blocking socket stayed in the system until the other side read, so `write_time` and `write_within` had no effect there, in every version of `std/net` before this one: a client that asked for a large answer and did not read it held a thread of the server for good. Every socket of a connection is non-blocking now. It was found when the loop, which was to write without waiting, waited.

**What the measurement found.** With 10,000 idle connections parked, requests from 16 other connections fell from 145,000 a second to 67,000, although the idle ones had no thread. `sample` showed the time in `poll`, `recvfrom`, and `send`: on macOS, `poll` costs more for every socket that the process holds, even those it is not asked about. With a `kqueue` for each thread the server answers 147,103 requests a second with no idle connection and 144,255 beside 10,000, with one thread while they are idle (Apple M4 Max; measured again with M5: 147,188 and 142,774). On Linux a task waits with `poll` on its own socket and its pipe, and the parked connections are in `epoll`; that was measured later, beside Elixir (`benchmarks/results/linux-arm64-docker/beam.md`). `benchmarks/idle.py` writes the numbers for the three languages to `benchmarks/results/idle.md`.

## 8. How it was checked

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
- **Not run at the first stage:** Linux (see the end of this section), and `nexus test` with tests that leave tasks running.

**The second stage.** `std/task_test.nx` has 17 tests and `std/sync_test.nx` 8; the 144 tests that `std` had then and the 13 and 23 of the packages run under both sanitizers without a report, as does `examples/service` under load. Five mechanisms were broken one at a time (the wake on a stop, the stop check of a condition wait, the second watch of a parked connection, the helper threads of `map`, the wake for a new stop time), and a test failed or hung each time. The waits with `poll`, which Linux uses, were run on macOS with `kqueue` switched off; the `epoll` set of the parked connections ran on Linux later (end of this section).

A second agent was asked to break what the stage added. The stress of parked connections held: 40 clients, random pauses around parking and expiry, no report and no wrong answer. It found these, which are fixed and have tests:

| Finding | Cause |
|---|---|
| A stop time set while a task slept already was missed: a sleep of a minute ran the whole minute | `stop_after` stored the time and woke nobody |
| `park_after = 0` kept a thread with every quiet connection, and `idle_time` no longer closed them | 0 means "no end" to `read_within` |
| `idle_time = 0`, which was no limit, closed every waiting connection within a second | the new look at who has waited took 0 as no time |
| A sleep of the longest `i64` returned at once in a task | the end of the wait overflowed |
| `task.spawn` or `task.map` with work that returns nothing crashed the compiler | a type parameter that stood for nothing was given a place to be kept. It is an error at the call now |
| `let f: Bound<fn(i64) -> i64> = bound(same)` was refused | `bound` did not read the written type |

Reading the code for the fix of the first found one more: with `poll`, a wait of more than 2,000 seconds asked for 23 days.

Fixed after the review, and each with tests:

- `Option.Some(f())` and `Box { value: f() }`, where `f` returns nothing, crashed the compiler, as before this stage. They are errors now.
- A request that had come in part held its thread until the rest came. It waits without one now (section 7); three tests, each of which fails with its part taken out.
- A test that hung had to be ended from outside, which left its process behind. `nexus test` ends it itself (`--timeout`).

**On Linux.** The stage was run on Linux arm64 (kernel 7.0 in Docker, clang 19): the whole suite passed, and then the 147 tests of `std` and the 13 and 23 of the packages ran under the address and the thread sanitizer. The thread sanitizer found one more fault, which macOS had not shown: a turn put its connection into the table, let go of the lock, and then asked for the socket to be watched. In between, another thread could close the socket, and the number could already be a new connection's. Both are done inside the lock now, and 15 runs of the HTTP tests gave no report where the first run had. x86-64 was not run here, since the emulation crashed the Rust compiler; CI ran it at the next push, at `346e344`, and passed.

**A third review** was given the resumable reader. About 2,350 ways of splitting requests gave no different answer and no way to read another request than the one sent; 60 clients that reset and closed at random gave no report from the sanitizers. It found:

| Finding | Cause | What was done |
|---|---|---|
| `head_time = 0` or `body_time = 0`, which were no limit, answered 408 to a request in two parts | the time was added to now | 0 or less is no limit again; a very long time no longer overflows, in `net.read_within` either |
| Lines after the last chunk had no total limit: one connection took the server to 1.1 GB in a second. The committed server did the same | each line was limited, not their number | 8 KiB of trailers (431), and framing held to 16 KiB and 8 bytes for each byte of body (413) |
| `nexus test --timeout` waited as long as a program that the test had started | that program holds the output pipes open | the runner takes what is there after a second |
| Slow clients cost several times the CPU | a thread for every arrival | not fixed then; the third stage did (section 7) |

With these fixes in, Linux arm64 was run again: the suite passed, the 149 tests of `std` and the 13 and 23 of the packages gave no report under either sanitizer, and neither did 10 more runs of the HTTP tests under the thread sanitizer.

**The third stage.** `std/net/http_test.nx` has 23 tests, `std/net_test.nx` 9, `std/task_test.nx` 21; the 160 tests of `std` and the 13 and 23 of the packages run under both sanitizers without a report. Each new mechanism was broken and a test failed: the socket left blocking, the handler run on the loop, writers closed by a stop, requests waiting for a thread closed by a stop, the chunk reader run twice, the set watching the wrong direction, and both checks of the time for an answer. One test failed now and then on a busy machine because its answer of 4 MB fit into the buffers of a connection after all; it sends 16 MB now.

A review of the loop ran about 500 random pipelines with slow reads and half-closes, and 200 clients that did not read, without a sanitizer report. It found:

| Finding | Cause | What was done |
|---|---|---|
| After `stop`, requests already sent were not answered, and an answer on its way could be cut off | a connection that waited for its thread looked like one with nothing to do | marked, and left by `stop`; a test |
| Pieces of exactly 4,096 bytes cost a thread each | a full read was taken to mean that more was behind it | the loop looks first |

It was run on Linux arm64 as the second stage was: the suite passed, the 160 tests of `std` and the 13 and 23 of the packages ran under both sanitizers without a report, and so did 10 more runs each of the HTTP, net, and task tests under the thread sanitizer. x86-64 was not run here; CI ran it at `f5cff57` and passed.

**What the sanitizers of these three stages saw** was the runtime, the C files of the libraries, and every allocation and release of memory, but not the reads, the writes, and the data of the code generated from NEXUS: the compiler did not mark its functions for them. It does since the ninth part of the plan (`20-v0.1-scope.md`), and all tests of `std` and of the packages then ran clean under the address and the thread sanitizer on macOS.

## 9. Kill criterion

The plan asked for one. For this stage:

> If safe code (no `unsafe` block and no `extern` of its own) that imports `std` can be made to race, and closing the hole needs a marker on types for what may cross threads (`Send`/`Sync` in Rust), or a lifetime in the source, then the claim "one set of rules" is false for threads, and the model in section 2 is replaced, not patched.

A hole that is closed by making a runtime function stop writing through a shared borrow, or by a private field, does not trigger it: that is the rule of section 2 being enforced. A hole that needs the type system to tell types apart does.

A second, softer criterion: if a server written this way is slower than the one with threads in C by more than the run-to-run difference, the abstraction costs too much. Measured after the move (Apple M4 Max, medians of 5): the HTTP server answers 145,268 requests a second on kept connections, against 144,994 before; the service reads a row 127,831 times a second, against 124,025. Both are inside the run-to-run difference. After the second stage: 146,576 and 128,199. After the third: 147,103 and 126,673.

## 10. What is left, and why it waits

- **More than one element for each borrower.** `each` lends elements one by one. Two tasks that each work on a half of one list, as two slices, still cannot be written: a part of a list can only be read, not lent with `&mut`, and `start` takes owned values. A borrow held by any task of a group, as `std::thread::scope` of Rust allows, needs the checker to know that a group ends before a borrow does.
- **Tasks that are not threads.** Done since, with M11: `31-light-tasks.md`.
- **Closures.** `work` gets what it needs from outside as one argument, moved in. Three values need a struct. This is the cost of having no closures, and it is paid at every `with`.
- **Deadlock.** Two mutexes taken in two orders wait for ever, and nothing checks it. Go and Rust do not either.
- **A wait that a failed task was to end.** A task that fails ends alone (`26-failure-isolation.md`). A receiver of a channel, or a `when`, that counts on it waits until the channel is closed or it is asked to stop.
