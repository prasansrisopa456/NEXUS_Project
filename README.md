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

NEXUS is experimental. The architecture documents are a proposal, and the bootstrap compiler covers the first two milestones of it and part of the third; what it supports today is in [`docs/20-v0.1-scope.md`](docs/20-v0.1-scope.md).

> This package is a design proposal, not a completed implementation. Architectural choices marked *proposed* must be validated through prototypes, benchmarks, security review, and ADRs. The measurements in it are of the bootstrap compiler on a few small programs.

## Vision

NEXUS is a new general-purpose programming language with an independently specified language semantics, intermediate representation, memory model, execution model, and runtime architecture. Its design goals are approachable syntax, strong safety guarantees, predictable resource behavior, efficient native execution, structured concurrency, and, over the long term, support for systems, AI infrastructure, distributed services, and games.

NEXUS borrows deliberately from existing languages: ownership from Rust, lightweight tasks from Go, and actors and supervision from Erlang/Elixir. Its intended contribution is memory safety and data-race freedom without lifetime annotations and without a tracing garbage collector; see `docs/00-positioning.md`.

The 1.0 scope is the core language, compiler, runtime, and server-side use. GPU, game, distributed, and embedded support are post-1.0 directions.

## Building and running

The bootstrap compiler is written in Rust and needs `cargo` and `clang`. It is built and tested on macOS Apple Silicon and on Linux x86-64; on Linux the tests of the C FFI also need the header of zlib (`zlib1g-dev` on Debian and Ubuntu).

```bash
cargo build                                   # build the compiler
cargo run -- run examples/fizzbuzz.nx         # compile and run a program
cargo run -- build examples/hello.nx -o hello # produce a native executable
cargo run -- test tests/testcmd/passing.nx    # run the `test_...` functions in a file
cargo run -- emit-ir examples/fizzbuzz.nx     # print the NEXUS IR
cargo run -- run examples/http/server.nx      # an HTTP server on http://127.0.0.1:8080
cargo test                                    # run the compiler test suite
```

## A first look

A first program, saved as `hello.nx`:

```nexus
fn main() {
    let message = "Hello, NEXUS"
    print(message)
}
```

Owned strings and borrows, from the v0.2 work in progress:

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

A program can be split into modules. `import shapes` loads `shapes.nx` from the directory of the main file and makes its `pub` declarations usable, by their own names or as `shapes.area(...)`. A function can also be called on its first argument, as in `names.list_push(name)`.

The largest programs so far are in `examples/json`: a generic hash map and a JSON parser and writer, both written in NEXUS. Run one with `cargo run -- run examples/json/json_demo.nx`.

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

Measured against Rust and Go on 2026-12-26. Lower is better. Each number is the median wall-clock time of 10 runs of the whole program, after one run to warm up. The last column is the first measurement, at commit `432c847`, before the compiler put the access to lists, arenas, and strings inline.

| Benchmark | NEXUS | Rust | Go | NEXUS against Rust | NEXUS against Go | NEXUS before |
|---|---:|---:|---:|---:|---:|---:|
| `parse`: build a text of 2,000,000 numbers, read it 5 times | 59 ms | 46 ms | 62 ms | 1.29x | 0.95x | 139 ms |
| `sort`: quicksort of 2,000,000 numbers | 121 ms | 111 ms | 124 ms | 1.09x | 0.97x | 178 ms |
| `hashmap`: 500,000 inserts, 1,000,000 lookups, every second key removed | 26 ms | 38 ms | 52 ms | 0.71x | 0.51x | 82 ms |
| `alloc`: 4,000,000 short strings made and released | 132 ms | 151 ms | 115 ms | 0.87x | 1.15x | 250 ms |
| `graph`: 20,000,000 steps along links between 1,000,000 nodes | 72 ms | 78 ms | 74 ms | 0.92x | 0.97x | 115 ms |

Peak memory:

