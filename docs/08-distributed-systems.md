# 08 — Distributed Systems

> **Status: post-1.0 direction.** This document records intent so the core design does not block it. No work on it starts before the v0.3 exit criteria in `20-v0.1-scope.md` are met. Nothing in it is built: `std/net` gives connections and `std/net/http` a server, but there is no cluster, discovery, or messages between nodes, and `std/net/pubsub` works on one machine only. Several machines is M12 of `24-production-plan.md`, not started.

## 1. Scope

Distributed features are optional runtime and library capabilities. A local actor and a remote actor must not be assumed to have identical failure or delivery guarantees.

## 2. Core capabilities

- node identity and membership;
- authenticated connections;
- service and actor discovery;
- versioned message schemas;
- routing and backpressure;
- health checks and failure detection;
- retries with bounded policies;
- tracing and correlation IDs;
- graceful rolling shutdown.

## 3. Delivery semantics

Document at-most-once, at-least-once, and application-level effectively-once patterns. Exactly-once side effects cannot be promised by a transport alone. Idempotency keys and durable state are application concerns.

## 4. Security

Use authenticated, encrypted transport by default. Define trust boundaries, node authorization, key rotation, replay protection, and resource quotas.

## 5. Partition behavior

Specify behavior during network partitions. Avoid implying that remote actors are reliable local objects. APIs should expose timeouts and remote errors.

## 6. Initial implementation

Start with a transport abstraction and a single supported encrypted transport. Add cluster membership and remote actor support only after local actors, serialization, and supervision are stable.
