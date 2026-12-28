# 19 — Open Questions Before Implementation

> The implementation has answered some of these. 1: yes, `let mut`. 2: overflow stops the program, and `+%`, `-%`, `*%` wrap. 5: there are no closures; `bind` gives a function one value to read. 6: a module has no code that runs. 9: a task owns its data, and `task.each` lends the elements of a list. 11: no, a task is a thread. 13: a `panic` returns to the nearest `task.attempt` or ends its task; in `main` it ends the program. 14: a channel holds at most the number of values it was made with, and `send` waits for room; the mailbox of a connection holds at most a number of bytes, and `post` never waits and returns `false`. 15: one level, NIR. 16: LLVM. 17: Rust. The rest are open.

## Proposed answers for the v0.1 blockers

Only four questions block the first milestone. Each has a proposed answer, to be confirmed by ADR; the rest are resolved when a milestone in `20-v0.1-scope.md` needs them.

| Question | Proposed answer |
|---|---|
| 7. Memory model | Hybrid: unique ownership, second-class borrows, regions with checked handles. No tracing collector. |
| 9. References across suspension | Not allowed. A task owns its data or receives it by move. Revisit for scoped tasks after v0.3. |
| 16. First backend | LLVM. |
| 17. Bootstrap language | Rust. |

Two smaller defaults are also proposed so the frontend can start: mutation is opt-in with `let mut` (question 1), and integer overflow traps unless a wrapping operation is used (question 2).

The proposed 1.0 scope boundary (question 28) is the core language, compiler, runtime, standard library, tooling, and server profile. GPU, game, distributed, and embedded work is post-1.0.

## Language semantics
1. Is mutation opt-in (`let mut`)?
2. Are integers checked by default, wrapping, or profile-configurable?
3. What is the exact evaluation order?
4. Are exceptions excluded from the core?
5. How are closures and captures represented?
6. How are modules initialized?

## Memory
7. Is the safe core affine/borrow-checked, region-based, or hybrid?
8. Which objects can use managed memory?
9. How do async tasks hold references across suspension?
10. What are destructor and cancellation guarantees? (Destructors: answered for the bootstrap compiler in `04-memory-safety.md`, section 5. Cancellation: a task is asked to stop and leaves by its ordinary ways out, so its destructors run, `25-concurrency-threads.md`, section 6. What a panic releases: everything held back to the nearest `task.attempt` or to the start of the task; in `main` outside both, nothing, it ends the program. `26-failure-isolation.md`.)

## Concurrency
11. Are tasks scheduled on a work-stealing pool by default?
12. Are actors core syntax or standard-library abstractions?
13. How are task failures propagated?
14. What mailbox and queue backpressure defaults apply?

## Compiler
15. What are the IR levels and invariants?
16. Which backend is used for the first native release?
17. What is the bootstrap implementation language?
18. What is the cross-compilation strategy?

## GPU and games (post-1.0)
19. Which GPU backend is first: Vulkan, Metal, Direct3D 12, or WebGPU?
20. Is shader code written in NEXUS or a dedicated shader subset?
21. Which ECS storage model is selected?
22. Which physics/audio libraries are integrated first?
23. Is the initial game target desktop only?

## Product and governance
24. What license governs the language and standard library?
25. Who approves language changes?
26. What compatibility guarantees are offered?
27. What is the initial supported platform matrix?
28. What is the 1.0 scope boundary?
