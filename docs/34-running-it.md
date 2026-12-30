# NEXUS — Running it

Status: three stages of four are built, 2026-12-30: `std/inspect`, a look into the running program; `std/trace`, which follows one request through its tasks and on to other programs; and `std/service`, which puts a new version of a server into place without a dropped request. The fourth, several machines, waits for the owner's decision. This is M12 in `24-production-plan.md`. Sections 1 to 5 are the look, section 6 is tracing, and section 7 the new version; section 8 is what several machines would take; section 9 the stages; sections 10 to 12 what is not done.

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

## 6. Following one request

The look says what is slow now. What was slow an hour ago, and in which of five services, is what tracing is for. A request has a trace, with a number of 32 digits; each part of it is a span, with a name, a beginning, a length, values, and the span that it is a part of.

### What a program writes

```
let tracer = trace.open(otlp.sender("shop", &string_from("http://127.0.0.1:4318")))?
```

`std/README.md` has the chapter. `examples/service` opens a tracer if `TRACES` is set. The rest comes by itself: the server begins a span for each request, the clients and the statements begin theirs inside it, and tasks take over where they were started. A program adds its own with `let part = trace.begin("price")`, which ends with its owner.

The design had `trace.span("name", &state, work)`, with a function for the part. A value that ends with its owner says the same with less: the language ends it on every way out, `?` and a failure among them.

### How it works

**The task knows its span.** `NxFlow` in `runtime.c` has a stack of the spans that the task is in, and a task that is started begins with the one on top of the starter's stack. No function has a parameter more. A span is counted by those who are in it, so a task may outlive the span that it was started in, and what it begins then is still a part of it.

**Not kept is not free, and cheap.** Whether a trace is kept is decided where it begins, for all of it: `one_in` of the options, or the flag in the `traceparent` that came. One that is not kept has numbers all the same, because the log shows them and the next program is told them; its spans have no name and no values.

**Without a tracer** each place asks one number in memory whether one is open, and goes on.

**Spans that end wait in a list** with room for 10,000. A task of the tracer takes them once a second and gives them to a function of the program. If that function fails, it costs its batch. If the room is full, spans are lost and counted: a collector that does not answer must not make the service slow or its memory grow. When the tracer ends, the last batch is given on, and waited for.

**Others are read with care.** `traceparent` is taken only as the standard writes it, and `tracestate` member by member, 32 at most and 512 bytes. A header that is wrong begins a new trace. The numbers come from a fast generator that each thread begins with random bytes of the system, so that two traces with the same one are not to be expected. They are no secrets: whoever has seen one can work out the next, so a program must not use them as a key or a password.

**The numbers of what is asked outside.** A request that the program sends has `traceparent` with the number of its own span, so what the next service does hangs below it. A header that the program set itself stays as it is. The connection that a client of HTTP/2 keeps for all is in no trace.

### What goes out

A trace leaves the program, for a place that more people can read than its database. So:

| From | In the span | Not in it |
|---|---|---|
| a request that is answered | method, pattern of the route, path, status | what follows `?`, headers, bodies, the address of who asks |
| a request that is made | method, host, port, status | the path, which may carry a password or a token, and what follows it |
| a statement | its text as the program wrote it | its parameters; the message of a failure, which repeats values: kind and number stand for it |
| a command to Redis | its name | keys and values |

What a program puts into a span with `trace.text`, and what it writes into the text of a statement in place of a parameter, goes out.

A server that anyone can reach sets `follow` to false. Else whoever sends the header has every request kept, and may join traces that are not theirs.

### What was checked and measured

- `std/trace_test.nx`, 15 tests: spans in tasks, over a failure, over HTTP/1.1 and HTTP/2 from client to server; what is kept; what is lost; the tracer that ends; headers that are wrong. A test of `std/database/sql` has that no value of a statement is in its span.
- **The tests that the W3C keeps beside the standard** (`scripts/test-tracecontext.sh`): all 41 for level 2 of Trace Context, and 40 for level 1, where one is only for level 2; with tasks that share threads and with a thread for each.
- The traces of `examples/service` in Jaeger 1.76: names, statements below their request, and a trace that began in another program.
- A program in which eight tasks begin spans, fail in them, start tasks that outlive them, and hand on headers, while tracers open and end and two others look: no report under AddressSanitizer and ThreadSanitizer, and none from the tests of `std/trace`, HTTP, tasks, and the log, but for the race inside OpenSSL that `31-light-tasks.md` describes, which the version before has too.

Cost, measured as in section 5, with a handler that answers a short text and does nothing else. Medians of five turns, thousands of requests a second:

| Asked | Before | Now | A tracer that keeps none | One that keeps all |
|---|---:|---:|---:|---:|
| HTTP/1.1, 256 connections | 436 | 440 | 418 | 311 |
| HTTP/1.1, 256 connections, 32 at once | 1289 | 1338 | 1200 | 590 |
| HTTP/2, 256 connections | 278 | 278 | 267 | 225 |

