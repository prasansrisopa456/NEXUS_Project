# NEXUS — Consolidated Project Documentation



---


# 01 — Project Charter

## 1. Purpose

Develop a new programming language and toolchain for modern software systems. NEXUS should make common programming tasks straightforward while exposing advanced control when performance, safety, or hardware access requires it.

## 2. Product vision

**One language, multiple computing models.** A single language should support:
- backend services and APIs;
- systems software and database components;
- concurrent and distributed applications;
- AI infrastructure and GPU compute;
- 2D/3D games and game-engine development;
- embedded and resource-constrained applications, subject to target support.

## 3. Non-goals for the first release

- Replacing every existing language or ecosystem.
- Shipping a complete AAA game engine with NEXUS 1.0.
- Guaranteeing Rust-equivalent performance before measurement.
- Implementing every GPU vendor backend in the first prototype.
- Providing transparent distributed transactions by default.
- Making unsafe native interoperability magically memory-safe.

## 4. Design principles

1. **Semantics before syntax:** define what programs mean before polishing surface syntax.
2. **Safety by construction:** safe code should have explicit, testable guarantees.
3. **Predictable resources:** allocation, task lifetime, and I/O should be observable.
4. **Structured concurrency:** child tasks have explicit ownership and lifecycle.
5. **Native-first, portable by layers:** native compilation is a primary target; portability is designed into the backend and runtime.
6. **Small core, rich modules:** game, GPU, network, and distributed capabilities are layered.
7. **Interoperability:** practical adoption requires C ABI and platform integration.
8. **Evidence-based performance:** benchmark claims require reproducible tests.

## 5. Success criteria

A useful 1.0 is not defined by a marketing speed claim. It is defined by:
- a published language specification;
- a deterministic and reproducible compiler toolchain;
- native executables on the initial supported platforms;
- sound type checking for the documented safe subset;
- documented memory and concurrency guarantees;
- a usable standard library and package manager;
- debugger, formatter, linter, profiler, and test runner;
- stable FFI boundary;
- benchmark suite and compatibility policy;
- real sample applications maintained in CI.

## 6. Initial target platforms

Recommended first targets:
- Linux x86-64;
- Linux AArch64;
- macOS Apple Silicon;
- Windows x86-64.

Additional targets—Android, iOS, WebAssembly, embedded MCUs, consoles—require separate ABI, sandbox, and platform engineering work.

## 7. Product layers

- NEXUS Core Language
- NEXUS Compiler
- NEXUS Runtime
- Standard Library
- Developer Toolchain
- Optional profiles: Server, System, AI, Game, Distributed, Embedded

A profile is a build configuration and dependency selection, not a different language dialect.



---


# 02 — Language Specification (Initial Proposal)

## 1. Status

This is a provisional specification outline. The grammar, evaluation order, integer overflow behavior, module rules, and ABI must be formally specified before 0.1 is declared stable.

## 2. Surface-language goals

- readable declarations and control flow;
- static types with local type inference;
- explicit mutability;
- expression-oriented constructs where they improve clarity;
- consistent error propagation;
- no hidden unbounded task creation;
- explicit unsafe and foreign boundaries.

## 3. Illustrative syntax

```nexus
fn main() {
    let message = "Hello, NEXUS"
    print(message)
}

fn add(a: i32, b: i32) -> i32 {
    a + b
}

struct Player {
    id: u64,
    name: String,
    health: f32,
}

enum LoadResult<T> {
    Ready(T),
    Failed(Error),
}
```

These examples are illustrative only. Final punctuation, block rules, mutability, and return semantics are open specification items.

## 4. Mutability

Prefer immutable bindings by default:

```nexus
let title = "World"
let mut score: i32 = 0
score += 1
```

Mutation should be visible in source. The compiler must define whether interior mutability exists and which synchronization primitive protects it.

## 5. Functions and modules

Functions are first-class values. Modules define visibility and dependency boundaries. Imports should be explicit and deterministic. Cyclic module dependencies should either be prohibited or given precise initialization semantics.

## 6. Control flow

