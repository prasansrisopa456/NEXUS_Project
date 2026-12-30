# NEXUS — Sending to a Waiting Connection

Status: proposed 2026-12-28, and the three points of section 9 decided by the owner the same day. The four stages of section 7 are built (sections 11 to 14). This is the design of M9 in `24-production-plan.md`.

## 1. What cannot be written today

A connection of `net.serve_turns` gets a turn when bytes come, when there is room to write, or when its time has come. No other task can wake it. A server therefore cannot push a chat message, a price, or the progress of a long job to a client that says nothing. It has two ways around: look on a timer (`Turn.WaitUntil`), which is late by up to the timer and costs a turn for every connection that has nothing to say, or give the connection a thread that waits on a channel (`net.serve`), which is what `serve_turns` is there to avoid.

## 2. What a program writes

A **mailbox** holds what is to be sent on one connection. The connection owns it; any number of tasks hold a **sender** to it.

```nexus
// std/net
pub fn mailbox(most: i32) -> Mailbox                      // at most `most` bytes may wait
pub fn sender(box: &Mailbox) -> Sender
pub fn same(to: &Sender) -> Sender                        // one more, for another task
pub fn post(to: &Sender, message: String) -> bool         // never waits; false: not queued
pub fn post_shared(to: &Sender, message: &Shared<String>) -> bool   // one copy for many
pub fn finish(to: &Sender)                                // no more will come
pub fn attach(conn: &mut Conn, box: Mailbox) -> bool      // false: no loop serves it
pub fn take_mail(conn: &mut Conn) -> List<Shared<String>> // in a turn
pub fn mail_ended(conn: &Conn) -> bool                    // finished, and all of it taken
```

A turn of `serve_turns` attaches a mailbox, gives the sender to whoever is to write (a list of subscribers in a `sync.Mutex`, for one), and from then on calls `take_mail` and writes what it gets. The loop does not write the messages itself: only the turn knows where its own output stands and how its protocol frames a message.

In the HTTP server a handler answers with a response whose body comes later:

```nexus
fn prices(feed: &Feed, request: &mut http.Request) -> http.Response {
    let box = net.mailbox(64 * 1024)
    subscribe(feed, net.sender(&box))
    http.events(box)                 // 200, text/event-stream
}

// in any task
net.post(&subscriber, http.event("price", &string_from("101.5")))
```

`http.events(box)` is `http.streamed(200, "text/event-stream", box)` with what server-sent events need. `http.event(name, data)` gives the text of one event.

## 3. How it works

