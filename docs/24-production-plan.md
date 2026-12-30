# 24 — Plan: the packages a production service needs

**Status:** a plan, written 2026-12-26 at the request of the project owner. M0 to M6 and M8 to M11 are built, and three of four stages of M12; M7 is not started. M8 to M12 were added 2026-12-27, from a comparison with Erlang/Elixir. It names what is missing between the language as it stands and a service that someone could run in production, and the order to build it in. The sizes are estimates by the hand that wrote the compiler, not measurements.

It does not replace `16-roadmap-and-team.md`. It fills in Phases 4 to 6 of that document with the packages by name.

## Where it stands

As of 2026-12-28. "Built" means the code is in this repository and its tests pass in CI; nobody outside the project has reviewed any of it.

| Step | What | State | Left to do |
|---|---|---|---|
| M0 | What the language needs for the rest | built | nothing; errors of several kinds have a convention and no common type (`std/README.md`) |
| M1 | Encodings, hashes, `jwt` | built | `jwt` in a repository of its own |
| M2 | Time, files, network, HTTP/1.1 | built | nothing |
| M3 | SQL interface and SQLite | built | `sqlite` in a repository of its own |
| M4 | Concurrency | built, three stages | a borrow held by any task of a group (sketched in `31-light-tasks.md`, section 10, not checked); tasks that are not threads are M11 |
| M5 | TLS, PostgreSQL, MySQL | built | a review of the two protocols and of the use of OpenSSL by someone outside; `postgres` in a repository of its own |
| M6 | HTTP/2 | built, five stages, the measurement among them: a server on nghttp2 that speaks HTTP/1.1 too, and a client, both with and without TLS and with what gRPC needs (`33-http2.md`) | a review from outside; the speed of a gRPC call by the client (section 8 there) |
| M7 | HTTP/3 | not started | all of it, and only if a user needs it |
| M8 | A failure that does not end the program | built, reviewed inside the project | a review from outside; what `26-failure-isolation.md`, section 17, still lists as not covered, x86-64 among it |
| M9 | A connection another task can write to | built, four stages, the measurement among them (`29-waiting-connections.md`) | a review from outside |
| M10 | WebSocket, publish and subscribe | built, four stages, the measurement among them (`30-websocket-pubsub.md`) | a review from outside |
| M11 | Tasks that cost little | built: tasks that share threads are the default, in four stages, and the kill criterion is met; `NEXUS_TASKS=0` gives each task a thread again (`31-light-tasks.md`) | a review from outside; a borrow held by any task of a group, and closures |
| M12 | Running it, several machines | built, three of four stages: a look into the running program, tracing of one request, and a new version of a server without a dropped connection (`34-running-it.md`) | several machines, after 1.0; a review from outside |

**Next, in the order that the owner gave on 2026-12-30:**

1. The speed of what is there. The first part is done: tasks stay with their workers, and a server answers up to 52% more small requests than before (`31-light-tasks.md`, section 7.5). So is the second: a gRPC server answers 2.2 times as many messages in 512 open calls, which is what Go does (section 7.6 there). And the third, loops that compute: against Rust `parse` went from 1.23 to 1.04 times, `churn` from 1.33 to 1.07, and `sort` from 1.07 to 0.96, with every check still there (`20-v0.1-scope.md`, "Loops that compute"). What is left to look at: small functions of other files, which are not put inline and cost `hashmap` 12%, and a gRPC call by the client, which is at 0.7 to 0.9 times Go.
2. After 1.0: stage 4 of M12, several machines, as `08-distributed-systems.md` says. The owner decided this on 2026-12-30.
3. M7, once a user needs it. The owner confirmed this on the same day.

Until M7 is there, a proxy in front speaks HTTP/3 to browsers. The owner had put the milestones before the tuning of speed.

**Open beside the milestones.** None of these is code of a milestone, and several can change what the milestones should be.

- No Go developer has tried the tutorial (`22-v0.3-evaluation.md`, the third kill criterion).
- The owner has not confirmed the target user, the thesis, or the names (`00-positioning.md`), or questions 1 to 4 of section 11.
- There is no license file, and the name NEXUS has not been checked for availability or trademarks.
- Nothing is released: the download page of the website has no files. The one tag, `v0.3.0`, is there for `nexus get`.
- There is no formatter or language server, sums are not checked at every build, and `nexus serve` runs on no public machine.
- Windows is not supported.
- `27-cognitive-standard.md` and `28-teacher-system.md` are proposals that wait for the owner's answers; nothing in them is built.

## 1. Where the language stands