So a program that opens no tracer pays nothing that can be seen, one that keeps none 4 to 7%, and a span that is kept takes 2 to 3.5 microseconds of a processor, the program's function that receives it not counted. For a request that asks a database that is little; for one that does nothing it is up to half, and `one_in` is there for it. Starting a task costs the same as before.

## 7. A new version without a dropped connection

The BEAM replaces code in the program that runs. NEXUS is compiled ahead of time: the new program is started, takes over the listener, and the old one finishes what it has begun.

### What a program writes

```
let running = service.open()?
let listener = service.listen(&running, &string_from("0.0.0.0"), 8080)?
service.ready(&running)
http.run(listener, handler, http.limits())
```

`std/README.md` has the chapter `std/service`. `examples/service` is written so. `SIGUSR2` starts the program that is now in the file of this one; `SIGTERM` ends the service.

### A stop that loses nothing

Before a server can be replaced it has to be able to end. `net.stop` closed every connection of HTTP/1.1 that waited to read, one with half a request among them, and a client that sent its next request at that moment got an error. Now:

| Connection | After `net.stop` |
|---|---|
| it had connected and was not accepted yet | it is served, unless another program has the same socket |
| HTTP/1.1, no request on it | `drain_time`, a second, for one more, whose answer says `Connection: close` |
| HTTP/1.1, requests are here | all are answered; the last says `Connection: close` |
| HTTP/1.1, half a request | `drain_time` for the rest of its head; a body has its usual time |
| HTTP/2 | two steps, below |
| `http.events` | ends with its last chunk, and the client asks again |
| another answer that is sent as it is posted | `write_time` to come to its end, then it is cut |
| WebSocket | closed with 1001, two seconds for the client to end its side |

**The last answer has to arrive.** To close a connection with bytes unread resets it, and the answer can be lost with it. So the server ends its own side, and reads and drops what comes until the client has closed, for a second at most.

**HTTP/2 in two steps**, as RFC 9113 (6.8) advises. A single `GOAWAY` with the last request loses what the client had sent before it read that. The first says 2^31-1, which is only "ask no more here", and behind it goes a `PING`. When its answer is here, the client has read both, and what it had sent before has come. After a tenth of a second more, because many clients answer a `PING` on one thread while another sends, or after `drain_time` if no answer comes, the second `GOAWAY` names the last request. nghttp2 sends a `PING` before all else, so it is given one only when the first `GOAWAY` has gone.

**`net.stop` is for all servers of the program.** The flag was cleared by the first server that returned, and another could miss it. The servers are counted now, and the last one clears it.

### How the place is given over

**Signals** are blocked in every thread before `main`, and one thread waits for them with `sigwait`. No call in another thread is broken off, and nothing runs inside a handler of a signal, where nearly nothing is allowed. Before `service.open` the two that end a program end it as ever.

**The new program** is started with `posix_spawn`: after `fork` in a program with threads only few calls are allowed. It gets the arguments, the environment, and the directory that the old one was started with, kept before `main`; a directory that was a link stays the link, so that `current -> releases/42` leads to the new release. The listeners have the numbers from 3, and behind them is a pipe. `NEXUS_SERVICE` says which listener was asked for with which host and port. All else is closed in the new program: every socket is made with `FD_CLOEXEC`, and Linux closes the rest at the start (macOS has a flag for it).

**Ready is one byte in that pipe.** The old program looks at it and stops. If the pipe ends without one, or `ready_time` is over, the new program is gone or is ended, and the old one goes on. It has not stopped to accept meanwhile, so nobody noticed.

**Both have the same socket**, not two on one port. So a client that has connected and waits belongs to whoever accepts next, and none is refused or reset, as happens with `SO_REUSEPORT` when one of two sockets is closed with clients in its queue.

**The file of the look** is taken over: a program that finds it in use looks which process listens there, and takes it away only from the one that it replaces.

### What was checked and measured