**Data.** A mailbox is a `Shared<sync.Mutex<Mail>>`: the messages, their bytes, the limit, whether it is closed or finished, whether something has arrived since the last turn began, and the bell of the loop that serves the connection, once it is attached. A bell is a `Shared<sync.Mutex<Bell>>`: the numbers of the connections that have mail, and the descriptor that wakes the loop (`EVFILT_USER` of the loop's `kqueue`; an `eventfd` in its `epoll` set). The bell does not refer back to the server, so nothing holds itself.

**A post** appends the message and, if nothing had arrived yet, rings: it puts the number of the connection on the bell and wakes the loop. Posts that follow before the turn ring nothing. A mailbox that has mail when it is attached rings when the turn that attached it has ended, unless that turn took the mail.

**A task that has the connection may wait for it itself.** Since 2026-12-30 a task whose connection has had mail waits for the socket and for more mail for up to 5 ms after its turn, before the loop has the connection again. A post then wakes that task and rings nothing (`31-light-tasks.md`, section 7.6). With `NEXUS_TASKS=0` it is always the loop that waits.

**A turn** starts by marking the mail as seen, inside the lock, and then runs. After the connection is parked again, the loop or the thread looks once more: if something arrived meanwhile, it rings. Both the append and the mark happen under one lock, so a message is either there when the turn takes the mail or rings after it. A turn that does not take its mail gets no further turn for it until another post, so there is no spinning.

**The ring does not take a connection that waits for its thread.** Such a connection is in the table and is marked `handed`; the turn its thread is about to get takes the mail.

**A connection that waits for room to write** is woken by a ring, cannot write, and waits again. That costs one turn for each burst of posts, and nothing is lost: the turn after the room comes takes the mail.

**The limit.** `post` refuses a message that would put more than `most` bytes in the queue. A turn takes mail only when it has sent what it had, so a connection holds about twice `most` at the most.

**The end.** A mailbox that is dropped, attached or not, is closed: `post` returns false from then on, and a program uses that to drop the subscriber. A connection closes its mailbox when it ends, whatever ended it. A handler that fails after it has given away a sender drops its mailbox on the way out. When the loop ends, the bell is closed, so that a late post does not write to a descriptor number that has another owner.

**A ring that comes late.** The number of a closed connection can be given to a new one while its ring is still on the bell. The new connection then gets one turn with nothing to do.

**What does not change.** A program that attaches nothing gets the turns it gets today. A connection with a TLS layer is written by its turns as now, so no layer is touched from two threads. `net.serve`, with its thread for each connection, keeps using channels; `attach` returns false there.

## 4. An answer in parts

`std/net/http` sends the head of a streamed response with `Transfer-Encoding: chunked`, attaches the mailbox, and sends each message as one chunk. `finish` sends the last chunk, and the connection goes on to its next request.

| Matter | What happens |
|---|---|
| A client that does not read | `write_time` applies to what is being sent, as to any answer; then the connection is closed |
| A quiet stream | it is not closed for being idle; `http.events` sends a comment line after `beat_time` of silence (30 s), so that a dead client is found and a proxy keeps the connection |
| A client that closes | the read gives the end, or the write fails; the connection and its mailbox close |
| A request sent while the stream runs | it waits in the buffer; beyond the limit of a head the connection is closed |
| `net.stop` | `http.events` ends with its last chunk, and the client asks again; any other stream has `write_time` to come to its end and is then closed without a last chunk, so the client sees that it was cut (since M12, stage 3; before, both were cut at once) |
| HTTP/1.0 | no chunks; the end of the connection is the end of the body |
| `HEAD` | the head only; the mailbox is dropped |
| Middleware | a streamed response is a `Response`: headers can be added. A time limit covers the handler, not the stream; the access log has its line when the handler returns |
| `limits.connections` | a stream counts as a connection like any other; the default of 1,024 is to be raised by who serves many |
| `http.serve`, one connection on the caller's thread | has no loop: a streamed response is answered with 500 |

No code outside `std/net/http` makes a `Response` with its fields today (searched in the repository), so a new field breaks none of it.

## 5. The two smaller items of M9

**A wait that says it was stopped.** `sync.when` waits on when its task is asked to stop, which is what M8 left open: a call that fails while it owns such a task waits for ever (`26-failure-isolation.md`, section 17). The proposal is that `when` returns `Option<R>`, nothing when the task was asked to stop, as `receive` and `when_within` do. It breaks code that calls `when`; in the repository that is three calls in tests. `std/task` uses `when` to wait for its own groups and must keep waiting, so it gets a private form. For `join`, which twelve calls use for its result, a second function is added, `task.join_or_stopped`, and `join` stays.

**A listener that the parent passed on.** `net.inherited_listener() -> Option<Listener>` takes the socket that systemd, or another parent that sets `LISTEN_FDS` and `LISTEN_PID`, has opened. It checks that the descriptor is a listening socket and gives it out once in a process, so safe code cannot make two owners of one socket. The parent keeps the socket while the program is restarted, and no connection is refused.

## 6. What was measured before this design

A throwaway C program on macOS arm64, loopback, 10,000 connections that wait, 100 bytes to each, 21 rounds: the time from the first post until a second thread had received the last message.

| Way | Median | Range |
|---|---:|---:|
| One thread posts, one loop is woken, writes, and watches again | 38 ms | 30 to 42 ms |
| One thread writes to the sockets itself | 45 ms | 32 to 54 ms |

Both figures include the thread that receives, and nothing of NEXUS: no turn, no boundary around it, no framing. They say that handing the writing to one loop is not what will limit this, and they give no figure for NEXUS itself.

Also tried: a `Shared<sync.Mutex<...>>` in a struct, cloned into two tasks that each put 1,000 messages in it, with the thread sanitizer and the leak check. 2,000 arrived, no report.

## 7. Stages, each checked before the next

| Stage | What | Checked by |
|---:|---|---|
| 1 | Mailbox, sender, bell, and the loop that wakes, in `std/net` | tests on raw `serve_turns`: full, closed, finished, a failed turn, `stop`; many tasks posting while turns run, with every message counted; leak check and both sanitizers, macOS and Linux |
| 2 | Streamed responses and server-sent events in `std/net/http` | a client that reads the chunks; a slow one, one that closes, one over TLS; the service example |
| 3 | The measurement | one message to 10,000 waiting clients, NEXUS beside Elixir in the same Docker environment: time to the last, memory, threads; the HTTP server again, for section 8 |
| 4 | `when`, `join_or_stopped`, `inherited_listener` | a failed task that owns a waiting one now ends; a restart under a parent that holds the socket refuses no connection |

Each stage is a commit of its own, with its documents.

## 8. Done when, and when to stop

Done when one task sends a message to 10,000 connections that wait, with no thread for any of them, every one arrives, and the time to the last is written down beside that of Elixir.

The design goes back to the owner if the HTTP server answers more than 5% fewer requests a second and more than the difference between two runs, as in M8, or if the broadcast takes more than twice the time of Elixir and the time cannot be found and removed.

## 9. Decided by the owner (2026-12-28)

| Question | Decision | The way not taken |
|---|---|---|
| A post to a full mailbox | `post` returns false and the message is not queued; the program decides what to do with a slow client | close the connection, so that no client gets a stream with a hole in it |
| `sync.when` for a task that is asked to stop | returns `Option<R>`, which changes programs that call it | a new function beside it, with `when` and the wait for ever that M8 found left as they are |
| The bar of the measurement | no slower than twice Elixir | no bar: write the figure down and judge it then |

## 10. What this does not do

No WebSocket and no publish and subscribe: M10 is built on the sender (it has been built since: `30-websocket-pubsub.md`). No message to a task, only to a connection; a channel does that. No delivery to another machine (M12). Nothing tells a sender that the client has received a message, only that it was queued.

## 11. Stage 1: the mailbox and the loop that wakes

Done 2026-12-28, in `std/net.nx` and `std/net.c`. Nothing in the compiler changed.

**As designed**, with two differences. One more sender is made with `net.same(&sender)`, as `same(&pool)` does for a database: a value with a `private` field cannot be cloned outside its module. `mail_ended` was added, without which a turn could not tell that `finish` was called.

**Checked** by nine tests in `std/net_test.nx`: a post to a connection that waits; a post while its turn runs; eight tasks posting 4,000 numbered messages to one connection, each of which arrived once and in the order of its task; 20 messages to 100 connections; a client that does not read, which fills its mailbox and costs fewer than 5 turns in 300 ms; `finish`; a client that goes and a turn that fails; a connection that only gets messages under an idle limit; and mailboxes that no connection holds. Taking out the look after a connection is parked makes the second fail, and taking out the mark at the start of a turn makes the fifth fail.

The tests of `std`, of the packages, and of `tests/run` passed on macOS arm64 and Linux arm64, with the address and the thread sanitizer; on Linux the address sanitizer reports the same six programs of `tests/run` as before this stage. `net_test` was also run many times over, eight at a time, with no failure left: on macOS, 80 runs in a row use up the ports of the machine, so the address sanitizer run there was repeated in batches of 24, 96 runs in all.

**Cost.** The HTTP server, which does not use mail yet, answered 0.2% fewer requests a second on kept connections, within the 2% between two runs (macOS, 10 rounds in turns). Its figure for a new connection for each request varied too much between runs to say anything (47%). Not measured on Linux.

**Not yet there.** No program outside the tests uses a mailbox, `std/net/http` does not know of one, and the broadcast to 10,000 connections has not been measured. That the ring leaves alone a connection that waits for its thread has no test of its own. A turn on the loop that is woken for a message runs on the loop, so one post to very many connections holds the loop until all their turns have run; how long that is came with stage 3, which changed it (section 13).

## 12. Stage 2: answers in parts and server-sent events

Done 2026-12-28, in `std/net/http.nx`.

**As section 4 says**, with these differences. `streamed` takes a content type, as `respond` does, and not a list of headers; more are added with `add_header`. The silence before a comment line is a field of `Limits`, `beat_time`, so that it can be set, and tested. A program that writes all the fields of `Limits` itself would have to name it; none in the repository does. An empty message is not sent, because a chunk of no bytes ends a body. The example is in `std/README.md`, where the test suite runs it; `examples/service` was not extended.

**Checked** by 13 tests in `std/net/stream_test.nx` and one in `https_test.nx`: the head and the chunks of a stream, and the next request after it; the client of the module reading a whole stream; HTTP/1.0; `HEAD`; a request sent while a stream runs; a client that leaves, one that talks on, and one that does not read; comment lines, and a stream that stays past the idle time; `net.stop`; one event to 100 clients; `serve`, which answers 500; and a stream over TLS that is posted after its handler has returned. `curl` read a stream of events over HTTP/1.1, over HTTP/1.0, and twice on one connection.

The tests of `std`, of the packages, and of `tests/run` passed on macOS arm64 and Linux arm64, with the address and the thread sanitizer; on Linux the address sanitizer reports the same six programs as before. The three test files of the server were run 24 times each, eight at a time, under each sanitizer on both, with no failure.

**Cost.** The server of `examples/http` answered 0.2% more requests a second on kept connections than before this stage, within the 2% between two runs (macOS, 10 rounds in turns); the figure for new connections varied too much to say anything (52%). Not measured on Linux.

**Not yet there.** No browser has read a stream of these, only `curl` and programs in NEXUS. What a waiting stream costs in memory, and a broadcast to 10,000 of them, come with stage 3.

## 13. Stage 3: the measurement

Done 2026-12-28. `python3 benchmarks/broadcast.py` holds 10,000 streams of server-sent events, asks the server to publish, and takes the time until the last stream has the event; the server in Elixir is `benchmarks/beam` on Bandit, with its processes in a `Registry`. Both send the same bytes in an event. In Docker on the Apple M4 Max, Linux arm64, 16 processors, the client in the same container; 5 runs of each in turns, 20 messages a run (`benchmarks/results/linux-arm64-docker/broadcast.md`):

| | NEXUS | Elixir |
|---|---:|---:|
| To the last of 10,000, ms (median, range of the runs) | 16.4 (16.1 to 17.1) | 16.9 (16.1 to 17.0) |
| A request on another connection, 2 ms after the publish, ms | 7.2 | 5.6 |
| Memory with the streams, MB (a stream, KB) | 50.9 (5.0) | 355.7 (17.9) |
| Threads with the streams, and after the messages | 3, then 37 | 48, 48 |

That is 0.97 times the time of Elixir, within the bar of section 9. The first run of the measurement gave 209 ms. Two things made the difference.

**A wait of no time slept.** To read what is there and no more, a turn of the loop gives `read_within` 1 nanosecond. The clock often reads the same again when the wait is worked out, and the system was then asked to wait that nanosecond: a millisecond or more with `poll` on Linux (590 of 60,000 such reads in one profile, 1.4 ms each, which was most of the time the loop was not on the processor), and on macOS, whose clock has steps of a microsecond, nearly every one of them, 25 µs on average. It was so since M4, for every request that the loop read. Now a wait of less than a microsecond is none (`std/net.nx`), and a read with no time to wait does not ask the system a second time (`std/net.c`). 20,000 such reads on macOS took 500 ms and take 5. The broadcast went from about 230 ms to 48.

**One thread wrote to all.** What was left was processor time of the loop, most of it `send`. Threads beside the loop alone helped little, 48 to 41 ms with 8: they waited for one another at the lock of the table of waiting connections. With each thread taking its connections out of the table at once and putting them back at once, 8 threads wrote in 17 ms.

**What differs from the design.** When 256 connections or more have mail at once, their turns are shared by up to 8 threads, or as many as there are processors, and the loop only hands the shares out. So turns on `On.Loop` can run beside one another and beside the loop; they could already run beside turns on threads, and share nothing that they could change. Fewer than 256 are written by the loop, as before. Had the loop taken a share itself, a request on another connection would have waited for the whole broadcast (99th of 100 such requests: 23 ms, against 10 to 14 without). A part of a share that was put back in pieces of 128, to hold the lock for less, was slower (20 ms against 15 in that sitting) and was not kept.

**Checked** by a new test in `std/net_test.nx`: 600 connections get 20 messages each while one of the threads is held up, with connections among them that ask for a thread and others whose turn fails; every one gets all of its own in order, and a `stop` in the middle of a broadcast leaves none behind. It fails if a share is not written, and if the second look after a batch (section 3) is left out. Also, by a script that is not in the repository: 200 events in a row to 10,000 streams, of which every stream got all in order, 0.5 to 0.6 s in all against 1.85 for Elixir, with at most 25 threads in the server.

**Cost, for section 8.** The server of `examples/http`, against the last commit before M9, medians of 10 runs in turns: on Linux arm64 in Docker 0.4% more requests a second on kept connections and 1.2% fewer with a new connection for each; on macOS 1.2% and 0.6% fewer. All within the difference between two runs.

**Not measured.** x86-64, and a network between client and server: over loopback a `send` includes the work of the receiving side. A broadcast to fewer than 256, which the loop writes alone. After the messages the server holds 82 MB, 31 more than before them: the threads are kept for the next time.

## 14. Stage 4: the two smaller items

Done 2026-12-28.

**A wait that says it was stopped.** `sync.when` returns `Option<R>`: nothing, with `work` not called, when the task was asked to stop and the value is not ready. It is `when_within` with no end of time, and the two share their loop; in a task, a long wait in it looks every 20 milliseconds whether the task was asked to stop, as `receive` does. `task.join_or_stopped` is the second function beside `join`. The case that M8 left open, a call that fails while it owns a task in `when`, now ends (`std/task_test.nx`).

**What `std/task` needed.** The end of a group, `wait`, and `join` must go on waiting. A private function of another module cannot be called, so the private form of section 5 is in `std/task`: a shield that the runtime counts for the thread (`compiler/src/runtime.c`), behind which no wait gives up. It is taken away by a `Drop`, so a failure inside takes it away too.

**Programs that call `when` change**, as section 9 decided: they now take the value out of an `Option`. A `work` that returned nothing no longer compiles with `when`, because an `Option` holds a value; `std/task` had one, and it returns a number now.

**A listener that the parent passed on.** `net.inherited_listener()` gave the socket number 3 if `LISTEN_PID` names this process, `LISTEN_FDS` is at least 1, and it is a TCP socket that listens. It is looked at before `main`: a number that is open then cannot be taken by anything the program opens later, so safe code cannot make two owners of one socket. macOS has no answer to `SO_ACCEPTCONN`, and the state of TCP is asked there instead.

**What differs from the design.**

- Only the first socket was given when the stage was done. Since 2026-12-28 each call gives the next passed socket, so a program with two, such as HTTP and HTTPS, gets both; one that is no TCP listener is passed over. The test passes two, and a local socket before a TCP one.
- A socket that is not TCP, such as a local one, is not taken: `std/net` has no listener of that kind.
- The passed socket is set not to block. Two programs may wait on it while one takes over from the other, and `accept` would otherwise hold the one that comes second.
- `serve_turns`, and so `net/http`, stops watching a passed socket when `stop` is called. It used to accept a connection while stopping and close it at once, which for a socket that the next program will serve is a refusal. A listener that the program opened itself is treated as before.

**Checked** by `a_listener_passed_on_by_the_parent_is_served` in `compiler/tests/suite.rs`: a server on a socket that the test holds is stopped while a request runs, and started again. A connection made while it stopped and five made while no server ran are all answered by the second one. It fails if the stopping server still watches the socket. A socket named for another process, a connection, a local socket, and a file are not taken.

**Not covered.** No signal is handled: how a running server is told to stop is the program's own matter, a request as in the test. Tried by hand, and not part of the tests: behind `systemd-socket-activate` of systemd 257 on Linux arm64, an IPv4 and an IPv6 socket were served, and a local one was not taken. Not tried: a socket unit under a running `systemd`.
