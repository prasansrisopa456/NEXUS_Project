# NEXUS — Running it

Status: stage 1 of four is built, 2026-12-30: `std/inspect`, a look into the running program. The other three are a design: following one request through its tasks, a new version of a server without a dropped connection, and several machines. This is M12 in `24-production-plan.md`. Sections 1 to 5 are the look, as it is built; sections 6 to 8 what the other stages are to be and what stands in their way today; section 9 the stages; section 10 what is not done.

## 1. What is missing without it

A server that is slow at three in the morning has to be asked what it does, and until now a NEXUS program had no answer. `top` shows a processor that is not busy, a debugger stops the program and shows threads, and since tasks share threads (`31-light-tasks.md`) a thread says nothing of the task that waits. The log says what has ended, and what is slow has not ended. The BEAM has `observer`, Go has the list of its goroutines in `net/http/pprof`.

The question to be answered is one: **this request is slow, what does it wait for?**

## 2. What a program writes

```
let inspector = inspect.open(&string_from("/run/app/look"))?
```

From then on, until `inspector` ends, `curl --unix-socket /run/app/look http://app/` gives lines for a person and `/json` the same for a program. `std/README.md` has the chapter, with what an answer looks like. `examples/service` opens one if `LOOK` is set.

A task is described by what it does (`task.label`; a server of HTTP does it for each request), how long it has been there, which task started it, and what it waits for: to read or to write, and with whom; a time; a lock, and which task had it; a change behind a lock; the tasks of a group; the result of a task; a value from a channel, or room in one; the addresses of a name; a connection to be made; the connections of a server.

So the question is answered by going from line to line: the request waits for its tasks, which are named; one of them waits for a lock that another had; that one waits to read from the database at this address since four seconds.

## 3. How it works

**Each task notes its own waits.** The state that the runtime keeps for a task or a thread (`NxFlow` in `runtime.c`) has a reason, the time when the wait began, and what is waited for: a descriptor, a lock, a group. The task writes them before it waits, and takes the reason away after. They are atomic numbers without an order between them: who looks may see the reason of a wait with the time of the one before, for some nanoseconds. That is the price for a wait that costs one look at the clock and four writes to memory that only this task writes.

**The tree was there.** Groups form a tree, so that a request to stop reaches every task below. The look walks the same tree. What was added is a list of the groups that no task made, and that threads are linked into their groups as tasks are. The lock of a group is held while its tasks are looked at, so none of them can end meanwhile; its tasks cannot begin or end for that time.

**The oldest are kept.** A look at 100,000 tasks must not become an answer of 10 MB. The tasks go through a heap of the size that was asked for, and what is left are the oldest, sorted. All are counted.

**Labels are said only while somebody can look.** A server that has no inspector does not make them.

**The answer comes from the program itself**, over HTTP, in a task of a group of its own. It does not use `net.serve`, because `net.stop` ends every server of a program: a look has to work above all while a program ends and something holds it up. At most eight ask at once.

## 4. Who may look

The names of paths are names of customers and numbers of orders. So the look is a file and not a port:

- a socket of the kind `AF_UNIX` with the mode 0600, set before it is listened on: at no time can another user connect;
- of a path, what comes before `?`; no header, no body, no value of a channel or a lock;
- a label is what a client sent. Control characters, the second row of them (U+0080 to U+009F), and what is not UTF-8 become `?`, so that no path can clear the terminal of who looks or write over it. It is cut at 127 bytes, never inside a character;
- the program cannot be changed through it. There is no way to stop a task, and none to set anything.

A proxy that puts it on the network takes all of that away.

## 5. What was checked and measured

`std/inspect_test.nx` has a task in every kind of wait but three (a name, a connection being made, the connections of a server) and asks what is seen: the task that holds a lock, the group that a task waits for and its tasks, the address, the time of a wait that looks many times; labels cleaned and cut; the oldest of 101 tasks; the numbers of the process; both answers over the socket; an inspector that ends while a client says nothing; and a request to a server that leads to the task it waits for. `std/net_test.nx` has the local sockets. Both pass with tasks that share threads and with a thread for each.

A program in which eight tasks start and end groups of ten without a pause while two others look, for four seconds, ran without a report under AddressSanitizer and ThreadSanitizer.

Cost, on Linux arm64 in Docker, an Apple M4 Max, four processors for the server, medians of four turns with the version before, thousands of requests a second:

| Asked | Before | Now | Now, with an inspector open |
|---|---:|---:|---:|
| HTTP/1.1, 256 connections | 444 | 440 | 438 |
| HTTP/1.1, 256 connections, 32 at once | 1335 | 1260 | 1262 |
| HTTP/2, 256 connections | 285 | 280 | 279 |
| HTTP/2, 256 connections, 32 at once | 1585 | 1565 | 1573 |