| There is | There is not |
|---|---|
| A compiler for macOS Apple Silicon and Linux x86-64, with ownership, borrows, arenas, generics, traits with static dispatch, `Option`/`Result`, `for`, C FFI, operators on bits, and a destructor (`Drop`) | Tasks that are not threads. Since M4 there are threads owned by a group and asked to stop by it, a mutex that owns its value, an atomic number, a channel, and connections that wait without a thread (`std/task`, `std/sync`, `std/net`, `25-concurrency-threads.md`) |
| Packages: `nexus.mod`, `nexus get`, `nexus.sum`, `nexus doc`, `nexus serve` | A package in a repository of its own: `jwt`, `sqlite`, and `postgres` are fetched from this one |
| A standard library, `std/`, that a program imports without a `require`: encodings, gzip, JSON, a hash map, SHA-1, SHA-2, SHA-3, HMAC, ML-DSA, random bytes, `io`, `fs`, `os`, `time`, `log` | Bytes as a type, a common error type, a struct filled from JSON by its field names |
| `std/net`, `std/net/http`, and `std/net/https`: TCP, UDP, name lookup; an HTTP/1.1 server with a router and middleware; a client; TLS 1.2 and 1.3 for both. `std/net/http2` and `std/net/https2`: the same handlers over HTTP/2 and HTTP/1.1 on one port, and a client, without TLS and with it | HTTP/3, zstd and brotli, gzip of a body as it is made |
| `std/crypto/tls`, `rsa`, `ecdsa`, `ed25519`, `x509`, on OpenSSL | |
| `packages/jwt`: HS256, HS384, HS512, ML-DSA-44, 65, 87, RS256, ES256, EdDSA, JWKS | A review of the ML-DSA code by anyone outside the project |
| `std/database/sql`, a database interface, and drivers with pools: `packages/sqlite`, `packages/postgres`, `std/database/mysql`; `std/database/redis` and `std/aws` | Migrations |
| `examples/service`: a REST service with JSON, JWT, and its data in SQLite, PostgreSQL, or MySQL, measured against Go on SQLite | A cache or a session in the service; what its threads change together so far is the rate limit and the pools |
| A test runner (`nexus test`), and guides whose examples the suite runs | |
| A failure that ends one task and not the program, an answer of 500 for a handler that failed, and `task.supervise` (`26-failure-isolation.md`) | |
| A look into the running program, one request followed through its tasks and on to other programs, and a new version of a server put into place without a dropped request (`34-running-it.md`) | Metrics |
| A message from any task to a waiting connection, server-sent events, WebSocket as server and client, and publish and subscribe (`29-waiting-connections.md`, `30-websocket-pubsub.md`) | What else Erlang/Elixir have for a server that runs for long: several machines (M12) |

This table was written with the plan and brought up to date after the third stage of M12.

## 2. The target

A plan for "every package" has no end. This one has a target that can be run:

> A REST service with JSON bodies, tokens signed as JWT, and a SQL database, behind a reverse proxy that speaks TLS, HTTP/2, and HTTP/3 to the world.

Each milestone below ends with a part of that service running. A package that the service does not need is in section 7, after the ones it does.

## 3. Before and beside this plan

Two things from `22-v0.3-evaluation.md` are still open, and both can change the language under these packages:

- Go developers have not tried the tutorial (recommendation 3). If the borrow rules cannot be taught, the packages are written for a language that has to change.
- The owner has not confirmed the target user, the thesis, and the names (recommendation 4).

Milestones 1 to 3 are safe to start now: they are small, they are the first real users of the package commands, and writing them is itself evidence for the first kill criterion. Milestone 4, concurrency, should not start before the two points above are settled, because it is the second half of the thesis and the most expensive part to redo.

It did start before: the owner ordered it, with both points still open. The first stage is built (section 5, M4), and the risk named here stands: if the borrow rules change after Go developers have tried them, that stage is redone with them.

## 4. Decisions to make first

1. **Where the packages live.** Go keeps `net/http` and `crypto` in the standard library and `mysql` and `jwt` outside it. Proposed here: one package `std`, shipped with the compiler and versioned with it, for milestones 1 to 6; separate repositories with their own versions for drivers and everything in section 7. The compiler could not find a package that is not in `nexus.mod` when this was written; since M0 it finds `std` without a line there. The drivers and `jwt` are in `packages/` until they have repositories of their own. Changed 2026-12-27: the owner asked for connections to MySQL, Redis, and the services of AWS in the standard library, so `mysql` moved to `std/database/mysql`, and `redis` and `aws` were written in `std`; `jwt`, `sqlite`, and `postgres` stay in `packages/`.
2. **Write or wrap.** Proposed rule: write in NEXUS what has published test values and no secret-dependent timing that matters (encodings, hashes, HMAC, protocols); wrap a reviewed C library for everything else in cryptography (TLS, RSA, ECDSA, password hashing). `11-standard-library.md` already says not to invent cryptography. (As built, `std/crypto/pbkdf2`, a password hash added with M3, is written here, against this rule.)
3. **What a package may do.** Every wrapped C library is `unsafe` and `extern`, which `nexus get` already reports. Proposed: a package in `std` keeps `unsafe` in one file per C library, as `examples/http/net.nx` did and `std/net.nx` does.

