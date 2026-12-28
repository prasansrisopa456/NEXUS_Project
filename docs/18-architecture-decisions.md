# 18 — Architecture Decision Records (Initial Register)

These are decision topics, not final decisions. Each must be resolved through an ADR with alternatives, evidence, and consequences.

Where the compiler has already taken a direction: ADR-001 as proposed; ADR-002 decided; ADR-003 threads owned by a group, without actors (`25-concurrency-threads.md`; what a failure does is in `26-failure-isolation.md`); ADR-004 one level, NIR; ADR-005 LLVM; ADR-009 sums in `nexus.sum`, without signing; ADR-011 Rust. ADR-012 is not confirmed by the owner.

## ADR-001: Memory model
Options: borrow/affine model, region-first model, hybrid ownership and managed heap. Evaluate usability, soundness, compile time, runtime overhead, and async interaction.

**Proposed direction:** unique ownership, second-class borrows, and regions with checked handles; reference counting as a library; no tracing collector. To be validated by v0.2–v0.3.

## ADR-002: Type system
Options: nominal types with traits, structural interfaces, or a constrained hybrid. Define generics, variance, dynamic dispatch, and compile-time evaluation.

**Decided (2026-12-26, project owner):** nominal traits with explicit `impl`. A type implements a trait only where an `impl Trait for Type` says so, and a type parameter names the traits it needs, as in `fn show_all<T: Show>(...)`. Dispatch is static: the compiler makes one copy of a generic function for each type it is used with. Dynamic dispatch is a later, separate step, to be added if the v0.3 HTTP server needs it. It did not, and neither did the database interface (`24-production-plan.md`). Variance and compile-time evaluation remain open.

## ADR-003: Concurrency model
Options: structured tasks plus actors, actor-first, or task-only core with actor library. Define cancellation, failure, and scheduling semantics.

## ADR-004: IR design
Define number of IR levels, ownership representation, effects, task operations, debug information, and verification invariants.

## ADR-005: Backend strategy
Bootstrap with LLVM or another established backend; decide when a direct backend is justified.

**Proposed direction:** LLVM only, through 1.0.

## ADR-006: Runtime linkage
Choose static/minimal runtime, optional full runtime, and ABI boundaries.

## ADR-007: GPU strategy
Post-1.0. Choose portable abstraction, native backends, shader language, and kernel compilation pipeline.

## ADR-008: Game architecture
Post-1.0. Choose ECS storage model, render graph design, asset format strategy, and physics/audio integration policy.

## ADR-009: Package trust
Choose registry signing, provenance, sandboxing, dependency resolution, and offline behavior.

## ADR-010: ABI and compatibility
Define when ABI stability is promised and how language editions and standard-library compatibility work.

## ADR-011: Implementation language
Choose the language the bootstrap compiler is written in and whether self-hosting is a goal.

**Proposed direction:** Rust; self-hosting is not a 1.0 goal.

## ADR-012: Positioning
Confirm the target user and thesis in `00-positioning.md`. This decision precedes all others.
