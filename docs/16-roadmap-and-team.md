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

### Phase 6 — Server profile
Deliverables: HTTP, async I/O integration, observability, maintained sample services.

### Phase 7 — Production hardening and 1.0
Deliverables: security review, compatibility policy, release candidate, 1.0.

### Post-1.0 directions
Not scheduled: GPU and SIMD prototype, 2D then 3D game runtime, remote messaging and cluster support, embedded targets.

Phases 0–3 correspond to the v0.1–v0.3 milestones. A go/no-go decision is made after Phase 3, before runtime and concurrency work begins.

As it went: Phases 0 to 3 are done and evaluated in `22-v0.3-evaluation.md`. The project owner ordered the concurrency work to start with that decision still open. Of Phases 4 to 6, threads, channels, the standard library, packages, a test runner, documentation, HTTP/1.1, and sample services are built; a scheduler, a formatter, and a language server are not, and of observability there is a log. `24-production-plan.md` has the order of the rest.

## 2. Indicative schedule

Phases 0–3 are covered in detail by the v0.1–v0.3 milestones in `20-v0.1-scope.md`: roughly 9–12 months for one experienced developer. The decision to continue is made there, against the kill criteria in `00-positioning.md`.

A production-oriented 1.0 limited to the core language, runtime, standard library, tooling, and server profile is a multi-year effort: plan for 3–5 years with a small experienced team. For reference, Go took about five years from first design to 1.0 with a funded team, and Rust took about nine. A solo developer should treat v0.3 as the goal and 1.0 as contingent on attracting contributors.

GPU, game, and distributed work is not included in these figures. A complete competitive game engine is a separate multi-year effort.

## 3. Suggested team roles

- language architect;
- compiler/IR engineers;
- type-system and static-analysis engineer;
- runtime/concurrency engineers;
- standard-library/platform engineer;
- GPU/graphics engineer (post-1.0);
- developer-tools engineer;
- QA/fuzzing/security engineer;
- technical writer and release engineer.

One person may cover multiple roles in an early prototype, but review responsibilities should remain explicit.

## 4. Risk management

Highest risks:
- second-class borrows proving too restrictive for common code (see the kill criteria in `00-positioning.md`);
- memory model complexity;
- interaction between ownership and async tasks;
- compiler correctness;
- runtime portability;
- GPU abstraction leakage;
- scope expansion into a full game engine;
- insufficient ecosystem adoption.

Mitigation: small milestones, executable prototypes, formal invariants, ADRs, external review, and hard release gates.
