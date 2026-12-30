# NEXUS — WebSocket, and Publish and Subscribe

Status: built 2026-12-28: `std/net/websocket`, `std/net/pubsub`, `http.switch_protocols`, `examples/chat`. This is M10 in `24-production-plan.md`. Its defaults follow RFC 6455 and the WebSocket Security Cheat Sheet of OWASP, and take the safer way where they leave a choice (section 6). Sections 1 to 8 say what it is; section 9 what was checked; section 10 the measurement; section 11 what differs from the design; section 12 what it does not do; section 13 the client, added after the four stages.

## 1. What could not be written before

Since M9 a server can send to a client that waits, as server-sent events, which go one way. A chat, a game, or an editor that several people share needs both ways on one connection, and browsers do that with WebSocket (RFC 6455). `std/net/http` could not switch a connection to another protocol: a request had one answer, and the next bytes were read as the next request. And every program that sends one message to many kept its own list of senders, with its own removal of those that had gone.

## 2. What a program writes

A handler of `std/net/http` answers a request with a socket. What the program keeps for it is a value of its own type, and each event is given to a function that may change it. In short, from `examples/chat/server.nx`:

```
struct Member {
    chat: Shared<Chat>,
    name: String,
    room: String,
    place: Option<pubsub.Subscription>,   // left when this is dropped
}

// Once, when the server starts.
let sockets = websocket.sockets(websocket.options(origins), bind(sessions, signed_in))
let rooms: Shared<pubsub.Topics<websocket.Message>> = pubsub.topics(bind(0, may))

// The handler.
websocket.accept(&chat.sockets, request, member, hear)

fn hear(member: &mut Member, socket: &mut websocket.Socket, event: websocket.Event) {
    match event {
        websocket.Event.Open => member.place = pubsub.join(&member.chat.rooms, &member.room, &member.name, websocket.delivery(socket)),
        websocket.Event.Text(line) => pubsub.publish(&*member.chat.rooms, &member.room, &member.name, websocket.text(&line)),
        websocket.Event.Binary(_) => websocket.close(socket, 1003, "text only"),
    }
}
```

There is no event for the end. A connection can end without a turn: its time runs out, or the server stops. What runs however it ends is the `Drop` of what the program keeps: there the place leaves its room, and a program that says "Ann left" says it there.

The functions:

```
// std/net/websocket
pub enum Event { Open, Text(String), Binary(String) }
pub fn options(origins: List<String>) -> Options         // the pages that may connect; the rest as section 6
pub fn sockets(options, authenticate: Bound<fn(&http.Request) -> Option<String>>) -> Shared<Sockets>
pub fn accept<S>(sockets, request, state: S, on: fn(&mut S, &mut Socket, Event)) -> http.Response
pub fn user(socket) -> String
pub fn send(socket, message: Message)                    // to this client, when the function returns
pub fn close(socket, code: i32, reason: str)
pub fn text(line: &String) -> Message
pub fn binary(bytes: &String) -> Message
pub fn sender(socket) -> Sender                          // for other tasks
pub fn same(to: &Sender) -> Sender
pub fn post(to: &Sender, message: &Message) -> bool      // never waits; false: not queued
pub fn shut(to: &Sender, code: i32)                      // close one socket from another task
pub fn shut_user(sockets: &Sockets, user: &String) -> i32   // every socket of a user, as at a logout
pub fn delivery(socket) -> Bound<fn(&Message) -> bool>   // for a room

// std/net/pubsub
pub enum Act { Join, Publish }
pub fn topics<M>(may: Bound<fn(&String, &String, Act) -> bool>) -> Shared<Topics<M>>
pub fn join<M>(topics, topic, name, deliver: Bound<fn(&M) -> bool>) -> Option<Subscription>
pub fn publish<M>(topics, topic, name, message: M) -> Option<i32>   // how many took it
pub fn announce<M>(topics, topic, message: M) -> i32               // the server itself
pub fn members<M>(topics, topic) -> List<String>
pub fn expel<M>(topics, topic, name) -> i32
```

Only `websocket.text` and `websocket.binary` make a `websocket.Message`, and a socket takes nothing else. A string that a user of a chat typed cannot reach another client as bytes of the protocol by a mistake of the program: it does not compile. The frames of a server are the same for every client, so one copy serves a whole room.

## 3. How it works

