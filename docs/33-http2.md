# NEXUS — HTTP/2

Status: built, five stages, 2026-12-29 and 2026-12-30: `std/net/http2`, a server that takes the handlers of `std/net/http` and answers HTTP/2 and HTTP/1.1 on one port; `std/net/https2`, the same over TLS, which browsers speak; what gRPC needs of a server, a body that is read as it comes and header fields after the body of an answer; and a client, over TLS and without it. This is M6 in `24-production-plan.md`. The frames are read and written by the C library nghttp2, which the owner chose over writing the protocol. Sections 1 to 6 say what it is and why; section 7 what was checked, with the result of h2spec; section 8 its speed beside Go and beside HTTP/1.1, and where the time goes; section 9 the stages; section 10 what it does not do. The measurements were made while a task was a thread unless `NEXUS_TASKS` was set. Since then tasks that share threads are the default (`31-light-tasks.md`): what is said here of `NEXUS_TASKS` is what a program does now, and what is said of threads is what it does with `NEXUS_TASKS=0`.

## 1. What is missing without it

A proxy in front of a NEXUS service speaks HTTP/2 to browsers, and HTTP/1.1 to the service. That is enough for a site. It is not enough for a service that is asked by other services over HTTP/2 without a proxy, for gRPC, which has no other form, or for a program that is to be reached by browsers with nothing in front of it. In HTTP/1.1 one connection answers one request at a time; in HTTP/2 it answers many beside one another. The same holds for a program that asks others: `http.get` opens a connection for every request, and a service that has only HTTP/2, as every gRPC service, could not be asked at all.

## 2. What a program writes

The same handler, given to another `run`:

```
import "std/net/http"
import "std/net/http2"

fn hello(request: &mut http.Request) -> http.Response {
    http.text(200, "hello")
}

let mut router = http.router()
http.route(&mut router, "GET", "/hello", bound(hello))
http2.run(listener, http.handler(router), http2.limits())
```

Over TLS, with the settings that `tls.server` of `std/crypto/tls` made from a certificate and its key:

```
https2.run(listener, http.handler(router), http2.limits(), config)
```

Both answer HTTP/1.1 on the same port, as `http.run` and `https.run` do. The router, the middleware, gzip, `http.streamed`, and `http.events` work the same in both versions. `examples/http2/server.nx` is a whole server, and `examples/http2/tls.nx` one over TLS.

What a handler can tell apart:

- the header `host` is what the client sent as `:authority`, and header names are in small letters, as HTTP/2 has them. `http.header` never looked at capitals;
- `cookie` that came in several parts is one header, joined with `; ` (RFC 9113, 8.2.3);
- `http.switch_protocols`, and so WebSocket, is answered with 500 and a line on stderr over HTTP/2, which has no status 101. Over HTTP/1.1 it works on the same port, and a browser opens a connection of HTTP/1.1 for a WebSocket by itself;
- header fields of an answer that HTTP/2 does not have (`Connection`, `Keep-Alive`, `Transfer-Encoding`, `Upgrade`, `Proxy-Connection`) are left out, and the names of the others are written in small letters.

**A body that is read as it comes.** A handler gets its request when all of it is here. A server can ask for some requests earlier, as soon as their header fields are here, and the handler then reads the body while the client sends it:

```
fn is_upload(request: &http.Request) -> bool {
    string_eq(&request.path, &string_from("/upload"))
}

fn upload(request: &mut http.Request) -> http.Response {
    let mut body = http.body(request)
    let mut piece = string_new()
    let mut length: i64 = 0
    loop {
        match body.read(&mut piece, 65536) {
            Result.Ok(count) => {
                if count == 0 {
                    break
                }
                length += count as i64
                piece = string_new()
            },
            Result.Err(_) => return http.status_only(400),
        }
    }
    let mut answer = string_new()
    string_push_int(&mut answer, length)
    http.respond(200, "text/plain", answer)
}

let mut limits = http2.limits()
limits.early = Option.Some(bound(is_upload))
```

`http.body` gives an `io.Reader` for any request, one that came whole and one of HTTP/1.1 too, so such a handler works for all of them. A read waits for `each.body_time` at most, or as `http.body_within` says, and its error tells a wait that was too long (`net.timed_out`) from a rest that will not come. The reader may be moved to a task that reads on after the handler has given its answer, and so a client and a server can talk both ways at once.

**Header fields after the body of an answer**, for what is known only at the end:

```
let mut response = http.streamed(200, "text/plain", box)
let after = http.trailers(&mut response)
// later, in the task that posts the body
http.add_trailer(&after, "checksum", &sum)
net.finish(&to)
```

Over HTTP/1.1 the body then goes in chunks and the fields after the last one, where many clients and proxies drop them. HTTP/1.0, the answer to `HEAD`, and a status without a body have no place for them.

**gRPC** is these two together. `examples/http2/grpc.nx` answers its four kinds of calls. It gives messages back as they came: there is no protobuf in the standard library and no code made from a `.proto` file, so a real service has to read and write its messages itself.

**The client.** One `Client` for a program, shared by its tasks:

```
import "std/net/http2"
import "std/net/https2"

let client = shared_new(https2.client(http2.client_options()))
let answer = http2.get(&*client, &string_from("https://example.com/"))?
```

It keeps one connection to each server, opened when first needed, and the requests of all tasks go beside one another on it. `get` and `fetch` take and give what `http.get` and `http.fetch` do, with the whole answer. `https2.client` offers both versions in the handshake, and a server that has only HTTP/1.1 is asked in that, with a connection for each request. `http2.client` is for servers without TLS, which have to be known to speak HTTP/2; it needs no OpenSSL, and refuses a URL of `https://`. `https2.client_with` takes a `tls.Config`, for a root of one's own or a certificate to show. `examples/http2/client.nx` asks for several pages at once.

For a body that is sent as it is made and an answer that is read as it comes there is `open`:

```
let box = net.mailbox(65536)
let to = net.sender(&box)
let call = http2.open(&*client, "POST", &url, &headers, box)?
net.post_within(&to, message, 10 * time.SECOND)
net.finish(&to)
let mut response = http2.answer(call)?
let after = http.trailers(&mut response)
let mut body = http.answer_body(&mut response)
// read `body` to its end, and then
let fields = http.trailer_fields(&after)
```