- **Replaced under load** (`scripts/test-replace.py`): 64 connections ask without a pause, half over HTTP/1.1 and half over HTTP/2 with Go's client, and the server is replaced 20 times, every 0.4 seconds; in the clear and over TLS, with tasks that share threads and with a thread for each. No request that was sent was lost: 3.0 million in the 80 replacements on macOS, 1.6 million on Linux arm64 in Docker with four processors for server and clients together. The slowest answer took 14 and 63 milliseconds. The last version, told to end when the clients had gone, ended in 0.01 to 0.07 seconds.
- **What the server cannot help with.** Go's client fails some requests by itself, 18 to 232 in each of these runs. It had chosen a connection of HTTP/2 just before that was told to end, and then neither sent the request nor used another connection, because the body cannot be read twice. The test looks whether a byte of the request was written, asks such a one again, and counts them. A request without a body, or with one that Go can read again, does not have this.
- The same load on a server of Go that hands its listener to another in the same process and calls `Shutdown`, 20 times, on macOS: 1,142 and 1,146 requests failed in two runs, those of the kind above not counted, 683 and 651 of them over HTTP/1.1. `Shutdown` closes a quiet connection of HTTP/1.1 at once, and over HTTP/2 sends one `GOAWAY` with the last request that it has seen. A client whose requests can be sent again does that without a word, so few programs in Go see this.
- A test of the suite replaces a server by one that ends before it is ready, by one that is never ready, and by two that are good; ends one with a request in it, with two signals, and by its time; and has a socket and the notices of systemd go from one to the next, against a stand-in.
- Tests of each module for the table above.
- Under AddressSanitizer and ThreadSanitizer: a server that is replaced 12 times under load, in both modes of tasks, and the tests of the modules. No report but the one of the race inside OpenSSL that `31-light-tasks.md` describes.

Cost, measured as in section 5 against the version before. Medians of five turns, thousands of requests a second:

| Asked | Before | Now |
|---|---:|---:|
| HTTP/1.1, 256 connections | 439 | 444 |
| HTTP/1.1, 256 connections, 32 at once | 1282 | 1261 |
| HTTP/2, 256 connections | 277 | 272 |
| HTTP/2, 256 connections, 32 at once | 1533 | 1607 |

The differences go both ways, and one turn differs from the next by as much.

## 8. Stage 4: several machines

Membership, messages between machines, and publish and subscribe across them. `08-distributed-systems.md` puts this after 1.0, and the plan does not move it. It is large, the other three do not need it, and most services that need it today have it from Redis, NATS, or their database: `std/database/redis` subscribes to messages, so a room of `std/net/pubsub` on several machines can be built on it by a program. Whether it is to be built now is the owner's decision.

## 9. The stages

| Stage | What | State |
|---:|---|---|
| 1 | A look into the running program | built |
| 2 | Tracing of one request through its tasks | built; section 6 |
| 3 | A new version of a server without a dropped connection | built; section 7 |
| 4 | Several machines | not started; after 1.0, as the owner decided on 2026-12-30 |

## 10. What the look does not do

- **It does not see a wait inside C, or for a file.** Such a task runs, for all that the runtime knows. How long it has run without a wait is shown, and is the hint.
- **It has no stack of calls.** Which line a task waits at is not shown. The reason and the label take its place.
- **It does not know the holder of a lock between threads**, with `NEXUS_TASKS=0`; nor of any lock whose holder was not among the tasks it named.
- **It says nothing of the past**: no counts of waits, no times by path. The access log has the time of each request, and tracing what it was spent on.
- **A task that was started and has not begun** is only counted, in the queues.
- **It is not there unless the program opened it.** A signal that opens one would be a way in that nobody asked for.
- **Nobody outside the project has reviewed it.**

## 11. What tracing does not do

- **The span of a server ends when its handler returns.** An answer that is sent piece by piece after that, or a connection that becomes a WebSocket, is not in it. A client of HTTP/2 that reads the body as it comes (`http2.answer`) has a span that ends with the header fields.
- **A batch that cannot be sent is lost**, with a line on standard error. It is not kept and not sent again. A collector beside the program is the usual answer.
- **`otlp.sender` speaks no TLS and sends no token.** `otlp.encode` and a function of the program do.
- **A statement does not name its kind of database**, and the calls inside a driver, such as a wait for a connection of its pool, are not shown apart.
- **The status of gRPC is not looked at**: a call that failed with a status in its trailers is shown as answered.
- **The choice is made at the beginning.** To keep only what was slow or failed, all has to go to a collector that chooses.
- **There are no metrics**, no events in a span, and no links between traces.
- **One tracer at a time** in a program.
- **Nobody outside the project has reviewed it.**

## 12. What a new version does not do

- **It cannot save a request that HTTP/1.1 loses by design.** A client that sends on a quiet connection at the moment when the server closes it, after `drain_time`, gets an error. Every server has this, also when its idle time is over; HTTP/2 does not. A longer `drain_time` makes it rarer.
- **What is in memory does not go along**: rooms, counts of a rate limit, sessions. A WebSocket and a stream of events end, and their clients connect again.
- **The two versions run beside each other for a time**, so they have to agree on the tables of the database and on what they write into it.
- **After `ready` there is no way back.** To go back is to replace the program again, with the old file.
- **It is not for a container**, whose first process is the program: there the platform starts the new version beside the old one, and `SIGTERM` is what it needs. An answer without an end holds a stop up for `write_time`, 30 seconds, and Kubernetes kills after 30 as well, so one of the two has to be changed there.
- **It was not tried with systemd itself**, only with what stands for it in the test: a socket passed on, and a reader of the notices.
- **One program**, not several workers on one port.
- **Nobody outside the project has reviewed it.**
