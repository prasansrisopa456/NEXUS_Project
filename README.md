<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nexus-wordmark-dark.svg">
    <img src="assets/nexus-wordmark-light.svg" alt="NEXUS" width="280">
  </picture>
</p>

<p align="center">
  <b>Memory safety without lifetime annotations and without a garbage collector.</b><br>
  A design for a new programming language, and a compiler for it that you can build and run today.
</p>

<p align="center">
  <a href="#building-and-running">Get started</a> ·
  <a href="#a-first-look">A first look</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#benchmarks">Benchmarks</a> ·
  <a href="#package-contents">Docs</a> ·
  <a href="docs/00-positioning.md">Positioning</a>
</p>

<p align="center">
  <img src="assets/nexus-overview.svg" alt="NEXUS at a glance: no lifetime annotations, no garbage collector, checked handles, tested on macOS and Linux" width="100%">
</p>

NEXUS compiles to native code. A value has one owner and is freed where that owner ends; a borrow is checked by the compiler without a lifetime written in the source; and values that point at each other live in an arena and are named by handles that are checked when they are used.

NEXUS is experimental. The architecture documents are a proposal, and the bootstrap compiler covers the first three milestones of it, and after them came packages, a standard library, M0 to M6 and M8 to M11 of `docs/24-production-plan.md`; what it supports today is in [`docs/20-v0.1-scope.md`](docs/20-v0.1-scope.md).