Both sides can go on at once, which is what a call of gRPC is. Even a request without a body is sent whole only with `net.finish`. Whoever lets go of the call, of its answer, or of the body before the end ends it, and the server is told. `tests/grpc/client.nx` makes the four kinds of calls of gRPC this way, by hand as the server above.

An error says whether the server has done nothing with the request (`http2.untouched`): it was refused, or came after the last one that the server took before it closed the connection. Such a request may be sent again whatever it asks for. `fetch` does so by itself, up to nine times: at once, and then after pauses that grow from 5 milliseconds, together one to three seconds. Any other request is sent once.

## 3. Why a library, and how it is held

nghttp2 is the library that curl and the HTTP/2 of Apache use. It keeps the states of the streams, HPACK, and flow control, which is where a first version of our own would have its faults. What it costs is a library to install: a program that imports `std/net/http2` needs nghttp2 with its header and `pkg-config` to build, and no other program does.

It is used in memory: bytes go in (`nghttp2_session_mem_recv`) and bytes come out (`nghttp2_session_mem_send`). It never sees a socket, never waits, and starts no thread. So the waits are those of `std/net`, a connection waits as one of HTTP/1.1 does, and all of it works the same with tasks that share threads, where a C call that blocks holds the thread of other tasks.

| Where | What |
|---|---|
| `std/net/http2.c`, about 880 lines | what nghttp2 leaves to a server: the header fields and the body of each request, what is still to be sent of each answer, and the limits of section 5 |
| `std/net/http2_client.c`, about 450 lines | the same for a client: requests, answers, and what is new of them |
| `std/net/http2.h`, about 100 lines | what both use: a buffer that grows, a list of header fields, and frames as bytes to send |
| `std/net/http2.nx`, about 3,000 lines | the server: the version of a connection, its turns, the handlers and their queue, requests and answers; and from line 1,670 on the client: its connections, the tasks that carry them, and those who wait |
| `std/net/https2.nx`, about 70 lines | TLS on the connections. It is a module of its own so that only a program that uses both needs OpenSSL and nghttp2 |

nghttp2 lets pass a frame for a stream that has closed, because it does not keep who closed it. `http2.c` reads the head of each frame as well and remembers the last 128 streams, so that a client that goes on after its own end is told `STREAM_CLOSED`, one that uses a stream it has passed over `PROTOCOL_ERROR`, and one that has not yet seen the server's end of a stream nothing. The same place counts `CONTINUATION` frames, which nghttp2 before 1.61 does not.

The functions of nghttp2 with `ssize_t` are used, which newer versions mark as old and still have: the ones that replace them are not in the nghttp2 of Ubuntu 24.04.

## 4. How it works

**A connection** is one of `net.serve_turns`. A turn does everything that can be done now, in rounds: it takes the answers that handlers have given and what was posted to answers that are sent as they are made, writes, reads what has come, and gives requests to handlers. On the loop it never waits, reads 16 KiB and writes four times 64 KiB at most, and then asks for a thread, so that no client holds the others. On a thread it waits only when every request is answered: for the next one, for `park_after` (5 ms), as HTTP/1.1 does.

**Which version** a connection speaks is settled once, before its first request.

- *Over TLS* by the handshake (ALPN): the server has `h2`, `http/1.1`, and `http/1.0`, in this order, and takes the first that the client offers too. A client that offers nothing gets HTTP/1.1, and one that offers only others is refused in the handshake. With a cipher of TLS 1.2 that RFC 9113 rules out (9.2.2: no key made for the connection, or no AEAD) `h2` is passed over, and the client gets HTTP/1.1 instead of a connection that it may end. TLS 1.3 has no such ciphers.
- *Without TLS* by the first bytes. A client of HTTP/2 starts with 24 fixed bytes (RFC 9113, 3.4), and anything else is HTTP/1.1. The bytes may come one at a time; as long as they could be either, the server waits, for `head_time`. The connection then keeps the state of one of the two, and the code of HTTP/1.1 is that of `http.run` (`http.talk`, `http.talk_on`).

A connection that is opened before there is a request for it, as browsers and proxies do, may stay quiet for `idle_time`, as under `http.run`. Over TLS with `h2` a client says its first bytes with the handshake, and has `head_time` for them.

**A request** is given to its handler once it is whole, its body among it, as in HTTP/1.1. A handler that fails is answered with 500, on its stream alone.

**An early request.** When the header fields of a request are here and its body is not, `early` of the limits is asked, if the program gave one. If it says yes, the handler is called now, in a task of its own, because it will wait for its client. The function gets the request without its body and runs on the thread that reads for every connection, so it only looks. If it fails, that is said on stderr and the request comes whole.

What comes of an early body goes into a buffer between the connection and the reader, and the client gets room for more only as that is read (section 5). A reader that has taken 16 KiB wakes the connection for it. A body whose reader is dropped is thrown away as it comes. When the client resets the request or goes, the next read is an error, after what had come before is read. When the answer has been sent whole and the body has not ended, the client is told that the rest is not wanted, and reads fail.

**Quick handlers cost no second thread.** The thread that has read requests lets go of the connection (`Turn.Beside` of `std/net`), calls their handlers one after the other, takes the connection back, and writes all the answers at once. If it is not back within a millisecond or two, the loop takes the connection: each request that no handler has yet gets a task of its own, and the connection reads and writes on. So a slow handler delays the other requests of its connection by a millisecond or two, and those of other connections not at all: a quick request that came 300 times right behind one of 10 ms was answered after 0.3 ms (median), 1 ms (99 of 100), and 4.3 ms at worst. While most handlers of a connection take longer than a millisecond, the thread is not tried first, and each request has a task at once.

**The queue.** There are never more handlers at once than `handlers`, those on the threads of connections among them. What goes beyond that waits in one queue for the whole server, and whoever has answered takes the next request from it. Where tasks share a few threads, one that has called handlers for a millisecond lets the others run before the next. A request whose client goes, or resets it, before its turn came leaves the queue with its body at that moment.

**An answer** goes into a list of the connection. If the connection has gone on without the thread, an empty message to its mailbox wakes it. No thread waits for a handler.

**An answer that is sent as it is posted** (`streamed`, `events`) has a mailbox of its own, and a connection may have as many of them as it has streams. `std/net` had one mailbox for a connection; `net.also_wake(conn, &box)` ties more to it. A mailbox is emptied only when its client has taken what was there before, so what waits for a slow reader is bounded by the mailbox, and `net.post` says no when it is full.