**Switching.** `http.switch_protocols(response, turn)` holds a `Bound<fn(&mut net.Conn, &mut String, net.On) -> net.Turn>`. The server writes the head of the answer with status 101, and from then on every turn of that connection is a call of `turn`. `std/net/websocket` is built on it and imports `http`; `http` does not know WebSocket. `http.secure(request)` says whether a request came over TLS, and `net.encrypted(conn)` the same of a connection.

**The state.** `accept<S>` puts `state` and `on` behind that `Bound`, whose type does not name `S`. A turn takes the state out, calls `on` with `&mut`, and puts it back; turns of one connection never run at once. The program writes no lock for it.

**Turns.** The thread that watches the sockets does what cannot wait, and a thread is taken for the program's code:

| On the loop | On a thread |
|---|---|
| writing what was posted and what is left over; reading; unmasking a message as its bytes come; answering a ping; the close handshake | every call of `on`, with each whole message in order; `authenticate` again |

The time that `on` takes is not counted in the times of the client (the ping, a message that has begun). While something waits to be sent to a client, nothing more is read from it.

**What is refused**, each with its close code: a frame of a client without a mask, a bit or an opcode that means nothing here, a control frame that is split or longer than 125 bytes, a part of a message where none was started, a new message before the last one has ended, a close with a code that may not be sent (1002); text that is not UTF-8, as soon as the wrong byte comes (1007); a message larger than the limit, seen from the head of a frame before its bytes are kept (1009); more messages than the rate, a message in too many pieces (more than 128 of them, and one for every 16 bytes it has so far), a message that does not come whole in time (1008); a function of the program that fails (1011, with a line on stderr). Messages that came whole before the fault are given to the program first, and its answers sent before the close.

**The handshake** is refused with 400 if it is not one, 426 (with `Sec-WebSocket-Version: 13`) for another version, 403 for an origin that is not in the list or a connection that may have come in the clear (section 6), 401 for no user or one who was signed out while the handshake was under way, and 429 when the user or the address has its most sockets. No extension is ever agreed to. The body of the request is not kept for the life of the socket.

**The end.** A close from the client is answered and the connection closed at once. When the server ends a socket for a fault, it sends the close, ends its side of the connection, and reads and drops what still comes until the client has ended its own, for `write_time` and 1 MiB at most: to close at once with bytes unread would reset the connection, and the frame of close could be lost. `close` and `shut` send their frame after what was sent or posted before it, wait for the client's for `write_time`, and close; from then on `post` says `false`. A socket that another task has shut is told no more of the messages that its client sent. `net.stop` closes each socket with 1001 and gives its client two seconds to end its side; before stage 3 of M12 it cut the socket off without a close frame, and a browser saw code 1006. The client may connect again.

## 4. Publish and subscribe

`std/net/pubsub` keeps rooms by name. It knows no protocol: `Topics<M>` holds rooms of one kind of message, and a member is its name and the function that gets a message to it. `websocket.delivery(socket)` is that function for a socket; a program makes its own for server-sent events (`M` is then `String`, as `http.event` gives it) or for a task of its own.

The rooms are made with `may(name, topic, act)`, and there are none without it. It is asked at every join and every publish, with no lock held. `announce` is for the server itself, and `expel` takes out a user who may not be there any more.

`publish` calls each member while it holds the room, so every member gets the messages of a room in one order. `join` gives a `Subscription`, whose `Drop` leaves the room, and a room without members is gone. The lock of the list of rooms and that of a room are never held together: a room that has lost its last member is marked dead, and another of its name takes its place.

A member that says it could not take a message is taken out. For a socket, that is when more than `waiting` bytes wait for it; `delivery` then lets it have all that waited and closes it with 1008: it connects again and asks for what it missed, and no client is left with a room that has a hole in it. A function of a member that fails takes that member out, with a line on stderr, and the room goes on: the others get the message, and who published it does not fail.

It is on one machine. Several are M12.

## 5. Two changes to `std/net`

A connection that the loop closes, because its time ran out or the server stops, was dropped by the loop while it held the lock of its table of connections. What the program keeps is dropped with it, and with WebSocket that `Drop` is the program's code, which leaves rooms and may publish. The loop now takes such connections out and drops them on a thread, so that a `Drop` that takes long holds up nothing else.