## 5. Milestones

### M0 — What the language needs for the rest

**Done, with one change:** no new type for bytes; a `String` is the bytes. See "The production plan, first part" in `20-v0.1-scope.md`. Whether a database interface needs dynamic dispatch was answered in M3: it does not. For errors of several kinds a convention was written 2026-12-28 (`std/README.md`, "Errors of several kinds"): an `enum` of the program that holds them, which `?` fills. There is no common type.

To be checked or added before the first package, because every later one leans on them:

- a type for bytes, apart from `String`, that the runtime can read into and write from without a copy;
- arithmetic that wraps and bit rotation for unsigned 32- and 64-bit numbers, for hashes. Overflow stops the program, and `+%`, `-%`, `*%` wrap;
- `import "std/..."` without a line in `nexus.mod`;
- a common error type, or a convention for one, so that `?` works across packages;
- traits `Reader` and `Writer`. Traits have static dispatch only; a database interface that picks a driver at run time needs either dynamic dispatch or a design that does without it. Decide which.

Done when: a program reads bytes from a file through `Reader`, hashes them, and prints the hex, with no `unsafe` outside `std`.

### M1 — Encodings and hashes, and the first package outside `std`

**Done:** `hex`, `base64`, `json`, `sha1`, `sha256`, `sha512`, `hmac`, `rand` are in `std/`, and `jwt` is in `packages/jwt` until it has a repository of its own. The "done when" below was met 2026-12-28: with an empty cache, `nexus get` fetched `jwt` at the tag `v0.3.0` from GitHub, its tests passed as fetched, and a `nexus.sum` with another sum was refused. `sqlite` and `postgres` were fetched the same way. See "The production plan, second part" in `20-v0.1-scope.md`, and the guides `std/README.md` and `packages/jwt/README.md`. Added with M2: `std/crypto/sha3` and `std/crypto/mldsa` (ML-DSA, FIPS 204), and `jwt` signs with `ML-DSA-44`, `ML-DSA-65`, `ML-DSA-87`. That is a signature written here and not a reviewed library wrapped, against decision 2 of section 4; it is checked against OpenSSL and not reviewed for timing, and the third part of `20-v0.1-scope.md` says so.

| Package | Contents | Write or wrap |
|---|---|---|
| `std/encoding/hex` | encode, decode | write |
| `std/encoding/base64` | standard and URL alphabets, with and without padding | write |
| `std/encoding/json` | `examples/json` moved, with numbers, escapes, and limits on depth and size reviewed | write |
| `std/crypto/sha256`, `sha1`, `sha512` | hashes, checked against the published values | write |
| `std/crypto/hmac` | HMAC over any of the hashes, and a comparison in constant time | write |
| `std/crypto/rand` | random bytes from the operating system (`getrandom`, `arc4random_buf`) | wrap |
| `jwt` (own repository) | sign and verify HS256/HS384/HS512; claims `exp`, `nbf`, `iat`, `aud`, `iss`; refuses `alg: none` and an algorithm the caller did not name | write |

Size: small. About 2,000 lines with tests.

Done when: `nexus get` fetches `jwt` from a real git host, which had not been done with any package before 2026-12-28, and a test verifies tokens made by another implementation.

### M2 — Time, files, the network, and HTTP/1.1 as a package

**Done:** every row below is in `std/`, with `examples/service` as the service of section 2, which got its database with M3. It answers about 132,000 requests a second with a JWT checked on each, 1.50 times the same service in Go (`benchmarks/results/service.md`). gzip came 2026-12-28: `std/compress/gzip` on zlib, and the middleware `std/net/http/compress`, apart from the others so that a program without it needs no zlib. A limit on the time of a handler came with M8, and a response sent in parts with M9. A file, a listener, and a connection close by themselves, through `Drop`, which the language got for this. See "The production plan, third part" in `20-v0.1-scope.md`.