**Priorities.** The streams of a connection get its room in turns, a frame each. What a client says of priorities is not followed: the scheme of RFC 7540 is gone from RFC 9113, and the server says so with `SETTINGS_NO_RFC7540_PRIORITIES`; that of RFC 9218 would let a client name one stream before the others.

**The end.** After `net.stop` each connection sends two `GOAWAY`, since stage 3 of M12: the first only says to ask no more, and the second, when the client has shown with the answer to a `PING` that it knows, or after `drain_time`, names the last stream that is served (`34-running-it.md`, section 7). What has come until then is answered, and a request that has begun to come may come to its end. `http.events` end. An answer of `streamed`, and an early request whose body has not ended, have `write_time` and are then cut with `CANCEL`, since a handler may have done a part of the work. A request that comes after the second `GOAWAY` is not read, since the client will send it to another server. Then the server ends its side and reads what still comes until the client has closed, for one second at most: to close at once with bytes unread would reset the connection, and `GOAWAY` could be lost. For this `std/net` has `Turn.WaitOrStop`: a connection that `net.stop` does not close but gives a turn. A server that ends because its task was asked to stop (`task.stop`) closes its connections at once, as that of HTTP/1.1 does.

**The client** has one task for each connection, and that task alone touches the socket and nghttp2. It has to be one: OpenSSL does not let one task read a connection while another writes it, and nghttp2 is not made for two either. Whoever asks puts an order on a list, wakes the task by its mailbox, and waits for a reply of its own. No lock is held while anybody waits for the network. The task is `net.drive`, the turns of `serve_turns` for a connection that the program opened. It reads also while the server takes nothing of what it is sent, because a server may wait for that before it takes more.

- *Tasks that ask a new server at the same moment* open one connection: the first connects, the others wait for it, and if it fails all of them get its error. The next request tries anew.
- *More requests than the server takes at once* (`SETTINGS_MAX_CONCURRENT_STREAMS`) wait in the client, in their order. nghttp2 would take them and keep them for itself, where they could not be told that they were never sent.
- *The first request goes out with the first bytes* and does not wait for the settings of the server. One that the server has no place for is then refused, and sent again.
- *When the server says `GOAWAY`*, the requests that it still answers go on, those after the last one that it names are sent again on a new connection, and the old one is closed after its last answer.
- *When the time of a request is over* and the server has said nothing at all since it was sent, the connection may lead nowhere, as after a firewall has forgotten it. New requests get a new connection, and those that are on the old one may still be answered.
- *`100 Continue`, `103 Early Hints`*, and other answers before the answer are passed over.

## 5. The limits, and where they come from

### Of the server

Every value is a field of `http2.Limits`, except where the table says "fixed". `streams` and `handlers` below 1 are 1. Those of `http.Limits` are in the field `each` and mean the same as for HTTP/1.1.

| Against | Limit | Value | What happens | From |
|---|---|---|---|---|
| Many requests at once | `streams` | 100 | nghttp2 refuses the stream (`REFUSED_STREAM`), or ends the connection if the client knew | RFC 9113, 6.5.2: not below 100. nginx has 128, Go 250 |
| Rapid reset (CVE-2023-44487): a request is reset as soon as it is sent, so it never counts as open while its handler works | `streams`, also for the handlers | 100 | a request beyond 100 handlers of the connection that still run is refused, whatever became of their streams | Go, since the CVE: no more handlers than streams |
| The same, and resets that a client provokes from the server (CVE-2025-8671) | `resets`, `resets_second` | 1000, and 33 more each second | `GOAWAY` with `ENHANCE_YOUR_CALM` | the numbers of nghttp2, whose own limit is switched off so that this one holds; here both sides count, and every error code. 0 is no limit |
| Handlers of all connections together | `handlers` | 1024 | a request waits for its turn | the 1024 of HTTP/1.1, where a connection has one handler |
| Header fields that are too long | `each.head` | 8 KiB, and 32 bytes for each field | 431; the server says the limit in `SETTINGS_MAX_HEADER_LIST_SIZE` | RFC 9113, 6.5.2, for the count; 8 KiB as in HTTP/1.1. Go has 1 MiB |
| A few bytes that stand for long header fields (HPACK) | fixed | 8 times `each.head` | `ENHANCE_YOUR_CALM`; what is over the limit is never kept | Go closes when a block is far over its limit |
| `CONTINUATION` without end (CVE-2024-27316, CVE-2024-28182) | fixed | 8 frames | `ENHANCE_YOUR_CALM` | nghttp2 since 1.61 |
| A body that is too long | `each.body` | 1 MiB | 413, when `content-length` says so or as it comes; the rest is not wanted (`RST_STREAM` with `NO_ERROR`). It does not hold for an early body, whose handler stops reading when it has had enough | as in HTTP/1.1 |
| Many bodies at once | `bodies` | 8 MiB for a connection | `REFUSED_STREAM`: nothing was done, the client may send it again. Early bodies count with what of them is not read; near the limit the client gets no more room instead | a choice made here: 8 bodies of the most size |
| `PING`, `SETTINGS`, `PRIORITY`, `WINDOW_UPDATE`, empty `DATA` without end | `overhead` | 1 MiB: the bytes that came may be 8 times what was of use and this together | `ENHANCE_YOUR_CALM`, after 8 MiB of nothing else | nginx, the same rule and number |
| Answers to those that are not read | fixed, in nghttp2 | 1000 | the connection is closed. Nothing is read either while a client does not take what it is sent | nghttp2's default; Go has 10,000 |
| Small faults and frames without use, such as those of an unknown kind | fixed, in nghttp2, newer versions | 10,000, and 330 more each second | the connection is closed | nghttp2's default (seen in 1.71; 1.59 has none) |
| Settings in one frame | fixed, in nghttp2 | 32 | the connection is closed | nghttp2's default |
| A client that stops inside its header fields, or after the first bytes of HTTP/2 | `each.head_time` | 10 s | `GOAWAY`, closed | as in HTTP/1.1. Go waits 10 s for the first bytes |
| A handshake of TLS that does not end, or first bytes that could still be either version | `each.head_time` | 10 s | closed | as in `https.run` |
| A client that says nothing at all | `each.idle_time` | 60 s | closed | as in HTTP/1.1 |
| A body that does not come | `each.body_time` | 30 s, for an early body for each read | 408; for an early body the read gives an error, and the handler says the answer | as in HTTP/1.1 |
| A client that does not read, or gives no window | `each.write_time` | 30 s for each answer that waits, and as long again while the connection took 1 MiB or more in that time (fixed): about 35 KB in a second | the answers are given up, each with `CANCEL`, and the connection is closed; if the system took the last bytes into its own buffer, the connection is a quiet one from then on and ends by `idle_time` | 30 s as in HTTP/1.1; the 1 MiB is a choice made here, the window of a stream |
| A connection with no request on it | `each.idle_time` | 60 s; `PING` does not lengthen it | `GOAWAY`, closed | as in HTTP/1.1 |
| Connections | `each.connections` | 1024 | closed at once | as in HTTP/1.1 |

