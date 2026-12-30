# 05 — Concurrency and Parallel Execution

> This document is the proposal. What is built is in `25-concurrency-threads.md`: tasks owned by a group and asked to stop by it, deadlines, a mutex that owns its value, an atomic number, a channel, connections that wait without a thread, and `task.each`, which lends the elements of a list to several threads. Added since: a task that fails ends alone and can be run again (`26-failure-isolation.md`), and any task can send to a waiting connection, with WebSocket and publish and subscribe on that (`29-waiting-connections.md`, `30-websocket-pubsub.md`). The syntax of section 3 below, `async`, and actors are not built. Tasks share a few threads of the system (`31-light-tasks.md`), without `async`.

## 1. Model

NEXUS should provide a unified task model with multiple execution strategies:
- structured asynchronous tasks for I/O;
- parallel jobs for CPU-bound work;
- actors or isolated state owners for message-driven systems;
- explicit OS threads for specialized integration.

These are complementary tools, not interchangeable abstractions.

## 2. Structured concurrency

Every spawned task belongs to a scope, supervisor, or explicitly detached lifecycle. Unbounded detached tasks should be discouraged. Scope exit must define whether children are joined, cancelled, or transferred to an owner.

## 3. Illustrative syntax

```nexus
fn fetch_all(urls: List<Url>) -> Result<List<Bytes>, Error> {
    task_scope |scope| {
        let tasks = urls.map(|url| scope.spawn(async {
            http.get(url).await?
        }))
        tasks.join_all()
    }
}
```

The final syntax and cancellation semantics are open.

Under the proposed memory model, a task owns the data it captures or receives it by move; borrows are not held across suspension points. Concurrency work starts after the v0.3 milestone.

## 4. Scheduler

Proposed scheduler components:
- worker-local queues;
- work stealing;
- I/O completion integration;
- task priorities with starvation prevention;
- cancellation propagation;
- bounded queues and backpressure;
- optional CPU affinity;
- metrics for queue depth and task latency.

## 5. Actors

Actors own state and communicate through messages. Local actor messages may use optimized in-process representations; remote messages require serialization and protocol versioning, and remote actors are post-1.0. Actor mailboxes need configurable bounds and backpressure.

## 6. Data-race prevention

Safe shared mutable state must be protected by:
- ownership transfer;
- message passing;
- locks;
- atomics with specified memory ordering;
- verified disjoint data access.

## 7. Failure model

Specify panic isolation, task failure propagation, supervisor restart policies, retry limits, timeout behavior, and shutdown ordering. Automatic restart must not duplicate non-idempotent side effects.

## 8. Determinism

Do not promise deterministic task scheduling. Provide deterministic testing facilities where possible, including virtual clocks, seeded randomness, and controlled task schedulers.