| Package | Contents | Write or wrap |
|---|---|---|
| `std/time` | wall clock, monotonic clock, durations, RFC 3339 and HTTP dates | wrap the clock, write the rest |
| `std/os`, `std/fs` | arguments, environment, exit, files, directories; settings from a `.env` file (`os.load_env`, what godotenv does for Go) | wrap libc |
| `std/log` | levels, structured fields, JSON lines | write |
| `std/net` | TCP listener and connection, UDP, name lookup, deadlines on read and write | wrap sockets |
| `std/net/http` | `examples/http` moved: server with keep-alive, chunked bodies, limits on header and body size, timeouts; a router; a client | write |
| `std/net/http/middleware` | a handler wrapped by another: request log, request id, recovery from a failed handler, limits on body size and time, CORS, security headers, checking a JWT, a rate limit per client, gzip when `compress/gzip` exists | write |

A middleware is a function that takes a handler and returns one. The language has functions as values and `bind(state, function)` for a function with state, which the server already uses for its handler; whether a chain of them reads well without closures is one of the things this milestone finds out.

Size: medium. About 4,000 lines.

Done when: the service of section 2 answers requests with JSON and checks a JWT, with one thread per connection, as the server then had, and is measured again against Go as in `20-v0.1-scope.md`, stage 7.

### M3 — A database

**Done.** `std/database/sql` and `packages/sqlite` are there, and `examples/service` stores its users and notes. A statement is a `str`, which a program cannot build, so the compiler keeps the rule of the "done when" below. The service, with the thread sanitizer and with the address sanitizer, takes reads and writes from 16 clients without a report. (Since then: those runs checked the C code and the runtime, not the code generated from NEXUS. That was closed after M5, and the tests of `std` and of the packages ran clean with it checked; see "the ninth part" in `20-v0.1-scope.md`.) One thing is not as planned: SQLite did need a pool, kept in C behind a lock then and in NEXUS since M4. `sqlite` is in this repository, like `jwt`. See "The production plan, fourth part" in `20-v0.1-scope.md`.

| Package | Contents | Write or wrap |
|---|---|---|
| `std/database/sql` | connection, statement with parameters, rows, transactions, null values; the interface a driver implements | write |
| `sqlite` (own repository) | driver over `sqlite3` | wrap |

SQLite comes first because it needs no network, no TLS, and no pool, so the interface can be designed against a real driver before the hard ones.

Size: medium. About 2,500 lines.

Done when: the service stores and reads its data, a statement can only be built with parameters and not by joining text, and every test runs clean under the address sanitizer.

### M4 — Concurrency (Phase 4 of the roadmap)

The largest step, and the one the thesis is about. `05-concurrency.md` has the model; none of it is designed in detail.

- tasks that belong to a scope, and a scope that ends when its tasks have;
- the rule for what may cross to another task: owned values move, `Shared` needs a count that is atomic or a type of its own, borrows cross only into a scope that ends before they do;
- channels, a mutex that owns what it guards, atomics;
- a scheduler: threads first, then non-blocking I/O with `kqueue` and `epoll`;
- cancellation and deadlines that reach into `std/net`.

Size: large. It changes the compiler, the runtime, and `std/net`. It needs its own design document, its own kill criterion, and a review that tries to write a data race the compiler accepts, as the three reviews of borrows did.

Done when: the HTTP server has no thread in C, a connection pool is written in safe NEXUS, and the review finds no accepted race.

**First stage done: threads.** `std/task` and `std/sync` are there; the loop that accepts and the threads of `std/net` are NEXUS; the table of the rate limit and the pool of `packages/sqlite` are each a value in a `sync.Mutex`, and their C is gone. The language got `private` fields, without which a mutex could be read around its lock, and three built-ins for `unsafe` code. `25-concurrency-threads.md` has the design, the rule for what crosses threads (every value may, because no value can be written through a `&` borrow), the kill criterion, and the review. 

**Second stage done: stopping, and connections without a thread.** A task is asked to stop and every wait that can answer "nothing" observes it, deadlines included; `net.serve_turns` keeps a quiet connection in `kqueue` or `epoll` without a thread, and `std/net/http` is built on it. A generic function became a value where its type arguments are known, which gave `task.spawn`, `join`, `start_with`, and `map`. **Third stage done: lending, and slow clients.** `task.each` lends the elements of a borrowed list to several threads, and a client that sends or reads slowly costs no thread and little of a processor. Of the list above, what is left is a borrow held by any task of a scope; `each` covers the elements of a list. A scheduler of green threads is not built: a handler holds its thread while it runs.

### M5 — TLS, and the databases across a network