The windows of flow control are 1 MiB for the connection and as much as a body may be, 1 MiB at most, for a stream, the numbers of Go. They do not limit memory, because a body is kept until it is whole: `bodies` does. HPACK has the table of 4 KiB that RFC 9113 starts with, on both sides.

**Early bodies are held by the windows.** The window of the stream is given back only as the handler reads, so what waits of one body is at most its window. The window of the connection is given back at once, so that a handler that does not read stops its own request and no other, for as long as `bodies` has place for one more full window of the connection. Beyond that it too is given back only as handlers read. Then one slow handler can hold up the other bodies of its connection, and the memory stays within `bodies`.

**What one connection can hold in memory** at the defaults: 8 MiB of bodies, 100 heads of 8 KiB, and the answers that its client has asked for and not taken. The size of an answer is the program's: a handler that gives 10 MiB lets one connection hold 1,000 MiB. A client that takes nothing holds them for 30 seconds. One that takes 1 MiB in each 30 seconds, on purpose, holds them for as long as that lasts, about 8 hours for these 1,000 MiB: that is the price of not cutting a client that reads steadily, of whom 100 answers of 1 MB at 3 MB in a second used to be reset. After `net.stop` nobody gets more time, so that the server ends. A program with large answers lowers `streams` or sends them with `http.streamed`.

### Of the client

A client chooses whom it asks, but a server may be broken, or not the one that was meant. The first five are fields of `http2.ClientOptions`.

| Against | Limit | Value | What happens |
|---|---|---|---|
| A server that does not answer | `wait` | 30 s for connecting with the handshake, and again for a request with its answer; with `open` for the header fields, and then for each read | an error (`net.timed_out`), and the server is told that the answer is not wanted (`CANCEL`) |
| An answer that is too long | `most` | 16 MiB, for `get` and `fetch` | an error; the other requests go on |
| Header fields that are too long | `head` | 64 KiB, with 32 bytes for each field, those before and after the body together; the server is told | an error; with 8 times as much the connection ends |
| A connection that nobody uses | `idle_time` | 45 s, less than the 60 s of our server and the 75 s of nginx, so that the client closes first as a rule | closed |
| A server that is gone while calls stay open | `ping_after` | off | `PING` after so long without a word, and without an answer in the same time again the connection ends |
| An answer that is not read | fixed | 4 MiB for each call of `open`, the window of its stream, as in Go | the server has to wait. The connection has a window of 1 GiB, given back at once, so a call that nobody reads holds no other |
| A server that takes nothing of what it is sent | fixed | 30 s | the connection ends |
| `CONTINUATION` without end, and frames of no use | fixed | 8 frames; 8 times what was of use and 1 MiB together | the connection ends, as in the server |
| A push | fixed | not allowed (`SETTINGS_ENABLE_PUSH` 0) | the connection ends, with `PROTOCOL_ERROR` |

What one connection can hold in memory is so 16 MiB for each `fetch` that runs and 4 MiB for each call of `open`.

## 6. Changes to `std/net` and `std/net/http`

- `net.also_wake`, `take_from`, `box_ended`: more than one mailbox for a connection.
- `Turn.Beside(work)`: a thread that does short work for its connection without holding it (section 4). While a thread uses it, the loop looks every millisecond instead of every 50; a server that does not is not changed.
- `Turn.WaitOrStop(time)` and `net.stopping()`: a connection that has something to finish when the server stops.
- `http.received`, `answer_to`, `take_stream`, `beats`: what a server of another version of HTTP needs to call a handler and to send what it gives. Targets are read by the same code as in HTTP/1.1, so a path means the same in both.

- `http.talk`, `talk_on`: a connection of HTTP/1.1 in a server that speaks another version too.
- `net.post_within(&to, message, wait)`: a `post` that waits for room, for a task that makes messages faster than its client reads them.
- `http.body`, `body_within`, `trailers`, `add_trailer`: section 2. For a server of another version of HTTP: `inflow`, `comes_by`, `pour`, `break_off`, `drained`, the end of a body that the server fills, and `take_trailers`, `trailer_fields`.
- `net.drive`: the turns of one connection that the program opened, for a client that carries the requests of many tasks.
- `http.answer_body`: the body of an answer that comes as it is read. For a client of another version of HTTP: `answered`, `answer_comes_by`, `put_trailers`, `is_method`, and `authority`, the host of a URL as a request names it. `http.fetch` uses the last one now too: it named an address of version 6 without its brackets.
- A handler that gives on an answer of the client that is still coming is answered with 502, and stderr says why: its body has to be read and sent.
- `nxnet_arrived`, inside the module: how many bytes wait unread, by which the loop leaves a connection to a thread (section 8).

The server of HTTP/1.1 does what it did, and its speed did not change: 306,000 requests a second at 16 connections, 308,000 before.

## 7. What was checked

**h2spec** 2.6.0 (`scripts/test-h2spec.sh`, which CI runs on Linux, without TLS and with it, with tasks that share threads and with `NEXUS_TASKS=0`) has 146 cases. Over TLS, and in stage 1 also without it:

| nghttp2 | Where | Passed | Failed |
|---|---|---:|---|
| 1.68.0 | Ubuntu 26.04, arm64 | 144 | the two below |
| 1.71.0 | macOS arm64 | 144 | the two below |
| 1.64.0 | Debian 13, arm64 | 145 | the first |
| 1.59.0 | Ubuntu 24.04, arm64 | 145 | the first |

