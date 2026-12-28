# 00 — Positioning (Proposed)

**Status:** proposed thesis. The project owner has not yet confirmed or replaced it. Every other document depends on this one. The mechanism of section 3 is built (the compiler, and tasks on threads in `std/task`) and was checked against section 6 at the end of v0.3 (`22-v0.3-evaluation.md`); what is built today is in `24-production-plan.md`, "Where it stands".

## 1. The question this document answers

Why would a developer choose NEXUS instead of Rust, Go, Zig, Swift, or Mojo? If this question has no specific answer, the project should stay a learning exercise and not be scoped as a production language.

## 2. Target user

Backend and infrastructure developers who want native performance and memory safety, and who find Rust's lifetime annotations too costly for everyday service code and Go's garbage collector and data-race exposure too weak a guarantee.

Game, GPU, distributed, and embedded developers are not target users for 1.0.

## 3. Thesis

**Memory safety and data-race freedom without lifetime annotations and without a tracing garbage collector.**

The proposed mechanism has three parts:

1. **Unique ownership with moves** for values that own resources.
2. **Second-class borrows:** a borrow can be passed down into a call, but cannot be stored in a struct field, returned beyond its source, or held across a suspension point. This removes the need for lifetime parameters in source code.
3. **Regions and handles** for graph-shaped or long-lived shared data: objects live in an arena and are referred to by checked handles, not references. Reference-counted sharing is available as a type, `Shared<T>`, built into the compiler for now.

Structured concurrency is the second half of the thesis: tasks own their data or receive it by move, so the borrow rules stay simple in concurrent code.

## 4. What NEXUS gives up

- Some zero-cost patterns that Rust expresses with stored references; these need a handle, a copy, or `unsafe`.
- A stable ABI, a second backend, and domain runtimes before 1.0.
- Syntax novelty. The surface syntax is deliberately close to Rust; the difference is in the memory and concurrency model.

## 5. Relationship to existing languages

NEXUS borrows deliberately: ownership from Rust, lightweight tasks from Go, actors and supervision from Erlang/Elixir, second-class references from research languages such as Hylo. The contribution is the combination and the restriction that makes it annotation-free, not any single feature.

## 6. Kill criteria

Stop or re-scope the project if, at the end of the v0.3 milestone (see `20-v0.1-scope.md`):

- the second-class borrow rule rejects common service code (parsers, request handlers, collections, iterators) without a clear, teachable rewrite;
- handle-based regions cost more than about 10–15% throughput against equivalent Rust on the benchmark set in `15-testing-and-benchmarks.md`;
- the rules cannot be explained to a Go developer in a short tutorial.

## 7. Decisions the owner must confirm

- Is the thesis in section 3 the one to pursue, or is there a different one?
- Is the goal a production language, a research vehicle, or a learning project? The roadmap in `16-roadmap-and-team.md` assumes the first only after v0.3 succeeds.
