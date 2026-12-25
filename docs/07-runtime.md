# 07 — Runtime Architecture and Profiles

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
- optional distributed transport.

## 3. Execution profiles

Profiles are build configurations, not separate language dialects.

| Profile | Typical components |
|---|---|
| Server | async I/O, HTTP, database clients, observability |
| System | minimal runtime, FFI, atomics, OS interfaces |
| AI | tensor and GPU libraries, data pipeline |
| Game | frame scheduler, ECS, rendering, audio, input |
| Distributed | actors, transport, discovery, tracing |
| Embedded | constrained allocator, no_std-like subset, hardware HAL |

## 4. Runtime modes

- **Minimal:** basic allocation, error handling, and platform support.
- **Concurrent:** task scheduler and async I/O.
- **Full:** actors, supervision, diagnostics, and optional distributed services.
- **Game:** frame clock, job system, asset and GPU resource services.

## 5. Observability

Runtime metrics should include allocation counts, live bytes, task count, queue depth, scheduler latency, I/O wait, actor mailbox depth, and optional GPU metrics. Metrics must be low-overhead and configurable.