1. *5.3.1, case 2: a `PRIORITY` frame that makes a stream depend on itself* is to be answered with `PROTOCOL_ERROR`. The rule is in RFC 7540; RFC 9113 took it out with the scheme of priorities, and says of the fields of this frame only what they are (6.3). The frame is ignored.
2. *6.9.1, case 3: `WINDOW_UPDATE` frames that take the window of a stream above 2^31-1* are to be answered with `RST_STREAM`. nghttp2 1.68 and 1.71 end the connection, with `GOAWAY`. RFC 9113 has a server end "either the stream or the connection" there (6.9.1), and lets it treat any error of a stream as one of the connection (5.4.1).

The tool goes by the older RFC in the first, and in the second asks for one of two ways that are allowed. Neither is worked around.

Without TLS one more fails since stage 2: *3.5, case 2, an invalid connection preface*. The port speaks HTTP/1.1 too, so a client that starts with neither is answered with a 400 of HTTP/1.1 and closed. RFC 9113 asks for the end of the connection and lets `GOAWAY` be left out, since such a client is not speaking HTTP/2 (3.4). The tool reads the 400 as a frame and does not see that the connection ends; a test of the module does.

The first run had 9 failures; the other 7 were frames after the end of a stream, a `PRIORITY` frame on stream 0, and a stream below one that was open, which `http2.c` now sees for itself (section 3).

**nghttp2 1.67 and 1.68**, the second of which is the one of Ubuntu 26.04, also end the connection for a request with a `connection` field, or any other field that is not allowed, where the versions before and after them reset its stream only. The other requests of that connection end with it. RFC 9113 allows both, since a malformed request is an error of a stream (8.1.1) that may be treated as one of the connection (5.4.1). It matters behind a proxy that sends the requests of many clients on one connection and forwards such a field. It cannot be changed from here: these two versions end the session (`nghttp2_session_terminate_session` in `inflate_header_block`) without asking the program first, and the only way around it is to switch off the checks of nghttp2 and write them again. Version 1.69 went back to an error of the stream, so the way out is a newer nghttp2.

**The tests of the module** (`std/net/http2_test.nx`, 41, which `cargo test` runs) speak the protocol frame by frame: every row of section 5 but the three that are fixed in nghttp2 and the count of connections; requests, answers, `HEAD`, trailers, `100-continue`; handlers beside one another, slow ones among quick ones; two large answers that share a connection; the window; two streams of events on one connection; a stop with a handler that runs, half a request, and a quiet client; both versions on one port, with the first bytes one at a time, connections opened ahead, and a stop before the version is known. Nine are of stage 3: a body that is answered as it comes, fields after a body in both versions, a body that nobody reads beside others that go on, the limit that early bodies have together, a body that does not end, a handler that answers without reading, what is not early, many that talk at once, and padding. Each read has an end of 10 seconds and each test one of 60.

Over TLS (`std/net/https2_test.nx`, 5): each list of protocols that a client may offer, and none; three ciphers of TLS 1.2, one of them ruled out; bodies longer than a record in both versions; a WebSocket on the same port; the time of a handshake, quiet connections without a thread, and a stop.

One more test is in `cargo test` (`connections_get_their_turn_when_handlers_share_a_thread`): clients that never stop asking a server whose tasks share a thread, where a task that did not let go of its thread once left 62 of 64 connections without an answer.

**The tests of the client** (`std/net/http2_client_test.nx`, 24) ask the server of this module and one that is written there frame by frame, so that it can be a bad one. With the first: whole answers and what a request has in it; bodies of 5 MB both ways; 1,000 requests of 40 tasks on one connection that takes 8 at once; a call where both sides talk; times; a connection that goes quiet, a server that stops and starts again, and a client that ends while calls wait. With the second: requests that are refused, reset, or cut, and which of them are sent again; `GOAWAY` with a request before and one after the last; header fields that are too long; floods; seven answers that break the protocol; `103`; an answer before the body is sent; a server that says nothing; `PING`; calls that are let go; and the windows in both directions. Three more are over TLS (`https2_test.nx`): one connection for all, a certificate that nobody has signed, and a server that has only HTTP/1.1.

They found three faults: requests that waited to the end of their time after the client itself had ended the connection, because the server broke the protocol; a silent server that was now and then taken for one that had answered, because the clock was read twice; and requests that were refused together and came back together, until their tries were used up.

They pass with the leak check, with AddressSanitizer, and with ThreadSanitizer, each with threads and with `NEXUS_TASKS`, on Linux arm64 (with TLS, ThreadSanitizer reports a race inside `libcrypto`, which is not built with it, when two threads make TLS contexts at the same time; with what OpenSSL itself does left out it reported nothing in 8 runs of 8); on macOS arm64 the sanitizers ran for stage 1, and the leak check for both. nghttp2 itself is not built with the sanitizers. On x86-64 they had not run when this was written; CI does.

**gRPC** (`scripts/test-grpc.sh`, which CI runs on Linux, with tasks that share threads and with `NEXUS_TASKS=0`): `examples/http2/grpc.nx` against version 1.86.0 of the gRPC library of Go, which nobody of this project wrote. The four kinds of calls, empty messages and one of 3 MB; one of 5 MB, which is refused with its status; a method that is not there; 10,000 messages one way, 100 MB each way in one call, 360 calls at once on 4 connections; calls that are given up and calls with a deadline; a call that is not read beside others that are; and a server that stops while calls run. All of it is as the library expects. h2spec has the same result with every request early as with none.

**The client against servers of Go** (the same script; `tests/grpc/client.nx` and `tests/grpc/server`): the gRPC library, with the four kinds of calls and what is said above of the server, 300 calls at once on one connection, 200 that are let go, and one that is not read beside others; and `net/http` over TLS and without it, with bodies of 5 and 10 MB, header fields after a body, `HEAD`, an answer before the body is sent, `103`, an answer that is cut, 400 requests at once where Go takes 250, and 400 to a server that ends its connection after every answer. In that last one, with 20 tasks at once, one request of 8,000 used up its ten tries and got the error that says that it may be sent again; the script has 8 tasks. Four sites of the web, with OpenSSL and the roots of the system, answered over HTTP/2 too.

**Other clients.** Chrome: a page and 30 requests of its script over `h2` on one connection, and a WebSocket on the same port. `curl` over TLS in both versions, and with TLS 1.2 and a cipher that is ruled out, where it gets HTTP/1.1. `curl --http2-prior-knowledge`, alone and with 20 requests of a second each on one connection, which were answered in 2 seconds; `h2load`, 1,800,000 requests with no failure.