And after `net.stop`, a connection that comes to wait to read is closed. Before, one that always had something to read was handed from turn to turn, and `serve_turns` did not return until the client stopped: with a socket, a client decided when the server stopped. Since stage 3 of M12 each socket is closed with 1001 at a stop and has two seconds for the client to end its side (`34-running-it.md`, section 7).

## 6. Safety: the defaults, and where they come from

Every value can be changed in `Options`, or in `http.Limits` where it is the server's.

| Matter | Default | From |
|---|---|---|
| `Origin`, which a browser sends and a page cannot forge. A browser sends the cookies of a site with a socket that another site opens | one of the list that `options` is given, whole; no list, no page. `Host` is not compared, so a name that is made to point at the server gains nothing (DNS rebinding) | RFC 6455, 10.2: verify it, answer 403. OWASP: an explicit allowlist |
| No `Origin`, or `null` | refused. A program with clients that are not browsers says so (`without_origin`), which lets in a request with none; `null` is never let in | RFC 6455, 10.2 and 4.2.1: a request without one is not from a browser |
| Who it is | `sockets` is not made without `authenticate`, which every handshake is asked of; nothing means 401. An empty name is a socket with no user, which a program says on purpose | RFC 6455, 10.5: left to the server. OWASP: authenticate at the handshake |
| Still signed in | `authenticate` is asked again every 30 minutes with the same request (`recheck`); a socket whose user it no longer names is closed with 1008 | OWASP: check the session again, every 30 minutes commonly |
| A logout | `shut_user` closes every socket of the user, and refuses a handshake that had asked `authenticate` before the call (remembered for 10 minutes). The program ends the session first. What the client had sent and the program had not been told of is not told | OWASP: close them at once, with 1008 |
| What a user may do | rooms are not made without `may`, asked at every join and publish | OWASP: authorize each action |
| TLS | a connection from another machine must have it, or 403. One from this machine passes without, unless the request says it was passed on (`X-Forwarded-For`, `X-Forwarded-Proto`, `Forwarded`): then it is a proxy, which has to be named. Behind a proxy that `proxies` names, `X-Forwarded-Proto: https` is believed. `without_tls` turns it off | RFC 6455, 10.6: should. OWASP: always in production |
| Sockets of one user | 10; beyond that 429 | OWASP: a limit for each user, preferred; no number |
| Sockets of one address | 100; beyond that 429. For a connection from a named proxy, the address is the last of `X-Forwarded-For` that is not such a proxy; from anyone else the header is not read | OWASP: a limit for each address; no number |
| Sockets and connections in all | 1,024 (`limits.connections`) | — |
| Size of a message, after its parts are put together | 64 KiB | RFC 6455, 10.4: limit it; no number. OWASP: 64 KB or less |
| Messages from one user, on all their sockets together (from one address for sockets with no user) | 100 at once, 100 more each minute; beyond that 1008. A message counts as one, and one more for every 4 KiB after the first; a frame of control counts as one, but not the close, nor the pong to the server's ping. Connecting again starts nothing anew | OWASP: 100 a minute as a starting point |
| Masks, control frames, UTF-8, bad input | refused as in section 3 | RFC 6455, 5.1, 5.5, 8.1, 10.7: must |
| Compression | none | OWASP: off unless needed. RFC 6455, 9: no extension that was not asked for |
| A silent client | a ping after 30 seconds, closed 30 seconds later | OWASP: heartbeat and idle limit; no number |
| A message that has begun | whole within 30 seconds | none of the two; so that a slow client cannot hold memory |
| A slow reader | 1 MiB waiting (more than one user can send at once at the default rate), `write_time` for what is being sent, nothing read meanwhile | OWASP: backpressure; no number |
| What is logged | a line for each socket closed for what its client did, for each that the server shuts with 1008 or whose user is no longer signed in, and for each handshake refused for who asks: the code, the address, and the user, never a message or a token. An ordinary opening and closing get none; the access log has the handshake | OWASP: log these, never contents or tokens |

The numbers that neither gives (10, 100, 30 seconds, 4 KiB, 1 MiB) are a choice made here.

**What this costs a program.** It names its origins before any browser gets in, and writes `authenticate`, and `may` if it has rooms. Behind a proxy it names the proxy, or no connection counts as one with TLS, and all its clients together have the 100 sockets of one address. A game or an editor raises the rate, and a program whose users send large messages fast raises `waiting` with it.

**What stays with the program**, since a library cannot know it: whether a password, cookie, or token is right; what a user may do with each message beyond rooms; the shape of what it parses; not putting a token in the query, which ends up in logs.

