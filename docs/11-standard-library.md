# 11 — Standard Library

## 1. Standard library policy

Keep the core library stable, portable, and well-tested. Fast-moving or vendor-specific integrations should live in separately versioned packages. The first milestones implement only a small subset of `core`, `collections`, `string`, and `io`; see `20-v0.1-scope.md`.

## 2. Proposed modules

- `core`: primitive types, memory, panic, intrinsics;
- `collections`: list, map, set, deque, heap;
- `string`: Unicode and text processing;
- `math`: scalar, vector, matrix, quaternion;
- `time`: clock, duration, timer;
- `io` and `fs`: streams and file system;
- `net`: TCP, UDP, sockets;
- `http`: HTTP client/server;
- `async`: tasks, scopes, cancellation;
- `sync`: locks, atomics, channels;
- `actor`: local actor primitives;
- `crypto`: vetted cryptographic interfaces;
- `encoding`: JSON, binary, text encodings;
- `process`: process and environment APIs;
- `testing`: assertions, fixtures, property tests;
- `reflect`: constrained runtime metadata;
- `gpu`: optional GPU abstraction (post-1.0);
- `game`: optional game runtime modules (post-1.0).

## 3. Security-sensitive modules

Cryptography should use reviewed implementations or bindings to established libraries initially. Do not invent cryptographic algorithms. API design should make secure defaults easy and insecure choices explicit.