Required constructs:
- `if` / `else`;
- `loop`, `while`, `for`;
- `break` / `continue`;
- `match` with exhaustive pattern checking;
- `return`;
- `defer` or an equivalent deterministic cleanup construct, subject to semantic review.

## 7. Error handling

Use typed results rather than unchecked exceptions as the default:

```nexus
fn read_config(path: Path) -> Result<Config, IoError> {
    let bytes = fs.read(path)?
    parse_config(bytes)
}
```

The `?` operator is illustrative. The specification must define error conversion, cleanup, cancellation, and panic behavior.

## 8. Unsafe code

Unsafe operations must be lexically visible and isolated:

```nexus
unsafe {
    // Explicit low-level operation.
}
```

Safe code must not be able to trigger undefined behavior through operations that the language claims to validate. FFI and raw-pointer operations require explicit contracts.

## 9. Compatibility

The language needs:
- semantic versioning for compiler and standard library;
- edition or language-version policy;
- stable ABI policy only after ABI design matures;
- migration tools for breaking changes;
- reproducible package lockfiles.



---


# 03 — Type System

## 1. Goals

Provide compile-time guarantees without requiring excessive annotations. The type system should be expressive enough for systems and game programming, while diagnostics remain understandable.

## 2. Core types

- fixed-width integers: `i8`…`i128`, `u8`…`u128`;
- floating point: `f16` where supported, `f32`, `f64`;
- `bool`, `char`, `String`;
- tuples and arrays;
- slices and spans;
- structs and enums;
- function and closure types;
- `Option<T>` and `Result<T, E>`;
- references and ownership-qualified handles;
- task, actor, and GPU resource handles in their respective modules.

Avoid an ambiguous platform-sized integer in public interfaces unless its width is explicit in the target ABI.

## 3. Static typing and inference

Use static typing. Infer local types when the expression is unambiguous. Require annotations at public API boundaries where inference would make interfaces unstable or unclear.

## 4. Generics

Generics should support monomorphization for performance-sensitive code, with optional type erasure or dynamic dispatch where code size matters. The design must specify:
- trait/interface constraints;
- associated types;
- specialization policy (prefer no unstable specialization initially);
- generic ABI behavior;
- compile-time evaluation limits.

## 5. Traits and interfaces

Use a coherent abstraction model for shared behavior. Decide whether traits are nominal, structural, or a carefully bounded combination. Dynamic dispatch should be explicit or inferable only under well-defined rules.

## 6. Algebraic data types

Enums with payloads and exhaustive pattern matching should be core features. Exhaustiveness checking is especially valuable for error handling and game-state logic.

## 7. Effect system

Proposed effect annotations describe externally observable capabilities, such as:
- `IO`;
- `Network`;
- `GPU`;
- `Spawn`;
- `Unsafe`;
- `Clock`;
- `Random`.

Effects should be inferred locally where safe, while public API boundaries can declare constraints. Do not turn effects into an overly complex annotation burden.

## 8. Type-system soundness

Before 1.0, document:
- subtyping and variance;
- aliasing rules;
- closure capture rules;
- generic soundness;
- initialization and drop semantics;
- FFI escape hatches;
- interaction between effects, async tasks, and cancellation.



---


# 04 — Memory Architecture and Safety

## 1. Design objective

Make safe memory management the default without forcing every developer to manually express lifetimes. Do not promise that one mechanism is optimal for all allocation patterns.

## 2. Proposed memory regions

1. **Stack/local:** short-lived values with statically known lifetime.
2. **Region/arena:** groups of objects sharing a lifetime; useful for request scopes, frames, and temporary graphs.
3. **Unique ownership:** one logical owner controls destruction.
4. **Shared immutable:** freely shareable immutable data.
5. **Shared mutable:** accessible only through synchronization or a verified exclusive-access protocol.
6. **Managed heap:** optional tracing or reference-counted facilities for graph-shaped or dynamically shared data.

## 3. Ownership inference

The compiler may infer moves, borrows, and destruction when the result is unambiguous. When it cannot prove safety, it must:
- produce a diagnostic explaining the conflict;
- suggest a safe restructuring;
- allow explicit annotations or APIs;
- never silently weaken safe guarantees.

## 4. Aliasing rule