| Benchmark | NEXUS | Rust | Go |
|---|---:|---:|---:|
| `parse` | 16.8 MB | 17.0 MB | 37.1 MB |
| `sort` | 17.9 MB | 19.1 MB | 39.0 MB |
| `hashmap` | 24.4 MB | 19.0 MB | 17.3 MB |
| `alloc` | 2.6 MB | 2.8 MB | 10.4 MB |
| `graph` | 43.9 MB | 26.2 MB | 40.6 MB |

What the numbers say:
- NEXUS is faster than Rust on `graph`, `alloc`, and `hashmap`, 9% slower on `sort`, and 29% slower on `parse`. From one run to the next a number moves by 2 to 3%. Against Go it is faster on every program but `alloc`.
- `graph` is the test of handles, the third part of the thesis. NEXUS reads every node through a checked `Handle`; the Rust program uses an index into a `Vec`, which is checked against the length only. NEXUS takes about 0.9 times as long. The limit in `docs/00-positioning.md` is 10 to 15% slower than Rust, so this program is inside the limit on this machine. On Linux x86-64 it depends on the processor; see below. It is one program: it does not settle the question.
- `hashmap` was the largest gap, 1.71 times Rust, when the map of `examples/json/map.nx` kept a separate list for every bucket. The map is now one flat table of slots beside the list of entries, and the program takes 26 ms where it took 58, with 24 MB where it had 39. Nothing in the compiler changed for this. The comparison favours NEXUS in one way: the keys are numbers, the built-in `hash` of a number is the number, and Rust's `HashMap` runs SipHash on every key to resist chosen keys. A map with keys of text was not measured.
- NEXUS uses about the same memory as Rust on `parse`, `sort`, and `alloc`, and 1.7 times as much on `graph`, where every value in an arena has an 8-byte header and the program also keeps a list of handles. An executable is 55 to 75 KB, against 480 KB for Rust and 2.4 MB for Go.
- NEXUS stops the program on integer overflow and Rust in release mode does not, so the NEXUS programs do more checking. That is the whole gap on `parse`, and it was measured: the building of the text takes 19 ms in NEXUS and 22 ms in Rust, and the loop that reads it, `value = value * 10 + digit` for every byte, takes 1.7 times as long as in Rust. With the overflow checks taken out of the generated code by hand the loop is as fast as Rust's; with the check of the index taken out instead it gains 4%. A language that keeps the checks pays this in a loop that does nothing but arithmetic. The compiler now tests a product with a constant against a range, one comparison where the general test is a second multiply, which makes this loop 3% faster.

What changed between the two measurements:
- reaching a list element, an arena value, or a byte of a string, and the common case of `list_push`, `list_pop`, and `string_push`, are written in LLVM IR and placed inline, with the same checks as before. They were calls into the C runtime;
- the generated code is built with `clang -O2` instead of `-O1`;
- `string_push_int` writes the digits itself instead of calling `snprintf`;
- the map of the `hashmap` program is one flat table, as described above. The other numbers are from the same run and differ from the earlier ones by what one run differs from the next.