What the tests found in this code, among others: a turn that ended while there was more to send and room for it, so that the rest never went; a time that had passed and whose answer waited for the next bytes of the client; and with nghttp2 1.59 a connection that ended without `GOAWAY`.

**A review that tried to break it** found six more, each held by a test now: requests of clients that had left stayed in the queue with their bodies (866 MB after 120 connections); handlers ran for requests after the last one that `GOAWAY` names; an answer sent as it is posted could stop for good when a turn used up its rounds; `streams` of 0 refused everything; nghttp2's own limit on resets came before that of the program, and resets with the code 0 were not counted; and two failed starts of a thread could leave a request with nobody to answer it. The last cannot be brought about from outside any more, and its test holds only that requests are answered when the system has no thread.

**A second review**, of the faster form of section 8, checked that each answer belongs to its request, in millions of them, and found none wrong, missing, or given twice. It found one fault, held by a test now: a request whose client closed right after sending it was not run.

## 8. Its speed, and where the time goes

**Beside Go**, stage 5, measured again on 2026-12-30 after the tuning of tasks (`31-light-tasks.md`, sections 7.5 and 7.6) by `benchmarks/http2.py`: Go 1.27.5 with `net/http` and version 1.86 of the gRPC library, everything with the settings it has when nobody sets any, in one container on Linux arm64 (Apple M4 Max, 16 processors). Each number is the median of 5 runs of a second that take turns, after half a second to warm up. Who asks runs on the same machine. All numbers, with TLS, the slowest and fastest runs, and memory, are in `benchmarks/results/linux-arm64-docker/http2.md`.

The server without TLS, asked by `h2load`:

| Connections × at once on each | Threads, a second | Tasks, the default | Go | Processor time for each: threads, tasks, Go (µs) | 99th of 100: threads, tasks, Go (ms) |
|---|---:|---:|---:|---:|---:|
| 1 × 1 | 59,000 | 59,000 | 39,000 | 8.9, 8.9, 21 | 0.03, 0.03, 0.06 |
| 16 × 1 | 329,000 | 419,000 | 73,000 | 16, 15, 53 | 0.14, 0.10, 1.7 |
| 256 × 1 | 700,000 | 886,000 | 310,000 | 13, 12, 27 | 0.84, 1.7, 4.9 |
| 1,000 × 1 | 644,000 | 849,000 | 408,000 | 15, 11, 25 | 2.0, 4.9, 11 |
| 16 × 32 | 1,559,000 | 1,673,000 | 264,000 | 3.2, 3.3, 31 | 0.49, 0.46, 9.9 |
| 256 × 32 | 1,753,000 | 1,742,000 | 520,000 | 3.5, 3.5, 23 | 4.0, 4.0, 203 |
| 16 × 1, 100 kB there and back | 116,000 | 115,000 | 7,300 | 56, 61, 351 | 0.43, 0.34, 5.8 |

So it answers 1.5 to 6.3 times as many small requests as Go. Over TLS 1.3 it is 1.4 to 6.3 times, and with the server on 4 processors 1.5 to 8.3 times. With bodies of 100 kB it is 16 times without TLS, and 7 times over it. Why Go is that far behind there was not looked for.

gRPC is closer. The server of `examples/http2/grpc.nx`, asked by the client of the Go library, and the client of `std/net/http2`, asking the servers of Go, beside what Go does in its place:

| Against Go (1.00x) | Server, threads | Server, tasks | Client, threads | Client, tasks |
|---|---:|---:|---:|---:|
| `GET`, 1 at once | | | 0.85x | 1.25x |
| `GET`, 64 on 1 connection | | | 0.82x | 0.97x |
| `GET`, 512 on 8 | | | 0.81x | 1.02x |
| a gRPC call, 1 at once | 0.88x | 0.91x | 0.82x | 0.94x |
| a gRPC call, 64 on 1 | 0.57x | 1.02x | 0.46x | 0.82x |
| a gRPC call, 512 on 8 | 0.27x | 1.40x | 0.61x | 0.70x |
| a message in an open call, 1 at once | 1.03x | 0.99x | 1.09x | 1.10x |
| a message in an open call, 64 on 1 | 0.27x | 0.91x | 0.29x | 0.83x |
| a message in an open call, 512 on 8 | 0.16x | 1.03x | 0.60x | 0.92x |

The work is not the same: the library of Go reads and writes protobuf, and NEXUS, which has none, gives the bytes back as they came. That is in favour of NEXUS.

**What the measurement names.**

- *gRPC with threads.* Every open call is a thread, and at 512 calls the server does 16 to 27% of what Go does. With tasks it is 103 to 140%.
- *gRPC messages at 512 calls* were the one place where the server with tasks was far behind, at 0.46x: the one thread of `serve_turns` read every message and wrote every answer of all connections. Since then a task that has a connection waits for its messages itself (`31-light-tasks.md`, section 7.6), and it is 1.03x.
- *Many calls on one connection* have one task that reads and writes for all of them. There the server is at 0.91x with messages and the client at 0.83x, with less processor time for each than Go (1.5 and 1.6 µs against 2.1 and 2.2). The client had 0.95x before the tuning, for twice the processor time.
- *A gRPC call by the client* is at 0.70x to 0.94x with tasks. Its processor time is that of Go or less with up to 64 calls at once, and 20 µs against 13 with 512 on 8 connections. What holds it up was not looked for.
- *Few processors and many connections at once, with threads.* With the server on 4 processors and 1,000 connections that open together, the longest wait was 1.4 s, and 0.6 s with 256 connections of 32 requests; Go had 22 and 172 ms, and tasks 7 and 12. HTTP/1.1 has it too (0.9 to 1.4 s). It does not come with 16 processors (18 ms). The slowest requests are those from the time when the connections open: 600 to 1,000 threads, each with a connection whose client goes on asking, share the processors with the one thread that takes new connections. That is the likely cause. Threads that do not wait for the next request once there are many of them were tried: with 4 of them for each processor the longest wait was 19 to 31 ms, but the 99th of 100 went from 5 to 17 to 28 ms and there were 9 to 20% fewer requests, and with 16 the 99th was 65 to 125 ms. So it was not taken. Tasks have become the default since, with stage 4 of `31-light-tasks.md`, and with them this does not come.