The core invariant should be equivalent to: multiple readers may coexist, or one writer may have exclusive access, but conflicting access cannot occur without synchronization.

The precise model—affine types, borrow checking, region constraints, or a hybrid—must be selected by prototype and formal review.

## 5. Destruction and cleanup

Specify deterministic destruction for owned resources. Cleanup must run correctly on normal return and error propagation. Cancellation behavior must be defined; destructors should not block indefinitely or perform arbitrary asynchronous work.

## 6. Garbage collection decision

Do not add a mandatory global garbage collector to the core. Evaluate optional managed heaps for selected use cases. Measure pause time, throughput, fragmentation, memory overhead, and implementation complexity.

## 7. Game-specific allocation

Provide frame and level/scene arenas as libraries or runtime facilities:
- frame arena: reset after a frame or job scope;
- scene arena: release when a scene unloads;
- asset lifetime: explicit reference/resource handles;
- GPU allocations: separate resource ownership and synchronization model.

## 8. Required validation

- use-after-free tests;
- double-free tests;
- aliasing and mutation tests;
- destructor ordering tests;
- cancellation cleanup tests;
- FFI boundary tests;
- fuzzing of compiler and runtime memory operations.



---


# 05 — Concurrency and Parallel Execution

## 1. Model

NEXUS should provide a unified task model with multiple execution strategies:
- structured asynchronous tasks for I/O;
- parallel jobs for CPU-bound work;
- actors or isolated state owners for message-driven systems;
- explicit OS threads for specialized integration.

These are complementary tools, not interchangeable abstractions.

## 2. Structured concurrency

Every spawned task belongs to a scope, supervisor, or explicitly detached lifecycle. Unbounded detached tasks should be discouraged. Scope exit must define whether children are joined, cancelled, or transferred to an owner.

## 3. Illustrative syntax

```nexus
fn fetch_all(urls: List<Url>) -> Result<List<Bytes>, Error> {
    task_scope |scope| {
        let tasks = urls.map(|url| scope.spawn(async {
            http.get(url).await?
        }))
        tasks.join_all()
    }
}
```

The final syntax and cancellation semantics are open.

## 4. Scheduler

Proposed scheduler components:
- worker-local queues;
- work stealing;
- I/O completion integration;
- task priorities with starvation prevention;
- cancellation propagation;
- bounded queues and backpressure;
- optional CPU affinity;
- metrics for queue depth and task latency.

## 5. Actors

Actors own state and communicate through messages. Local actor messages may use optimized in-process representations; remote messages require serialization and protocol versioning. Actor mailboxes need configurable bounds and backpressure.

## 6. Data-race prevention

Safe shared mutable state must be protected by:
- ownership transfer;
- message passing;
- locks;
- atomics with specified memory ordering;
- verified disjoint data access.

## 7. Failure model

Specify panic isolation, task failure propagation, supervisor restart policies, retry limits, timeout behavior, and shutdown ordering. Automatic restart must not duplicate non-idempotent side effects.

## 8. Determinism

Do not promise deterministic task scheduling. Provide deterministic testing facilities where possible, including virtual clocks, seeded randomness, and controlled task schedulers.



---


# 06 — Compiler and Intermediate Representation

## 1. Compiler ownership

NEXUS owns its lexer, parser, semantic analysis, type checker, safety analysis, IR, and optimization policy. A backend such as LLVM may be used to emit machine code, but it does not define NEXUS language semantics.

## 2. Pipeline

1. source loading and module graph;
2. lexing;
3. parsing to AST;
4. name and visibility resolution;
5. type and effect checking;
6. ownership and safety analysis;
7. lowering to typed NEXUS IR;
8. optimization passes;
9. lowering to target/backend IR;
10. code generation, linking, and debug metadata.

## 3. NEXUS IR requirements

The custom IR should represent:
- typed values and control flow;
- explicit memory operations and ownership transfers;
- function calls and closures;
- task creation, await, cancellation, and joins;
- actor send/receive operations;
- effect and capability information;
- source locations and debug scopes;
- target-independent operations.

Do not encode every high-level concept permanently into one monolithic IR. Use well-defined lowering stages and verifiable IR invariants.

## 4. Optimization