How it was measured:
- Machine: Apple M4 Max, macOS 27.3.1. NEXUS with Apple clang 21.0.0 and `-O2`; rustc 1.101.0 with `-C opt-level=3`; Go 1.27.4.
- The three programs of a benchmark use the same algorithm and must print the same text, or the run fails. The time includes starting the process.
- `hashmap` is not like for like, as described above: the three maps hash a number in three ways, and Go uses its built-in `map`. In `graph`, Go uses pointers and a garbage collector.
- These are five small programs on one machine. They do not show how a server or a large program behaves.
- On Linux x86-64 the programs were measured once, on a shared machine of CI (AMD EPYC 9V74, clang 21): against Rust, NEXUS took 1.01 times as long on `parse`, 1.04 on `sort`, 0.88 on `hashmap`, 0.65 on `alloc`, and **1.41 on `graph`**, which is outside the limit. The main cause was where the memory of an arena starts: half of the values lay across two lines of the cache. That is fixed, and `graph` is at 1.10 on that machine and 1.31 on another kind (AMD EPYC 9V45), where half of the gap is the setup of the program, which touches more memory than Rust's. The results of the first run are in `benchmarks/results/linux-x86-64`; how the cause was found, and what is left, is in `docs/20-v0.1-scope.md`. Since then the compiler tells the optimizer that a write to a number never changes the length of a list or the generation of a slot, which takes away a second check of the same handle: `graph` gained 2 to 4% on three x86-64 machines (1.08 on the EPYC 9V74) and lost about 10% on Apple Silicon, to 0.97 times Rust. That loss is in the first milliseconds of the walk only; after them the two loops take the same, so a longer run does not show it.

The sources are in `benchmarks/nexus`, `benchmarks/rust`, and `benchmarks/go`. Every run is in `benchmarks/results/raw.csv`, with build times and executable sizes in `benchmarks/results/summary.md` and the versions in `benchmarks/results/environment.txt`. To repeat the measurement, with `cargo`, `rustc`, `go`, and `clang` installed:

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
- `docs/20-v0.1-scope.md` — the first three milestones and their exit criteria
- `docs/21-competitive-assessment.md` — how NEXUS can and cannot compete with existing languages
- `NEXUS-CONSOLIDATED.md` — all documents in one file, generated by `scripts/build-consolidated.sh`
- `compiler/` — the bootstrap compiler (Rust)
- `examples/` — sample programs (`.nx`)
- `tests/` — programs that must run correctly (`run/`) and programs that must be rejected (`errors/`)
- `diagrams/` — architecture diagrams in PNG and SVG, generated by `diagrams/generate.py`
- `assets/` — the pictures of this page, generated by `assets/generate.py`

## Recommended reading order

1. Positioning, then v0.1 scope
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

The architecture documents are a proposal. Implementation has started: the v0.1 milestone in `docs/20-v0.1-scope.md` is complete, and v0.2 meets its exit criteria: owned strings, moves, automatic destruction, borrows without lifetime annotations, generics, lists, `Option` and `Result` with `?`, modules, and a JSON parser and a hash map written in NEXUS itself. v0.3 has started with arenas and checked handles, which make graphs and linked structures safe without stored borrows (`examples/graph.nx`), and with `Shared<T>`, a reference-counted value that is copied only when one of several owners writes to it (`examples/shared.nx`), traits with static dispatch (`examples/traits.nx`), and a C FFI: functions of the C library, other libraries, and C files of the program are called from `unsafe` blocks, checked against their headers, with structs by value and with NEXUS functions that C calls back (`examples/ffi.nx`). On top of that there is a small HTTP/1.1 server with a thread for every connection, written in NEXUS with `unsafe` only where it meets C (`examples/http`). Writing it showed four gaps, which are closed: constants, a borrow kept in a `let`, a part of a string borrowed without a copy (`&text[a..b]`), and functions as values. A function can also return a borrow of what a borrowed parameter refers to (`fn name_of(user: &User) -> &String`), still without a lifetime in the source: the caller treats the result as a borrow of every borrowed argument. A lookup that may find nothing returns `Option<&T>`, which the caller takes apart where the call stands, and a function can be given state of its own with `bind(state, function)`, which the server uses for its handler. The thesis in `docs/00-positioning.md` is not tested until v0.3 is done. The four questions that block v0.1 have proposed answers in `docs/19-open-questions.md`; the remaining open questions are resolved through ADRs as each milestone needs them.

## About this package

**Document set:** NEXUS-LANG-001  
**Version:** 0.3 — Architecture Proposal with positioning and v0.1 scope  
**Status:** Draft for engineering review  
**Working name:** NEXUS (name availability and trademark status not yet checked)