**Done.** `examples/service` runs on PostgreSQL 17 and on MySQL 8.4 over TLS with a pool of at most 20 connections, and `scripts/test-databases.sh` restarts each database under the load of 16 clients: the answers are 503 while it is away, every request succeeds again within two seconds of its return, and every note answered with 201 is there. Not as planned: the library is OpenSSL (question 3 of section 11); HTTPS is `std/net/https` and not a part of `std/net/http`, so that plain HTTP needs no OpenSSL; the signatures with a public key are `jwt/pk`, beside `jwt`, for the same reason; `postgres` and `mysql` are in `packages/` and not in repositories of their own, like `jwt` and `sqlite`; and `postgres` prepares each statement as it sends it and keeps none, where `mysql` keeps 32. Nobody outside the project has reviewed the two protocols or the use of OpenSSL. A fuzzer has run since against what a server sends to the two drivers and found one fault in each, both fixed (the ninth part of `20-v0.1-scope.md`); OpenSSL is not fuzzed here. See "The production plan, eighth part" in `20-v0.1-scope.md`. (Since then: `mysql` is `std/database/mysql`; see the tenth part there.)

| Package | Contents | Write or wrap |
|---|---|---|
| `std/crypto/tls` | client and server, certificates, ALPN, TLS 1.2 and 1.3 only | wrap OpenSSL or BoringSSL |
| `std/crypto/rsa`, `ecdsa`, `ed25519`, `x509` | sign and verify, read keys and certificates | wrap the same library |
| `std/net/http` | HTTPS for client and server | write over `tls` |
| `jwt` | RS256, ES256, EdDSA, JWKS | write over the above |
| `mysql` (own repository) | the protocol, `caching_sha2_password` and `mysql_native_password`, prepared statements, TLS, pool | write |
| `postgres` (own repository) | the protocol, SCRAM-SHA-256, prepared statements, TLS, pool | write |

Size: large. About 8,000 lines, most of it the two protocols.

Done when: the service of section 2 runs against MySQL and against PostgreSQL over TLS with a pool, and survives the database being restarted under load.

### M6 — HTTP/2

Needs M4, because one connection carries many requests at once, and M5, because browsers speak HTTP/2 only over TLS with ALPN.

- frames, HPACK, flow control for the connection and for each stream, priorities ignored, `GOAWAY`, limits against the known floods (reset, settings, ping, continuation);
- server first, then client; `h2c` for traffic behind a proxy;
- the same handler serves HTTP/1.1 and HTTP/2.

Write or wrap: either. Writing it is about 5,000 lines and has a public conformance tool (`h2spec`) to test against. Wrapping `nghttp2` is quicker and adds a C library to every server. (The owner chose to wrap it; only a program that imports `std/net/http2` needs the library.)

Built, five stages. First a server without TLS and with it (`33-http2.md`), which answers HTTP/1.1 on the same port, and what gRPC needs of it: a body that a handler reads as it comes, and header fields after the body of an answer. The gRPC library of Go gets what it expects from `examples/http2/grpc.nx`. Of the 146 cases of `h2spec`, 144 or 145 pass over TLS, by the version of nghttp2, and one fewer without it; the document says why the others do not. Then a client that sends the requests of many tasks on one connection, and that the gRPC library and `net/http` of Go answer as they answer their own. Last the measurement beside Go: the server answers 1.4 to 8.3 times as many small requests, and with tasks 0.9 to 1.4 times as many gRPC calls and messages as the library of Go. The client makes 0.7 to 0.9 times as many gRPC calls.

Done when: `h2spec` passes, and gRPC becomes possible (section 7).

### M7 — HTTP/3

HTTP/3 is HTTP over QUIC: UDP, TLS 1.3 inside the transport, loss recovery, congestion control, connection migration. It is larger than HTTP/2 and TLS together. Go itself has no HTTP/3 server in its standard library.

Plan: wrap a C library (`ngtcp2` with `nghttp3`, or `quiche`, or `msquic`), after M6, and only if a user needs a NEXUS process to end QUIC itself.

### M8 to M12 — Beside Erlang/Elixir

A server on the BEAM outlives the failure of one request, holds very many connections that all take part, and can be looked into while it runs. NEXUS holds quiet connections without a thread (`25-concurrency-threads.md`, section 7) and has the compiler against data races. The rest of that list it does not have. These five milestones are the rest. They need M4 and M5, and neither M6 nor M7. (This was written before M8. M8 to M11 and three stages of M12 are built since.)

**Before them, a baseline.** Measured 2026-12-27 by `benchmarks/beam.py`: the server of the HTTP benchmark in NEXUS, one in Elixir on Bandit, and those in Rust and Go, on Linux arm64 in Docker with 16 processors. The first of two runs:

