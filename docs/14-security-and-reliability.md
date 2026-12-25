# 14 — Security and Reliability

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