**Beside HTTP/1.1**, stages 1 to 4. `h2load` and the servers of `examples/http` and `examples/http2` in one container, Linux arm64 on an Apple M4 Max with 16 processors, `GET /hello?name=NEXUS`, on a desktop with other programs open. Each number is the median of 12 runs (HTTP/2) or 8 (HTTP/1.1) of 2 seconds, each with a server of its own. "32" is 32 requests at once on a connection: streams of HTTP/2, and for HTTP/1.1 pipelining (`h2load --h1 -m 32`), which browsers do not use.

| Thousands of requests a second, with threads | 1 connection | 16 | 64 | 256 | 1000 |
|---|---:|---:|---:|---:|---:|
| HTTP/1.1, one at a time | 79 | 305 | 1,113 | 1,114 | 950 |
| HTTP/2, one at a time | 66 | 297 | 803 | 769 | 695 |
| HTTP/1.1, 32 | 368 | 3,312 | 3,825 | 3,854 | 3,696 |
| HTTP/2, 32 | 310 | 2,558 | 3,873 | 3,642 | 3,000 |

| With `NEXUS_TASKS` | 1 connection | 16 | 64 | 256 | 1000 |
|---|---:|---:|---:|---:|---:|
| HTTP/1.1, one at a time | 80 | 540 | 986 | 1,016 | 1,027 |
| HTTP/2, one at a time | 60 | 392 | 670 | 650 | 702 |
| HTTP/1.1, 32 | 380 | 3,003 | 3,537 | 3,636 | 3,613 |
| HTTP/2, 32 | 298 | 3,018 | 3,676 | 3,818 | 3,346 |

The second table is of 2026-12-30, after stage 3 of `31-light-tasks.md` gave the tasks several threads: medians of 3 runs of 1.5 seconds. Threads were measured in turns with them and gave the numbers of the first table within 14%. Beside those, tasks do 58% more one at a time over HTTP/1.1 at 16 connections and 17% more over HTTP/2, and 2 to 20% fewer at 64 and 256 connections.

So HTTP/2 is not faster than HTTP/1.1 for the same number of requests at once. With threads it does 69 to 97% as many one at a time, and 77 to 101% as many at 32. What it gains over a client that sends one request at a time on each connection is that 32 share a connection, and over pipelining, that a slow one holds none of those that came after it.

**No collapse.** In the 12 runs of each HTTP/2 number the slowest was within 13% of the median. With 8 busy loops beside the server the slowest of 8 runs was within 17%. With 16, one for each processor, the runs spread widely for one connection (31,000 to 189,000 a second at 32), and from 16 connections on the slowest was within 17%. A server that was disturbed for 1.3 of 6 seconds, by handlers that burn the processor and by a stop of the whole program for 100 milliseconds, still answered 79 to 84% of what it does undisturbed (medians of 5 runs, 16 to 1000 connections).

An earlier form of this did collapse, to a tenth: with 64 connections and 32 streams, runs of the same program gave from 390,000 to 3,700,000 requests a second. A thread was not allowed to call the handlers of its own connection while anything waited in the queue of the server. So one full queue, after one short delay, sent the requests of every connection there, each with a task to start, and it never emptied. In a second of a slow run 150,000 requests went through the queue, and in a fast one none. Now only the limit `handlers` keeps a thread from working.

**The first form** handed every request to another thread, and at 16 connections made 65,000 requests a second one at a time and 95,000 at 32. Its loop thread was busy all the time and the others hardly, since every answer went through it; at 32, 61% of the time was in the kernel. **Now** the threads share the work, and at 16 connections and 32 streams the kernel has 7% of the time, the C library with `malloc` and `free` 41%, the code of NEXUS 26%, and nghttp2 25%. For one request at a time the kernel has 47%: a read and a write for each request, as in HTTP/1.1.

**Why HTTP/2 is behind HTTP/1.1** with one request at a time is the work for a request: 6.4 microseconds against 3.9, measured with one thread. The difference is the frames and HPACK, and the copies between nghttp2 and the program.

**Other handlers**, with threads, beside the first form, at 16, 256, and 1000 connections. One that waits 1 or 10 milliseconds is answered as fast as it was or faster. One that burns 100 microseconds of a processor is answered 1.4 to 2.5 times as fast. One that burns 2 milliseconds is answered up to a fifth slower, but for 1000 connections with 32 streams, where the first form was not steady.

**Where the waits are long.** With `NEXUS_TASKS` and hundreds of connections some requests waited for one or two seconds until stage 3 of `31-light-tasks.md`. Of 1000 connections the longest is now 8 ms with one request at a time (threads: 16) and 89 ms with 32 (threads: 82); over HTTP/1.1 with 32 it is 151 ms against 71 (medians of the longest of 3 runs).

With threads the waits have two causes, found with `perf` by following each batch of requests from the client's write to its read:

- *Up to 64 connections*, the server is not the cause. The longest of 2,000,000 requests waited 5 to 12 ms on a quiet machine and 19 to 43 ms while 8 busy loops ran beside it: the threads that had to read were ready and waited for a processor.
- *With 1000 connections and 32 streams*, the slowest 1% were all read by the loop, which reads for one connection after the other, about 0.1 ms each. Since 2026-12-30 the loop leaves a connection to a thread, unread, when 256 bytes or more have come. In 7 runs of each form, taking turns, the 99th percentile went from 100 to 25 ms and the longest wait from 116 to 58 ms; requests a second did not change, there or at 16, 64, and 256 connections.

**Over TLS** (2026-12-30, the same machine, `h2load` with TLS 1.3, threads, medians of 5 runs of about 1.5 seconds):

| Thousands of requests a second | 1 connection | 16 | 64 | 256 | 1000 |
|---|---:|---:|---:|---:|---:|
| HTTP/2, one at a time | 53 | 280 | 542 | 504 | 452 |
| HTTP/2, 32 | 249 | 1,131 | 1,117 | 1,211 | 786 |

`h2load` encrypts and decrypts on the same processors, so a part of the difference to the table above is its own. HTTP/1.1 on this port is as fast as under `https.run`: 299,000 beside 304,000 requests a second at 16 connections, 645,000 beside 586,000 at 64, 538,000 beside 540,000 at 1000. The loop counts the bytes that wait before they are decrypted: when it did not, the slowest 1% of 1000 connections with 32 streams waited for 90 ms, and now for 23.

