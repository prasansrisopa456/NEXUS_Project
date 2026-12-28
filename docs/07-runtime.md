# 07 — Runtime Architecture and Profiles

> This document is the proposal. What exists is a small runtime in C (`compiler/src/runtime.c`) and, in `std`, threads and connections that wait without one (`25-concurrency-threads.md`), and messages to those connections (`29-waiting-connections.md`). A task that fails is unwound and ends alone (`26-failure-isolation.md`). There is no scheduler, no actor runtime, no choice of profile or mode, and no runtime metrics.

## 1. Runtime philosophy

Keep the minimal runtime small. Optional subsystems should be linked only when required. The compiler and runtime must agree on object layout, calling convention, task ABI, error propagation, and unwind/cleanup rules.

## 2. Components

- allocator and memory-region services;
- task scheduler;
- async I/O reactor;
- synchronization primitives;
- actor runtime;
- panic and error reporting;
- stack/unwind support;
- TLS and thread integration;
- profiling and tracing hooks;
- optional distributed transport (post-1.0).

## 3. Execution profiles

Profiles are build configurations, not separate language dialects.

| Profile | Typical components | Scope |
|---|---|---|
| Server | async I/O, HTTP, database clients, observability | 1.0 |
| System | minimal runtime, FFI, atomics, OS interfaces | 1.0 |
| AI | tensor and GPU libraries, data pipeline | post-1.0 |
| Game | frame scheduler, ECS, rendering, audio, input | post-1.0 |
| Distributed | actors, transport, discovery, tracing | post-1.0 |
| Embedded | constrained allocator, no_std-like subset, hardware HAL | post-1.0 |

## 4. Runtime modes

- **Minimal:** basic allocation, error handling, and platform support.
- **Concurrent:** task scheduler and async I/O.
- **Full:** actors, supervision, and diagnostics; optional distributed services post-1.0.
- **Game (post-1.0):** frame clock, job system, asset and GPU resource services.

## 5. Observability

Runtime metrics should include allocation counts, live bytes, task count, queue depth, scheduler latency, I/O wait, actor mailbox depth, and optional GPU metrics. Metrics must be low-overhead and configurable.