## 7. What was looked at before the design

- A throwaway program: a value that holds a `Bound` made from a generic state and a function `fn(&mut S, ...)`, called twice. The state changed between the calls, the program's code had no lock, the `Drop` of the state ran when the value ended, and the leak check passed.
- Another: rooms of `Topics<M>` whose members are `Bound<fn(&M) -> bool>`, with a `Message` made only by its module. Publishing a `String`, and making a `Message` outside the module, are both refused by the compiler.
- RFC 6455 was read in its text for the sentences named in section 6. The cheat sheet of OWASP was read as published on 2026-12-28.

## 8. Stages

| Stage | What | Checked by |
|---:|---|---|
| 1 | Connections dropped on a thread, and `http.switch_protocols` | a protocol of lines on a switched connection (`std/net/http_test.nx`), and one over TLS (`std/net/https_test.nx`) |
| 2 | `std/net/websocket` | `std/net/websocket_test.nx`, a WebSocket over TLS in `std/net/https_test.nx`, Autobahn |
| 3 | `std/net/pubsub` | `std/net/pubsub_test.nx` |
| 4 | `examples/chat`, and the measurement | a test in the suite that runs the chat; a try in Chrome; section 10 |

## 9. What was checked

- **Two reviews that tried to break it**, one as a hostile client and one with many things happening at once. They proved 13 faults, which were reproduced, fixed, and are now tested. Among them: the function of one member of a room, failing while another left, ended the program; the rate could be started anew by connecting again; a client that never stopped sending kept `net.stop` from returning; what was posted to a closing socket was said to be taken and was thrown away; a proxy on the same machine that was not named got past the rule of TLS.
- **Autobahn** (`tests/autobahn/run.sh`, `crossbario/autobahn-testsuite`, sections 1 to 7, 9, and 10; 12 and 13 are of compression): 301 cases, 298 OK and 3 that have no right answer, none failed. It is not run in CI: the image is for x86-64 alone and large.
- **The tests of `websocket`** (23) speak the protocol byte by byte: every refusal of section 3 and every row of section 6 that a test can see, a slow handler, messages before a close, text refused before its frame is whole, a stop while a client keeps sending.
- **The tests of `pubsub`** (7): permissions; 8 tasks publishing 1,600 messages while others join and leave, where two members heard the same in the same order; a full member; functions that fail, also while others come and go, and one that publishes to its own room.
- **The chat in Chrome** (a try, not a test in the repository, before the reviews): two users, Thai text and an emoji, the cookie unreadable by the page's script, and a sign out that closed the socket with 1008.
- **On macOS and on Linux arm64**: `cargo test` with and without the cache; the 36 test files of `std` and the packages and the 285 programs of `tests/run` and `tests/modules` under AddressSanitizer with UndefinedBehaviorSanitizer and under ThreadSanitizer, with the leak check; the tests of the servers 20 times each. No failure and no report. On Linux the programs are checked with `-fno-sanitize=function`, for the older fault that `20-v0.1-scope.md` records: without it six of them report it.

## 10. The measurement

Done 2026-12-28. `python3 benchmarks/broadcast.py --websocket` holds 10,000 sockets in rooms, asks the server to publish to a room, and takes the time until the last of the room has the message. NEXUS is `benchmarks/rooms/server.nx` on `websocket` and `pubsub`; Elixir is `benchmarks/beam` on Bandit, a `WebSock` process for each socket, found in a `Registry`. A message has the same bytes in both. In Docker on the Apple M4 Max, Linux arm64, 16 processors, the client in the same container; 5 runs of each in turns, 20 messages a run (`benchmarks/results/linux-arm64-docker/websocket.md`):

| | NEXUS | Elixir |
|---|---:|---:|
| One room of 10,000: to the last, ms (median, range of the runs) | 14.6 (13.9 to 15.8) | 14.4 (13.9 to 14.8) |
| The same: processor time of the server for a message, ms | 86.5 | 168.3 |
| The same: a request on another connection, 2 ms after the publish, ms | 6.3 | 6.0 |
| The same: memory with the sockets, MB (a socket, KB) | 98.1 (9.8) | 431.1 (24.8) |
| 100 rooms of 100, a message to one: to the last, ms | 4.0 (3.5 to 4.5) | 4.7 (3.5 to 6.1) |
| The same: a request on another connection, ms | 1.8 | 0.9 |
| The same: memory with the sockets, MB (a socket, KB) | 69.2 (6.9) | 285.7 (10.3) |