**What is done and what comes next** is one table at the top of [the plan](docs/24-production-plan.md#where-it-stands). In short: M0 to M6 and M8 to M11 are built, and M12 but for several machines: a program can be looked into while it runs, a request followed through its tasks and on to other programs, and a new version of a server put into place without a dropped request. Several machines come after 1.0, HTTP/3 (M7) waits for somebody who needs it, and what is worked on now is speed.

> This package is a design proposal, not a completed implementation. Architectural choices marked *proposed* must be validated through prototypes, benchmarks, security review, and ADRs. The measurements in it are of the bootstrap compiler on a few small programs.

## Vision

NEXUS is a new general-purpose programming language with an independently specified language semantics, intermediate representation, memory model, execution model, and runtime architecture. Its design goals are approachable syntax, strong safety guarantees, predictable resource behavior, efficient native execution, structured concurrency, and, over the long term, support for systems, AI infrastructure, distributed services, and games.

NEXUS borrows deliberately from existing languages: ownership from Rust, lightweight tasks from Go, and actors and supervision from Erlang/Elixir. Its intended contribution is memory safety and data-race freedom without lifetime annotations and without a tracing garbage collector; see `docs/00-positioning.md`.

The 1.0 scope is the core language, compiler, runtime, and server-side use. GPU, game, distributed, and embedded support are post-1.0 directions.

## Building and running

The bootstrap compiler is written in Rust and needs `cargo` and `clang`. It is built and tested on macOS Apple Silicon and on Linux x86-64; on Linux `std/compress/gzip` (and so `std/net/http/compress`) and the tests of the C FFI also need the header of zlib (`zlib1g-dev` on Debian and Ubuntu). TLS, the signatures with a public key, and what is built on them (`std/net/https`, `std/net/https2`, the public keys of `packages/jwt`, the drivers of PostgreSQL, MySQL, and Redis, `std/aws`, `examples/service`) need OpenSSL 3.0 or later with its header and `pkg-config` (`libssl-dev` and `pkg-config` there; `brew install openssl pkg-config` on macOS), `std/net/http2` and `std/net/https2` need nghttp2 with its header and `pkg-config` (`libnghttp2-dev`; `brew install libnghttp2`), and `packages/sqlite` needs `libsqlite3-dev`. `cargo test` and `scripts/fuzz.sh` use the address sanitizer of `clang` (`libclang-rt-dev` on Debian and Ubuntu), and `scripts/fuzz.sh` also needs Python. `scripts/test-databases.sh` runs the tests that need a database server, and needs Docker, the `openssl` command, and Python; `scripts/test-aws.sh` runs `std/aws` against a stand-in for AWS, and needs Docker and the `aws` command; `scripts/test-h2spec.sh` runs the server of HTTP/2 against h2spec, and needs Docker, `curl`, and the `openssl` command. `nexus get`, `nexus serve`, and `cargo test` need `git`, and `nexus get` through a proxy needs `curl`.

```bash
cargo build                                   # build the compiler
cargo run -- run examples/fizzbuzz.nx         # compile and run a program
cargo run -- build examples/hello.nx -o hello # produce a native executable
cargo run -- test tests/testcmd/passing.nx    # run the `test_...` functions in a file
cargo run -- new shop                         # make a directory with a new package
cargo run -- get github.com/someone/textkit   # in a package: fetch a package it requires
cargo run -- doc examples/json/map.nx         # what a file or a package declares with `pub`
cargo run -- serve                            # a site with package documentation, and a proxy, on http://127.0.0.1:8080
cargo run -- emit-ir examples/fizzbuzz.nx     # print the NEXUS IR
cargo run -- run examples/http/server.nx      # an HTTP server on http://127.0.0.1:8080
cargo run -- run examples/http2/server.nx     # the same over HTTP/2, for curl --http2-prior-knowledge; tls.nx beside it is for browsers
cargo run -- run examples/http2/grpc.nx       # the four kinds of gRPC calls, for grpcurl with echo.proto
cargo run -- build examples/http2/client.nx -o target/h2-client && target/h2-client https://www.example.com/   # asks for pages at once, those of a server on one connection
CHAT_USERS=ann:pw1,bob:pw2 cargo run -- run examples/chat/server.nx   # a chat with rooms, in a browser
(cd examples/service && JWT_KEY=$(openssl rand -base64 32) SERVICE_USER=ann SERVICE_PASSWORD=pw ../../target/debug/nexus run)   # a REST service with JWT and SQLite
cargo test                                    # run the compiler test suite
python3 scripts/test-replace.py               # replace a server many times while clients ask it; needs Go
scripts/fuzz.sh                               # give what reads outside bytes input after input, a minute each
```

## A first look

A first program, saved as `hello.nx`:

```nexus
fn main() {
    let message = "Hello, NEXUS"
    print(message)
}
```

Owned strings and borrows:

```nexus
fn greet(name: &String) -> String {
    let mut out = string_from("Hello, ")
    string_append(&mut out, &name)
    out
}

fn main() {
    let name = string_from("NEXUS")
    print(&greet(&name))
}
```

Errors as values, with `?` to pass them on:

```nexus
fn checked(n: i32) -> Result<i32, String> {
    if n < 0 {
        return Result.Err(string_from("negative"))
    }
    Result.Ok(n)
}

fn sum(a: i32, b: i32) -> Result<i32, String> {
    Result.Ok(checked(a)? + checked(b)?)
}

fn main() {
    match sum(2, -1) {
        Result.Ok(n) => print(n),
        Result.Err(message) => print(&message),
    }
}
```

A program can be split into modules. `import shapes` loads `shapes.nx` from the directory of the main file, or in a package from the directory of its `nexus.mod`, and makes its `pub` declarations usable, by their own names or as `shapes.area(...)`. A function can also be called on its first argument, as in `names.list_push(name)`.

The first large programs were those of `examples/json`: a generic hash map and a JSON parser and writer, both written in NEXUS. Run one with `cargo run -- run examples/json/json_demo.nx`. The largest now are in the standard library, `std/`: the HTTP/1.1 server with a router and a client, WebSocket, and the driver of MySQL; and the driver of PostgreSQL, in `packages/`. `std/README.md` is the guide, and `examples/service` is a REST service written on it.

See `docs/20-v0.1-scope.md` for what the compiler supports today and what is still missing.

## Architecture

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nexus-architecture-dark.svg">
    <img src="assets/nexus-architecture-light.svg" alt="NEXUS architecture: language, semantic checks, NEXUS IR, backends, runtime, and the directions after them" width="720">
  </picture>
</p>

The compiler owns every step down to its own IR, where ownership is checked and the places where values are freed are decided. LLVM is used only to turn that IR into machine code. More diagrams are in [`diagrams/`](diagrams/README.md).

## Benchmarks

Measured against Rust and Go on 2026-12-30. Lower is better. Each number is the median wall-clock time of 10 runs of the whole program, after one run to warm up. The last column is the first measurement, at commit `432c847`, before the compiler put the access to lists, arenas, and strings inline; `churn` was added later, and its first measurement is from the day it was written.

| Benchmark | NEXUS | Rust | Go | NEXUS against Rust | NEXUS against Go | NEXUS before |
|---|---:|---:|---:|---:|---:|---:|
| `parse`: build a text of 2,000,000 numbers, read it 5 times | 45 ms | 42 ms | 58 ms | 1.08x | 0.77x | 139 ms |
| `sort`: quicksort of 2,000,000 numbers | 105 ms | 109 ms | 123 ms | 0.96x | 0.85x | 178 ms |
| `hashmap`: 500,000 inserts, 1,000,000 lookups, every second key removed | 24 ms | 32 ms | 52 ms | 0.74x | 0.45x | 82 ms |
| `alloc`: 4,000,000 short strings made and released | 113 ms | 139 ms | 114 ms | 0.82x | 0.99x | 250 ms |
| `graph`: 20,000,000 steps along links between 1,000,000 nodes | 82 ms | 77 ms | 81 ms | 1.07x | 1.02x | 115 ms |
| `churn`: 200,000 values in an arena, 5,000,000 times one removed and one added | 21 ms | 20 ms | 59 ms | 1.07x | 0.36x | 50 ms |

Peak memory:

| Benchmark | NEXUS | Rust | Go |
|---|---:|---:|---:|
| `parse` | 16.8 MB | 16.9 MB | 37.0 MB |
| `sort` | 18.0 MB | 19.1 MB | 46.0 MB |
| `hashmap` | 24.4 MB | 18.9 MB | 17.3 MB |
| `alloc` | 2.6 MB | 2.7 MB | 10.4 MB |
| `graph` | 42.2 MB | 26.2 MB | 45.2 MB |
| `churn` | 10.6 MB | 9.7 MB | 16.8 MB |

What the numbers say:
- NEXUS is faster than Rust on `hashmap`, `alloc`, and `sort`, and 7 to 8% slower on `parse` and `churn`. Before 2026-12-30 it was 28% slower on `parse`, 31% on `churn`, and 8% on `sort`. From one run to the next a number moves by 2 to 3%, and `graph` by much more: single runs of it took from 76 to 177 ms here. Measured 25 times in turns with the Rust program on the same day it took 0.90 times as long. Against Go NEXUS is faster on `parse`, `sort`, `hashmap`, and `churn`, and level on `alloc` and `graph`.
- `graph` is the test of handles, the third part of the thesis. NEXUS reads every node through a checked `Handle`; the Rust program uses an index into a `Vec`, which is checked against the length only. NEXUS takes 0.9 to 1.07 times as long, as said above. The limit in `docs/00-positioning.md` is 10 to 15% slower than Rust, so this program is inside the limit on this machine. On Linux x86-64 it depends on the processor; see below. It is one program: it does not settle the question.
- `churn` is the other test of handles: values are removed from an arena and added to it all the time, so the free slots and the generations are at work. It took 2.25 times as long as Rust when removing a value and using a free slot again were calls into the runtime, 1.31 times when both were inline, and takes 1.07 times as long now. This page said that the rest was the check for overflow, because the Rust program with its own checks (`-C overflow-checks=on`) took as long as the NEXUS program. That was wrong: with the checks taken out of the NEXUS program by hand it was no faster. The time went into writing and reading the head of the arena and a copy of every value in memory, which is gone. The Rust program keeps its values in a vector of slots with a list of the free ones, and its index has no generation, so it does not notice an index of a value that was replaced.
- `hashmap` was the largest gap, 1.71 times Rust, when the map of `examples/json/map.nx` kept a separate list for every bucket. The map is now one flat table of slots beside the list of entries, and the program takes 26 ms where it took 58, with 24 MB where it had 39. Nothing in the compiler changed for this. The comparison favours NEXUS in one way: the keys are numbers, the built-in `hash` of a number is the number, and Rust's `HashMap` runs SipHash on every key to resist chosen keys. A map with keys of text was not measured.
- NEXUS uses about the same memory as Rust on `parse`, `sort`, `alloc`, and `churn`, and 1.6 times as much on `graph`, where every value in an arena has an 8-byte header and the program also keeps a list of handles. `hashmap` takes 1.3 times as much. An executable is 94 to 97 KB, against 480 KB for Rust and 2.4 MB for Go.
- NEXUS stops the program on integer overflow and Rust in release mode does not, so the NEXUS programs do more checking. On `parse`, a loop that does `value = value * 10 + digit` for every byte, that cost 28% and now costs 4 to 8%. Rust with its own checks turned on was slower than NEXUS there already before the change: 62 ms against 54, measured in turns.

What changed between the two measurements:
- on 2026-12-30, loops that compute: the optimizer is told that a length is never below 0 or above 2147483647, which the runtime now sees to, so that it can leave out a check that another one covers; a product with a positive constant is tested with one comparison; and a value goes into a list or an arena without a detour through memory. No check was taken out of the language. How it was found is at the end of `docs/20-v0.1-scope.md`;
- reaching a list element, an arena value, or a byte of a string, and the common case of `list_push`, `list_pop`, and `string_push`, are written in LLVM IR and placed inline, with the same checks as before. They were calls into the C runtime;
- the generated code is built with `clang -O2` instead of `-O1`;
- `string_push_int` writes the digits itself instead of calling `snprintf`;
- the map of the `hashmap` program is one flat table, as described above. The compiler did not change for it.

How it was measured:
- Machine: Apple M4 Max, macOS 27.3.1. NEXUS with Apple clang 21.0.0 and `-O2`; rustc 1.101.0 with `-C opt-level=3`; Go 1.27.4.
- The three programs of a benchmark use the same algorithm and must print the same text, or the run fails. The time includes starting the process.
- `hashmap` is not like for like, as described above: the three maps hash a number in three ways, and Go uses its built-in `map`. In `graph`, Go uses pointers and a garbage collector.
- These are six small programs on one machine. They do not show how a large program behaves; a server and the time to compile are measured below.
- On Linux x86-64 the first five programs were measured on shared machines of CI. In the last run, from `master` on an AMD EPYC 7763 with clang 21, NEXUS took against Rust 0.98 times as long on `parse`, 1.05 on `sort`, 0.82 on `hashmap`, 0.63 on `alloc`, and 1.12 on `graph`; the results are in `benchmarks/results/linux-x86-64`. In the first run `graph` was at **1.41**, outside the limit. The main cause was where the memory of an arena starts: half of the values lay across two lines of the cache. That is fixed. What is left depends on the processor, 1.08 to 1.24 on the four kinds that were measured, and half of it is the setup of the program, which touches more memory than Rust's. The compiler also tells the optimizer that a write to a number never changes the length of a list or the generation of a slot, which takes away a second check of the same handle and gained 2 to 4% there. How the cause was found is in `docs/20-v0.1-scope.md`.

### A server

The tables of the HTTP server and of the service were measured again on 2026-12-30, with tasks that share threads, which are the default since that day. A second run of each, and two with a thread for each task (`NEXUS_TASKS=0`), gave the same within 4% on connections kept open. With a new connection for each request NEXUS was between 0.98x and 1.09x of Rust, and between 0.98x and 1.14x of Go in the service. The table of the 10,000 idle connections is of 2026-12-27, when a task was a thread.

The HTTP server of `examples/http`, which is `std/net/http` with a router, against a server in Rust on the standard library only, with a thread for every connection (the NEXUS one holds a task for a connection only while it has a request), and one in Go with the HTTP of its library. All three answer `GET /hello?name=NEXUS` with the same text. A program asks from 16 connections at once, on the same machine; the number is the median of 5 rounds, in requests answered in a second, so higher is better.

| Server | Connections kept open | Against Rust | A new connection for each request | Against Rust | Memory after | Executable |
|---|---:|---:|---:|---:|---:|---:|
| NEXUS | 144,800 /s | 0.95x | 34,000 /s | 1.09x | 3.1 MB | 397 KB |
| Rust | 152,700 /s | 1.00x | 31,200 /s | 1.00x | 2.1 MB | 532 KB |
| Go | 115,100 /s | 0.75x | 30,000 /s | 0.96x | 22.7 MB | 8,074 KB |

The three are close because most of the time of a request this small is in the system, not in the server, and the program that asks runs on the same machine. What it shows is that the server in NEXUS, with its checks, is not behind one in Rust that does the same work. To repeat it: `python3 benchmarks/http.py`.

With many requests on the way at once on each connection (pipelining, which browsers do not use), the server is the limit and not the system. Set to send its answers together (`http.Limits.batch`, off unless it is set), it answers 23.6 million requests a second with 64 connections and 128 requests on each, on the same machine as the program that asks, on Linux in Docker, where it did 4.9 million before. With one request at a time on 64 connections it does 1.4 million there, set so or not: `benchmarks/results/linux-arm64-docker/pipeline.md`.

The same three servers with 10,000 connections open that send nothing, and 16 others asking:

| Server | Memory | Threads | Requests beside them |
|---|---:|---:|---:|
| NEXUS | 58.6 MB | 1 | 142,800 /s |
| Rust, a thread for every connection | 243.5 MB | 10,001 | 148,400 /s |
| Go | 205.3 MB | 18 | 115,400 /s |

A connection of the NEXUS server holds a task only while its handler runs and for a few milliseconds after; the rest of the time it waits in `kqueue` or `epoll`. A request that arrives slowly and an answer that is read slowly wait the same way: the thread that watches the sockets reads and writes them itself. 1,000 clients sending ten single bytes a second took 0.3 seconds of CPU in 5 seconds, against 0.7 with a thread for every connection, and 200 clients that did not read their answers held one thread and not 201. These were measured on macOS only, the two figures about slow clients once, with scripts that are not in the repository. `python3 benchmarks/idle.py` repeats the table. On Linux, in Docker, the same server was measured beside one in Elixir: with the 10,000 idle connections it held 49 MB against 495 MB, and it answered more on connections that stay open and about 18 to 20% less where every request opens a new one (`benchmarks/results/linux-arm64-docker/beam.md`, `python3 benchmarks/beam.py`). One event posted to 10,000 clients that waited for it had reached the last of them after 16.4 ms, and in Elixir after 16.9 ms, with 51 MB held against 356 MB (`broadcast.md` beside it, `python3 benchmarks/broadcast.py`).

A service closer to a real one, `examples/service`: a router, a log line for every request, and a JWT signed with HS256 checked on each `GET /me`, which does not touch the database. Against the same service in Go on `net/http`, with the token checked on its standard library. Measured the same way:

| Service | Connections kept open | Against Go | A new connection for each request | Against Go | Memory after | Executable |
|---|---:|---:|---:|---:|---:|---:|
| NEXUS | 136,100 /s | 1.56x | 32,600 /s | 1.14x | 10.3 MB | 770 KB |
| Go | 87,400 /s | 1.00x | 28,600 /s | 1.00x | 29.4 MB | 13,035 KB |

The same two services with their data in a SQLite file: `GET /notes/1` reads a row by its key and `POST /notes` adds one. NEXUS uses `packages/sqlite` on the SQLite of the system, with a pool of connections (its executable has the drivers of PostgreSQL and MySQL in it too, and links OpenSSL as a shared library); Go uses `database/sql` with `github.com/mattn/go-sqlite3` and statements prepared once. Connections kept open:

| Service | A row read | Against Go | A row added | Against Go |
|---|---:|---:|---:|---:|
| NEXUS | 127,000 /s | 1.97x | 26,300 /s | 1.11x |
| Go | 64,500 /s | 1.00x | 23,700 /s | 1.00x |

A read in NEXUS costs little more than the request without it, so the program that asks is the limit there; a write is limited by SQLite, which lets one connection write at a time, in both. There is no service in Rust to compare with here. The tasks of both servers in NEXUS are started by `std/task`, and what they change together, the counts of the rate limit and the pool of connections, is in a `sync.Mutex`. To repeat it: `python3 benchmarks/service.py`.

HTTP/2, beside `net/http` and the gRPC library of Go, on Linux in Docker with 16 processors. `h2load` asks the servers without TLS, and the gRPC client of Go asks the gRPC servers; requests, calls, or messages in a second:

| | NEXUS | NEXUS, a thread for each task (`NEXUS_TASKS=0`) | Go |
|---|---:|---:|---:|
| 256 connections, one request at a time | 886,200 | 700,300 | 309,700 |
| 256 connections, 32 at once on each | 1,742,400 | 1,752,800 | 519,800 |
| gRPC, 512 calls at once on 8 connections | 421,600 | 80,500 | 300,400 |
| gRPC, messages in 512 open calls on 8 connections | 1,399,500 | 212,800 | 1,359,500 |

For small requests the server is ahead of Go in every case measured, by 1.4 to 8 times. A gRPC server answers 0.9 to 1.4 times as much as that of Go, and with a thread for each task and many calls far less. The client makes 0.7 to 0.9 times as many gRPC calls as that of Go. With a thread for each task, a server on 4 processors also let some of 1,000 connections that opened together wait for 1.4 seconds, where Go and tasks that share threads had no wait above 0.03. All numbers are in `benchmarks/results/linux-arm64-docker/http2.md`, what they mean in `docs/33-http2.md`, section 8, and `python3 benchmarks/http2.py` repeats them.

### Time to compile

There is no large program in NEXUS yet, so `benchmarks/compile.py` writes one, the same in the three languages: units of a struct and five functions that use a list, a string, an `Option`, and a `match`. Median of three builds:

| Units | Lines of NEXUS | NEXUS, check only | NEXUS, whole build | NEXUS, `--quick` | Rust, no optimization | Rust, optimized | Go |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 5,216 | 0.02 s | 0.41 s | 0.17 s | 0.17 s | 0.57 s | 0.13 s |
| 1,000 | 52,124 | 0.11 s | 0.63 s | 0.31 s | 1.09 s | 4.99 s | 0.51 s |
| 5,000 | 260,604 | 0.53 s | 2.64 s | 1.17 s | 5.22 s | 25.38 s | 2.34 s |

Measured on an Apple M4 Max with macOS, 2026-12-29; the program is one file, and it was built without what is kept from earlier builds.

- The compiler reads and checks 260,000 lines in 0.5 s, about 490,000 lines a second, and the time grows in step with the size. Most of the rest of a whole build is `clang -O2`. Until 2026-12-29 clang was given one file after another, and the whole build of the largest program took 18.90 s; now it is given several at once, one for each processor (`NEXUS_JOBS=<n>` sets another number), and a file as large as the last two here is compiled in parts. With four at once the 1,000 units take 1.34 s, and with one 3.86 s, as before.
- A program of many files gains without being large: on the same machine a full build of `examples/service` went from 3.86 s to 0.65 s, and one of `examples/http` from 1.82 s to 0.54 s. Every source file is compiled on its own and what `clang` made of it is kept, so a later build compiles only the files that changed (0.32 s after a change in `examples/service`), and a program that did not change is only copied.
- `--quick`, for `build`, `run`, and `test`, leaves the optimization out. It is for trying a change: the programs above that were built with it took 1.2 (`alloc`) to 8.5 (`churn`) times as long to run. The runtime and the C files are optimized in every build.
- The parts of a very large file are optimized apart, so clang does not put a function of one part inline in another. No program in this repository is large enough for it.

### The files

The sources of the six programs are in `benchmarks/nexus`, `benchmarks/rust`, and `benchmarks/go`, and those of the servers in `benchmarks/http` and `benchmarks/service` (the NEXUS ones are `examples/http` and `examples/service`). Every run of the six programs is in `benchmarks/results/raw.csv`, with build times and executable sizes in `benchmarks/results/summary.md`, and the versions in `benchmarks/results/environment.txt`. The tables of the servers and of the time to compile are in `http.md`, `idle.md`, `service.md`, and `compile.md` beside them. To repeat the measurement, with `cargo`, `rustc`, `go`, and `clang` installed:

```sh
python3 benchmarks/run.py
```

## Package contents

- `docs/00-positioning.md` — target user, thesis, kill criteria (read first)
- `docs/01-project-charter.md` — vision, scope, success criteria
- `docs/02-language-specification.md` — syntax and semantic proposal
- `docs/03-type-system.md` — types, generics, inference, effects
- `docs/04-memory-safety.md` — ownership, regions, managed memory
- `docs/05-concurrency.md` — tasks, actors, structured concurrency
- `docs/06-compiler-and-ir.md` — frontend, custom IR, optimization, backends
- `docs/07-runtime.md` — runtime components and execution profiles
- `docs/08-distributed-systems.md` — remote actors, reliability, protocols (post-1.0)
- `docs/09-gpu-and-simd.md` — GPU, SIMD, compute model (post-1.0)
- `docs/10-game-development.md` — game runtime, ECS, graphics, audio, physics (post-1.0)
- `docs/11-standard-library.md` — standard library scope
- `docs/12-toolchain-and-ecosystem.md` — CLI, packages, IDE, debugging
- `docs/13-ffi-and-platforms.md` — native interoperability and targets
- `docs/14-security-and-reliability.md` — safety boundaries and threat model
- `docs/15-testing-and-benchmarks.md` — validation strategy
- `docs/16-roadmap-and-team.md` — staged delivery plan
- `docs/17-repository-and-tdd.md` — repository layout and development workflow
- `docs/18-architecture-decisions.md` — initial ADR register
- `docs/19-open-questions.md` — decisions to resolve before implementation
- `docs/20-v0.1-scope.md` — the first three milestones and their exit criteria, and what was built in them and after
- `docs/21-competitive-assessment.md` — how NEXUS can and cannot compete with existing languages
- `docs/22-v0.3-evaluation.md` — what v0.3 showed, against the kill criteria, and what to do before going on
- `docs/23-tutorial-for-go-developers.md` — the rules of the language for someone who knows Go, with a task in `tutorial/`
- `docs/24-production-plan.md` — a plan, and at its top what is built and what comes next: the packages a production service needs (JWT, databases, TLS, HTTP/1.1 to HTTP/3), and their order, and after them what Erlang and Elixir have for a server that runs for long
- `docs/25-concurrency-threads.md` — tasks owned by a group, a mutex that owns its value, a channel, stopping a task, connections that wait without a thread: the rule for what crosses threads, what is unsafe and why, the reviews, and the kill criterion
- `docs/26-failure-isolation.md` — a failure that ends a task and not the program: the design, its stages, what they cost, and what the review found
- `docs/27-cognitive-standard.md` — a proposal, not built: a cognitive layer (NCI) on NEXUS as data shapes, traits, and tests in a package of its own
- `docs/28-teacher-system.md` — a proposal, not built: a teacher that picks the lessons of a learner, an exam apart from it, and a gate that takes back what was lost
- `docs/29-waiting-connections.md` — M9: sending to a connection that waits, answers sent in parts, server-sent events, the measurement of one message to 10,000 connections, waits that say they were stopped, and a listener from the parent program
- `docs/30-websocket-pubsub.md` — M10: WebSocket, and publish and subscribe: the defaults for safety and where they come from, what was checked, the measurement beside Elixir, and the client
- `docs/31-light-tasks.md` — tasks that are not threads (M11): the design, what a prototype measured, its four stages as built (`NEXUS_TASKS=0` turns them off), and the kill criterion with what was measured for it
- `docs/33-http2.md` — HTTP/2 (M6): a server on the library nghttp2, which speaks HTTP/1.1 on the same port, and a client, both with and without TLS and with what gRPC needs, their limits and where they come from, the result of h2spec, and the measurement beside Go
- `docs/34-running-it.md` — running it (M12): a look into the running program, tracing of one request, and a new version of a server without a dropped connection, as built, with what they cost and what was checked; and what several machines would take
- `NEXUS-CONSOLIDATED.md` — all documents in one file, generated by `scripts/build-consolidated.sh`
- `compiler/` — the bootstrap compiler (Rust)
- `examples/` — sample programs (`.nx`)
- `std/` — the standard library, in NEXUS: encodings (hex, base64, JSON), a hash map, SHA-1, SHA-256, SHA-512, SHA-3, HMAC, PBKDF2, ML-DSA signatures, random bytes, `io`, `fs`, `os`, `time`, `log`, `sync` (a mutex that owns its value, an atomic number, a channel), `task` (tasks that share a few threads, owned by a group that can ask them to stop, results to join, a parallel map), `database/sql` (the interface of a SQL database), `database/mysql` and `database/redis` (their protocols written in NEXUS, over TLS, with a pool), `aws` (S3, SQS, SNS, SES, DynamoDB, Secrets Manager, Parameter Store, Lambda), `net` (TCP, UDP), `net/http` (server, router, client) and its middleware, `net/websocket`, `net/pubsub` (publish and subscribe), `net/https`, `net/http2` (on nghttp2), and on OpenSSL `crypto/tls`, keys (`pkey`), and the signatures with a public key (`rsa`, `ecdsa`, `ed25519`, `x509`), each with its tests; a program imports from it without a `require`. `std/README.md` is the guide, with an example for every module
- `packages/jwt/` — JSON Web Tokens signed with HMAC, ML-DSA, RSA, ECDSA, or Ed25519, with key sets (JWKS), as a package of its own on the standard library
- `packages/sqlite/` — SQLite as a driver of `std/database/sql`, with a pool of connections for a server
- `packages/postgres/` — PostgreSQL as a driver of the same interface, its protocol written in NEXUS, over TLS, with a pool
- `fuzz/` — the targets of `scripts/fuzz.sh`: JSON, HTTP requests and answers, JWT, what the drivers of PostgreSQL, MySQL, and Redis read from a server, and the XML of AWS
- `deploy/` — what a machine needs to run `nexus serve` as `pkg.nexus-lang.co`
- `tests/` — programs that must run correctly (`run/`), programs that must be rejected (`errors/`), programs of several files of both kinds (`modules/`), files for `nexus test` (`testcmd/`), the Autobahn test of WebSocket (`autobahn/`), which CI does not run, and for `scripts/test-grpc.sh` a gRPC client and servers in Go, with a client in NEXUS that asks them (`grpc/`), and the service that is replaced under load with its client in Go (`service/`)
- `tutorial/` — the task of the tutorial, with one solution
- `benchmarks/` — the programs, scripts, and results of the measurements above
- `scripts/` — the fuzzer, the tests against database servers and against a stand-in for AWS, those of HTTP/2 with h2spec and with the gRPC library and `net/http` of Go, that of tracing with the tests of the W3C, that of a server which is replaced while it is asked, and the consolidated document
- `diagrams/` — architecture diagrams in PNG and SVG, generated by `diagrams/generate.py`
- `assets/` — the pictures of this page, generated by `assets/generate.py`
- `webapp/` — the website, https://nexus-lang.co, in English and Thai, made from the documents, the standard library, and the packages of this repository; `webapp/README.md` says how to build and deploy it

## Recommended reading order

1. Positioning, then v0.1 scope, then the evaluation of v0.3
2. Project charter
3. Language specification
4. Type system and memory safety
5. Compiler and IR
6. Concurrency and runtime
7. Security, testing, roadmap, and ADRs
8. Post-1.0 directions: distributed systems, GPU, game development

## Key design rule

Keep the language core small and stable. Put domain-specific capabilities—game development, GPU computing, distributed services, and AI—in layered modules and runtimes. A server executable should not carry a game renderer; a small embedded executable should not carry a distributed scheduler unless requested.

## Current maturity

The architecture documents are a proposal. Implementation has started: the v0.1 milestone in `docs/20-v0.1-scope.md` is complete, and v0.2 meets its exit criteria: owned strings, moves, automatic destruction, borrows without lifetime annotations, generics, lists, `Option` and `Result` with `?`, modules, and a JSON parser and a hash map written in NEXUS itself. v0.3 added arenas and checked handles, which make graphs and linked structures safe without stored borrows (`examples/graph.nx`), and with `Shared<T>`, a reference-counted value that is copied only when one of several owners writes to it (`examples/shared.nx`), traits with static dispatch (`examples/traits.nx`), and a C FFI: functions of the C library, other libraries, and C files of the program are called from `unsafe` blocks, checked against their headers, with structs by value and with NEXUS functions that C calls back (`examples/ffi.nx`). On top of that there is a small HTTP/1.1 server, written in NEXUS with `unsafe` only where it meets C (first in `examples/http`, now `std/net/http`). It began with a thread for every connection; now a connection has one only while its handler runs and for a few milliseconds after. Writing it showed four gaps, which are closed: constants, a borrow kept in a `let`, a part of a string borrowed without a copy (`&text[a..b]`), and functions as values. A function can also return a borrow of what a borrowed parameter refers to (`fn name_of(user: &User) -> &String`), still without a lifetime in the source: the caller treats the result as a borrow of every borrowed argument. A lookup that may find nothing returns `Option<&T>`, which the caller takes apart where the call stands, and a function can be given state of its own with `bind(state, function)`, which the server uses for its handler. v0.3 is done, and what it showed about the thesis in `docs/00-positioning.md` is in `docs/22-v0.3-evaluation.md`: no kill criterion says stop, one of the three was not tested, and the check of borrows that a function returns has to be made into one analysis before the work on concurrency starts. That analysis is written and was reviewed, and the language has a `for` loop over a list in place of iterators; a tutorial for Go developers is written and has not been tried by anyone yet. After v0.3 came packages (`nexus.mod`, `nexus get`, `nexus doc`, `nexus serve`), a standard library, a destructor (`impl Drop for S`, so a file or a connection closes when its owner ends), and the first milestones of `docs/24-production-plan.md`: a REST service with JSON, JWT, and its data in a SQL database runs on the standard library (`examples/service`). A statement of SQL has to be text written in the source, so the compiler refuses one that was joined from what a user sent. The first stage of concurrency came next (`docs/25-concurrency-threads.md`): a task is owned by a group that waits for it, and what tasks change together is in a mutex that owns its value, an atomic number, or a channel; every value may cross to another thread, because no value can be written through a `&` borrow. Its second stage lets a group ask its tasks to stop, gives their waits a deadline, and keeps a quiet connection of a server without a thread. Its third lends the elements of a borrowed list to several threads (`task.each`) and keeps a client that sends or reads slowly without one. A task cannot hold a borrow of its own. Since M11 tasks share a few threads (`docs/31-light-tasks.md`). M5 added TLS and signatures with a public key on OpenSSL, HTTPS, and drivers for PostgreSQL and MySQL: the service runs on either over TLS and goes on by itself after the database is restarted under load. What reads bytes from outside is also run against a coverage-guided fuzzer (`fuzz/`). After it came M8 (`docs/26-failure-isolation.md`): a failure in a task ends that task and not the program, the HTTP server answers 500 for a handler that failed, `task.supervise` runs a failed task again, and a handler can be given a limit on its time. M9 let any task send to a connection that waits (`docs/29-waiting-connections.md`), and M10 is WebSocket and publish and subscribe on it (`docs/30-websocket-pubsub.md`, `examples/chat`). HTTP/2 is there as a server and a client, with and without TLS (`docs/33-http2.md`). None of it has been reviewed by anyone outside the project. The four questions that blocked v0.1 have proposed answers in `docs/19-open-questions.md`; the remaining open questions are resolved through ADRs as each milestone needs them.

## About this package

**Document set:** NEXUS-LANG-001  
**Version:** 0.3 — Architecture Proposal with positioning and v0.1 scope  
**Status:** Draft for engineering review  
**Working name:** NEXUS (name availability and trademark status not yet checked)