Initial passes:
- constant folding;
- dead-code elimination;
- common subexpression elimination;
- inlining with size controls;
- escape and allocation analysis;
- loop transformations;
- bounds-check elimination when proven safe;
- vectorization;
- link-time optimization;
- profile-guided optimization.

## 5. Backends

Start with one reliable native backend. Add targets only when ABI, debugging, runtime, and CI are ready. LLVM is a practical bootstrap backend; a direct backend is a later strategic option, not a prerequisite for a useful language.

## 6. Compiler quality

Required:
- deterministic builds;
- incremental compilation;
- readable diagnostics;
- source maps/debug info;
- compiler crash minimization;
- IR verifier;
- fuzz testing;
- compile-time resource limits;
- clear separation between compiler bugs and undefined/unsafe user behavior.



---


# 07 — Runtime Architecture and Profiles

## 1. Runtime philosophy

Keep the minimal runtime small. Optional subsystems should be linked only when required. The compiler and runtime must agree on object layout, calling convention, task ABI, error propagation, and unwind/cleanup rules.

## 2. Components

- allocator and memory-region services;
- task scheduler;
- async I/O reactor;
- synchronization primitives;
- actor runtime;
- panic and error reporting;
- stack/unwind support;
- TLS and thread integration;
- profiling and tracing hooks;
- optional distributed transport.

## 3. Execution profiles

Profiles are build configurations, not separate language dialects.

| Profile | Typical components |
|---|---|
| Server | async I/O, HTTP, database clients, observability |
| System | minimal runtime, FFI, atomics, OS interfaces |
| AI | tensor and GPU libraries, data pipeline |
| Game | frame scheduler, ECS, rendering, audio, input |
| Distributed | actors, transport, discovery, tracing |
| Embedded | constrained allocator, no_std-like subset, hardware HAL |

## 4. Runtime modes

- **Minimal:** basic allocation, error handling, and platform support.
- **Concurrent:** task scheduler and async I/O.
- **Full:** actors, supervision, diagnostics, and optional distributed services.
- **Game:** frame clock, job system, asset and GPU resource services.

## 5. Observability

Runtime metrics should include allocation counts, live bytes, task count, queue depth, scheduler latency, I/O wait, actor mailbox depth, and optional GPU metrics. Metrics must be low-overhead and configurable.



---


# 08 — Distributed Systems

## 1. Scope

Distributed features are optional runtime and library capabilities. A local actor and a remote actor must not be assumed to have identical failure or delivery guarantees.

## 2. Core capabilities

- node identity and membership;
- authenticated connections;
- service and actor discovery;
- versioned message schemas;
- routing and backpressure;
- health checks and failure detection;
- retries with bounded policies;
- tracing and correlation IDs;
- graceful rolling shutdown.

## 3. Delivery semantics

Document at-most-once, at-least-once, and application-level effectively-once patterns. Exactly-once side effects cannot be promised by a transport alone. Idempotency keys and durable state are application concerns.

## 4. Security

Use authenticated, encrypted transport by default. Define trust boundaries, node authorization, key rotation, replay protection, and resource quotas.

## 5. Partition behavior

Specify behavior during network partitions. Avoid implying that remote actors are reliable local objects. APIs should expose timeouts and remote errors.

## 6. Initial implementation

Start with a transport abstraction and a single supported encrypted transport. Add cluster membership and remote actor support only after local actors, serialization, and supervision are stable.



---


# 09 — GPU and SIMD Architecture

## 1. Goals

Support high-throughput numeric and parallel workloads without making GPU-specific complexity part of the basic language syntax.

## 2. CPU SIMD

Provide portable vector types and operations with:
- target-feature detection;
- scalar fallback;
- alignment rules;
- safe load/store APIs;
- explicit unsafe intrinsics where needed;
- reproducible floating-point mode options.

## 3. GPU model

Separate host code from device kernels. GPU buffers, textures, command queues, and synchronization fences have resource lifetimes distinct from ordinary CPU objects.

Illustrative API:

```nexus
let device = gpu.default_device()?
let input = device.buffer(data)?
let output = device.buffer::<f32>(count)?

device.dispatch(kernel, groups: [128, 1, 1], bindings: {
    input: input,
    output: output,
})?
```