| Server | Connections kept open (requests/s) | A new connection each (requests/s) | Memory with 10,000 idle connections (MB) | Requests/s beside them |
|---|---:|---:|---:|---:|
| NEXUS | 158,179 | 54,239 | 49.1 | 158,333 |
| Elixir | 130,838 | 66,079 | 494.8 | 129,147 |
| Rust | 162,059 | 31,327 | 138.4 | 163,375 |
| Go | 87,701 | 58,445 | 209.0 | 100,481 |

NEXUS is ahead of Elixir on kept connections and in memory, and behind it where every request has a connection of its own, by 18 to 20% in the two runs. A new connection gets its first turn on a thread that is started for it (`std/net.nx`, `serve_turns`); how much of the difference that was is measured with the first item of M11, which has since taken part of it away. The load is made on the same machine, so it shares the processors with the server. Not measured then: a chat, which NEXUS could not write well before M9 (rooms over WebSocket were measured with M10, `30-websocket-pubsub.md`, section 10); x86-64; processor time and latency. The tables are in `benchmarks/results/linux-arm64-docker/beam.md`.

### M8 — A failure that does not end the program

Before M8, a failed `assert`, or an index out of range, in any task ended the whole program, and no destructor ran. One bad request took down every connection of the server. This was the widest gap of the five.

- a failure ends the task, and what the task owned is released;
- what a failed task held a lock on is marked, so that the next to lock it learns that the value may be half changed;
- the server answers 500 and goes on (the "recovery from a failed handler" that M2 left out, and the limit on the time of a handler);
- supervisors: a group that is told when one of its tasks failed, and starts it again within a limit of restarts.

Ending a task from outside is not in the list. The BEAM can, because a process shares no memory; here a task ended from outside would leave its locks held and its values unended, so a task is asked to stop (`25-concurrency-threads.md`, section 6). The owner confirmed this (section 11).

This needs a design document first: it changes what the compiler generates for every path that can fail. That is `26-failure-isolation.md`; its eight stages are built: a failure returns to `task.attempt` or ends its task, a mutex held by a failed call is marked, the HTTP server answers 500 for a failed handler, `task.supervise` runs a failed task again, a handler can be given a limit on its time, and what the review of stage 8 found is fixed or listed there. Size: large.

Done when: a handler that fails on purpose answers 500, 10,000 such requests leave no memory and no lock behind under the sanitizers, and the requests beside them are answered.

### M9 — A connection that another task can write to

Before M9, a connection of `serve_turns` got a turn when bytes came, when there was room to write, or when its time had come. Another task had no way to wake it, so a server could not send to a client that said nothing, except by looking on a timer, or by keeping a thread for that connection that waited on a channel (`net.serve`), which is what `serve_turns` is there to avoid.

- a handle of a connection that any task can send to, with a limit on what waits to be sent;
- the loop wakes for it, as it does for a socket;
- an answer sent in parts (another of the things M2 left out; gzip, the last of them, came after M10), and server-sent events on it;
- in passing: `sync.when` and `task.join` that can say they were stopped, and a listener made from a socket that the parent program passed on, for a restart that drops no connection (`25-concurrency-threads.md`, section 10).

Size: medium. The design is `29-waiting-connections.md`, with the owner's decisions of 2026-12-28. It is built: a mailbox of a connection of `net.serve_turns` that any task can post to; answers of `std/net/http` sent as they are made, server-sent events among them; the measurement below, 16.4 ms to the last of 10,000 streams against 16.9 for Elixir in the same Docker (section 13 there); and `sync.when` and `task.join_or_stopped` that say they were stopped, with `net.inherited_listener` (section 14).

Done when: one task sends a message to 10,000 connections that wait, with no thread for each, and the time until the last has it is measured beside Elixir.

### M10 — WebSocket, and publish and subscribe

| Package | Contents | Write or wrap |
|---|---|---|
| `std/net/websocket` | the handshake, frames, ping and pong, closing, limits on the size of a message; on `serve_turns` and over TLS | write, over `http`, `sha1`, `base64` |
| `pubsub` | topics that connections subscribe to, a send to a topic, and who is there now (what Phoenix calls Channels and Presence) | write |

The wire protocol of Socket.IO is a package of its own in section 7, for a user whose clients speak it.

Size: medium. The design and what was built are `30-websocket-pubsub.md`, 2026-12-28: `std/net/websocket`, `std/net/pubsub` (in `std`, not a package), and `examples/chat`; the defaults for safety are in its section 6, Autobahn in its section 9, and the measurement beside Elixir in its section 10. A client was added after the stages, the same day (section 13 there).

