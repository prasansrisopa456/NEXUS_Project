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
