# 04 — Memory Architecture and Safety

## 1. Design objective

Make safe memory management the default without forcing every developer to manually express lifetimes. Do not promise that one mechanism is optimal for all allocation patterns.

## 2. Proposed memory regions

1. **Stack/local:** short-lived values with statically known lifetime.
2. **Region/arena:** groups of objects sharing a lifetime; useful for request scopes, frames, and temporary graphs.
3. **Unique ownership:** one logical owner controls destruction.
4. **Shared immutable:** freely shareable immutable data.
5. **Shared mutable:** accessible only through synchronization or a verified exclusive-access protocol.
6. **Managed heap:** optional tracing or reference-counted facilities for graph-shaped or dynamically shared data.

## 3. Ownership inference

The compiler may infer moves, borrows, and destruction when the result is unambiguous. When it cannot prove safety, it must:
- produce a diagnostic explaining the conflict;
- suggest a safe restructuring;
- allow explicit annotations or APIs;
- never silently weaken safe guarantees.

## 4. Aliasing rule

The core invariant should be equivalent to: multiple readers may coexist, or one writer may have exclusive access, but conflicting access cannot occur without synchronization.

The precise model—affine types, borrow checking, region constraints, or a hybrid—must be selected by prototype and formal review.

## 5. Destruction and cleanup

Specify deterministic destruction for owned resources. Cleanup must run correctly on normal return and error propagation. Cancellation behavior must be defined; destructors should not block indefinitely or perform arbitrary asynchronous work.

## 6. Garbage collection decision

Do not add a mandatory global garbage collector to the core. Evaluate optional managed heaps for selected use cases. Measure pause time, throughput, fragmentation, memory overhead, and implementation complexity.

## 7. Game-specific allocation

Provide frame and level/scene arenas as libraries or runtime facilities:
- frame arena: reset after a frame or job scope;
- scene arena: release when a scene unloads;
- asset lifetime: explicit reference/resource handles;
- GPU allocations: separate resource ownership and synchronization model.

## 8. Required validation

- use-after-free tests;
- double-free tests;
- aliasing and mutation tests;
- destructor ordering tests;
- cancellation cleanup tests;
- FFI boundary tests;
- fuzzing of compiler and runtime memory operations.
