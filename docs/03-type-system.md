# 03 — Type System

> This document is the proposal. The compiler has `i32`, `i64`, `f64`, `bool`, `str`, `String`, `Ptr`, structs, enums, `List<T>`, `Arena<T>` and `Handle<T>`, `Shared<T>`, `Option<T>`, `Result<T, E>`, function types, and `Bound<fn>`, with generics and traits dispatched statically. It has no other widths, `char`, tuples, arrays, closures, associated types, dynamic dispatch, or effects. A part of a list or a string can be borrowed, `&items[1..]`, but is not a type that can be written for a value. The as-built rules are in `02-language-specification.md`, sections 3 and 10, and `20-v0.1-scope.md`.

## 1. Goals

Provide compile-time guarantees without requiring excessive annotations. The type system should be expressive enough for systems and game programming, while diagnostics remain understandable.

## 2. Core types

- fixed-width integers: `i8`…`i128`, `u8`…`u128`;
- floating point: `f16` where supported, `f32`, `f64`;
- `bool`, `char`, `String`;
- tuples and arrays;
- slices and spans;
- structs and enums;
- function and closure types;
- `Option<T>` and `Result<T, E>`;
- second-class borrows (not storable in fields) and region handles;
- task, actor, and GPU resource handles in their respective modules.

Avoid an ambiguous platform-sized integer in public interfaces unless its width is explicit in the target ABI.

## 3. Static typing and inference

Use static typing. Infer local types when the expression is unambiguous. Require annotations at public API boundaries where inference would make interfaces unstable or unclear.

## 4. Generics

Generics should support monomorphization for performance-sensitive code, with optional type erasure or dynamic dispatch where code size matters. The design must specify:
- trait/interface constraints;
- associated types;
- specialization policy (prefer no unstable specialization initially);
- generic ABI behavior;
- compile-time evaluation limits.

## 5. Traits and interfaces

Use a coherent abstraction model for shared behavior. Traits are nominal, with an explicit `impl` for each type (ADR-002), and the v0.3 compiler dispatches them statically. Dynamic dispatch should be explicit or inferable only under well-defined rules.

## 6. Algebraic data types

Enums with payloads and exhaustive pattern matching should be core features. Exhaustiveness checking is especially valuable for error handling and game-state logic.

## 7. Effect system

Proposed effect annotations describe externally observable capabilities, such as:
- `IO`;
- `Network`;
- `GPU`;
- `Spawn`;
- `Unsafe`;
- `Clock`;
- `Random`.

Effects should be inferred locally where safe, while public API boundaries can declare constraints. Do not turn effects into an overly complex annotation burden.

The effect system is not part of v0.1–v0.3; it is designed after the memory model has been validated. Domain effects such as `GPU` are post-1.0.

## 8. Type-system soundness

Before 1.0, document:
- subtyping and variance;
- aliasing rules;
- closure capture rules;
- generic soundness;
- initialization and drop semantics;
- FFI escape hatches;
- interaction between effects, async tasks, and cancellation.
