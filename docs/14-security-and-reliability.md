# 14 — Security and Reliability

> This document is the aim. Built: `unsafe` blocks, a SHA-256 of each package version in `nexus.sum`, a report of `unsafe` and C code by `nexus get`, limits in the parsers and the HTTP server, TLS on OpenSSL, a fuzzer, a `panic` in a task that ends the task and not the program, and stack probes, so that a task that runs out of stack stops the program and does not write into the stack of another. `task.supervise` runs a failed task again. Not built: signatures of packages and a dependency audit. The as-built accounts are `26-failure-isolation.md` for failures and `30-websocket-pubsub.md`, section 6, for the defaults of WebSocket.

## 1. Threat model

Consider:
- malicious package dependencies;
- untrusted plugins and scripts;
- unsafe FFI;
- malformed network messages;
- compiler and parser vulnerabilities;
- resource exhaustion;
- supply-chain compromise;
- memory corruption in native libraries.

## 2. Security controls

- safe-by-default language subset;
- explicit unsafe blocks;
- package checksums and signatures;
- dependency audit;
- sandboxed build scripts;
- bounded task and mailbox queues;
- network authentication and encryption;
- parser and serializer limits;
- resource quotas;
- secret-handling guidance;
- reproducible release builds.

## 3. Reliability

- graceful shutdown;
- structured cancellation;
- health checks;
- fault isolation;
- crash diagnostics;
- runtime metrics;
- deterministic tests where possible;
- compatibility and rollback policy.

## 4. Cryptography

Use established, reviewed cryptographic libraries and standards. The language project should not design proprietary encryption algorithms.