Done when: a chat server passes the Autobahn test suite, and holds 10,000 clients in rooms with a message to a room as the measurement of M9 has it.

### M11 — Tasks that cost little

When this was planned a task was a thread of the system with 8 MB of stack reserved, and every turn of `serve_turns` that had work took one. An Erlang process is a few kilobytes, and its scheduler takes the processor from one that runs long.

- **first, threads that are kept.** Done 2026-12-27: a thread that has done a task waits a second for the next (`25-concurrency-threads.md`, section 3). On Linux in Docker, starting a thread cost 18 microseconds and waking one 10. A connection of its own for each request is now answered 7.5% faster with 21% less processor, which leaves it behind Elixir still; what is left is mostly the system waking threads;
- **then, tasks that are not threads**: a task that is put down where it waits and taken up again, worker threads with their queues, and a scheduler that no task can hold for ever. This was expected to change how the compiler builds every function that waits; the design gave each task a stack of its own, so it does not. What `extern` C that blocks does to a worker stays a question;
- mailboxes for a task, or actors (`05-concurrency.md`, section 5), if channels turn out not to be enough;
- beside it, from `25-concurrency-threads.md`, section 10: a borrow held by any task of a group, and closures.

Size: the pool is small. The rest is the largest item of this plan after M7, may fail, and needs its own design document and kill criterion.

The design is `31-light-tasks.md`, 2026-12-28, with measurements of a prototype and a kill criterion. Its four stages are built (2026-12-28 to 30). The kill criterion was measured after the third and is met (section 8 there), and with the fourth, which the owner ordered, tasks are the default.

Done when: 100,000 tasks that each wait on a connection run in one program, and one that computes without waiting does not stop the others.

### M12 — Running it, and several machines

- a look into the running program: the tasks, what each waits for, how long the queues are, memory, asked for over a socket (the `observer` of Erlang). Built: `std/inspect`;
- tracing of one request through the tasks it passes, and on to other programs. Built: `std/trace`, with OTLP in `std/trace/otlp`;
- a new version of a server without a dropped connection. The BEAM replaces code in the running program; compiled ahead of time, NEXUS starts the new program, hands it the listener (M9), and lets the old one finish its connections. Replacing code in place is not planned. Built: `std/service`;
- several machines: membership, messages between them, and publish and subscribe across them. `08-distributed-systems.md` puts this after 1.0, and this plan does not move it.

Size: the first three are medium; several machines is large. What is built, and what several machines would take, is `34-running-it.md`.

Done when: a server is replaced under load without a failed request, and the look into it shows which tasks a slow request waits for. Both are met: `scripts/test-replace.py` replaces a server under load, and `std/inspect` is the look.

### What works for all three versions before M5

A reverse proxy in front. Caddy, nginx, or a cloud load balancer speaks TLS, HTTP/2, and HTTP/3 to clients and HTTP/1.1 to the service on the same machine. `deploy/Caddyfile` does this for `nexus serve`. Most services in production in any language run this way, so after M2 a NEXUS service can be reached over all three versions, and M6 and M7 are about ending those protocols in the process itself. Since M5 the process can end TLS itself, with `std/net/https`; HTTP/2 to browsers and HTTP/3 are still the proxy's.

## 6. Order and what depends on what

```text
M0 language ─► M1 encodings, hashes, jwt(HS) ─► M2 time, net, http/1.1 ─► M3 sql, sqlite
                                                        │
                                   (evaluation 3 and 4) ▼
                                                 M4 concurrency ─► M5 tls, mysql, postgres, jwt(RS/ES)
                                                                        │
                                                                        ▼
                                                                   M6 http/2 ─► M7 http/3
```

M1 to M3 need no decision beyond section 4. From M4 on, every milestone of the diagram needs the one before it.

M8 to M12 branch off after M5 and run beside M6 and M7:

```text
M5 ─► baseline against Elixir ─► M8 failure ─► M9 push to a connection ─► M10 websocket, pubsub
                                      │
                                      └─► M11 light tasks ─► M12 running it, several machines
```

The order, which the owner confirmed for M8 to M10 ahead of M6 and M7, is M8, M9, M10, then M11, and M12 last. The pool of threads at the start of M11 needs none of the others and can be taken whenever the measurement asks for it. M12 also needs M9, for the listener that is handed on, and its last item needs M10.

The owner decided 2026-12-27 that the milestones are built first and speed is tuned, to compete with the others, afterwards. Each stage is still measured against its criterion, and what cannot be tuned in later, as the tasks of M11, is designed for speed from the start.

