# 15 — Testing and Benchmark Strategy

> This document is the strategy. What was measured is six programs, an HTTP server, a service, and the time to compile, against Rust and Go; and, against Elixir on Linux, the HTTP server, one message to 10,000 waiting clients, and WebSocket rooms (`benchmarks/`, with results in `benchmarks/results/`); no benchmark there compares with C. The fuzzer covers readers of bytes from outside, not the compiler; WebSocket has no fuzz target and was checked with Autobahn, by hand (`30-websocket-pubsub.md`, section 9).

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

Compare with Rust and Go for core language, memory, and server workloads; add Elixir for actor and supervision workloads; add C or C++ for game-frame and GPU workloads once those exist. Use equivalent algorithms and carefully documented configurations. Include established libraries where relevant and disclose when comparisons are not apples-to-apples.

## 3. Workloads

- CPU arithmetic and branch-heavy work;
- JSON and binary parsing;
- HTTP throughput and latency;
- database client workload;
- file processing;
- task scheduling;
- actor messaging;
- memory allocation and retention;
- game frame time and simulation (post-1.0);
- GPU kernel throughput (post-1.0);
- distributed message delivery (post-1.0).

## 4. Metrics

- compile time;
- executable size;
- throughput;
- p50/p95/p99 latency;
- peak RSS;
- allocations per operation;
- CPU utilization;
- task scheduling overhead;
- frame time and frame-time variance (post-1.0);
- GPU utilization and transfer overhead (post-1.0);
- energy per completed operation where measurable.

## 5. Fairness rules

Pin compiler versions, runtime settings, hardware, operating system, workload size, warm-up, repetitions, and statistical method. Publish source code and raw results. Never use one microbenchmark as proof of general superiority.

## 6. Release gates

A release candidate must pass correctness, memory safety, concurrency, fuzz, platform, and regression suites. Performance regressions need budgets and documented exceptions.
