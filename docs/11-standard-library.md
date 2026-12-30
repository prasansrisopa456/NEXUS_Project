# 11 — Standard Library

**Status:** a proposal of the modules. Much of it is built in `std/`, as section 2 says; the as-built account is `std/README.md`.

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

Built so far, in `std/` of this repository; `std/README.md` is the guide, with an example for each:

| Proposed | Built as |
|---|---|
| `collections` | `std/collections/map`; lists and arenas are in the compiler |
| `time` | `std/time`: two clocks, `sleep`, durations, dates, RFC 3339 and HTTP dates. No timer |
| `io` and `fs` | `std/io`, `std/fs`: files, directories |
| `net` | `std/net`: TCP, UDP, name lookup, time limits, and a mailbox to send to a waiting connection |
| `async` | `std/task`: threads owned by a group that waits for them and can ask them to stop, results to join, a parallel map, a list lent to several threads, and a failed task run again. No `async` and no tasks that are not threads |
| `sync` | `std/sync`: a mutex that owns its value, an atomic number, a channel |
| `http` | `std/net/http` with a router and a client, `std/net/http/middleware`, and `std/net/https` for TLS; answers in parts and server-sent events; `std/net/websocket` and `std/net/pubsub`. HTTP/1.1 only, and no WebSocket client |
| `crypto` | `std/crypto/sha1`, `sha256`, `sha512`, `sha3`, `hmac`, `pbkdf2`, `rand`, `mldsa`; and on OpenSSL, `tls`, `pkey`, `rsa`, `ecdsa`, `ed25519`, `x509` |
| `encoding` | `std/encoding/hex`, `base64`, `json` |
| `process` | `std/os`: arguments, environment, `.env` files, exit. No child processes |
| `testing` | `nexus test` runs `fn test_...`; there is no module of assertions |
| not in the list | `std/log`; `std/database/sql`, the interface of a SQL database, with drivers for SQLite and PostgreSQL in `packages/`; `std/database/mysql`, `std/database/redis`, and `std/aws`; `std/inspect`, `std/trace`, and `std/service` |

Not started: `string` beyond what the compiler has, `math`, `actor`, `reflect`.

## 3. Security-sensitive modules

Cryptography should use reviewed implementations or bindings to established libraries initially. Do not invent cryptographic algorithms. API design should make secure defaults easy and insecure choices explicit.

Where the code stands against this: the hashes, HMAC, PBKDF2, and ML-DSA in `std/crypto` are written in NEXUS and checked against published values and against OpenSSL. They are standard algorithms, not new ones, but they are not reviewed implementations, and the signing of ML-DSA has not been checked for timing that depends on the key. TLS, RSA, ECDSA, Ed25519, and certificates are those of OpenSSL. Random bytes come from the system.
