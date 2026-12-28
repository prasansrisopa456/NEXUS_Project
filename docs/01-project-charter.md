# 01 — Project Charter

> This document is the aim. Of section 5 there is not yet a published specification, a debugger, a formatter, a linter, a profiler, or a compatibility policy; of section 6 there is no Windows, and Linux AArch64 has been tried in Docker and is not in CI. What is built and what comes next is in `24-production-plan.md`, "Where it stands".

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

These are long-term directions, not 1.0 commitments. The 1.0 scope is the core language, compiler, runtime, standard library, and server-side use. GPU, game, distributed, and embedded support are post-1.0 and start only after the thesis in `00-positioning.md` has been validated through the milestones in `20-v0.1-scope.md`.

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

Recommended targets for 1.0 (v0.1 starts with one platform; see `20-v0.1-scope.md`):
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
- Optional profiles: Server and System for 1.0; AI, Game, Distributed, and Embedded post-1.0

A profile is a build configuration and dependency selection, not a different language dialect.