The differences are 0 to 2%, and one turn differs from the next by as much. With 32 requests at once over HTTP/1.1 it is 5 to 6%, in turns that differ by 10%: what of that is the look is not settled. Starting a task and waiting for it costs the same as before on Linux (1.05 microseconds from a task); on macOS 1.24 in place of 1.18 microseconds from a task and 6.8 in place of 6.0 from `main`.

A look, the best of five, in microseconds:

| Tasks | Counted only | The 1,000 oldest | All |
|---:|---:|---:|---:|
| 1,000 | 16 | 88 | 105 |
| 10,000 | 127 | 560 | 818 |
| 100,000 | 7,986 | 13,167 | 15,689 |

The lines of 1,000 tasks take 0.1 to 0.2 milliseconds more, their JSON 0.4 to 0.5.

## 6. Stage 2, a design: one request through its tasks

The look says what is slow now. What was slow an hour ago, and in which of five services, is what tracing is for. The form is settled outside: the header `traceparent` of W3C Trace Context carries the number of the trace and of the span that asked.

- A flow carries the two numbers, as it carries its group and its limit of time, and a task that is started takes them over. No function gets a parameter more.
- The server takes them from the header or makes them, and starts a span for the request; the clients of `std/net/http` and `http2` write the header; the drivers of the databases start a span for a statement, with its text and never its values.
- `task.attempt`-like in form: `trace.span("name", &state, work)` for a part of the program's own.
- Every line of `std/log` has the number of the trace, which alone makes a log readable.
- A span that ends is given to a function of the program, and one that writes the JSON form of OpenTelemetry (OTLP) comes with it. One in how many is kept is decided where the trace begins.

To settle: whether the look shows the trace of a task (it should), and what a span costs that is not kept (nothing but the two numbers, or it will be switched off).

## 7. Stage 3, a design: a new version without a dropped connection

The new program is started, takes over the listener, and the old one finishes what it has begun. Part of it is there: `net.inherited_listener`, and systemd that holds the socket. What is missing, found by reading the code for this document:

- **A server that is told to stop drops requests.** At `net.stop`, `serve_turns` closes at once every connection of HTTP/1.1 that waits to read, one with half a request among them, and a client that sends its next request at that moment gets an error. It has to go on for a time: answer what comes with `Connection: close`, and only then close. HTTP/2 tells the client which request was the last, and is right already.
- **No signal is heard.** A service is stopped by `SIGTERM`, and a NEXUS program dies of it. It has to be a stop as `net.stop` is.
- **Nothing starts the new program** when there is no systemd: with the listener passed on, told when it is ready, and with the old one going on if the new one fails to start. After `fork` in a program with threads only few calls are allowed, so all that `exec` needs is made before it.
- **`net.stop` is one for the whole program**, and is cleared when a server returns.
- The look has to pass to the new program: its file is replaced, and the old one must not take the new one away. The second half is built (`listen_local` looks whether the file is still its own); for the first a file on which the old program still listens has to be taken over on purpose.

Done when: a server is replaced while `h2load` asks it over HTTP/1.1 and HTTP/2, many times, and no request fails.

## 8. Stage 4: several machines

Membership, messages between machines, and publish and subscribe across them. `08-distributed-systems.md` puts this after 1.0, and the plan does not move it. It is large, the other three do not need it, and most services that need it today have it from Redis, NATS, or their database: `std/database/redis` subscribes to messages, so a room of `std/net/pubsub` on several machines can be built on it by a program. Whether it is to be built now is the owner's decision.

## 9. The stages

| Stage | What | State |
|---:|---|---|
| 1 | A look into the running program | built |
| 2 | Tracing of one request through its tasks | not started; section 6 |
| 3 | A new version of a server without a dropped connection | not started; section 7 |
| 4 | Several machines | not started; the owner decides whether before 1.0 |

## 10. What the look does not do

- **It does not see a wait inside C, or for a file.** Such a task runs, for all that the runtime knows. How long it has run without a wait is shown, and is the hint.
- **It has no stack of calls.** Which line a task waits at is not shown. The reason and the label take its place.
- **It does not know the holder of a lock between threads**, with `NEXUS_TASKS=0`; nor of any lock whose holder was not among the tasks it named.
- **It says nothing of the past**: no counts of waits, no times by path. The access log has the time of each request.
- **A task that was started and has not begun** is only counted, in the queues.
- **It is not there unless the program opened it.** A signal that opens one would be a way in that nobody asked for.
- **Nobody outside the project has reviewed it.**