This is a conceptual API, not final syntax.

## 4. Backend strategy

Use a portable abstraction for common operations, with vendor/native backends where necessary. Evaluate Vulkan compute, Metal, Direct3D 12, and WebGPU according to target needs. CUDA-specific integration may be offered as an optional ecosystem package; do not make the language core NVIDIA-only.

## 5. Shader and kernel toolchain

Define:
- kernel language subset;
- host/device type compatibility;
- memory address spaces;
- workgroup and synchronization rules;
- shader compilation and caching;
- reflection and binding layouts;
- debug and profiling support.

## 6. AI integration

Tensor operations, inference runtimes, and model formats should initially be libraries and bindings. Native tensor compiler optimizations can be a later project after the GPU and SIMD abstractions are stable.



---


# 10 — Game Development Architecture

## 1. Can NEXUS make games?

Yes, if the language and ecosystem deliberately support game workloads. The language itself does not automatically provide a game engine. NEXUS needs a game runtime, graphics abstraction, asset pipeline, editor tooling, and platform integrations.

## 2. Target progression

1. 2D games and tools;
2. 3D rendering and simulation;
3. multiplayer client/server games;
4. full engine and editor ecosystem.

Do not make a complete AAA engine a prerequisite for NEXUS 1.0.

## 3. Game runtime modules

- `game.core`: application lifecycle;
- `game.loop`: fixed and variable timestep;
- `game.ecs`: entities, components, systems;
- `game.scene`: scene/world management;
- `game.render`: render graph and render passes;
- `game.gpu`: GPU resources and command submission;
- `game.shader`: shader build pipeline;
- `game.physics`: collision and simulation;
- `game.audio`: spatial audio and mixing;
- `game.input`: keyboard, pointer, touch, controller;
- `game.animation`: skeletal and state-machine animation;
- `game.asset`: import, cache, streaming, hot reload;
- `game.ui`: immediate/retained UI facilities;
- `game.network`: replication and transport;
- `game.debug`: frame capture and profiling.

## 4. Game loop

Use a fixed timestep for deterministic simulation where needed and a variable/render timestep for presentation. Rendering should interpolate between simulation states when appropriate.

```nexus
game "Sample" {
    settings {
        window = [1600, 900]
        target_fps = 60
    }

    fn fixed_update(step: Duration) {
        world.simulate(step)
    }

    fn render(alpha: f32) {
        renderer.draw(world, alpha)
    }
}
```

## 5. ECS design

ECS should be data-oriented and support cache-friendly storage, archetype or sparse-set strategies, system scheduling, and explicit access declarations.

Systems should declare read/write access to component types. The scheduler can parallelize systems only when dependencies prove accesses do not conflict.

## 6. Rendering

Provide a graphics abstraction over Vulkan, Direct3D 12, Metal, and possibly WebGPU. The abstraction must not erase important platform capabilities. Support:
- render graph;
- command buffers;
- resource barriers;
- shader compilation;
- materials and pipelines;
- texture and mesh streaming;
- GPU profiling;
- device-loss handling.

## 7. Physics and audio

Physics and audio can begin as integrations with mature libraries behind stable NEXUS APIs. Reimplementing these engines is not necessary for the first game prototype. Define deterministic simulation requirements and platform-specific audio behavior.

## 8. Multiplayer

Support client prediction, server authority, interpolation, state replication, lag compensation hooks, and versioned network messages. Do not promise cheat prevention from the language alone.

## 9. Editor and hot reload

A serious game workflow needs:
- scene hierarchy and inspector;
- asset browser/importer;
- material and animation tools;
- play-in-editor;
- hot reload for code and assets where safe;
- frame debugger and profiler;
- build/export pipeline.

Hot reload must define which changes can be applied safely. Structural type changes may require restarting a world or process.

## 10. Recommended first game milestone

Build a small 2D sample with input, sprites, audio, collision, asset loading, and packaging. Then build a 3D sample with camera, meshes, materials, lighting, and GPU profiling. Only after those should a full editor be scoped.



---


# 11 — Standard Library

## 1. Standard library policy