**What two versions on one port cost** without TLS: nothing that can be measured in requests a second (681 and 667 thousand at 64 connections, 1,109 and 1,100 thousand at 1000 with 32 streams). When 1000 connections are opened at once, the slowest 1%, which are the first requests of each, wait for 36 ms instead of 28; the longest wait is the same.

**Memory.** After 900,000 requests the server held 7 MB. 1,000 connections that had asked once and were quiet held 19 KB each, and no thread.

**What stage 3 cost.** Medians of 4 runs each, beside the version before it, in the same container, in thousands of requests a second. All of these requests come whole.

| | Before | After |
|---|---:|---:|
| Threads, HTTP/1.1, 16 connections | 361 | 388 |
| Threads, HTTP/1.1, 256 | 1,109 | 1,126 |
| Threads, HTTP/2, one at a time, 16 | 320 | 314 |
| Threads, HTTP/2, one at a time, 64 | 813 | 815 |
| Threads, HTTP/2, 32 | 2,738 | 2,677 |
| Tasks, HTTP/1.1, 16 | 508 | 507 |
| Tasks, HTTP/2, one at a time | 377 | 374 |
| Tasks, HTTP/2, 32, two numbers of connections | 2,894 and 3,590 | 2,824 and 3,543 |

With 32 at once it is 1 to 2% less, and the rest is within the noise. The cause of the 2% was not looked for.

**gRPC**, the client of Go in Docker and the server on macOS on the same machine, 64 calls at once on 8 connections, 2 seconds, one run: a call with one message each way 102,000 to 105,000 times a second with threads and 159,000 with `NEXUS_TASKS`; messages there and back in calls that stay open 186,000 and 269,000 a second. The medians were 0.2 to 0.6 ms and the longest 2 to 4 ms. One call carried 100 MB each way at 372 to 400 MB a second. The client has a part in all of these.

**The client**, on macOS on the same machine, one connection to the gRPC server of Go, 2 seconds, one run each:

| Thousands a second | 1 task | 64 tasks |
|---|---:|---:|
| Calls with one message each way, threads | 20 | 91 to 94 |
| The same, `NEXUS_TASKS` | 20 | 96 |
| Messages there and back in calls that stay open, threads | 26 | 292 |
| The same, `NEXUS_TASKS` | 25 | 492 to 505 |

One call carried 100 MB each way at 304 to 321 MB a second. The server has a part in all of these. One connection has one task that reads and writes, so a program that has to ask for more makes more clients.

**What stage 4 cost the server**, whose C code now shares a file with the client: nothing that was seen. In turns with the version before it, 307,000 beside 306,000 requests a second at 16 connections with one request at a time (medians of 14 runs), and within 3% at 64 connections and with 32 at once.

**What did not help.** Fewer locks, fewer looks at the clock, and a `date` that is made once a second gave nothing that can be told from the noise with one request at a time, and about 7% with 32; they stayed.

## 9. The stages

| Stage | What | State |
|---:|---|---|
| 1 | A server without TLS, the limits, h2spec | built |
| 2 | Over TLS with ALPN, one server that speaks HTTP/1.1 or HTTP/2 as the client asks; without TLS, the two told apart by the first bytes | built |
| 3 | What gRPC needs of a server: header fields after the body of an answer, and a body that a handler reads as it comes | built |
| 4 | The client: requests of many tasks on one connection, over TLS and without it, with the calls of gRPC | built |
| 5 | The measurement, beside Go (section 8) | built; the first two parts of the tuning that it names are done too (`31-light-tasks.md`, sections 7.5 and 7.6) |

Stage 3 was not in the plan by name. The plan has "gRPC becomes possible" as part of being done, and a `http.Response` had no place for the status of a gRPC answer, which comes after its body. With stage 3 that part is met for a server, and with stage 4 for a client.

## 10. What it does not do

- **HTTP/2 without TLS is only for clients that know.** `Upgrade: h2c`, which RFC 9113 took out, is not followed: such a request is answered in HTTP/1.1. No browser speaks HTTP/2 without TLS.
- **One certificate for a server.** `tls.Config` holds one, whatever name the client asks for (SNI), and a new one needs a new start of the server. That is so for `https.run` too.
- **A client that shuts its sending side gets no answer.** The end of what it sends ends the connection. HTTP/1.1 answers such a client. A request whose client has gone may also not be run at all, above all when the server is busy: a client that has to know that its message arrived waits for the answer.
- **Without a thread, a connection is lost without a word.** When the system has no thread for a turn, `serve_turns` closes the connection. Over HTTP/2 that drops all its requests, and no `GOAWAY` says which of them were answered.
- **A handler is not told that its client has gone**, but for one that reads an early body, whose next read is an error, and one that posts to an answer, whose `net.post` is false. Any other runs to its end, or to the limit of time of the middleware, and its answer is thrown away. The same is so for HTTP/1.1.
- **No limit for each address.** A client that is cut off for a flood can connect again, as many times as `connections` allows. A proxy or a firewall is where that belongs.
- **One client can fill the queue.** `handlers` is for the whole server and first come, first served: 11 connections with 100 slow requests each hold all 1024.
- **A body is kept whole** before the handler is called, as in HTTP/1.1, unless `early` says otherwise. Over HTTP/1.1 there is no `early`.
- **An early request holds a task**, and one of `handlers`, for as long as its handler runs. A handler that gives its answer at once and leaves the rest to a task of its own, as the gRPC example does, is out of that count, and only `streams` and `connections` bound those tasks.
- **No protobuf** and no code from `.proto` files, no gRPC compression, and no health or reflection service.
- **The client opens one connection to a server**, whatever the server takes at once, and none ahead of time. It does not spread requests over the addresses of a name: it takes the first that answers.
- **The client follows no redirect** and keeps no cookies, as `http.fetch`. It knows no proxy.
- **A server that has only HTTP/1.1 costs a connection for each request**, as with `http.fetch`: none is kept for the next.
- **No push**, which browsers have dropped; no WebSocket over a stream (RFC 8441); no priorities; no `CONNECT`, which is answered with 400.
- **Nobody outside the project has reviewed it**, and neither `http2.c` nor `http2_client.c` is among the targets of `scripts/fuzz.sh`.
