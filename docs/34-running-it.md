# NEXUS — Running it

Status: stages 1 and 2 of four are built, 2026-12-30: `std/inspect`, a look into the running program, and `std/trace`, which follows one request through its tasks and on to other programs. The other two are a design: a new version of a server without a dropped connection, and several machines. This is M12 in `24-production-plan.md`. Sections 1 to 5 are the look, and section 6 is tracing, as they are built; sections 7 and 8 what the other stages are to be and what stands in their way today; section 9 the stages; sections 10 and 11 what is not done.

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
| 2 | Tracing of one request through its tasks | built; section 6 |
| 3 | A new version of a server without a dropped connection | not started; section 7 |
| 4 | Several machines | not started; the owner decides whether before 1.0 |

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
