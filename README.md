# NEXUS Programming Language
## Project Documentation Package

**Document set:** NEXUS-LANG-001  
**Version:** 0.2 — Consolidated Architecture Proposal  
**Status:** Draft for engineering review  
**Working name:** NEXUS (name availability and trademark status not yet checked)

> This package is a design proposal, not a completed implementation or a claim of measured performance. Architectural choices marked *proposed* must be validated through prototypes, benchmarks, security review, and ADRs.

## Vision

NEXUS is a new general-purpose programming language with an independently specified language semantics, intermediate representation, memory model, execution model, and runtime architecture. Its design goals are approachable syntax, strong safety guarantees, predictable resource behavior, efficient native execution, structured concurrency, and support for systems, AI infrastructure, distributed services, and games.

NEXUS is not intended to be a syntactic merger of Go, Rust, and Elixir. Those languages are reference points for evaluating design trade-offs only.

## Package contents

- `docs/01-project-charter.md` — vision, scope, success criteria
- `docs/02-language-specification.md` — syntax and semantic proposal
- `docs/03-type-system.md` — types, generics, inference, effects
- `docs/04-memory-safety.md` — ownership, regions, managed memory
- `docs/05-concurrency.md` — tasks, actors, structured concurrency
- `docs/06-compiler-and-ir.md` — frontend, custom IR, optimization, backends
- `docs/07-runtime.md` — runtime components and execution profiles
- `docs/08-distributed-systems.md` — remote actors, reliability, protocols
- `docs/09-gpu-and-simd.md` — GPU, SIMD, compute model
- `docs/10-game-development.md` — game runtime, ECS, graphics, audio, physics
- `docs/11-standard-library.md` — standard library scope
- `docs/12-toolchain-and-ecosystem.md` — CLI, packages, IDE, debugging
- `docs/13-ffi-and-platforms.md` — native interoperability and targets
- `docs/14-security-and-reliability.md` — safety boundaries and threat model
- `docs/15-testing-and-benchmarks.md` — validation strategy
- `docs/16-roadmap-and-team.md` — staged delivery plan
- `docs/17-repository-and-tdd.md` — repository layout and development workflow
- `docs/18-architecture-decisions.md` — initial ADR register
- `docs/19-open-questions.md` — decisions to resolve before implementation
- `diagrams/` — architecture diagrams in PNG and SVG

## Recommended reading order

1. Project charter
2. Language specification
3. Type system and memory safety
4. Compiler and IR
5. Concurrency and runtime
6. GPU and game development
7. Security, testing, roadmap, and ADRs

## Key design rule

Keep the language core small and stable. Put domain-specific capabilities—game development, GPU computing, distributed services, and AI—in layered modules and runtimes. A server executable should not carry a game renderer; a small embedded executable should not carry a distributed scheduler unless requested.

## Current maturity

This is an initial architecture baseline. Before implementation, the team must resolve the open questions in `docs/19-open-questions.md` and convert decisions into versioned specifications and ADRs.