## 7. Packages after the target

In their own repositories, in the rough order that services ask for them:

| Package | Needs | Write or wrap |
|---|---|---|
| `uuid` (v4, v7) | `crypto/rand` | write |
| `bcrypt`, `argon2` | — | wrap |
| config: flags, TOML, YAML. The environment and a `.env` file are in `std/os` since M2 | `os` | write |
| `validate` for request bodies | `json` | write |
| `compress/gzip` (since 2026-12-28 `std/compress/gzip`), `zstd` | — | wrap zlib, zstd |
| `redis` (since 2026-12-27 `std/database/redis`) | `net`, M4 for the pool | write |
| `migrate` for database schemas | `database/sql` | write |
| `socketio` (the server side of Socket.IO) | `websocket` (M10) | write |
| `html/template`, `text/template` | — | write |
| metrics (Prometheus text); tracing (OpenTelemetry over HTTP) is `std/trace` since 2026-12-30 | `http` | write |
| `smtp` | `net`, `tls` | write |
| `oauth2`, OpenID Connect client | `http` client, `jwt` | write |
| `s3` and other signed HTTP APIs (since 2026-12-27 those of AWS are `std/aws`) | `http` client, `hmac` | write |
| `protobuf`, then `grpc` | M6 | write |
| `mongodb`, `kafka`, `nats`, `amqp` | `net`, `tls`, M4 | write |
| `csv`, `xml`, `msgpack` | — | write |
| `cron`, rate limiter, retry with backoff | `time`, M4 | write |

## 8. Rules for every package

- Tests against published values or another implementation where one exists: hash vectors, RFC examples, `h2spec`, tokens and database traffic from the reference implementations.
- Every test program runs under the leak check, which the suite sets, and under the address and thread sanitizers, by hand (`NEXUS_CLANG_FLAGS`), before a stage is called done. The undefined-behavior sanitizer checks only the C code.
- Everything that reads bytes from outside (JSON, HTTP, the database protocols, JWT) has limits on size and depth and is run against malformed input, and against the fuzzer of `fuzz/` (`scripts/fuzz.sh`).
- `unsafe` only in the file that meets C. `nexus get` shows the user what remains.
- Secrets are compared in constant time and are not written to logs.
- A version is a tag `vX.Y.Z`. Before `v1.0.0` an interface may change; after it, it does not without a new major version.
- Documentation comments on everything `pub`, so that `nexus doc` and `nexus serve` have something to show.

## 9. What the tools need along the way

- `nexus get` against a real host, and `nexus serve` on a real machine (`deploy/README.md`): by M1. The first was done 2026-12-28; `nexus serve` runs on no public machine.
- Sums checked when building, not only when fetching; a choice of version when two packages need different ones: by M3, when programs have more than a few packages. Not done yet, after M5.
- A formatter and a language server (Phase 5): before asking other people to write packages.
- A fuzzer, and a way to run a package's tests under sanitizers with one command: by M2. Both came after M5: `scripts/fuzz.sh`, and `NEXUS_CLANG_FLAGS=-fsanitize=address nexus test`.
- More platforms. Linux arm64 is where most services are heading, and Windows is not supported at all.

## 10. Size, honestly

M0 to M3 are work for one person: on the order of 10,000 lines of NEXUS, most of it tests. M4 was a redesign of a part of the language and could have failed; M8 and M11 are the next of that kind. M5 to M12 and section 7 are what `16-roadmap-and-team.md` calls a multi-year effort with a small team, and what in every other language was written by a community over years. (M5, M6, and M8 to M11 of these are built since.) A language is used in production when other people write its packages, so the plan after M3 is as much about people as about code: the tutorial, the package site, and a first user with a real service.

## 11. Open questions for the owner

1. Is the service of section 2 the right target, or is there a real service waiting that should be the target instead?
2. `std` shipped with the compiler, and drivers outside it: accepted?
3. OpenSSL or BoringSSL for TLS? M5 took OpenSSL 3.0 or later, which systems already have; the owner has not confirmed it.
4. Answered: the owner chose to wrap `nghttp2`.
5. Answered: M4 did not wait for Go developers to try the tutorial; the owner ordered it. Still open is whether they try it before more is built on the borrow rules.
6. Answered 2026-12-27: M8 to M10 come before M6 and M7. A proxy already speaks HTTP/2 and HTTP/3 (section 5); nothing in front of a server gives it M8 to M10.
7. Answered 2026-12-27: a task is only asked to stop. M8 does not end one from outside.
