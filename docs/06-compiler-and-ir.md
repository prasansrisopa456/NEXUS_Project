# 06 — Compiler and Intermediate Representation

> This document is the proposal. Built: the pipeline of section 2 without effect checking, without optimization passes of its own, and without debug metadata; one level of IR (NIR); and LLVM as the backend. The as-built account is `20-v0.1-scope.md`. What is built and what comes next is in `24-production-plan.md`, "Where it stands".

## 1. Compiler ownership

NEXUS owns its lexer, parser, semantic analysis, type checker, safety analysis, IR, and optimization policy. A backend such as LLVM may be used to emit machine code, but it does not define NEXUS language semantics.

## 2. Pipeline

1. source loading and module graph;
2. lexing;
3. parsing to AST;
4. name and visibility resolution;
5. type and effect checking;
6. lowering to typed NEXUS IR;
7. ownership and safety analysis on the IR (built: `own.rs` for moves, `borrow.rs` for the borrows that a call returns; see ADR-004);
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

The v0.1 compiler implements the first level of this design as NIR: each function is a control-flow graph of basic blocks over typed locals, expressions are flattened into assignments to places, and a verifier checks every function before code generation. `nexus emit-ir` prints it. Since v0.2 it also represents ownership: a value that owns memory is used with `move`, and `drop` marks where one ends. Tasks and effects are not represented; a task is a call into the library.

## 4. Optimization

Planned passes (v0.1–v0.3 rely on the LLVM optimizer; NEXUS-level passes are added when measurements justify them):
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

Start with one reliable native backend. Add targets only when ABI, debugging, runtime, and CI are ready. LLVM is a practical bootstrap backend; a direct backend is a later strategic option, not a prerequisite for a useful language. The bootstrap compiler is written in Rust (ADR-011).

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