Keep the core library stable, portable, and well-tested. Fast-moving or vendor-specific integrations should live in separately versioned packages.

## 2. Proposed modules

- `core`: primitive types, memory, panic, intrinsics;
- `collections`: list, map, set, deque, heap;
- `string`: Unicode and text processing;
- `math`: scalar, vector, matrix, quaternion;
- `time`: clock, duration, timer;
- `io` and `fs`: streams and file system;
- `net`: TCP, UDP, sockets;
- `http`: HTTP client/server;
- `async`: tasks, scopes, cancellation;
- `sync`: locks, atomics, channels;
- `actor`: local actor primitives;
- `crypto`: vetted cryptographic interfaces;
- `encoding`: JSON, binary, text encodings;
- `process`: process and environment APIs;
- `testing`: assertions, fixtures, property tests;
- `reflect`: constrained runtime metadata;
- `gpu`: optional GPU abstraction;
- `game`: optional game runtime modules.

## 3. Security-sensitive modules

Cryptography should use reviewed implementations or bindings to established libraries initially. Do not invent cryptographic algorithms. API design should make secure defaults easy and insecure choices explicit.



---


# 12 — Toolchain and Ecosystem

## 1. CLI

Proposed commands:

```bash
nexus new app
nexus run
nexus build --release
nexus test
nexus fmt
nexus lint
nexus doc
nexus bench
nexus profile
nexus package add example/library
```

## 2. Package manager

Required properties:
- semantic versioning;
- lockfiles;
- checksums and package signatures;
- dependency audit;
- reproducible builds;
- offline cache;
- workspace/monorepo support;
- platform and feature selection;
- supply-chain provenance.

## 3. Developer tools

- Language Server Protocol implementation;
- formatter;
- linter and static analyzer;
- debugger integration;
- profiler and flamegraph export;
- documentation generator;
- test runner;
- benchmark harness;
- package registry;
- migration tool.

## 4. IDE support

Start with editor-neutral LSP and Debug Adapter Protocol support. Provide VS Code support first if resources are limited, but avoid hard-coding language semantics into one editor.

## 5. Build system

Support incremental builds, dependency graph caching, parallel compilation, cross-compilation, build scripts with sandboxing, and reproducible output.



---


# 13 — FFI and Platform Abstraction

## 1. Why FFI matters

A new language cannot recreate every operating-system API, GPU driver, codec, database client, and game middleware. Interoperability is essential for adoption.

## 2. Initial FFI

Prioritize C ABI:
- calling conventions;
- struct layout;
- alignment and padding;
- ownership transfer;
- callbacks;
- error mapping;
- opaque handles;
- thread-safety contracts.

C++ interoperability can be layered through generated bindings or C-compatible wrappers. Do not promise unrestricted C++ ABI compatibility in the first release.

## 3. Safety boundary

Foreign pointers and callbacks are unsafe unless wrapped by a verified safe interface. Document lifetime, aliasing, thread affinity, and error behavior.

## 4. Platform layer

Abstract clocks, threads, files, sockets, memory mapping, dynamic libraries, signals, and GPU surface creation. Keep platform-specific behavior visible where it affects correctness or performance.

## 5. ABI policy

Do not freeze a public stable ABI prematurely. Initially use static linking or versioned runtime interfaces. Define ABI stability only after object layout, generics, exceptions/unwinding, and async task representation are mature.



---


# 14 — Security and Reliability

## 1. Threat model

Consider:
- malicious package dependencies;
- untrusted plugins and scripts;
- unsafe FFI;
- malformed network messages;
- compiler and parser vulnerabilities;
- resource exhaustion;
- supply-chain compromise;
- memory corruption in native libraries.

## 2. Security controls

- safe-by-default language subset;
- explicit unsafe blocks;
- package checksums and signatures;
- dependency audit;
- sandboxed build scripts;
- bounded task and mailbox queues;
- network authentication and encryption;
- parser and serializer limits;
- resource quotas;
- secret-handling guidance;
- reproducible release builds.

## 3. Reliability

- graceful shutdown;
- structured cancellation;
- health checks;
- fault isolation;
- crash diagnostics;
- runtime metrics;
- deterministic tests where possible;
- compatibility and rollback policy.

