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