To the last, NEXUS takes 1.02 times the time of Elixir for the room of 10,000 and 0.85 times for a room of 100, within the bar of twice. The ranges of the runs overlap in both, so neither is shown to be the sooner.

**Not explained.** Why a socket costs 9.8 KB in one room and 6.9 KB in rooms of 100, and what sets the 4.0 ms of a room of 100, whose first has the message after 0.7 ms: the client, which runs on the same processors, was not ruled out.

**HTTP that was there.** `examples/http` built with the `std` of before M10 and with this one, asked in turns by 16 clients, medians. On Linux arm64 (in Docker, 9 runs of each): connections that are kept, -0.3% requests a second; a new connection for each, +0.5%. On macOS: +0.7% (9 runs) and -0.5% (15 runs, with a pause before each, without which the ports that closed connections still hold make the runs differ by a third). The criterion of the plan is no more than 5% slower.

**Not measured.** x86-64, and a network between client and server. Messages from the clients, so neither the reading of frames under load nor the rate. TLS.

## 11. What differs from the design

- `sockets` takes `authenticate`, and `accept` no longer takes the user. The design had the handler check the user, which left the check after the handshake to a socket's age: closed after 30 minutes. Now the function is asked again, and a user who is still signed in stays.
- `topics` takes `may`, and `publish` and `join` take the name of who asks. `announce` and `expel` were added.
- TLS is required from other machines; the design only said that `https.run` serves `wss`.
- 1 MiB may wait for a client, not 64 KiB. A message of 64 KiB and its frame is more than 64 KiB; and with 128 KiB, which was tried first, two large messages of one user could close others in the room as slow readers.
- A close from the server for a fault reads on until the client ends (section 3).

## 12. What this does not do

No compression (section 6). The client (section 13) does not connect again by itself, follow a redirect, or offer a subprotocol. No WebSocket over HTTP/2. No Socket.IO, which is a package of its own (section 7 of the plan). No history: a client that connects again gets what is published from then on. No rooms across machines.

A fault older than M10, seen in the review: in a program with two servers, one `net.stop` could end only one of them. It is fixed since stage 3 of M12: the servers are counted, and `net.stop` is for all of them.

## 13. The client

Added 2026-12-28, so that a NEXUS program can connect to another server this way. `std/README.md` has the guide, with a program that the suite runs.

`websocket.connect(url, options)` opens a `ws://` socket for the task that calls it, and `websocket.receive`, `client_send`, and `client_close` use it. The calls wait, as those of `std/net` do. `wss://` is opened by `std/net/wss`, a module of its own, so that a program without it needs no OpenSSL; the certificate of the server and its name are checked. `websocket.open_over` does the handshake on a connection that is there, and refuses `wss://` on one without TLS.

**The server is not trusted.** The handshake is refused for a status other than 101, HTTP other than 1.1, no `Upgrade: websocket` or `Connection: upgrade`, a missing, wrong, or second `Sec-WebSocket-Accept`, an extension or a protocol that nobody asked for, and a head over 16 KiB. A header of the program that is one of the handshake itself, or has a control byte in it, is refused before anything is sent. Frames are refused with the codes of section 3: a mask, a reserved bit, an opcode that means nothing, a control frame that is split or too long, parts out of order, and a bad close (1002); text that is not UTF-8, at the first wrong byte (1007); a message over the limit, 1 MiB, seen from the head of a frame (1009). A connection that ends without a close is an error, and so is a stop of the task, also while the server never stops sending.

**Checked** on macOS arm64 and on Linux arm64 in Docker: the 20 tests of `websocket_client_test.nx` and the one of `wss_test.nx`, and on macOS with the address sanitizer, without a report. 31 checks were taken out of a copy of the client one at a time, and the tests failed for each. The Autobahn test suite as a server against the client (`tests/autobahn/run-client.sh`, sections 1 to 7, 9, and 10): 301 cases, 298 passed, 3 informational, none failed, and the same for how the connections close. Sections 12 and 13 are of compression and were left out.

**Not measured, not checked.** Its speed; x86-64 by hand (CI runs the tests there once they are committed); the thread sanitizer. There is no limit on the number of parts of a message of the server, which the server side has.