## 4. Cryptography

Use established, reviewed cryptographic libraries and standards. The language project should not design proprietary encryption algorithms.



---


# 15 — Testing and Benchmark Strategy

## 1. Test layers

- lexer and parser unit tests;
- AST and semantic tests;
- type-system positive and negative tests;
- IR verifier tests;
- optimizer correctness tests;
- codegen conformance tests;
- runtime and memory tests;
- concurrency stress tests;
- FFI integration tests;
- cross-platform CI;
- fuzzing and property-based tests;
- end-to-end sample applications.

## 2. Benchmark languages

Compare with Go, Rust, and Elixir using equivalent algorithms and carefully documented configurations. Include established libraries where relevant and disclose when comparisons are not apples-to-apples.

## 3. Workloads

- CPU arithmetic and branch-heavy work;
- JSON and binary parsing;
- HTTP throughput and latency;
- database client workload;
- file processing;
- task scheduling;
- actor messaging;
- memory allocation and retention;
- game frame time and simulation;
- GPU kernel throughput;
- distributed message delivery.

## 4. Metrics

- compile time;
- executable size;
- throughput;
- p50/p95/p99 latency;
- peak RSS;
- allocations per operation;
- CPU utilization;
- task scheduling overhead;
- frame time and frame-time variance;
- GPU utilization and transfer overhead;
- energy per completed operation where measurable.

## 5. Fairness rules

Pin compiler versions, runtime settings, hardware, operating system, workload size, warm-up, repetitions, and statistical method. Publish source code and raw results. Never use one microbenchmark as proof of general superiority.

## 6. Release gates

A release candidate must pass correctness, memory safety, concurrency, fuzz, platform, and regression suites. Performance regressions need budgets and documented exceptions.



---


# 16 — Roadmap and Team Plan

## 1. Phases

### Phase 0 — Research and design
Deliverables: language charter, semantics decisions, type and memory prototypes, risk register, ADRs.

### Phase 1 — Frontend
Deliverables: lexer, parser, AST, diagnostics, module graph, basic type checker.

### Phase 2 — Core compiler
Deliverables: typed IR, verifier, simple optimizer, first native executable.

### Phase 3 — Safe memory subset
Deliverables: ownership/region analysis prototype, destruction rules, safety tests.

### Phase 4 — Runtime and concurrency
Deliverables: task runtime, structured concurrency, scheduler, async I/O, channels.

### Phase 5 — Standard library and tooling
Deliverables: package manager alpha, formatter, test runner, LSP alpha, docs.

### Phase 6 — Domain profiles
Deliverables: server profile, GPU prototype, 2D game runtime, then 3D prototype.

### Phase 7 — Distributed and production hardening
Deliverables: remote messaging, security review, compatibility policy, release candidate.

## 2. Indicative schedule

A small experienced team may need roughly 18–30 months for a credible production-oriented 1.0, depending heavily on scope and platform count. A solo developer should plan a narrower prototype first and expect a longer schedule. A complete competitive game engine is a separate multi-year effort.

## 3. Suggested team roles

- language architect;
- compiler/IR engineers;
- type-system and static-analysis engineer;
- runtime/concurrency engineers;
- standard-library/platform engineer;
- GPU/graphics engineer (later phase);
- developer-tools engineer;
- QA/fuzzing/security engineer;
- technical writer and release engineer.

One person may cover multiple roles in an early prototype, but review responsibilities should remain explicit.

## 4. Risk management

Highest risks:
- memory model complexity;
- interaction between ownership and async tasks;
- compiler correctness;
- runtime portability;
- GPU abstraction leakage;
- scope expansion into a full game engine;
- insufficient ecosystem adoption.

Mitigation: small milestones, executable prototypes, formal invariants, ADRs, external review, and hard release gates.



---


# 17 — Repository Structure and TDD

## 1. Proposed monorepo

