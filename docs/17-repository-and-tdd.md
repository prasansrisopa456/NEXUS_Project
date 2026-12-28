# 17 — Repository Structure and TDD

**Status:** the target layout and way of working. The text under the tree in section 1 and the last paragraph of section 4 say what exists today.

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

This is the target layout. The repository today is a Rust workspace with one crate, `compiler/`, whose parts are files of `compiler/src`: `lexer`, `parser`, `ast`, `check` (names and types), `lower` and `nir` (the IR), `verify`, `own` and `borrow` (ownership), `llvm` and `cshim` (code), `package`, `fetch`, `doc`, and `serve` (packages), `main`, `lib`, and `diag` (the command and its messages), and `runtime.c`. Beside it are `std/` and `packages/` in NEXUS, `tests/`, `fuzz/`, `examples/`, `tutorial/`, `benchmarks/`, `scripts/`, `deploy/`, `diagrams/`, `assets/`, `webapp/` (the website), and `docs/`. `effects/`, `tools/`, and `profiles/` do not exist. The `ai`, `game`, `distributed`, and `embedded` profiles are post-1.0.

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

Today a push to `master` and every pull request run `cargo test` on macOS Apple Silicon and Linux x86-64, and on Linux also the fuzzer for 20 seconds a target, the tests of `std/aws` against a stand-in, and the tests against PostgreSQL, MySQL, and Redis. Formatting, linting, benchmarks, a nightly run, the Autobahn test of WebSocket, and the check of the website are not there; the benchmarks are started by hand.