```text
nexus/
  compiler/
    lexer/
    parser/
    ast/
    resolve/
    types/
    effects/
    ownership/
    ir/
    optimizer/
    codegen/
  runtime/
    memory/
    task/
    scheduler/
    sync/
    io/
    actor/
    diagnostics/
  std/
    core/
    collections/
    io/
    net/
    async/
    math/
  profiles/
    server/
    system/
    ai/
    game/
    distributed/
    embedded/
  tools/
    cli/
    fmt/
    lint/
    lsp/
    debugger/
    profiler/
    package/
  tests/
    compiler/
    semantics/
    memory/
    concurrency/
    integration/
    fuzz/
  benchmarks/
  examples/
  docs/
```

## 2. Test-driven development cycle

For every language feature:
1. write a feature proposal and semantic rule;
2. add positive and negative compile tests;
3. define diagnostics;
4. implement parser and semantic support;
5. add IR representation and verifier rules;
6. implement code generation/runtime support;
7. add regression, fuzz, and benchmark coverage;
8. update language reference and migration notes.

## 3. Feature acceptance template

- User problem:
- Proposed syntax:
- Formal semantics:
- Type-system impact:
- Memory-safety impact:
- Concurrency impact:
- IR changes:
- Runtime changes:
- Diagnostics:
- Tests:
- Performance budget:
- Security review:
- Backward-compatibility impact:

## 4. CI gates

Every pull request should run formatting, linting, unit tests, compiler conformance tests, IR verification, runtime tests, and a representative benchmark smoke suite. Nightly CI should run fuzzing, stress tests, and broader platform matrices.



---


# 18 — Architecture Decision Records (Initial Register)

These are decision topics, not final decisions. Each must be resolved through an ADR with alternatives, evidence, and consequences.

## ADR-001: Memory model
Options: borrow/affine model, region-first model, hybrid ownership and managed heap. Evaluate usability, soundness, compile time, runtime overhead, and async interaction.

## ADR-002: Type system
Options: nominal types with traits, structural interfaces, or a constrained hybrid. Define generics, variance, dynamic dispatch, and compile-time evaluation.

## ADR-003: Concurrency model
Options: structured tasks plus actors, actor-first, or task-only core with actor library. Define cancellation, failure, and scheduling semantics.

## ADR-004: IR design
Define number of IR levels, ownership representation, effects, task operations, debug information, and verification invariants.

## ADR-005: Backend strategy
Bootstrap with LLVM or another established backend; decide when a direct backend is justified.

## ADR-006: Runtime linkage
Choose static/minimal runtime, optional full runtime, and ABI boundaries.

## ADR-007: GPU strategy
Choose portable abstraction, native backends, shader language, and kernel compilation pipeline.

## ADR-008: Game architecture
Choose ECS storage model, render graph design, asset format strategy, and physics/audio integration policy.

## ADR-009: Package trust
Choose registry signing, provenance, sandboxing, dependency resolution, and offline behavior.

## ADR-010: ABI and compatibility
Define when ABI stability is promised and how language editions and standard-library compatibility work.



---


# 19 — Open Questions Before Implementation

## Language semantics
1. Is mutation opt-in (`let mut`)?
2. Are integers checked by default, wrapping, or profile-configurable?
3. What is the exact evaluation order?
4. Are exceptions excluded from the core?
5. How are closures and captures represented?
6. How are modules initialized?

## Memory
7. Is the safe core affine/borrow-checked, region-based, or hybrid?
8. Which objects can use managed memory?
9. How do async tasks hold references across suspension?
10. What are destructor and cancellation guarantees?

## Concurrency
11. Are tasks scheduled on a work-stealing pool by default?
12. Are actors core syntax or standard-library abstractions?
13. How are task failures propagated?
14. What mailbox and queue backpressure defaults apply?

## Compiler
15. What are the IR levels and invariants?
16. Which backend is used for the first native release?
17. What is the bootstrap implementation language?
18. What is the cross-compilation strategy?

## GPU and games
19. Which GPU backend is first: Vulkan, Metal, Direct3D 12, or WebGPU?
20. Is shader code written in NEXUS or a dedicated shader subset?
21. Which ECS storage model is selected?
22. Which physics/audio libraries are integrated first?
23. Is the initial game target desktop only?

## Product and governance
24. What license governs the language and standard library?
25. Who approves language changes?
26. What compatibility guarantees are offered?
27. What is the initial supported platform matrix?
28. What is the 1.0 scope boundary?

