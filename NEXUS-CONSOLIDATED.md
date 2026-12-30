# NEXUS — Consolidated Project Documentation

> Generated from `docs/` by `scripts/build-consolidated.sh`. Do not edit by hand.

---

# 00 — Positioning (Proposed)

**Status:** proposed thesis. The project owner has not yet confirmed or replaced it. Every other document depends on this one. The mechanism of section 3 is built (the compiler, and tasks on threads in `std/task`) and was checked against section 6 at the end of v0.3 (`22-v0.3-evaluation.md`); what is built today is in `24-production-plan.md`, "Where it stands".

## 1. The question this document answers

Why would a developer choose NEXUS instead of Rust, Go, Zig, Swift, or Mojo? If this question has no specific answer, the project should stay a learning exercise and not be scoped as a production language.

## 2. Target user

Backend and infrastructure developers who want native performance and memory safety, and who find Rust's lifetime annotations too costly for everyday service code and Go's garbage collector and data-race exposure too weak a guarantee.

Game, GPU, distributed, and embedded developers are not target users for 1.0.

## 3. Thesis

**Memory safety and data-race freedom without lifetime annotations and without a tracing garbage collector.**

The proposed mechanism has three parts:

1. **Unique ownership with moves** for values that own resources.
2. **Second-class borrows:** a borrow can be passed down into a call, but cannot be stored in a struct field, returned beyond its source, or held across a suspension point. This removes the need for lifetime parameters in source code.
3. **Regions and handles** for graph-shaped or long-lived shared data: objects live in an arena and are referred to by checked handles, not references. Reference-counted sharing is available as a type, `Shared<T>`, built into the compiler for now.

Structured concurrency is the second half of the thesis: tasks own their data or receive it by move, so the borrow rules stay simple in concurrent code.

## 4. What NEXUS gives up

- Some zero-cost patterns that Rust expresses with stored references; these need a handle, a copy, or `unsafe`.
- A stable ABI, a second backend, and domain runtimes before 1.0.
- Syntax novelty. The surface syntax is deliberately close to Rust; the difference is in the memory and concurrency model.

## 5. Relationship to existing languages

NEXUS borrows deliberately: ownership from Rust, lightweight tasks from Go, actors and supervision from Erlang/Elixir, second-class references from research languages such as Hylo. The contribution is the combination and the restriction that makes it annotation-free, not any single feature.

## 6. Kill criteria

Stop or re-scope the project if, at the end of the v0.3 milestone (see `20-v0.1-scope.md`):

- the second-class borrow rule rejects common service code (parsers, request handlers, collections, iterators) without a clear, teachable rewrite;
- handle-based regions cost more than about 10–15% throughput against equivalent Rust on the benchmark set in `15-testing-and-benchmarks.md`;
- the rules cannot be explained to a Go developer in a short tutorial.

## 7. Decisions the owner must confirm

- Is the thesis in section 3 the one to pursue, or is there a different one?
- Is the goal a production language, a research vehicle, or a learning project? The roadmap in `16-roadmap-and-team.md` assumes the first only after v0.3 succeeds.

---

# 01 — Project Charter

> This document is the aim. Of section 5 there is not yet a published specification, a debugger, a formatter, a linter, a profiler, or a compatibility policy; of section 6 there is no Windows, and Linux AArch64 has been tried in Docker and is not in CI. What is built and what comes next is in `24-production-plan.md`, "Where it stands".

## 1. Purpose

Develop a new programming language and toolchain for modern software systems. NEXUS should make common programming tasks straightforward while exposing advanced control when performance, safety, or hardware access requires it.

## 2. Product vision

**One language, multiple computing models.** A single language should support:
- backend services and APIs;
- systems software and database components;
- concurrent and distributed applications;
- AI infrastructure and GPU compute;
- 2D/3D games and game-engine development;
- embedded and resource-constrained applications, subject to target support.

These are long-term directions, not 1.0 commitments. The 1.0 scope is the core language, compiler, runtime, standard library, and server-side use. GPU, game, distributed, and embedded support are post-1.0 and start only after the thesis in `00-positioning.md` has been validated through the milestones in `20-v0.1-scope.md`.

## 3. Non-goals for the first release

- Replacing every existing language or ecosystem.
- Shipping a complete AAA game engine with NEXUS 1.0.
- Guaranteeing Rust-equivalent performance before measurement.
- Implementing every GPU vendor backend in the first prototype.
- Providing transparent distributed transactions by default.
- Making unsafe native interoperability magically memory-safe.

## 4. Design principles

1. **Semantics before syntax:** define what programs mean before polishing surface syntax.
2. **Safety by construction:** safe code should have explicit, testable guarantees.
3. **Predictable resources:** allocation, task lifetime, and I/O should be observable.
4. **Structured concurrency:** child tasks have explicit ownership and lifecycle.
5. **Native-first, portable by layers:** native compilation is a primary target; portability is designed into the backend and runtime.
6. **Small core, rich modules:** game, GPU, network, and distributed capabilities are layered.
7. **Interoperability:** practical adoption requires C ABI and platform integration.
8. **Evidence-based performance:** benchmark claims require reproducible tests.

## 5. Success criteria

A useful 1.0 is not defined by a marketing speed claim. It is defined by:
- a published language specification;
- a deterministic and reproducible compiler toolchain;
- native executables on the initial supported platforms;
- sound type checking for the documented safe subset;
- documented memory and concurrency guarantees;
- a usable standard library and package manager;
- debugger, formatter, linter, profiler, and test runner;
- stable FFI boundary;
- benchmark suite and compatibility policy;
- real sample applications maintained in CI.

## 6. Initial target platforms

Recommended targets for 1.0 (v0.1 starts with one platform; see `20-v0.1-scope.md`):
- Linux x86-64;
- Linux AArch64;
- macOS Apple Silicon;
- Windows x86-64.

Additional targets—Android, iOS, WebAssembly, embedded MCUs, consoles—require separate ABI, sandbox, and platform engineering work.

## 7. Product layers

- NEXUS Core Language
- NEXUS Compiler
- NEXUS Runtime
- Standard Library
- Developer Toolchain
- Optional profiles: Server and System for 1.0; AI, Game, Distributed, and Embedded post-1.0

A profile is a build configuration and dependency selection, not a different language dialect.

---

# 02 — Language Specification (Initial Proposal)

## 1. Status

This is a provisional specification outline. The grammar, evaluation order, integer overflow behavior, module rules, and ABI must be formally specified before 0.1 is declared stable. Proposed defaults for the first milestones are recorded in `19-open-questions.md` and `20-v0.1-scope.md`. The bootstrap compiler builds much of it; the rules it fixes are listed in sections 3 and 10, and the as-built account is `20-v0.1-scope.md`, `25-concurrency-threads.md`, and `26-failure-isolation.md`. What is built and what comes next is in `24-production-plan.md`, "Where it stands".

## 2. Surface-language goals

- readable declarations and control flow;
- static types with local type inference;
- explicit mutability;
- expression-oriented constructs where they improve clarity;
- consistent error propagation;
- no hidden unbounded task creation;
- explicit unsafe and foreign boundaries.

## 3. Illustrative syntax

```nexus
fn main() {
    let message = "Hello, NEXUS"
    print(message)
}

fn add(a: i32, b: i32) -> i32 {
    a + b
}

struct Player {
    id: u64,
    name: String,
    health: f32,
}

enum LoadResult<T> {
    Ready(T),
    Failed(Error),
}
```

These examples are illustrative only. Final punctuation, block rules, mutability, and return semantics are open specification items.

The number types that exist are `i32`, `i64`, and `f64`; the others in the examples above are not built.

Rules fixed by the v0.1 implementation:
- source files use the `.nx` extension;
- a statement ends at the end of its line, and `;` may separate statements on one line;
- the last expression of a block, written without `;`, is the value of the block;
- enum variants are written with their enum name, as in `Shape.Circle(2.0)`, both when constructing and in `match` patterns;
- in the head of `if`, `while`, `for`, and `match`, a struct literal must be wrapped in parentheses;
- `for x in &list`, `for x in &mut list`, `for i, x in &list`, and `for i in start..end` are the loops over a list and over numbers. `for` and `in` are words only there, so they are still names elsewhere.

Rules fixed by the v0.2 implementation so far:
- `String` is an owned heap string; a literal has type `str` and becomes a `String` through `string_from("...")`;
- a value that owns heap memory is moved, not copied, and cannot be used after the move;
- a parameter type may be written `&T` or `&mut T`; the caller must write `&x` or `&mut x` for it, and `&mut` requires a `let mut` variable or a `&mut` parameter;
- `&` and `&mut` were allowed only directly as a call argument in v0.2 (since v0.3 they can also stand in a `let`, in what a function returns, and in the head of a `for`; section 10);
- inside a function, a borrowed parameter is used like a plain value, and assigning to a `&mut` parameter writes to the caller's value;
- a borrowed name, or a field or element of the value it refers to, is passed on to a borrowing parameter without writing `&` again, as in `string_len(s)`;
- a function, struct, or enum declares type parameters after its name, as in `fn id<T>(x: T) -> T`, and a type names its arguments, as in `Option<i32>`;
- type arguments of a call, struct literal, or variant are inferred; a call may also write them, as in `list_new<i32>()`, and a variant without values, such as `Option.None`, takes them from the expected type;
- `()` is not a type argument, written or inferred: a function that returns nothing gives no value to keep in a `Box<T>` or an `Option<T>`. A type parameter of a function may stand for nothing only where it is what a function returns, as in `sync.with` with work that returns nothing;
- when a `let` without a type leaves a type argument open, as in `let mut xs = list_new()`, the argument comes from the statements that use the name later in the block;
- a value of a type parameter `T` can be moved, passed on, stored, and returned, and the built-in functions `equal`, `hash`, `compare`, `clone`, and `to_string` take a borrow of it; the methods of the traits that `T` names as bounds can be called on it, and nothing else can be done with the value;
- the target of `as` is a plain type name, so `a as i32 < b` is a comparison;
- `List<T>` is the built-in growable list, and `xs[i]` names its element at index `i`, an `i32` counted from zero;
- a `String` has at most 2,147,483,647 bytes and a `List<T>` at most as many elements, the largest `i32`; one that would become longer ends the program, as running out of memory does;
- `Arena<T>` is the built-in region: it owns values of type `T`, `arena_add` gives a `Handle<T>` for a value, and `arena[handle]` names the value; a handle is copied freely and compared with `==`, and using a handle whose value was removed stops the program;
- `Shared<T>` is a value with a count of its owners: `shared_new(value)` makes one, `clone` gives another owner, and `*shared` names the value, which can be read and borrowed but not moved out; writing through a `Shared` first gives the writer its own copy of the value if there are other owners, so no owner changes what another sees;
- `extern fn name(params) -> result` declares a function written in C, optionally with headers, libraries, and C files in quotes after `extern`; its parameters and result are `i32`, `i64`, `f64`, `bool`, the address type `Ptr`, structs of these, or a `str` parameter, its parameters can end with `...`, it can end with `= "C expression"` to compute that in place of a call, and it can be called only inside an `unsafe { ... }` block; the built-in trait `CType` is the bound for the types that C has too; `fn_ptr(name)` gives C code the address of a NEXUS function to call;
- a `trait` declares methods, an `impl Trait for Type` gives them for one type, and a type parameter of a function names the traits it needs, as in `fn total<T: Shape>(...)`; a method is called as `value.method(args)`, and the function to call is chosen when the program is compiled;
- `Option<T>` and `Result<T, E>` are built-in enums, and `value?` unwraps a `Some` or an `Ok` and otherwise returns the `None` or the `Err` from the function;
- in a `match` on an enum that is borrowed or is an element of a list, a name bound to a payload that owns memory is a borrow of that payload, and the enum cannot be changed or moved until the arm ends; in a `match` on an enum the function owns, the payload is moved out;
- a character literal such as `'a'` or `'\n'` is an integer, the byte value of one ASCII character;
- `equal(&a, &b)`, `hash(&value)`, `compare(&a, &b)`, `clone(&value)`, and `to_string(&value)` are defined for every type, but `clone` not for one that holds a struct with a `Drop`, and none of them outside its module for one with a `private` field; `compare` returns a negative number, zero, or a positive number, and orders struct fields in the order of declaration and enum variants in the order of declaration; `print(&value)` prints the text that `to_string` gives;
- a pattern can contain patterns, as in `Result.Err(AppError.Parse(e))`, and a `match` is exhaustive when its patterns cover every value at every level;
- an argument that is copied is read before the call, so `f(&mut x, x.count)` is allowed;
- `value.function(args)` means `function(value, args)`, with the value borrowed as the first parameter of the function asks;
- `?` on a `Result` whose error type differs from the function's wraps the error in the one variant of the function's error enum that holds it;
- `module.name` names a `pub` declaration of an imported module; the module is called by the last part of its path, or by the name after `as`; `pub import` passes a module's exports on;
- `import a.b` at the top level of a file makes the `pub` functions, structs, and enums of the file `a/b.nx` usable by their names; the path is relative to the directory of the package, which is that of its `nexus.mod`, or of the main file for a program without one;
- `import "github.com/someone/textkit/words"` names a file of a package by path: the longest `module` path at its start says which package, this one or one that its `nexus.mod` requires with a version or a directory, and the rest is the file `words.nx` or `words/lib.nx` of it; the path of a package alone is its `lib.nx`;
- a declaration without `pub` is private to its file; cyclic imports are allowed, because a module has no code that runs when it is loaded.
- the fields of a struct can be named from every module, unless a field is declared `private name: T`: then only the module of the struct reads it, writes it, or makes the struct with a literal, and the functions that the language writes for every type (`equal`, `hash`, `compare`, `clone`, `to_string`, `print`) are refused for a type that holds such a struct. A type that guards a value, as `sync.Mutex` does, needs it;

## 4. Mutability

Prefer immutable bindings by default:

```nexus
let title = "World"
let mut score: i32 = 0
score += 1
```

Mutation should be visible in source. The compiler must define whether interior mutability exists and which synchronization primitive protects it. Built: safe code changes a value through a `&` borrow only with the `Mutex`, `Atomic`, and `Channel` of `std/sync`.

## 5. Functions and modules

Functions are first-class values. Modules define visibility and dependency boundaries. Imports should be explicit and deterministic. Cyclic module dependencies should either be prohibited or given precise initialization semantics. Built: cyclic imports are allowed, because a module has no code that runs when it is loaded.

## 6. Control flow

Required constructs:
- `if` / `else`;
- `loop`, `while`, `for`;
- `break` / `continue`;
- `match` with exhaustive pattern checking;
- `return`;
- deterministic cleanup. Built: the trait `Drop`, whose one method `fn drop(self: &mut Self)` the compiler calls once when the owner of a struct ends. There is no `defer`. The rules are in `04-memory-safety.md`, section 5.

## 7. Error handling

Use typed results rather than unchecked exceptions as the default:

```nexus
fn read_config(path: Path) -> Result<Config, IoError> {
    let bytes = fs.read(path)?
    parse_config(bytes)
}
```

The `?` operator is built, with the conversion of errors described above; the names in this example are illustrative (`std/fs` has `read_file`). A `panic` in `main` ends the program and runs no destructor. Inside `task.attempt`, and in a task, it releases what was held and ends there, with the reason (`26-failure-isolation.md`).

## 8. Unsafe code

Unsafe operations must be lexically visible and isolated:

```nexus
unsafe {
    // Explicit low-level operation.
}
```

Safe code must not be able to trigger undefined behavior through operations that the language claims to validate. FFI and raw-pointer operations require explicit contracts.

In the bootstrap compiler, `unsafe { ... }` is a block expression. It allows two things that are errors elsewhere: a call of a function declared with `extern fn`, and a call of the built-in functions that trust what C code did or that read and write the memory at an address: `string_added`, `string_from_ptr`, `string_from_bytes`, `ptr_get`, `ptr_set`, the `ptr_read` and `ptr_write` functions, and `ptr_to_fn`, `ptr_to_bound`, and `ptr_into_bound`, which take a function back from an address. It allows a third: `mut_of(&place)`, a `&mut` argument made from a place that is only borrowed with `&`, where the writer vouches that nothing else uses the value meanwhile. `list_data` and `list_lend` are for `std` alone (`25-concurrency-threads.md`, section 4). Everything else in the block is checked as usual.

## 9. Compatibility

The language needs:
- semantic versioning for compiler and standard library;
- edition or language-version policy;
- stable ABI policy only after ABI design matures;
- migration tools for breaking changes;
- reproducible package lockfiles.

## 10. Ownership and borrows (proposed)

Values that own resources have one owner and are moved on assignment or when passed by value. A borrow gives temporary access and is second-class: it can be passed into a call, but it cannot be stored in a field, returned beyond its source, or held across a suspension point.

```nexus
fn total(items: &List<Item>) -> i64 {      // borrow passed down into the call
    items.sum(|item| item.price)
}

struct Cache {
    entries: List<Entry>,                  // fields own their data
}
```

The `&` notation is what the compiler accepts; the closure in `total` is not, since there are no closures. The rules are defined in `04-memory-safety.md`, and no lifetime annotations appear in source code.

What the bootstrap compiler has of this, beyond borrows as call arguments (v0.3):

```nexus
const MAX_HEAD: i32 = 8 * 1024             // a constant, worked out by the compiler

fn version(head: &String, at: i32, end: i32) -> i32 {
    let text = &head[at..end]              // a part of a string, borrowed without a copy
    if string_len(text) == 8 { 1 } else { 0 }
}

fn rename(user: &mut User) {
    let name = &mut user.name              // another name for the place, until its last use
    string_push_str(name, " II")
}

fn apply(f: fn(i32) -> i32, n: i32) -> i32 {   // a function as a value
    f(n)
}

fn name_of(user: &User) -> &String {       // a borrow of what a borrowed parameter refers to
    &user.name
}

fn first_word(text: &String) -> &String {  // a part can be returned too
    &text[0..word_end(text)]
}

fn greet(user: &mut User) {
    let name = name_of(user)               // `name` is a borrow; `user` cannot change while it is used
    print(name)
    age_of(user) += 1                      // a `&mut` result is a place
}
```

A name made by `let name = &place`, or from a call that returns a borrow, is not a value: it cannot be stored in a struct, put in an `Option`, or moved from. A function returns a borrow only of something that one of its borrowed parameters refers to, which is what "not returned beyond its source" means here; the signature names no lifetime, and the caller treats the result as a borrow of every borrowed argument. A function may also return a borrow that may be absent, `-> Option<&T>`; this type can be written nowhere else, and the caller takes the result apart with a `match` where the call stands. A function value holds no values of its own; it is not a closure. A generic function is a value where its type arguments are known: from the function type that is wanted there, as in `let work: fn(i64) -> i64 = same`, from parameters that earlier arguments decide, or from the state given to `bind`; elsewhere its name is refused. A function with state is made from a value and a function that takes a `&` borrow of it, `bind(state, function)`, and has the type `Bound<fn(A) -> R>`; its owners are counted, and the state cannot be changed, except what a `sync.Mutex` or an `Atomic` in it guards. The details and the limits are in `20-v0.1-scope.md`, section 10.

---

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

---

# 04 — Memory Architecture and Safety

> Sections 1 to 3 are the proposal; sections 4 and 5 also say what the compiler does today. What is built and what comes next is in `24-production-plan.md`, "Where it stands".

## 1. Design objective

Make safe memory management the default without forcing every developer to manually express lifetimes. Do not promise that one mechanism is optimal for all allocation patterns.

## 2. Proposed memory regions

1. **Stack/local:** short-lived values with statically known lifetime.
2. **Region/arena:** groups of objects sharing a lifetime; useful for request scopes, frames, and temporary graphs.
3. **Unique ownership:** one logical owner controls destruction.
4. **Shared immutable:** freely shareable immutable data.
5. **Shared mutable:** accessible only through synchronization or a verified exclusive-access protocol.
6. **Shared ownership:** reference-counted library types for dynamically shared data. Graph-shaped data uses regions with checked handles. No tracing collector is planned.

## 3. Ownership inference

The compiler may infer moves, borrows, and destruction when the result is unambiguous. When it cannot prove safety, it must:
- produce a diagnostic explaining the conflict;
- suggest a safe restructuring;
- offer an explicit alternative: a move, a copy, a region handle, or a shared type;
- never silently weaken safe guarantees.

## 4. Aliasing rule

The core invariant should be equivalent to: multiple readers may coexist, or one writer may have exclusive access, but conflicting access cannot occur without synchronization.

Proposed model (ADR-001): unique ownership with moves, second-class borrows, and regions with checked handles. A borrow may be passed into a call, but it may not be stored in a field, returned beyond its source, or held across a suspension point. Source code therefore carries no lifetime annotations.

The v0.2 compiler implements the first part of this model: moves, deterministic destruction, and second-class borrows passed as call arguments. Within one call, a `&mut` argument may not overlap another borrowed argument, and a moved argument may not overlap a borrowed one. An argument that is copied is read before the call, so it does not count. Two elements of one list, as in `join(&mut xs[i], &xs[j])`, are allowed together: their indexes are only known when the program runs, so the compiler inserts a comparison, and the program stops with a message if they are the same element. A value is taken out of something borrowed with `exchange(&mut place, value)`, which leaves the new value in its place, so a borrowed value is never left empty. Because a borrow cannot be stored, this per-call check was the whole aliasing analysis of v0.2. Borrows of two different fields of one struct are allowed together. Ownership is tracked per field: moving one field out of an owned struct leaves the other fields usable, and the compiler destroys exactly the fields that are still held. In v0.2 the one borrow that is not a call argument was a name that a `match` pattern binds to a payload inside a borrowed enum or a list element. It lives only until the end of its arm, and during the arm the compiler rejects every assignment, `&mut` borrow, and move of the enum or of anything that contains it, so the payload cannot be freed or replaced while the name exists. Regions and handles came with v0.3, below.

The v0.3 compiler adds the regions: `Arena<T>` owns values and `Handle<T>` names them. A handle is not a borrow. It can be stored and copied, and each use is checked against the generation number of its slot, so a handle to a removed value stops the program instead of reading freed memory. While a value of an arena is borrowed for a call or bound by a pattern, the arena cannot be changed, by the same rules as for list elements. `Shared<T>` is the reference-counted type: its owners share one value, and a write gives the writer its own copy first when there are other owners. No owner changes what another reads, so sharing does not break the aliasing rule, and no cycle can be built from `Shared` alone. A `sync.Mutex` inside a `Shared` is the exception, and is meant to be: every owner sees what is written under the lock. With one, a program can put an owner of a value inside that value, without `unsafe`, and such a cycle is never released.

A borrow can also be the value of a `let`: `let name = &user.name` gives the place another name. This is not a first-class reference. The name cannot be stored or moved from, it has no type that can be written, and it cannot leave its block, except that a function may return the place it names under the rule of the next paragraph, so there is still nothing for a lifetime to describe. Between the `let` and the last statement that uses the name, the compiler rejects every assignment, `&mut` borrow, and move of what contains the place, which is the rule that pattern names already had. `&text[start..end]` borrows a part of a string in the same way; the part is a pointer and a length on the stack of the caller, read-only, and it is built again from the string each time the name is used, so it cannot outlive or outrun the string. A function value, `fn(i32) -> i32`, is the address of a function of the program and holds no values, so it borrows nothing and owns nothing.

A function can return a borrow, `fn name_of(user: &User) -> &String`, if the borrow is of something that a borrowed parameter refers to. The compiler checks this inside the function: the place that is returned must start at a `&` or `&mut` parameter, or at a borrow that another call made from such parameters only. In the caller the result is an address in a local, which is the first borrow in the compiler that is not re-made from its place at each use, so it is the one that needs a rule about time. The rule uses no lifetime: the result is taken to borrow from every borrowed argument of the call, all of them for a `&` result and the `&mut` ones for a `&mut` result. One analysis over the control-flow graph of the caller (`borrow.rs`) then shows that the address is good at every use. For each local that holds such a result it computes the places that the result may have been made from on any path to a point, where a result made from another result has the places of the first; it computes where the local is still used later; and it rejects every statement that assigns to, moves, ends, or mutably borrows a place that overlaps one of these while the local is still used, and, for a `&mut` result, every statement that reads one. Two places overlap unless they are different fields of one struct or different values of one variant. The analysis sees every statement of the function, also the ones the compiler adds to end a value, so it does not depend on a list of the ways a value can change. A `&String` or `&List<T>` result may be a part, which exists only as three words on a stack, so these are returned by writing the words into a place of the caller. Giving a string to C code with `string_ptr` does not move its bytes: every string has a byte after its capacity for the 0, because a part of the string may be borrowed elsewhere at that moment.

A result of the type `Option<&T>` is an address that may be null. It is the only place where this type can be written, and the result can only be taken apart by a `match` where the call stands or returned as it is, so no borrow is ever stored inside a value. A write inside a `Shared` value may copy the whole value for the writer, so it is refused while a returned borrow or a pattern refers into that value, whichever part the write is to; and the owner is made the only one after all arguments of a call are worked out, because a later argument may make another owner.

There is no iterator, because an iterator is a borrow kept in a value. `for x in &list` is the loop `while index < len { let x = &list[index] ... }` written by the compiler, so the name of the element is a borrow in a `let`, made again at each turn from the list and a number, and the rules of the loop are the rules that such a name already had. While the loop runs, the list can be read and its elements can be changed, and the list cannot grow, shrink, be replaced, or be mutably borrowed. A position in anything that is not a list is a number or a handle that the program keeps, and each step borrows the collection again.

A function with state, `Bound<fn(A) -> R>`, owns its state together with its other owners and gives the function a `&` borrow of it at each call. Nothing can change the state, except what a `sync.Mutex` or an `Atomic` in it guards, so the owners may be in different threads; the count of the owners is changed atomically.

This model is validated by the v0.2 and v0.3 milestones in `20-v0.1-scope.md`. If the kill criteria in `00-positioning.md` trigger, the model is revisited. The evaluation is `22-v0.3-evaluation.md`: none of the criteria said stop, and the third is not tested.

## 5. Destruction and cleanup

Specify deterministic destruction for owned resources. Cleanup must run correctly on normal return and error propagation. Cancellation behavior must be defined; destructors should not block indefinitely or perform arbitrary asynchronous work.

Built so far, in the bootstrap compiler:

```nexus
struct File { descriptor: i64 }

impl Drop for File {
    fn drop(self: &mut File) {
        close_descriptor(self.descriptor)
    }
}
```

- `drop` runs once, when the owner ends: the end of a block, a `return`, a `?`, an assignment over the value, the release of a list, an arena, an enum, or a struct that holds it. Values of a block are released in the reverse of the order they were made; fields after the `drop` of the struct that holds them.
- A struct with `Drop` is one value to the ownership check. No field can be moved out; `exchange` on a field is allowed. `drop` cannot be called.
- Such a value cannot be cloned, be a `const`, be written through a `Shared`, or cross to C by value.
- Only a struct, or an instance of a generic struct, can have one. There is no `impl<T> Drop`.
- A value without a name, made inside an expression, lives to the end of its block.
- A failure inside `task.attempt`, or in a task, runs the destructor of everything held between it and there (`26-failure-isolation.md`). In `main` outside an `attempt`, a `panic` ends the program and runs no destructor. A task is never ended from outside: it is asked to stop, leaves by its ordinary ways out, and its destructors run (`25-concurrency-threads.md`, section 6).

## 6. Garbage collection decision

Do not add a tracing garbage collector, mandatory or optional, before 1.0. Shared data uses reference counting or regions. If v0.3 shows that these are insufficient for common programs, reopen ADR-001 and measure pause time, throughput, fragmentation, memory overhead, and implementation complexity before adding a managed heap.

## 7. Game-specific allocation

Post-1.0. The region mechanism is intended to cover these cases as libraries, without new language features:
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

---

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

---

# 06 — Compiler and Intermediate Representation

> This document is the proposal. Built: the pipeline of section 2 without effect checking, without optimization passes of its own, and without debug metadata; one level of IR (NIR); and LLVM as the backend. The as-built account is `20-v0.1-scope.md`. What is built and what comes next is in `24-production-plan.md`, "Where it stands".

## 1. Compiler ownership

NEXUS owns its lexer, parser, semantic analysis, type checker, safety analysis, IR, and optimization policy. A backend such as LLVM may be used to emit machine code, but it does not define NEXUS language semantics.

## 2. Pipeline

1. source loading and module graph;
2. lexing;
3. parsing to AST;
4. name and visibility resolution;
5. type and effect checking;
6. lowering to typed NEXUS IR;
7. ownership and safety analysis on the IR (built: `own.rs` for moves, `borrow.rs` for the borrows that a call returns; see ADR-004);
8. optimization passes;
9. lowering to target/backend IR;
10. code generation, linking, and debug metadata.

## 3. NEXUS IR requirements

The custom IR should represent:
- typed values and control flow;
- explicit memory operations and ownership transfers;
- function calls and closures;
- task creation, await, cancellation, and joins;
- actor send/receive operations;
- effect and capability information;
- source locations and debug scopes;
- target-independent operations.

Do not encode every high-level concept permanently into one monolithic IR. Use well-defined lowering stages and verifiable IR invariants.

The v0.1 compiler implements the first level of this design as NIR: each function is a control-flow graph of basic blocks over typed locals, expressions are flattened into assignments to places, and a verifier checks every function before code generation. `nexus emit-ir` prints it. Since v0.2 it also represents ownership: a value that owns memory is used with `move`, and `drop` marks where one ends. Tasks and effects are not represented; a task is a call into the library.

## 4. Optimization

Planned passes (v0.1–v0.3 rely on the LLVM optimizer; NEXUS-level passes are added when measurements justify them):
- constant folding;
- dead-code elimination;
- common subexpression elimination;
- inlining with size controls;
- escape and allocation analysis;
- loop transformations;
- bounds-check elimination when proven safe;
- vectorization;
- link-time optimization;
- profile-guided optimization.

## 5. Backends

Start with one reliable native backend. Add targets only when ABI, debugging, runtime, and CI are ready. LLVM is a practical bootstrap backend; a direct backend is a later strategic option, not a prerequisite for a useful language. The bootstrap compiler is written in Rust (ADR-011).

## 6. Compiler quality

Required:
- deterministic builds;
- incremental compilation;
- readable diagnostics;
- source maps/debug info;
- compiler crash minimization;
- IR verifier;
- fuzz testing;
- compile-time resource limits;
- clear separation between compiler bugs and undefined/unsafe user behavior.

---

# 07 — Runtime Architecture and Profiles

> This document is the proposal. What exists is a small runtime in C (`compiler/src/runtime.c`) and, in `std`, threads and connections that wait without one (`25-concurrency-threads.md`), and messages to those connections (`29-waiting-connections.md`). A task that fails is unwound and ends alone (`26-failure-isolation.md`). There is no scheduler, no actor runtime, no choice of profile or mode, and no runtime metrics.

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
- optional distributed transport (post-1.0).

## 3. Execution profiles

Profiles are build configurations, not separate language dialects.

| Profile | Typical components | Scope |
|---|---|---|
| Server | async I/O, HTTP, database clients, observability | 1.0 |
| System | minimal runtime, FFI, atomics, OS interfaces | 1.0 |
| AI | tensor and GPU libraries, data pipeline | post-1.0 |
| Game | frame scheduler, ECS, rendering, audio, input | post-1.0 |
| Distributed | actors, transport, discovery, tracing | post-1.0 |
| Embedded | constrained allocator, no_std-like subset, hardware HAL | post-1.0 |

## 4. Runtime modes

- **Minimal:** basic allocation, error handling, and platform support.
- **Concurrent:** task scheduler and async I/O.
- **Full:** actors, supervision, and diagnostics; optional distributed services post-1.0.
- **Game (post-1.0):** frame clock, job system, asset and GPU resource services.

## 5. Observability

Runtime metrics should include allocation counts, live bytes, task count, queue depth, scheduler latency, I/O wait, actor mailbox depth, and optional GPU metrics. Metrics must be low-overhead and configurable.

---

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

---

# 09 — GPU and SIMD Architecture

> **Status: post-1.0 direction.** This document records intent so the core design does not block it. No work on it starts before the v0.3 exit criteria in `20-v0.1-scope.md` are met. Nothing in it is built: there is no GPU support and there are no vector types; a program can call a C library for such work with `extern` (`27-cognitive-standard.md`, section 5).

## 1. Goals

Support high-throughput numeric and parallel workloads without making GPU-specific complexity part of the basic language syntax.

## 2. CPU SIMD

Provide portable vector types and operations with:
- target-feature detection;
- scalar fallback;
- alignment rules;
- safe load/store APIs;
- explicit unsafe intrinsics where needed;
- reproducible floating-point mode options.

## 3. GPU model

Separate host code from device kernels. GPU buffers, textures, command queues, and synchronization fences have resource lifetimes distinct from ordinary CPU objects.

Illustrative API:

```nexus
let device = gpu.default_device()?
let input = device.buffer(data)?
let output = device.buffer::<f32>(count)?

device.dispatch(kernel, groups: [128, 1, 1], bindings: {
    input: input,
    output: output,
})?
```

This is a conceptual API, not final syntax.

## 4. Backend strategy

Use a portable abstraction for common operations, with vendor/native backends where necessary. Evaluate Vulkan compute, Metal, Direct3D 12, and WebGPU according to target needs. CUDA-specific integration may be offered as an optional ecosystem package; do not make the language core NVIDIA-only.

## 5. Shader and kernel toolchain

Define:
- kernel language subset;
- host/device type compatibility;
- memory address spaces;
- workgroup and synchronization rules;
- shader compilation and caching;
- reflection and binding layouts;
- debug and profiling support.

## 6. AI integration

Tensor operations, inference runtimes, and model formats should initially be libraries and bindings. Native tensor compiler optimizations can be a later project after the GPU and SIMD abstractions are stable.

---

# 10 — Game Development Architecture

> **Status: post-1.0 direction.** This document records intent so the core design does not block it. No work on it starts before the v0.3 exit criteria in `20-v0.1-scope.md` are met. Nothing in it is built: `std` has no `game` module and no graphics, audio, or input. The code in section 4 does not compile today, since NEXUS has no closures.

## 1. Can NEXUS make games?

Yes, if the language and ecosystem deliberately support game workloads. The language itself does not automatically provide a game engine. NEXUS needs a game runtime, graphics abstraction, asset pipeline, editor tooling, and platform integrations.

## 2. Target progression

1. 2D games and tools;
2. 3D rendering and simulation;
3. multiplayer client/server games;
4. full engine and editor ecosystem.

Do not make a complete AAA engine a prerequisite for NEXUS 1.0.

## 3. Game runtime modules

- `game.core`: application lifecycle;
- `game.loop`: fixed and variable timestep;
- `game.ecs`: entities, components, systems;
- `game.scene`: scene/world management;
- `game.render`: render graph and render passes;
- `game.gpu`: GPU resources and command submission;
- `game.shader`: shader build pipeline;
- `game.physics`: collision and simulation;
- `game.audio`: spatial audio and mixing;
- `game.input`: keyboard, pointer, touch, controller;
- `game.animation`: skeletal and state-machine animation;
- `game.asset`: import, cache, streaming, hot reload;
- `game.ui`: immediate/retained UI facilities;
- `game.network`: replication and transport;
- `game.debug`: frame capture and profiling.

## 4. Game loop

Use a fixed timestep for deterministic simulation where needed and a variable/render timestep for presentation. Rendering should interpolate between simulation states when appropriate.

```nexus
import game

fn main() -> Result<(), game.Error> {
    let app = game.App.new("Sample", game.Settings {
        window: [1600, 900],
        target_fps: 60,
    })?

    app.run(
        fixed_update: |world, step| world.simulate(step),
        render: |world, renderer, alpha| renderer.draw(world, alpha),
    )
}
```

This is an illustrative library API. The game runtime is a set of modules and adds no syntax to the language.

## 5. ECS design

ECS should be data-oriented and support cache-friendly storage, archetype or sparse-set strategies, system scheduling, and explicit access declarations.

Systems should declare read/write access to component types. The scheduler can parallelize systems only when dependencies prove accesses do not conflict.

## 6. Rendering

Provide a graphics abstraction over Vulkan, Direct3D 12, Metal, and possibly WebGPU. The abstraction must not erase important platform capabilities. Support:
- render graph;
- command buffers;
- resource barriers;
- shader compilation;
- materials and pipelines;
- texture and mesh streaming;
- GPU profiling;
- device-loss handling.

## 7. Physics and audio

Physics and audio can begin as integrations with mature libraries behind stable NEXUS APIs. Reimplementing these engines is not necessary for the first game prototype. Define deterministic simulation requirements and platform-specific audio behavior.

## 8. Multiplayer

Support client prediction, server authority, interpolation, state replication, lag compensation hooks, and versioned network messages. Do not promise cheat prevention from the language alone.

## 9. Editor and hot reload

A serious game workflow needs:
- scene hierarchy and inspector;
- asset browser/importer;
- material and animation tools;
- play-in-editor;
- hot reload for code and assets where safe;
- frame debugger and profiler;
- build/export pipeline.

Hot reload must define which changes can be applied safely. Structural type changes may require restarting a world or process.

## 10. Recommended first game milestone

Build a small 2D sample with input, sprites, audio, collision, asset loading, and packaging. Then build a 3D sample with camera, meshes, materials, lighting, and GPU profiling. Only after those should a full editor be scoped.

---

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

---

# 12 — Toolchain and Ecosystem

**Status:** partly built. Sections 1 and 2 say what exists. Of section 3 there are only the documentation generator (`nexus doc`) and the test runner (`nexus test`); section 4 is not started; of section 5, a module that has not changed is not compiled again by `clang`, and there is no parallel compilation, cross-compilation, or build script. The as-built account of packages is `20-v0.1-scope.md`, "Packages".

## 1. CLI

What exists: `nexus build`, `run`, `test`, `check`, `emit-ir`, and `emit-llvm`, for one `.nx` file or for the package of the current directory, and `nexus new`, `get`, `list`, `doc`, and `serve` for packages (section 2). A build is optimized unless `--quick` is given to `build`, `run`, or `test`, so there is no `--release`; `--quick` builds in a fraction of the time, and the program it makes runs slower. The commands proposed at first, of which `fmt`, `lint`, `bench`, and `profile` do not exist and `package add` became `nexus get`:

```bash
nexus new app
nexus run
nexus build --release
nexus test
nexus fmt
nexus lint
nexus doc
nexus bench
nexus profile
nexus package add example/library
```

## 2. Package manager

What exists, as five steps (see `20-v0.1-scope.md`, "Packages"): a package is a directory with a file `nexus.mod`, which says the path of the package, its main file, and the packages it requires, each with a version or with the directory it is in. `import "path"` names a file of a package by the path of the package, as in Go. `nexus build`, `run`, `test`, and `check` without a file work on the package of the current directory, and `nexus new <name>` makes one. `nexus get <path>` fetches a package with `git` from the address that its path is, at a tag `v1.2.0`, into a cache on the machine, and `nexus.sum` keeps a SHA-256 of each version. `nexus get` and `nexus list` say which packages have `unsafe` blocks and C code. `nexus doc` writes what a package declares with `pub`, with its comments, as one page of Markdown. `nexus serve` is a site that shows that documentation for any package it is asked for, and a proxy that `nexus get` reads through `NEXUS_PROXY`; it keeps what it fetched.

One program has one version of a package: if two packages require different versions of a third, `nexus get` refuses and says which. What does not exist: a way to have both or to choose the higher one, sums checked at every build, signatures, an audit of dependencies, a public record of sums, and a `nexus serve` that anybody runs: the program is there, and no machine with a name has it.

The design is Go's and not a central registry: the path of a package is the address of its repository, a version is a tag of it, `nexus.mod` lists the versions, and `nexus.sum` keeps their sums. It needs no server; a proxy is something a team or the project may add.

Required properties:
- semantic versioning;
- lockfiles;
- checksums and package signatures;
- dependency audit;
- reproducible builds;
- offline cache;
- workspace/monorepo support;
- platform and feature selection;
- supply-chain provenance.

## 3. Developer tools

- Language Server Protocol implementation;
- formatter;
- linter and static analyzer;
- debugger integration;
- profiler and flamegraph export;
- documentation generator;
- test runner;
- benchmark harness;
- package registry;
- migration tool.

## 4. IDE support

Start with editor-neutral LSP and Debug Adapter Protocol support. Provide VS Code support first if resources are limited, but avoid hard-coding language semantics into one editor.

## 5. Build system

Support incremental builds, dependency graph caching, parallel compilation, cross-compilation, build scripts with sandboxing, and reproducible output.

---

# 13 — FFI and Platform Abstraction

**Status:** section 2.1 says what of the FFI is built (the full account is `20-v0.1-scope.md`, section 10, stage 4); the rest is the proposal. Of section 4, `std` has clocks, threads, files, and sockets, and no memory mapping, dynamic libraries, signal handling, or GPU surfaces. The platforms are macOS Apple Silicon and Linux x86-64; Windows is not supported.

## 1. Why FFI matters

A new language cannot recreate every operating-system API, GPU driver, codec, database client, and game middleware. Interoperability is essential for adoption.

## 2. Initial FFI

Prioritize C ABI:
- calling conventions;
- struct layout;
- alignment and padding;
- ownership transfer;
- callbacks;
- error mapping;
- opaque handles;
- thread-safety contracts.

C++ interoperability can be layered through generated bindings or C-compatible wrappers. Do not promise unrestricted C++ ABI compatibility in the first release.

## 2.1 What the bootstrap compiler has (v0.3)

A first part of this is implemented; `docs/20-v0.1-scope.md` section 10, stage 4, has the details and the limits.

```nexus
extern "stdlib.h" fn getenv(name: str) -> Ptr                        // the C library, checked against its header
extern "z" "zlib.h" fn crc32(crc: i64, data: Ptr, len: i32) -> i64   // a library, linked with -lz
extern fn snprintf(out: Ptr, room: i64, format: str, ...) -> i32     // any number of further arguments
extern fn qsort(base: Ptr, count: i64, size: i64, order: Ptr)        // calls a function back

struct Summary { least: f64, most: f64, mean: f64 }
extern "ffi.c" fn summarize(values: Ptr, count: i32) -> Summary      // a C file; a struct by value

extern "limits.h" fn int_max() -> i32 = "INT_MAX"                    // a C expression, here a constant
extern "time.h" fn year(of: Ptr) -> i32 = "((struct tm *)of)->tm_year + 1900"  // a field of a C struct

fn checksum(text: &String) -> i64 {
    unsafe { crc32(0, string_ptr(text), string_len(text)) }
}

fn by_size(a: Ptr, b: Ptr) -> i32 {
    let x: f64 = unsafe { ptr_get(a) }
    let y: f64 = unsafe { ptr_get(b) }
    if x < y { 0 - 1 } else if x > y { 1 } else { 0 }
}

fn sort(values: &mut List<f64>) {
    unsafe { qsort(list_ptr(values), list_len(values) as i64, 8, fn_ptr(by_size)) }
}
```

From the list above: calling conventions and struct layout are left to the C compiler, which compiles a small function for each call that needs it, and the optimizer then puts that function inline; callbacks are functions of plain values, named with `fn_ptr`; an opaque handle is a `Ptr`, which NEXUS code can hold and compare, and read only in `unsafe`. Ownership transfer, error mapping, and thread-safety contracts are not expressed: the safe function that wraps a call is where they are kept by hand.

A function of the program that C code only carries, and does not call, goes through as an address: `fn_to_ptr(handler)` gives a `Ptr`, and `unsafe { ptr_to_fn(address) }` takes the function back where its type is written. A function with state goes the same way with `bound_into_ptr` and, in `unsafe`, `ptr_into_bound`; `std/task` hands a task to its thread like this. The HTTP server did so with its handler before it was built on `std/task`. A borrowed part of a string, `&text[a..b]`, has an address and a length for C code, from `string_ptr` and `string_len`, but no 0 byte after it, so `string_cstr` refuses it.

A string given to C with `string_ptr` or `string_cstr` is only read: the 0 byte after its text is kept there by whatever changes the string, so threads that share a borrow of one string can each give it to C.

One limit found by the standard library: a struct with a `Drop` cannot cross to C by value. A second one is gone: a C file that modules in two directories name (`"h.c"` and `"../h.c"`) is compiled once.

## 3. Safety boundary

Foreign pointers and callbacks are unsafe unless wrapped by a verified safe interface. Document lifetime, aliasing, thread affinity, and error behavior.

## 4. Platform layer

Abstract clocks, threads, files, sockets, memory mapping, dynamic libraries, signals, and GPU surface creation. Keep platform-specific behavior visible where it affects correctness or performance.

## 5. ABI policy

Do not freeze a public stable ABI prematurely. Initially use static linking or versioned runtime interfaces. Define ABI stability only after object layout, generics, exceptions/unwinding, and async task representation are mature.

---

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

---

# 15 — Testing and Benchmark Strategy

> This document is the strategy. What was measured is six programs, an HTTP server, a service, and the time to compile, against Rust and Go; and, against Elixir on Linux, the HTTP server, one message to 10,000 waiting clients, and WebSocket rooms (`benchmarks/`, with results in `benchmarks/results/`); no benchmark there compares with C. The fuzzer covers readers of bytes from outside, not the compiler; WebSocket has no fuzz target and was checked with Autobahn, by hand (`30-websocket-pubsub.md`, section 9).

## 1. Test layers

- lexer and parser unit tests;
- AST and semantic tests;
- type-system positive and negative tests;
- IR verifier tests;
- optimizer correctness tests;
- codegen conformance tests;
- runtime and memory tests;
- concurrency stress tests;
- FFI integration tests;
- cross-platform CI;
- fuzzing and property-based tests;
- end-to-end sample applications.

## 2. Benchmark languages

Compare with Rust and Go for core language, memory, and server workloads; add Elixir for actor and supervision workloads; add C or C++ for game-frame and GPU workloads once those exist. Use equivalent algorithms and carefully documented configurations. Include established libraries where relevant and disclose when comparisons are not apples-to-apples.

## 3. Workloads

- CPU arithmetic and branch-heavy work;
- JSON and binary parsing;
- HTTP throughput and latency;
- database client workload;
- file processing;
- task scheduling;
- actor messaging;
- memory allocation and retention;
- game frame time and simulation (post-1.0);
- GPU kernel throughput (post-1.0);
- distributed message delivery (post-1.0).

## 4. Metrics

- compile time;
- executable size;
- throughput;
- p50/p95/p99 latency;
- peak RSS;
- allocations per operation;
- CPU utilization;
- task scheduling overhead;
- frame time and frame-time variance (post-1.0);
- GPU utilization and transfer overhead (post-1.0);
- energy per completed operation where measurable.

## 5. Fairness rules

Pin compiler versions, runtime settings, hardware, operating system, workload size, warm-up, repetitions, and statistical method. Publish source code and raw results. Never use one microbenchmark as proof of general superiority.

## 6. Release gates

A release candidate must pass correctness, memory safety, concurrency, fuzz, platform, and regression suites. Performance regressions need budgets and documented exceptions.

---

# 16 — Roadmap and Team Plan

## 1. Phases

### Phase 0 — Research and design
Deliverables: language charter, semantics decisions, type and memory prototypes, risk register, ADRs.

### Phase 1 — Frontend
Deliverables: lexer, parser, AST, diagnostics, module graph, basic type checker.

### Phase 2 — Core compiler
Deliverables: typed IR, verifier, simple optimizer, first native executable.

### Phase 3 — Safe memory subset
Deliverables: ownership/region analysis prototype, destruction rules, safety tests.

### Phase 4 — Runtime and concurrency
Deliverables: task runtime, structured concurrency, scheduler, async I/O, channels.

### Phase 5 — Standard library and tooling
Deliverables: package manager alpha, formatter, test runner, LSP alpha, docs.

### Phase 6 — Server profile
Deliverables: HTTP, async I/O integration, observability, maintained sample services.

### Phase 7 — Production hardening and 1.0
Deliverables: security review, compatibility policy, release candidate, 1.0.

### Post-1.0 directions
Not scheduled: GPU and SIMD prototype, 2D then 3D game runtime, remote messaging and cluster support, embedded targets.

Phases 0–3 correspond to the v0.1–v0.3 milestones. A go/no-go decision is made after Phase 3, before runtime and concurrency work begins.

As it went: Phases 0 to 3 are done and evaluated in `22-v0.3-evaluation.md`. The project owner ordered the concurrency work to start with that decision still open. Of Phases 4 to 6, threads, channels, the standard library, packages, a test runner, documentation, HTTP/1.1, and sample services are built; a scheduler, a formatter, and a language server are not, and of observability there is a log. `24-production-plan.md` has the order of the rest.

## 2. Indicative schedule

Phases 0–3 are covered in detail by the v0.1–v0.3 milestones in `20-v0.1-scope.md`: roughly 9–12 months for one experienced developer. The decision to continue is made there, against the kill criteria in `00-positioning.md`.

A production-oriented 1.0 limited to the core language, runtime, standard library, tooling, and server profile is a multi-year effort: plan for 3–5 years with a small experienced team. For reference, Go took about five years from first design to 1.0 with a funded team, and Rust took about nine. A solo developer should treat v0.3 as the goal and 1.0 as contingent on attracting contributors.

GPU, game, and distributed work is not included in these figures. A complete competitive game engine is a separate multi-year effort.

## 3. Suggested team roles

- language architect;
- compiler/IR engineers;
- type-system and static-analysis engineer;
- runtime/concurrency engineers;
- standard-library/platform engineer;
- GPU/graphics engineer (post-1.0);
- developer-tools engineer;
- QA/fuzzing/security engineer;
- technical writer and release engineer.

One person may cover multiple roles in an early prototype, but review responsibilities should remain explicit.

## 4. Risk management

Highest risks:
- second-class borrows proving too restrictive for common code (see the kill criteria in `00-positioning.md`);
- memory model complexity;
- interaction between ownership and async tasks;
- compiler correctness;
- runtime portability;
- GPU abstraction leakage;
- scope expansion into a full game engine;
- insufficient ecosystem adoption.

Mitigation: small milestones, executable prototypes, formal invariants, ADRs, external review, and hard release gates.

---

# 17 — Repository Structure and TDD

**Status:** the target layout and way of working. The text under the tree in section 1 and the last paragraph of section 4 say what exists today.

## 1. Proposed monorepo

```text
nexus/
  compiler/
    lexer/
    parser/
    ast/
    resolve/
    types/
    effects/
    ownership/
    ir/
    optimizer/
    codegen/
  runtime/
    memory/
    task/
    scheduler/
    sync/
    io/
    actor/
    diagnostics/
  std/
    core/
    collections/
    io/
    net/
    async/
    math/
  profiles/
    server/
    system/
    ai/
    game/
    distributed/
    embedded/
  tools/
    cli/
    fmt/
    lint/
    lsp/
    debugger/
    profiler/
    package/
  tests/
    compiler/
    semantics/
    memory/
    concurrency/
    integration/
    fuzz/
  benchmarks/
  examples/
  docs/
```

This is the target layout. The repository today is a Rust workspace with one crate, `compiler/`, whose parts are files of `compiler/src`: `lexer`, `parser`, `ast`, `check` (names and types), `lower` and `nir` (the IR), `verify`, `own` and `borrow` (ownership), `llvm` and `cshim` (code), `package`, `fetch`, `doc`, and `serve` (packages), `main`, `lib`, and `diag` (the command and its messages), and `runtime.c`. Beside it are `std/` and `packages/` in NEXUS, `tests/`, `fuzz/`, `examples/`, `tutorial/`, `benchmarks/`, `scripts/`, `deploy/`, `diagrams/`, `assets/`, `webapp/` (the website), and `docs/`. `effects/`, `tools/`, and `profiles/` do not exist. The `ai`, `game`, `distributed`, and `embedded` profiles are post-1.0.

## 2. Test-driven development cycle

For every language feature:
1. write a feature proposal and semantic rule;
2. add positive and negative compile tests;
3. define diagnostics;
4. implement parser and semantic support;
5. add IR representation and verifier rules;
6. implement code generation/runtime support;
7. add regression, fuzz, and benchmark coverage;
8. update language reference and migration notes.

## 3. Feature acceptance template

- User problem:
- Proposed syntax:
- Formal semantics:
- Type-system impact:
- Memory-safety impact:
- Concurrency impact:
- IR changes:
- Runtime changes:
- Diagnostics:
- Tests:
- Performance budget:
- Security review:
- Backward-compatibility impact:

## 4. CI gates

Every pull request should run formatting, linting, unit tests, compiler conformance tests, IR verification, runtime tests, and a representative benchmark smoke suite. Nightly CI should run fuzzing, stress tests, and broader platform matrices.

Today a push to `master` and every pull request run `cargo test` on macOS Apple Silicon and Linux x86-64, and on Linux also the fuzzer for 20 seconds a target, the tests of `std/aws` against a stand-in, and the tests against PostgreSQL, MySQL, and Redis. Formatting, linting, benchmarks, a nightly run, the Autobahn test of WebSocket, and the check of the website are not there; the benchmarks are started by hand.

---

# 18 — Architecture Decision Records (Initial Register)

These are decision topics, not final decisions. Each must be resolved through an ADR with alternatives, evidence, and consequences.

Where the compiler has already taken a direction: ADR-001 as proposed; ADR-002 decided; ADR-003 threads owned by a group, without actors (`25-concurrency-threads.md`; what a failure does is in `26-failure-isolation.md`); ADR-004 one level, NIR; ADR-005 LLVM; ADR-009 sums in `nexus.sum`, without signing; ADR-011 Rust. ADR-012 is not confirmed by the owner.

## ADR-001: Memory model
Options: borrow/affine model, region-first model, hybrid ownership and managed heap. Evaluate usability, soundness, compile time, runtime overhead, and async interaction.

**Proposed direction:** unique ownership, second-class borrows, and regions with checked handles; reference counting as a library; no tracing collector. To be validated by v0.2–v0.3.

## ADR-002: Type system
Options: nominal types with traits, structural interfaces, or a constrained hybrid. Define generics, variance, dynamic dispatch, and compile-time evaluation.

**Decided (2026-12-26, project owner):** nominal traits with explicit `impl`. A type implements a trait only where an `impl Trait for Type` says so, and a type parameter names the traits it needs, as in `fn show_all<T: Show>(...)`. Dispatch is static: the compiler makes one copy of a generic function for each type it is used with. Dynamic dispatch is a later, separate step, to be added if the v0.3 HTTP server needs it. It did not, and neither did the database interface (`24-production-plan.md`). Variance and compile-time evaluation remain open.

## ADR-003: Concurrency model
Options: structured tasks plus actors, actor-first, or task-only core with actor library. Define cancellation, failure, and scheduling semantics.

## ADR-004: IR design
Define number of IR levels, ownership representation, effects, task operations, debug information, and verification invariants.

## ADR-005: Backend strategy
Bootstrap with LLVM or another established backend; decide when a direct backend is justified.

**Proposed direction:** LLVM only, through 1.0.

## ADR-006: Runtime linkage
Choose static/minimal runtime, optional full runtime, and ABI boundaries.

## ADR-007: GPU strategy
Post-1.0. Choose portable abstraction, native backends, shader language, and kernel compilation pipeline.

## ADR-008: Game architecture
Post-1.0. Choose ECS storage model, render graph design, asset format strategy, and physics/audio integration policy.

## ADR-009: Package trust
Choose registry signing, provenance, sandboxing, dependency resolution, and offline behavior.

## ADR-010: ABI and compatibility
Define when ABI stability is promised and how language editions and standard-library compatibility work.

## ADR-011: Implementation language
Choose the language the bootstrap compiler is written in and whether self-hosting is a goal.

**Proposed direction:** Rust; self-hosting is not a 1.0 goal.

## ADR-012: Positioning
Confirm the target user and thesis in `00-positioning.md`. This decision precedes all others.

---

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

---

# 20 — v0.1 to v0.3 Scope

**Status:** v0.1 to v0.3 are done (sections 8 to 10). Sections 1 to 7 are the scope as it was set, when this was the only work that should start before the thesis in `00-positioning.md` had been tested. Sections 8 to 10 are a log: what they say is missing, and the limits they list, are those of the time each part was written. What was built after v0.3, the parts of `24-production-plan.md` included, is logged at the end of section 10, each part as it stood when it was written. M8 is logged in `26-failure-isolation.md`, M9 in `29-waiting-connections.md`, M10 in `30-websocket-pubsub.md`, and the threads that are kept (the first item of M11) in `25-concurrency-threads.md`, section 3. What is built and what comes next is in `24-production-plan.md`, "Where it stands".

## 1. Purpose

Reach a running compiler quickly, then use it to test the memory-model thesis. Everything outside this document is deferred until v0.3 passes its exit criteria.

## 2. Fixed choices for these milestones

| Topic | Choice | Reason |
|---|---|---|
| Implementation language | Rust | algebraic data types, mature LLVM bindings, good tooling |
| Backend | LLVM | already the proposed bootstrap backend in `06-compiler-and-ir.md` |
| Platform | macOS Apple Silicon, and Linux x86-64 since stage 6 of v0.3 | two are enough to show what depends on the platform |
| Runtime | none beyond libc and a panic handler | no scheduler, no async |
| Memory model | unique ownership, second-class borrows, arenas | see `00-positioning.md` |
| Integers | overflow traps; wrapping is an explicit operation | simplest safe default |
| Tooling | `nexus build`, `nexus run`, `nexus test` only | no package manager, no LSP |

## 3. v0.1 — it runs (target: 3 months solo)

In scope:
- lexer, parser, AST, readable diagnostics with source locations;
- `fn`, `let`, `let mut`, `if`, `while`, `loop`, `return`;
- `i32`, `i64`, `f64`, `bool`, string literals;
- `struct`, `enum` with payloads, exhaustive `match`;
- single-file programs, `print`, process exit code;
- typed IR with a verifier, lowered to LLVM, native executable.

Exit criteria:
- 50 or more passing compile-and-run tests and 50 or more expected-error tests in CI;
- three sample programs: FizzBuzz, a recursive expression evaluator, a tokenizer for a small language.

## 4. v0.2 — it is safe (target: +3 months)

In scope:
- heap allocation with unique ownership, moves, deterministic destruction;
- second-class borrows (shared and exclusive) checked by the compiler;
- `String`, growable list, generics by monomorphization;
- `Result`, `Option`, and `?`;
- modules and multi-file builds.

Exit criteria:
- negative tests for use-after-move, use-after-free, double free, and aliasing violations all rejected at compile time;
- a JSON parser and a hash map written in safe NEXUS.

## 5. v0.3 — the thesis is tested (target: +3 to 6 months)

In scope:
- arenas with checked handles; reference-counted shared type as a library;
- traits or interfaces (resolve ADR-002 first);
- C FFI sufficient to call libc and one external library;
- benchmark harness comparing with Rust and Go on parsing, collections, and allocation-heavy workloads;
- Linux x86-64 as a second platform.

Exit criteria:
- a small HTTP/1.1 server (blocking I/O, thread per connection is acceptable) written in safe NEXUS except for the FFI layer;
- benchmark results published with source and raw data;
- a written evaluation against the kill criteria in `00-positioning.md`.

## 6. Explicitly out of scope until v0.3 passes

Async tasks and the scheduler, actors, effects, the package manager, LSP, incremental compilation, Windows, optimization passes beyond what LLVM provides, and everything in documents 08, 09, and 10.

## 7. After v0.3

If the kill criteria are not triggered, continue with Phase 4 in `16-roadmap-and-team.md` (runtime and structured concurrency). If they are, either change the memory model and repeat v0.2–v0.3, or close the project as a completed learning exercise.

## 8. Status of v0.1

v0.1 is complete on macOS Apple Silicon. Source files use the `.nx` extension.

Implemented in `compiler/` and covered by `cargo test`:
- lexer, parser, and type checker with source-located diagnostics;
- every language feature listed in section 3, plus `as` casts between numeric types, compound assignment, and `break`/`continue`;
- NIR, the typed NEXUS IR: a control-flow graph of basic blocks over typed locals, printed by `nexus emit-ir`;
- a verifier that checks every NIR function before code generation, with its own unit tests;
- native executables through textual LLVM IR compiled by `clang`, so no LLVM library has to be installed;
- run-time traps, reported with the source line, for integer overflow, division by zero, out-of-range narrowing casts, and failed `assert`;
- built-in functions `print`, `assert`, `str_len(s)`, and `str_byte(s, index)`;
- the commands `nexus build`, `run`, `test`, `check`, `emit-ir`, and `emit-llvm`;
- `nexus test <file.nx>`, which runs every function named `test_...` in its own process and reports each result;
- 71 compile-and-run tests in `tests/run`, 87 expected-error tests in `tests/errors`, and tests of the `test` command in `tests/testcmd`;
- the three sample programs in `examples/`, plus `hello.nx`;
- CI on GitHub Actions (`.github/workflows/ci.yml`), which runs `cargo test` on macOS.

Known limits, to be addressed by later milestones:
- a type cannot contain itself, because there is no boxed or list type yet;
- `str` literals are immutable and cannot be sliced or compared; the owned `String` type from v0.2 covers building and comparing text;
- `print` takes one value and prints `f64` with six significant digits;
- patterns bind enum payloads by name only; nested patterns are not supported;
- there are no methods, generics, modules, or closures;
- only macOS Apple Silicon has been tested.

## 9. Status of v0.2

v0.2 meets both of its exit criteria, and the limits that its stages recorded along the way are closed. Seven stages are implemented and covered by `cargo test`: the ownership core, generics, moves out of fields, the growable list, `Option`, `Result`, and `?`, modules, and the JSON parser and hash map written in NEXUS.

Done:
- `String`, an owned, growable byte string on the heap. `str` remains the type of a literal.
- Unique ownership with moves. A type that owns heap memory (`String`, or a struct or enum that contains one) is moved by assignment, by passing it to a function, and by returning it. Every other type is still copied.
- Deterministic destruction. A value is freed when its owner goes out of scope, when it is overwritten, and on every early `return`, `break`, and `continue`. The compiler decides this statically; there are no run-time drop flags.
- Second-class borrows. A parameter is declared `&T` (read) or `&mut T` (read and write), and the caller writes `&x` or `&mut x`. A borrow can only be written as a call argument, so it cannot be stored, returned, or outlive the call. No lifetime annotations exist.
- Compile-time rejection of use after move, a move inside a loop, a move out of a borrowed value, writing through a `&` borrow, and two arguments of one call that alias when one of them is `&mut` or a move.
- The ownership analysis runs on NIR (`compiler/src/own.rs`), after the first verifier pass and before LLVM generation. The verifier runs again on its output.
- The runtime is now C (`compiler/src/runtime.c`), embedded in the compiler and compiled with each program. With the environment variable `NEXUS_LEAK_CHECK=1`, a program exits with code 102 if it ends with heap memory still allocated. The test suite sets it for every program.
- Built-in functions: `string_new`, `string_from`, `string_clone`, `string_len`, `string_byte`, `string_eq`, `string_push`, `string_push_str`, `string_append`, `string_slice`; `print(&s)` prints a `String`.
- Numbers and text. `string_push_int` and `string_push_float` append a number; a float is written as the shortest text that reads back as the same number. `string_to_int` and `string_to_float` read a whole string as a number and return an `Option`.
- Character literals. `'a'` is the byte value of one ASCII character, an integer, so it can be compared with a byte of a string and used as a `match` pattern. The escapes are `\n`, `\t`, `\r`, `\0`, `\\`, `\'`, and `\"`. A float literal may have an exponent without a fraction, as in `1e21`.
- `equal(&a, &b)` and `hash(&value)` work on every type. They compare and hash a value part by part: the fields of a struct, the variant and payload of an enum, the elements of a list. They are the one operation a type parameter has, so a generic container can use any type as a key. `hash` is never negative, and equal values have equal hashes.
- Generics by monomorphization. Functions, structs, and enums take type parameters, as in `fn id<T>(x: T) -> T` and `enum Option<T> { Some(T), None }`. The compiler creates one instance for each set of type arguments that the program uses, named like `Option<i32>`.
- Type arguments are inferred. At a call, a struct literal, or a variant, they come from the argument types and from the type the context expects, as in `let x: Option<i32> = Option.None`. They are written out only in type positions.
- A generic function is checked once where it is declared, with its type parameters left open. There a type parameter supports no operations and counts as a type that owns memory, so a generic function that compiles is type-correct and memory-safe for every type it is used with. The ownership analysis runs on this open form as well as on the instances.
- Moves out of fields. A field of a struct that the function owns can be moved out, as in `let name = user.name`, and a `match` on such a field can bind an owned payload. The other fields stay usable, the moved field can be assigned again, and the struct as a whole cannot be used until it is. The analysis tracks each field that owns memory separately, so at the end of the scope only the fields that are still held are destroyed.
- `List<T>`, a growable list on the heap that owns its elements. The built-in functions are `list_new()`, `list_push(&mut xs, value)`, `list_pop(&mut xs)`, `list_len(&xs)`, and `list_swap(&mut xs, a, b)`.
- An element is a place, written `xs[i]`, like a field. It can be read if its type is copied, assigned, and passed with `&` or `&mut`, as in `string_push(&mut names[0], 33)`. No borrow of an element is ever stored, so a list cannot change while one of its elements is in use. An index out of range and a pop from an empty list stop the program with a message.
- A type may contain a list of itself, as in `struct Tree { kids: List<Tree> }`, which is how recursive data is written.
- `Option<T>` and `Result<T, E>` are built in, with the variants `Option.Some(value)`, `Option.None`, `Result.Ok(value)`, and `Result.Err(error)`. They are ordinary generic enums, so `match` and ownership work on them as on any other enum.
- `value?` gives the value inside `Some` or `Ok`. On `None` or `Err` the function returns that `None` or `Err` at once, after destroying what it still holds. The function must return the same kind, and for a `Result` the same error type.
- Modules. A program can span several files. `import util.text` loads `util/text.nx` from the directory of the main file, once, however many files import it. A module may import other modules, and two modules may import each other.
- Each file has its own names. A declaration marked `pub` can be used, by its short name, in the files that import its module; everything else is private to its file, so two modules can use the same private name. An import is not passed on unless it is written `pub import`: a file sees only the modules it imports itself. A module cannot see the main file.
- Compile errors name the file they are in, and a run-time error in a module names the module's file as well as the line. `nexus test` runs the `test_` functions of the main file and of every module it loads.
- Patterns that leave the value in place. A `match` on an enum that is borrowed, or that is an element of a list, can name a payload that owns memory, as in `Json.Text(s) => print(&s)`. The value is not moved: the name is a borrow of the payload, and it can be written through if the enum can be. Until the arm ends, the enum and everything that contains it cannot be assigned, borrowed with `&mut`, or moved, so the variant cannot change while its payload is in use. A payload of a copied type is still copied.
- A hash map and a JSON parser written in NEXUS, in `examples/json`. `map.nx` (143 lines) is a hash map that is generic in its key and its value, with insert, find, remove, and growth. `json.nx` (517 lines) parses a whole RFC 8259 document into a tree, with escapes, surrogate pairs, a check that strings are valid UTF-8, number syntax, a nesting limit, and error positions, and writes a tree back as text. A number is read to the nearest `f64` and written so that it reads back as the same number. Both use only the safe language, with no `unsafe` block and no C function. `json_test.nx` checks 78 lines of output over valid and invalid documents, and every program runs under the leak check.
- Tests: 182 compile-and-run tests and 255 expected-error tests in single files, 44 programs with modules in `tests/modules`, of which 26 must be rejected, and 3 programs in `examples/json`. Ownership accounts for 35 and 33 of the single-file tests, generics for 12 and 32, moves out of fields for 11 and 15, lists for 18 and 30, `Option`, `Result`, and `?` for 8 and 13, patterns in place for 7 and 12, character literals, number conversion, `equal`, and `hash` for 6 and 11.

Each limit that an earlier stage recorded has since been closed:
- Taking a value out of something borrowed. `exchange(&mut place, value)` puts a new value in and returns the old one, so a function that takes `&mut User` can take the name and leave another.
- Methods. `value.function(args)` is another way to write `function(value, args)`. The value is passed the way the first parameter asks for: borrowed for `&T` and `&mut T`, moved or copied otherwise. Any function can be called this way, as in `names.list_push(name)`.
- Type arguments at a call, as in `list_new<i32>()` and `id<i64>(5)`. They are still inferred when they are left out.
- Taking an element out of a list. `list_remove(&mut xs, i)` returns the element at `i` and closes the gap. `list_try_pop(&mut xs)` returns an `Option` instead of stopping the program on an empty list.
- Two elements of one list in one call, as in `join(&mut xs[i], &xs[j])`. The indexes are compared when the program runs, and the program stops with a message if they are the same element.
- Errors of different types. In a function that returns `Result<T, AppError>`, `?` on a `Result<U, ParseError>` wraps the error in the one variant of `AppError` that holds a `ParseError`. `ok_or(option, error)` turns an `Option` into a `Result`, so `ok_or(found, error)?` works in a function that returns a `Result`.
- Names with their module. `shapes.area(...)`, `shapes.Rect { ... }`, the type `shapes.Rect`, and the pattern `shapes.Shape.Dot` name a declaration of the imported module `shapes`. A nested module is named by its last part, and `import geometry.shapes as round` gives it another name. Two imports may export the same name; using it without the module is then an error that says which two modules to choose from. A declaration of the file itself wins over an imported one.
- Re-export. `pub import shapes` passes the exports of `shapes` on to the files that import this one.
- Repeated builds. The executable built from a program is kept, and a build of the same program copies it instead of running clang again. On the JSON tests this takes `nexus run` from 0.9 s to 0.1 s. The environment variable `NEXUS_NO_CACHE` turns this off.

- Borrows passed on. A borrowed name is passed to a borrowing parameter as it is, as in `string_len(s)`, and so is a field or an element of the value it refers to, as in `list_len(b.items)`. Writing `&` is still accepted.
- Type arguments from later use. `let mut xs = list_new()` takes its element type from the statements that use `xs` later in the block, such as `list_push(&mut xs, 1)`. The same holds for any generic call or variant in a `let` without a type.
- Ordering, copying, and printing any value. `compare(&a, &b)`, `clone(&value)`, and `to_string(&value)` are defined for every type, like `equal` and `hash`, so a generic function can sort, copy, and print values of type `T`. `print(&value)` prints any value, as in `Shape.Many([Point { x: 1, y: 2.5 }])`.
- Patterns inside patterns. `Result.Err(AppError.Parse(e))` is one pattern. The parser rewrites such a `match` into nested ones, and the check for missing cases covers every level.
- One compiled unit for every file. A build compiles every source file to its own object file and keeps it. After a change to one file, clang compiles only that file again and the objects are linked. A test in the suite builds the JSON example, changes `map.nx`, and checks that exactly one object file is new.

Limits that remain:
- type parameters still have no bounds. The five built-in functions work on every type, but a program cannot declare its own operation for all types, and the order that `compare` gives cannot be changed for a type. v0.3 adds traits and bounds, see section 10;
- a type argument is taken from later use only for a `let` without a type, not for a field or an argument;
- in a `match` with patterns inside patterns, an arm that matches a number needs a `_` arm after it at the same level;
- the compiler still reads and checks every file on every build; only the work of clang is saved. An instance of a generic function is compiled with the file that declares the function, so a new use of `Map<K, V>` with other types compiles `map.nx` again. clang does not inline across files. (Since 2026-12-29 the files are compiled several at once, a very large file is compiled in parts, and `--quick` leaves the optimization out: see "Time to compile" in `README.md`.)

What writing the JSON parser and the hash map showed:
- The language could not express them at first. Nothing could read a `String` or a list inside a borrowed enum, so a tree could not be walked through a borrow. Patterns that leave the value in place were added for this. The work also found one compiler bug, a value that owns memory and is discarded at the end of a `match` arm.
- A lookup cannot return a borrow, so `map_find` returns the index of an entry and the caller writes `m.entries[i].value`. This works and stays safe, but it exposes the layout of the map to its users.
- Reaching a value three levels down in a JSON tree takes three nested `match` expressions, each with arms for the cases that do not apply. `json_number_at` and `json_text_at` shorten the common case by returning copies. This is the main cost of second-class borrows found so far, and v0.3 has to measure it on larger programs.
- Four smaller gaps showed up and are now closed. A copied argument, as in `unlink(&mut m, m.entries[i].hash, i)`, is read before the call, so it may come from a place that another argument borrows with `&mut`. Keys can be of any type, through `equal` and `hash`. Bytes are written as character literals instead of numbers. Numbers are converted by `string_to_float` and `string_push_float`, and a string can be sliced.

Next is v0.3, the test of the thesis, described in section 5.

## 10. Status of v0.3

The eight stages of v0.3 are done and its three exit criteria are met. The evaluation is in `22-v0.3-evaluation.md`; the decision that section 7 asks for is the project owner's. (Since then the owner ordered Phase 4 to start, as M4 of the production plan; the target user, the thesis, and the names are still not confirmed.) The stages, in order:

1. arenas with checked handles — done;
2. a reference-counted shared type — done;
3. traits — done, with static dispatch;
4. the C FFI — done;
5. the HTTP/1.1 server — done, and the four gaps in the language that it showed are closed;
6. Linux x86-64 as a second platform — done;
7. the benchmarks against Rust and Go — done, see below;
8. the written evaluation against the kill criteria — done, in `22-v0.3-evaluation.md`. It finds that no criterion says stop, that the third was not tested, and that the check of returned borrows has to become one analysis before Phase 4.

Of the four things that the evaluation asks for before Phase 4, the first two are done: see "After stage 8" below. The tutorial of the third is written, `23-tutorial-for-go-developers.md`, with its task in `tutorial/`; it has not been given to anyone. The third and the fourth need people: Go developers to try it, and the owner for the target user, the thesis, and the names.

### Stage 1: arenas with checked handles

Done:
- `Arena<T>` is a built-in type that owns values of type `T`. `Handle<T>` names one of them. A handle is a plain value: it is copied, stored in fields and lists, and compared with `==`, and it owns nothing. A struct can therefore hold handles to values of its own type, which is how lists with links in both directions, trees with links to the parent, and graphs with cycles are written.
- `arena_new()`, `arena_add(&mut arena, value)`, which gives the handle, `arena_remove(&mut arena, handle)`, which gives the value back, `arena_has(&arena, handle)`, `arena_len(&arena)`, and `arena_handles(&arena)`, which gives a list of the handles of all values.
- `arena[handle]` names the value, like `list[index]`. It can be read, assigned, borrowed for a call, and matched in place. The ownership rules for list elements apply unchanged: a value is not moved out, a pattern that refers to a value locks the arena for the arm, and two values of one arena can be borrowed in one call, with a run-time check that the handles differ.
- Every use of a handle is checked. A slot of the arena has a generation number, and a handle holds the number its slot had when the value was added. `arena_remove` raises the number, so a handle to a removed value stops the program with `the value of this handle is not in the arena`, even after the slot holds a new value. No use of a handle reads freed memory.
- `equal`, `hash`, `compare`, `clone`, `to_string`, and `print` work on arenas and handles. A clone of an arena keeps the slots and generations, so a handle to a value names the copy of that value in the clone.
- `examples/graph.nx` is a graph with cycles and a breadth-first search. The tests add a doubly linked list, an expression graph, a tree whose nodes own arenas of children, and arenas in generic code.
- Tests: 7 compile-and-run tests, of which 3 must stop with a stale or repeated handle, and 9 expected-error tests. The totals are 189 and 264.

Limits:
- a handle does not record which arena it came from. Used with another arena of the same type, it names whatever value has the same slot and generation there, or stops the program. This is a wrong result, not unsafe memory;
- a generation is 32 bits. A slot that is filled and emptied 2^32 times can match an old handle again;
- an arena does not give memory back until it is destroyed; empty slots are reused;
- every `arena[handle]` costs a bounds check and a comparison. The benchmarks of stage 7 measure this against the 10–15% limit of the kill criteria.

### Stage 2: the reference-counted shared type

Section 5 calls this type a library. A library cannot yet be given the means to write it, so `Shared<T>` is built into the compiler, like `List<T>` and `Arena<T>`.

Done:
- `Shared<T>` is a value on the heap with a count of its owners. `shared_new(value)` moves a value there, `clone(&shared)` gives another owner of the same value, and the value is destroyed with its last owner. `shared_count(&shared)` gives the number of owners.
- `*shared` names the value. A field of a shared struct and an element of a shared list or arena are written directly, as in `config.name` and `numbers[0]`, and `&shared` is accepted where a borrow of the value is wanted, as in `string_len(&text)`.
- Reading never copies. Writing through a `Shared`, as in `config.retries = 5`, `*count += 1`, or `&mut config.name`, changes this owner only: if there are other owners, the writer first gets its own copy of the value and the others keep the old one. The only owner writes in place. `shared_unique(&mut shared)` does this step on its own. The owner must be a place that can be written to, so a `let` without `mut` and a `&` borrow stay read-only.
- A value that owns memory cannot be moved out; it is borrowed or cloned. A pattern on `*shared` binds names in place, and they only read.
- No owner can change what another owner sees, so a shared value cannot be made to point to itself. A program cannot build a cycle of `Shared` values, and counting never leaks. (Since M4 this holds only without a `sync.Mutex`: a mutex in a `Shared` lets a program put an owner of a value inside it, and that cycle is never released; see `04-memory-safety.md`.)
- The count is atomic, so that owners can later be in different threads.
- The last owner releases a value without recursion through other `Shared` values: a chain of a million links is destroyed in a loop.
- A type may contain a `Shared` of itself, as in `enum Tree { Leaf, Node(Shared<Tree>, i32, Shared<Tree>) }`. `examples/shared.nx` uses this for a tree whose versions share their unchanged parts.
- `equal`, `hash`, `compare`, and `to_string` work on the value inside.
- Tests: 2 compile-and-run tests, 1 example, and 11 expected-error tests. The totals are 191 and 275.

Limits:
- a write to a value with other owners copies the whole value, and the source does not show which writes copy. `shared_count` tells before the write;
- the atomic count is not tested with threads, because the language has none yet. The count of live heap blocks that the leak check uses is not atomic;
- a deeply nested value that does not go through `Shared`, such as a tree of `List` inside `List` a million levels deep, is still destroyed by recursion. `clone`, `compare`, and `to_string` are recursive for every type;
- there is no weak reference. It is not needed to break cycles, since there are none. (Until M4, see above.)

### Stage 3: traits

ADR-002 is decided: nominal traits with an explicit `impl`, and static dispatch first.

Done:
- `trait Name { fn method(self: &Self, ...) -> ... }` declares the methods a type must have. `Self` is the type that implements the trait. The first parameter of every method is `self`, passed as `Self`, `&Self`, or `&mut Self`.
- `impl Trait for Type { ... }` gives the methods for one type. The type can be a struct, an enum, a built-in type such as `i32`, or an instance such as `List<i32>`. The compiler checks that every method is there, that there are no others, and that each signature is the one the trait declares.
- A type parameter of a function names the traits it needs: `fn total<T: Shape>(...)`, or several with `+`. Inside the function, a value of type `T` has the methods of those traits and nothing more. A call of the function with a type that has no `impl` is an error at the call, and a generic function is still checked once on its own, before it is used.
- A method is called as `value.method(args)`, as `method(&value, args)`, or with the trait as `Trait.method(&value, args)`. The last form is needed only when two traits give a type a method of the same name.
- Dispatch is static. A method of an `impl` is an ordinary function, named like `Shape.area<Circle>`, and a generic function is compiled once for each type it is used with, so a call through a bound costs what a direct call costs.
- Traits follow the module rules: a `pub trait` can be implemented and used as a bound by the modules that import it, and `module.Trait` names it.
- `examples/traits.nx` shows shapes with two traits; the tests add a sort that takes its order from a trait, traits on values in lists and arenas, and traits across modules.
- Tests: 1 compile-and-run test, 1 example, 16 expected-error tests, and 2 programs with modules. The totals are 192, 291, and 46 programs with modules, of which 27 must be rejected.

Limits:
- no dynamic dispatch: values of different types cannot be put in one list through a trait; an enum does that;
- an `impl` is for one type. There is no `impl` for all `List<T>` whose `T` implements a trait;
- a trait method must take `self`, so a trait cannot declare a function such as `fn zero() -> Self`;
- a trait has no methods with a body of its own, no type parameters, and no trait it builds on;
- only functions have bounds. A generic struct or enum cannot require a trait of its type parameter;
- the built-in `equal`, `compare`, `hash`, `clone`, and `to_string` are not traits, so a type cannot replace them with its own.

### Stage 4: the C FFI

Done:
- `extern fn name(params) -> result` declares a function written in C. With nothing more, the function is in the C library. Texts in quotes after `extern` say where else it is, and there can be several: `"z"` is a library, linked with `-lz`; `"native/libthing.a"` is a library file next to the source file; `"pkg:name"` is an installed package whose options `pkg-config` gives (a name, not a path or a `.pc` file); `"framework:Name"` is a framework on macOS; `"file.c"` is a C file next to the source file, which the compiler compiles with the program and compiles again when it or anything it includes changes; `"file.h"` is a header that declares the function. `nexus build`, `run`, and `test` take `-L dir` and `-I dir` for libraries and headers that are somewhere else.
- The parameters and the result are values that C has too: `i32`, `i64`, `f64`, `bool`, the new type `Ptr`, an address, and structs whose fields are these. A parameter can also be a `str`, which C receives as a string that ends with a 0 byte. Everything else, such as a `String` or a borrow, is rejected at the declaration.
- A function with a header is checked against it. The compiler writes a small C function that includes the header and calls the real one, and the C compiler compiles it. So the C compiler converts each value to the type the header gives: a `size_t`, an `unsigned long`, a `float`, a `short`, or a `char` is declared with the type NEXUS has. A call with the wrong number of arguments, or with a number where the header has an address, is an error that names the line of the declaration. `nexus check` runs this check too.
- The small C functions cost nothing when the program runs. The C compiler turns them into LLVM IR, which is put into each module of the program, and the optimizer puts them inline: the executable calls `strlen` itself.
- A declaration can end with a C expression: `extern "limits.h" fn int_max() -> i32 = "INT_MAX"`. The expression is what the small function computes, with the parameters under their names. This reaches what is not a function: a constant, a variable such as `errno`, a `sizeof`, a field of a C struct that NEXUS cannot declare (`"((struct record *)of)->level"`, also for a `char`, a `float`, an array, a union, or a bit-field), and the function at an address (`"((int32_t (*)(int32_t))function)(value)"`). The C compiler checks it against the headers.
- A struct is passed and returned by value. How that is done differs from one platform to the next, so here too the call goes through a small C function that the C compiler compiles. A NEXUS struct of numbers, `bool`, `Ptr`, and such structs has the layout of the C struct with the same fields. With a header, a struct result is checked: the call is the one the header declares, and the two structs must have the same size.
- `extern fn printf(format: str, ...) -> i32` declares a function that takes any number of further arguments. Each can be an `i32`, `i64`, `f64`, `bool`, `str`, or `Ptr`. With a header, the C compiler makes the call and checks the declared parameters.
- C code can call NEXUS functions. `fn_ptr(name)` gives the address of a function that takes and returns only `i32`, `i64`, `f64`, `bool`, `Ptr`, and structs of these, and C calls it like a C function; `qsort` sorts a list this way. `fn_ptr` of a C function gives the address of that function.
- `Ptr` is a value like an integer: it is copied, compared with `==`, stored in structs and lists, and printed. Safe code can make one and move it: `ptr_null()`, `ptr_is_null(p)`, `ptr_offset(p, bytes)`, `ptr_to(&value)` and `ptr_to_mut(&mut value)` for the address of a value, `list_ptr(&list)` for the first element of a list. Reading and writing through one is allowed only in `unsafe`: `ptr_get(p)` and `ptr_set(p, value)` for the types that C has too, at any address, aligned or not, and `ptr_read_i8`, `u8`, `i16`, `u16`, `u32`, `f32` and `ptr_write_i8`, `i16`, `u32`, `f32` for the C types that NEXUS has no type for. The built-in trait `CType` is the trait of the types that C has too; a generic function with `T: CType` can use these functions on a `T`.
- A C function can only be called inside `unsafe { ... }`, a block that otherwise is like any other. The compiler cannot check what C code does, so the block marks the places a reader has to check by hand. A function that wraps the call is an ordinary function, and the code that calls it needs no `unsafe`.
- Strings cross in these ways. `string_ptr(&text)` gives C the bytes without a copy, for a function that also takes the length. `string_cstr(&text)` is the same for a function that reads up to the first 0 byte, and stops the program if the string has a 0 byte in it, since C would then read only a part. `string_spare(&mut text, count)` makes room for `count` more bytes and gives their address, and after C has written there, `string_added(&mut text, count)` makes them part of the string. `string_from_ptr(p)` copies a C string into a new `String`, and `string_from_bytes(p, count)` copies `count` bytes, whatever they are.
- A string costs nothing more than before. `string_ptr` writes the 0 byte when C asks for the bytes, and first makes room for it if the string is full; a second call does not move the bytes. (Since the fourth part of the production plan, below, the 0 byte is written by whatever changes the string, and `string_ptr` writes nothing.) An earlier form kept one more byte for every string, which moved a string of 16 bytes into the next size of block and made the `alloc` benchmark 40% slower (187 ms against 132 ms); the full run of the benchmarks found it. After the change the five programs take 60, 121, 59, 131, and 72 ms, against 57, 119, 58, 132, and 70 ms in the recorded measurement, and an executable is 55 KB instead of 37 KB because the runtime has grown. The recorded results are left as they were.
- Two modules can declare the same C function, if the declarations agree. A declaration follows the module rules: `pub extern fn` can be called as `module.name` by the modules that import it.
- `examples/ffi.nx` reads an environment variable, computes a checksum with zlib's `crc32` through `zlib.h`, formats numbers with `snprintf`, sorts a list with `qsort` and a NEXUS function, and gets a struct back from a C file, each behind a safe function.
- Tests: 14 compile-and-run tests, 1 example, 44 expected-error tests, 8 programs with modules, and a test that finds a library by `-L`, by its file, by `pkg-config`, and its header by `-I`. The totals are 206, 335, and 54 programs with modules, of which 31 must be rejected. `pkg-config` was also tried by hand with the real program and two installed packages, `liblz4` and `libzstd`: text was compressed and read back.

Limits:
- a declaration without a header is not checked against anything, as in C itself when the header is left out;
- with a header, a struct argument is not checked, because C has no way to ask for the type of a parameter. A declaration with a C expression that names the C struct is checked, as `tests/modules/ffi_c_structs` shows. The arguments for `...` are never checked against the format, as in C;
- a C struct with a field that NEXUS has no type for cannot be declared as a NEXUS struct. It is reached through its address, one C expression for each field;
- a function for C has no state of its own: what it needs is passed as a `Ptr`, the way C libraries do it. A run-time error in it ends the program, also when C code is in the middle of something;
- an address of a function that C gives back is called through a C expression that says what kind of function it is; there is no type for it in NEXUS;
- a C expression is text for the C compiler. A mistake in it is reported by clang, with the line of the declaration;
- `pkg-config` must be installed for `"pkg:name"`. The compiler does not look for libraries by itself;
- `string_ptr` writes the 0 byte, and may make room for it, through a shared borrow. That is harmless with one thread, and has to be looked at again before strings are shared between threads. (It was a race once a server shared one: found by the thread sanitizer and closed in the fourth part of the production plan, below.)

### Stage 5: the HTTP/1.1 server

This is the first exit criterion of v0.3: a small HTTP/1.1 server, written in safe NEXUS except for the FFI layer. It is in `examples/http`, and `nexus run examples/http/server.nx` starts it.

Since then the library part has moved: `http.nx`, `net.nx`, `net.c`, and `http_test.nx` of `examples/http` are gone, and what they did is in `std/net`, `std/net/http`, and their tests. Only `server.nx` is left there. The lines below describe the stage as it was built.

Done:
- `http.nx` (546 lines) is HTTP. It reads the request line and the headers with limits on their size, decodes `%XX` in the path and the query, reads a body with `Content-Length`, answers `Expect: 100-continue`, answers `HEAD` without a body, keeps a connection open for the next request, and reads requests that were sent before the answer to the one before. A request that is not HTTP as the server reads it gets the status that says how, 400, 408, 413, 414, 431, 501, or 505, and the connection is closed. Two `Content-Length` headers that differ, a line that ends without `\r\n`, a header with a space before the colon, and a `%00` in the path are refused.
- `net.nx` (107 lines) and `net.c` (141 lines) are the FFI layer: a listening socket, reading and writing a connection, the time, and a thread for every connection. The `unsafe` blocks of the server are in `net.nx`, except one in `http.nx`: the thread of a connection takes back the function that answers requests, which went through the C code as an address. A silent connection is closed after 5 seconds.
- `server.nx` (190 lines) is a program on top: five paths, with a query, a request body, a 404, and a 405 with `Allow`. A program gives the server a function, `http.run(listener, answer)`, and the function that a thread runs is in the library.
- Each connection has a thread of its own. The threads share nothing that NEXUS owns, and nothing in the language had to change for that: a NEXUS program has no global values, a function given to C with `fn_ptr` takes only plain values, and every value has one owner. The runtime needed one change: the count of live blocks for the leak check is now atomic, which the `alloc` benchmark does not notice (131 ms before and after).
- Checked with the sanitizers of clang: the server was built with `-fsanitize=thread` and with `-fsanitize=address`, and served 4,000 requests from 16 clients at once and 500 bodies of 270 KB with no report. The sanitizers see the runtime and the C layer, not the code generated from NEXUS. The new environment variable `NEXUS_CLANG_FLAGS` gives such options to every run of clang.
- Tests: `http_test.nx` checks 52 lines of output of the reader and the writer without a connection, 24 of them heads that are right or wrong in one way each. A test with real connections starts the server and sends requests that are right, requests that are wrong, three requests on one connection, two requests at once, a body in two parts, a body of one megabyte, and 400 requests from 8 clients at once while another client stays silent; then it stops the server, which must end with every block released. The suite has 10 tests.
- A first look at speed, not a benchmark: on the machine of stage 7, `ab` with 16 clients gets about 180,000 answers a second on connections that stay open and about 38,000 a second with a new connection for each. The executable is 96 KB.

What writing it showed about the language, as the server was first written:
- a borrow could not be kept in a local, so `let query = &request.query` was an error, and the code that works on one field became a function that takes the field. That happened three times in 700 lines;
- there were no views of a string. `string_slice` copies, so the head of each request was copied once to be read;
- there were no function values, so the server could not be given a function. A trait and a generic function did it, and the function that a thread runs was written in the program, not in the library, because `fn_ptr` does not take an instance of a generic function;
- there were no constants, so a limit was a function that returned a number;
- every one of these was a small detour, and none needed `unsafe`. Once the compiler accepted the server, it answered every request of the first trial correctly, and the tests written afterwards found no bug in it. That is one program, written by the author of the compiler.

The four gaps are closed, and the server now uses what closed them. The next section says how.

Limits:
- a body sent in chunks is not read; the answer is 501. There is no TLS, no compression, and no HTTP/2 (since then: chunked bodies in the third part, TLS in the eighth, HTTP/2 in `33-http2.md`);
- the server listens on this machine only (127.0.0.1), with IPv4;
- the number of threads is not limited, and the only timeout is the 5 seconds of silence. This is a server for a test, not for the open internet;
- a run-time error in the code of one connection, such as an integer overflow, ends the whole server;
- a response is built in memory before it is sent, and a request body is at most 1 MB.

### After stage 5: constants, borrows in a `let`, parts of a string, function values

Done:
- **Constants.** `const MAX_HEAD: i32 = 8 * 1024` at the top of a file, with `pub` for other modules, which can also write `module.NAME`. The type is `i32`, `i64`, `f64`, `bool`, or `str`. The value is made of literals, operators, casts between numbers, and other constants, and the compiler works it out: an overflow, a division by zero, and a constant that needs itself are compile errors. A use of the name is replaced by the value, so a constant costs nothing when the program runs.
- **Borrows in a `let`.** `let name = &user.name` and `let tag = &mut user.tags[i]` give a place another name. The name is passed to a `&` or `&mut` parameter as it is, read, and, with `&mut`, assigned to. It is still second-class: it cannot be stored in a struct, returned, or moved from, and it has no type that can be written. So there are still no lifetimes. The rule that keeps it safe is the one that `match` patterns already had: from the `let` to the last statement of the block that uses the name, the compiler rejects an assignment to, a `&mut` borrow of, and a move of anything that *contains* the place. A list cannot shrink under a borrowed element, and an enum cannot change its variant under a borrowed payload. The value itself can still change through another name, and the borrow sees the change: the name stands for the place, and is not a copy of an address. The index of `&list[i]` is fixed at the `let` and checked at each use.
- **Parts of a string.** `&text[start..end]`, `&text[start..]`, `&text[..end]` borrow a part of a `String` without a copy, as a call argument or in a `let`. A function that takes `&String` reads the part like any string, so nothing in a library changes: `parse_head(&buffer[..end])`. A part is always borrowed with `&`, never `&mut`, and never moved; `clone` and `string_slice` make a string of its own from it. The range is checked when the part is used, and a range out of bounds stops the program. A part of a part is a part. For C code, `string_ptr` gives the address of the first byte, and `string_cstr` stops the program, because no 0 byte follows a part.
- **Function values.** The name of a function is a value of the type `fn(i32, &String) -> bool`: it goes into a variable, a parameter, a result, a field, a list, and a variant, and it is called like a function, also as `table.steps[i].run(value)`. A generic function can take a function over its type parameters, as in `map<T, U>(items: &List<T>, f: fn(&T) -> U)`. A function value is the address of the function: 8 bytes, copied freely, with nothing to destroy. It holds no values of its own, so it is not a closure. Two are equal if they are the same function, and `print` shows the type. `fn_to_ptr(f)` gives the address as a `Ptr`, and `unsafe { ptr_to_fn(address) }` takes it back where the type is written; that is how a function travels through C code that starts a thread.
- The server uses all four. Its limits are constants. `http.run(listener, answer)` takes the function that answers, and the function that each thread runs moved from the program into `http.nx`; the trait `Handler` is gone. The pages of `server.nx` are a table of functions. The head of a request is parsed in the buffer it was read into, the version and the parts of the query are looked at in place, and the three functions that existed only to borrow one field are gone or take a part. In the same rough measurement as before, one run of `ab`, connections that stay open got about 180,000 answers a second where they got about 160,000.
- Tests: 11 new programs in `tests/run`, 52 new programs that must be rejected in `tests/errors`, and 3 new directories in `tests/modules`. The suite has 217, 385, and 57 of them. The five benchmarks are unchanged.

What was found while doing it:
- a pattern could have moved a payload out through a borrowed name. `let seen = &shape` followed by `match seen { Shape.Named(name) => consume(name) }` took the string out of an enum that was only borrowed, which the ownership analysis did not see because the enum itself was owned by the function. A name that a pattern binds through a borrow is now a borrow too. It was found by reading the checker against the lowering while writing the tests that attack the feature, not by a program that uses it, and it has a test now;
- the first rule kept a borrow in force until the end of its block, which rejected a correct program as soon as it was a page long. The rule now ends with the last use of the name, which the compiler finds by looking at the statements of the block; it needed no analysis of control flow, because a borrow cannot leave its block.

Limits, as they were then; the next part closes all but the first two:
- a function value cannot hold values, so a handler has no state of its own; state that the program needs has to come from the request or from C. Closures are not planned before the evaluation;
- a built-in function, a C function, and a generic function cannot be a value; a function that calls it can;
- a constant cannot be a `String`, a struct, or a list, cannot be declared inside a function, and cannot be used as a pattern of a `match`;
- a borrow in a `let` cannot be `&mut` to a value inside a `Shared`, because another owner could be made while the name is in use;
- a part can be taken of a `String` only, not of a `str` or of a list, and only by bytes: the compiler does not check that a part starts and ends between characters;
- there is still no function that returns a borrow or a part. `http.header` still returns a copy of the value it finds.

### After stage 5, second part: borrows that a function returns

Done:
- **A function returns a borrow.** `fn name_of(user: &User) -> &String { &user.name }`, and `-> &mut T` for a place that the caller can write to. The borrow is of something that a borrowed parameter refers to: a field, an element, a part, a payload that a pattern names, a value in an arena or behind a `Shared`, or what another such function returned. The compiler rejects a borrow of anything that ends with the function. The value that ends the body is the borrow; an `if` or a `match` returns it from each branch with `return`. A `&mut` result needs a `&mut` parameter.
- **In the caller**, `let name = name_of(&user)` makes `name` a borrow, with the same rules as `let name = &user.name`: it is passed on, read, and, with `&mut`, written to, and it cannot be stored or moved from. Without a name the result is used where it stands: `print(name_of(&user))`, `age_of(&mut user) += 1`, `match pick(&shape) { ... }`, `string_len(rest(rest(&text)))`. With `let mut` or a written type the name is a variable with a copy of the value, for the types that are copied.
- **There is still no lifetime in the source.** The signature does not say which parameter the result comes from, so the compiler takes it to come from every borrowed argument: all of them for a `&` result, the `&mut` ones for a `&mut` result. From the call to the last statement that uses the name, or to the end of the statement if there is no name, each of these arguments is locked: no assignment, no `&mut` borrow, no move, of it, of a part of it, or of what contains it. A `&mut` result is the only way to its value, so its arguments are not borrowed with `&` either. A borrow that is made from a borrow, by another call, a field, or a part, keeps the locks of the first under its own name. This is the one place where the rule is coarser than Rust's: with `longer(&a, &b)`, both `a` and `b` are locked while the result is used, whichever one it is.
- **A part can be returned**, `fn rest(text: &String) -> &String { &text[1..] }`, which the string view of the server needed. A part is made where it is taken, on the stack, so a function that returns `&String` or a `&List<T>` writes the three words of the result into a place of the caller and returns its address. No bytes are copied.
- **The other limits of the first part**, closed in the same round: `let x = &mut` into a value inside a `Shared` (the owner is made the only one at each write through the name, not once at the `let`); parts of a `str` and of a list, `&names[1..3]`, with `string_is_char_start(&text, i)` to ask whether a part of text would start between characters; and constants of struct types whose fields are constants, with their fields usable in other constants.
- The server uses it: `http.header_or(request, name, &missing)` returns the value of a header where it is, and `keeps_open` and the check for `Expect: 100-continue` no longer copy a string for each request.
- Tests: 8 new programs in `tests/run`, 49 new programs that must be rejected in `tests/errors`, and 1 new directory in `tests/modules`; 3 programs that used to be rejected are valid now and moved. The suite has 225, 431, and 58 of them.

What was found while doing it. Every one of these was a program that the compiler accepted and that read or freed memory it should not have; each was found by writing programs against the rules, not by using the feature, and each has a test now:
- **two arguments of one call.** `both(&user, name_mut(&mut user))` passed a value and a `&mut` borrow into the same value to one function. The check of the arguments of a call compares places, and the place of the second argument is the local that holds the returned borrow. The arguments are now checked again after all of them are made, against the locks of the borrows that the others made;
- **a second `&mut` borrow made from the first.** With `let second = pick_mut(first)`, a `match first { ... }` could name a payload while `second` replaced the variant. A `match` that names values in place is now a use that an exclusive lock rejects;
- **a `match` that takes an owned enum apart** moved its payload out without asking the locks, while a `&mut` borrow of the enum was still in use;
- **`string_ptr` moved the bytes of a string that was only borrowed.** A string that was exactly full got room for the 0 byte when it was given to C code, through a `&` borrow. Any part of the same string that was borrowed at that time, `f(&text[2..], &text)`, then pointed at freed memory. This hole was in the first part too, from the day parts were added; returning borrows made it easy to reach. Every string now has one byte after its capacity for the 0, so `string_ptr` writes it and changes nothing else;
- one rule was too strict: a borrow whose last use was a statement stayed locked through the value that ends the block.

Limits, as they were then; the next part closes the first two:
- a function value cannot hold values, and a built-in function, a C function, a generic function, and a function that returns a borrow cannot be a value. Closures change the type of every function value, from an address to an address with its values, and are left for after the evaluation;
- a borrow cannot be inside another value, so a function cannot return `Option<&String>`. `http.header_or` takes the value that stands for "not there"; `http.header`, which returns `Option<String>`, still copies. This is the second-class rule itself, and it is the limit that the evaluation has to weigh most;
- the result is taken to come from every borrowed argument, as described above. A program that needs the finer rule passes fewer borrows to the function, or ends the use of the result first;
- a method of a trait and a C function cannot return a borrow;
- a `&String` that a function returned is good for `string_cstr` only if it is a whole string, not a part;
- a constant cannot be a `String` or a list, cannot be declared inside a function, and cannot be used as a pattern of a `match`;
- a part is taken by bytes or elements; `string_is_char_start` is there to ask, and the compiler does not ask by itself.

### After stage 5, third part: a borrow that may be absent, functions with state, and a second audit

Done:
- **A function returns a borrow that may be absent.** `fn header(request: &Request, name: str) -> Option<&String>`, and `Option<&mut T>`. The function ends with `Option.Some(&place)`, `Option.None`, or a call of another function of this kind. The result is still not a value: the caller takes it apart where the call stands, `match header(&request, "Host") { Option.Some(value) => ..., Option.None => ... }`, or returns it as its own result. `value` is a borrow with the rules of the second part, locked to the arguments of the call for the arm. It is an address that may be null, so nothing is stored and nothing is copied.
- This is not a borrow inside a value. `Option<&T>` can be written only as the result of a function; it cannot be the type of a variable, a field, a parameter, or an element, and the result cannot be kept in a `let`. The second-class rule stands, and the case that made it hurt, a lookup that may find nothing, has a form.
- `http.header` returns `Option<&String>` and `http.header_or` is gone; `map_get` and `map_get_mut` of `examples/json/map.nx` return a borrow of the value at a key, so a user of the map no longer sees its layout.
- **A function with state.** `bind(state, function)` takes a value and a function whose first parameter is a `&` borrow of that value, and gives a `Bound<fn(A) -> R>`: the function without its first parameter. It is called like a function. `bound(function)` gives a function without state the same type, so one parameter takes both. The value is one address, of a block that holds the count of its owners, the function, and the state; `clone` gives another owner, and the last owner destroys the state.
- The state cannot be changed: the function gets `&State`. That is what lets every thread of the server call the same handler. `http.run(listener, bind(site, answer))` gives the server a handler that knows its site; `bound_to_ptr(&handler)` and, in `unsafe`, `ptr_to_bound(address)` take it through the C code that starts a thread, where each thread becomes an owner. The server ran under the address sanitizer and under the thread sanitizer with requests at the same time, without a report.
- The type of a function value did not change: `fn(i32) -> i32` is still an address and costs what it did. `Bound` is a second type, and a call of it tests whether there is state.
- Tests: 9 new programs in `tests/run` and 38 in `tests/errors`. The suite has 234, 469, and 58 of them.

What a second audit found. After the second part a separate review wrote programs against the rules of borrows, without knowing which holes had been found before. It found four more programs that the compiler accepted and that read freed memory. Each is closed and has a test:
- **an element and a part of one list in one call.** `change(&mut names[0], &names[0..])` was accepted: the check of the arguments of a call took an element and a part to be apart. They overlap now, and so do two parts;
- **a pattern on an element reached through a part.** With `let part = &shapes[0..]` and `match part[0] { Shape.Named(text) => ... }`, the arm could assign to `shapes[0]` while `text` was in use. The lock of a pattern compared an element with a part as different places;
- **`&mut` into a `Shared` value, then another owner in the same call.** `write(&mut *a, clone(&a))` made `a` the only owner when the first argument was worked out, and the second argument then made another owner, so the function wrote to a value that two owners had. The owner is now made the only one after all arguments, just before the call;
- **a write inside a `Shared` value under a borrow of another field.** With `let name = name_of(&(*a).name)`, `(*a).age = 5` was accepted as a write to another field. But a write inside a `Shared` value may first copy the whole value, and `name` then pointed into the old one, which another owner could free. A write or a `&mut` borrow inside a `Shared` value is now refused while any borrow that a call returned from inside it, or a pattern into it, is in use.
- two rules were too strict and are fixed: a borrow that a call returned on the left of `&&` or `||` stayed locked through the right side, and `both(&mut people[0].name, &mut people[0].tags)` stopped the program because the two indexes were the same, though the fields are apart.

Four holes, after the tests of the second part had found four, is the number to remember: the rules of the second part are checked by a list of locks that grew case by case, not by one analysis that is known to be complete. The evaluation has to say whether that is good enough, or whether returned borrows need the flow analysis that `own.rs` does for moves.

Limits:
- there is no syntax for a function written where it is used, and nothing is captured: the state is one value that the program names and passes to `bind`. A function that needs two things takes a struct;
- the state of a function cannot be changed. State that changes goes through an arena, or through C;
- `bind` and `bound` do not take a built-in function, a C function, a generic function, or a function that returns a borrow, as before;
- a borrow that may be absent is taken apart where the call stands. It cannot be kept in a `let`, passed to a function, or tested without a `match`; `Result<&T, E>` and a struct of borrows do not exist;
- an element and a part of one list, or two parts, cannot be passed to one call if one of them is `&mut`, even when they are apart;
- a part of what a call returned cannot be taken where the call stands, `&rest(&text)[1..]`; the result is given a name first;
- the limits of the second part that are not named here still hold.

### Stage 6: Linux x86-64

Done:
- the compiler, the runtime, and every program of the suite build and run on Linux x86-64: the 12 unit tests and the 10 tests of the suite, with all 238 programs of `tests/run`, the 469 of `tests/errors`, the 58 of `tests/modules`, the examples, the JSON parser and the map, and the HTTP server with real connections and a thread for each;
- CI runs the same `cargo test` on both platforms for every push;
- `.github/workflows/benchmarks.yml` runs the benchmarks on both platforms when it is started by hand, and `benchmarks/run.py` takes the directory for its results, so a run elsewhere does not replace the results in the repository.

What it took. The compiler writes LLVM IR as text without a target in it and gives it to the `clang` of the machine, which also compiles the C code of the program, so the way values are passed to C is clang's on each platform. One thing in the runtime depended on the platform:
- an address was printed with `%p`, whose text is up to the C library: the address 0 is `0x0` on macOS and `(nil)` on Linux. The runtime writes the number itself now.

One thing depended on the machine and not on NEXUS: the tests of the C FFI call zlib, whose header is not installed on a plain Linux system. CI installs it.

How it was checked before CI: the compiler and its tests were built for `x86_64-unknown-linux-gnu` and run in a container of Ubuntu 24.04 with clang 18, on an Apple Silicon machine that emulates x86-64. That shows that the programs are right, not how fast they are.

Limits:
- the times on Linux x86-64 are from one run on a shared machine of CI; see stage 7. On that machine `graph` was outside the limit of the kill criterion; the cause was found and most of it is closed, see stage 7;
- two versions of clang were used on Linux: 18 in the container, and 21 on the machines of CI. The IR uses `ptr` for every address, which clang before 15 does not read;
- the sanitizers and `NEXUS_LEAK_CHECK` were run on macOS; on Linux only the leak check was tried, on one program;
- Linux on ARM and Windows are not tried. (Since then Linux arm64 has been tried by hand in Docker, `cargo test` and the sanitizers among it, `30-websocket-pubsub.md`, section 9; CI runs Linux x86-64 and macOS only. Windows is still not tried.)

### Stage 7: benchmarks

Done ahead of its place in the order, to have a baseline:
- five programs, each written in NEXUS, Rust, and Go with the same algorithm: `parse`, `sort`, `hashmap`, `alloc`, and `graph`. `benchmarks/run.py` builds them, checks that the three print the same text, and writes every run to `benchmarks/results/raw.csv`;
- the results and how to read them are in the Benchmarks section of `README.md`.

First measurement, at commit `432c847`:
- NEXUS took 1.5 to 3.1 times as long as Rust, and 1.4 to 2.4 times as long as Go;
- on `graph`, the test of handles, NEXUS was 47% slower than Rust with indexes into a `Vec`. The kill criterion allows 10 to 15%.

The cause was in the compiler: every access to a list element, an arena value, or a byte of a string was a call into the C runtime. The compiler now writes these, and the common case of `list_push`, `list_pop`, and `string_push`, in LLVM IR that clang places inline, with the same checks. The generated code is built with `-O2`, and `string_push_int` no longer calls `snprintf`.

Second measurement, with these changes:
- against Rust, NEXUS takes about 0.9 times as long on `graph` and on `alloc`, 1.08 on `sort`, 1.28 on `parse`, and 1.71 on `hashmap`;
- `graph` is now inside the limit of the kill criterion. One program does not settle it;
- the gap on `hashmap` is in the map of `examples/json/map.nx`, which keeps a separate list for every bucket.

Third measurement, after the map of `examples/json/map.nx` became one flat table of slots beside its list of entries (linear probing, at most half of the slots in use, sizes that are primes):
- `hashmap` takes 26 ms where it took 58, and 0.79 times as long as Rust where it took 1.71; peak memory is 24 MB where it was 39. The compiler did not change;
- the keys of the program are numbers, which hash to themselves in NEXUS, and Rust's map runs SipHash on each. With keys of text the result may differ, and that was not measured;
- `examples/json/map_test.nx` runs 400,000 inserts, removals, and lookups on a map of numbers and a map of text against a plain list of what each key should hold;
- the gap that is left is `parse`, 1.3 times Rust.

The cause of the gap on `parse`, measured by timing the two halves of the program apart and by changing the generated LLVM IR by hand:
- building the text is not slower: 19 ms against 22 ms in Rust. All of the gap is in the loop that reads it, which takes 1.7 times as long;
- the check of the index costs 4% of that loop. The checks for overflow in `value = value * 10 + digit` cost the rest: without them the loop takes 242 ms for 50 passes where Rust takes 251. With them the path of a digit has about twice the instructions and a second taken branch;
- removing the checks while clang is free to rewrite the loop without branches made it twice as slow, so the first reading of that experiment was wrong, and it shows how much the shape of this loop depends on its branches;
- what was changed: a product with a constant, `x * 10`, is tested by comparing `x` with the range of values whose product fits, and then multiplied without a check. The loop is 3% faster, and the whole program by less than a run differs from the next. 616 products at the ends of those ranges, for `i32` and `i64` and for positive and negative constants, give the result or the panic that exact arithmetic says, and 4 programs in `tests/run` keep that (238 there now);
- what was tried and taken back: telling clang that the length of a string or a list fits in an `i32`, so that it drops the check of an index in a loop that stays below the length. It made the loop another 8% faster, but it needs the runtime to stop a string or a list from growing past that length, and that test in the function that grows a string made `alloc` 3% slower; `sort` and `graph` did not change. It is worth another look with a guard that is not on that path (done on 2026-12-30: "Loops that compute" at the end of this document);
- what is left is the price of stopping on overflow. It can be lowered only by proving that a value cannot overflow, which needs an analysis of ranges that the compiler does not have, or by giving the language arithmetic that wraps, which is a decision about the language and not about the compiler.

Fourth measurement, the first on Linux x86-64: the benchmark workflow on a machine of CI (AMD EPYC 9V74, clang 21.1.8, rustc 1.100.1, Go 1.26.12), at commit `c1f44bb`, 10 runs. The results are in `benchmarks/results/linux-x86-64`.

| Benchmark | NEXUS | Rust | Go | NEXUS against Rust |
|---|---:|---:|---:|---:|
| `parse` | 84 ms | 83 ms | 103 ms | 1.01x |
| `sort` | 169 ms | 162 ms | 191 ms | 1.04x |
| `hashmap` | 53 ms | 60 ms | 89 ms | 0.88x |
| `alloc` | 172 ms | 265 ms | 210 ms | 0.65x |
| `graph` | 169 ms | 119 ms | 170 ms | 1.41x |

- **`graph` takes 1.41 times as long as Rust on this machine**, where it takes 0.92 times as long on Apple Silicon. The limit of the kill criterion is 1.10 to 1.15. This is the program that tests handles, so it is the number that matters most, and on this platform it fails. The cause has not been looked for. Two things differ from Rust and may weigh more here: a node is larger in an arena (40 MB against 25 MB at the peak), and every step checks the generation of a handle;
- `parse`, the gap on Apple Silicon, is no gap here: 1.01. The checks for overflow that cost there cost nothing that shows on this processor;
- `alloc` is much faster than Rust here, which says more about the allocator of the C library on each system than about either language;
- it is one run on a shared machine. The minimum and the maximum of each program are within 5% of its median, except for `hashmap` and for Go, so the numbers are steadier than the kind of machine suggests, but they have not been repeated.

The cause of `graph` on Linux x86-64. It was looked for with variants of the program and of its LLVM IR, measured by the benchmark workflow on a branch of its own, nine runs on four kinds of processor (AMD EPYC 9V74, 7763, and 9V45, Intel Xeon 6975P-C). The program has two halves, and both were slower:
- **the walk, 1.27 to 1.29 times Rust.** It was not the check of a handle: with the check taken out of the IR by hand, and the checks for overflow too, the loop was the same instructions as Rust's and still 1.13 to 1.20 times as slow. It was not the alignment of the loop, not transparent huge pages, and not the size of a node: Rust with a node of 32 bytes was faster than with its own 24. It was where the memory of the arena starts. `realloc` gives a large block an address that is 16 past a multiple of 4096, so a slot of 32 bytes lay across two lines of the cache half of the time, and the 384 nodes that the walk settles into needed half as many lines again, more than the first cache of those processors holds. The Rust program slowed down by the same amount when its nodes were given that layout and that address (1.13 times its own time on the EPYC 7763). The memory of an arena now starts at a multiple of 64 bytes, and still grows with `realloc`. On the EPYC 7763 the walk went from 1.26 to 1.03 times Rust;
- **the setup, 2.6 to 3.0 times Rust**, which is 16 to 27 ms of a program of 85 to 130. Most of it is memory: the program touches 40 MB where Rust touches 24, because a slot has 8 bytes for its generation and its state in front of the value, and because the handles are kept in a list of 8 MB, which Rust does not need since an index can be worked out and a handle cannot. The time of the first loop is in proportion to the memory in both languages. Reading that list at random places costs both languages the same when Rust is given such a list. Adding a value to an arena was a call into the runtime and is now written inline for the common case, as `list_push` is; it gained about 6% of the setup. The rest is the price of a generation in every slot and of handles that cannot be forged;
- **what was left in the walk** was one thing that was measured then and is done now, below: after the program writes to a value in the arena, the compiler read the header of the arena again and checked the handle again, because it could not tell clang that a write to a value never changes a header. Saying so in the IR by hand (type-based alias information) took the second check away and 6 to 8% off the walk, to 0.95 times Rust on the EPYC 7763.

After the two changes, `graph` as the benchmark has it, on the two kinds of machine where it was run again:

| Machine | NEXUS | Rust | NEXUS against Rust | before |
|---|---:|---:|---:|---:|
| AMD EPYC 9V74 | 131 ms | 119 ms | 1.10x | 1.41x |
| AMD EPYC 9V45 | 110 ms | 84 ms | 1.31x | not measured |

So on the machine of the fourth measurement it is at the edge of the limit, and on another it is outside it, with a walk at 1.12 and a setup at 2.6 times Rust. The limit of the kill criterion is about the price of a handle against an index. Measured on the walk alone it is met on the three processors where the walk was measured after the change (0.93, 1.03, and 1.12 times Rust); measured on this whole program it is not met everywhere, and half of the program is setup, where the price is memory. The evaluation has to say which of the two it means. These runs were made on a branch with other programs in the list; the five programs have not been run again on Linux from `master`.

What went wrong on the way, to be said plainly: the first reading was that the check of a handle is expensive on x86-64, and that was wrong. It took the Rust program with the layout of a slot, and then with the same unaligned address, to see that the two languages are equally slow there.

Alias information. The compiler now tells clang which memory a read or a write can touch, with type-based alias information on the loads and stores of the IR. There are two kinds. A *header* is a word of a list, a string, or an arena (address, length, capacity) or one of the two words in front of each value of an arena; these are read and written only by the short functions that the compiler writes inline and by the runtime. A *value* is a number, a truth value, or a handle that the program reads or writes through a place. A value is never a header, so after the program writes a value, a length or a generation that was read before is still good, and the second check of the same index or handle goes. Everything else carries no mark and may be either: a copy of a whole struct or enum, the bytes of a string, the tag of an enum, what `exchange` and `swap` move, what `unsafe` code reads through a `Ptr`, and all that C does. That is what keeps it sound where a number and a header lie in the same bytes, as the payloads of two variants of one enum do: a value changes its variant only by a store of the whole value, which has no mark. Two programs test this (`numbers_and_headers_in_the_same_bytes`, `arena_value_written_between_checks`); they print the same with and without optimization, and the 229 programs of `tests/run` that do not need a library give no report under the address and undefined-behaviour sanitizers.

What it gained was measured with the IR of each program as the compiler wrote it before and after the change, built and run in the same job, 15 runs each, on three machines of CI. `graph_long` is `graph` with a walk ten times as long, so that the setup weighs little:

| Machine | `graph` before | after | against Rust, before and after | `graph_long` before | after | against Rust, before and after |
|---|---:|---:|---:|---:|---:|---:|
| AMD EPYC 9V74 | 133 ms | 128 ms | 1.12x, 1.08x | 1041 ms | 1011 ms | 0.97x, 0.95x |
| AMD EPYC 9V45 | 98 ms | 95 ms | 1.28x, 1.23x | 758 ms | 740 ms | 1.13x, 1.10x |
| Intel Xeon 8573C | 162 ms | 160 ms | 1.26x, 1.24x | 1331 ms | 1280 ms | 1.16x, 1.11x |
| Apple M4 Max | 67 ms | 75 ms | 0.87x, 0.97x | 581 ms | 593 ms | 0.80x, 0.81x |

- on x86-64 the walk is 2 to 4% faster on every machine, less than the 6 to 8% that the change by hand gave on the EPYC 7763. `parse`, `sort`, `hashmap`, and `alloc` did not move by more than the runs differ;
- **on Apple Silicon `graph` is slower, by about 10%**, and `graph_long` by 2%. The loop has 28% fewer instructions and takes more cycles. It was looked into, and it is not a cost of the loop: once the walk has run for some milliseconds the two loops take the same, 12.9 cycles a step against 12.7, measured over 180,000,000 steps, and in a small program that holds only the two loops they take the same from the first step, on the performance cores and on the efficiency cores. The whole difference is 10 to 30 million cycles in the first 5,000,000 steps or so, where the new loop runs at 16 to 20 cycles a step for some milliseconds at a time and then drops back, in two or three levels; the old loop does that too, less often. It is real cycles at full clock speed, not the clock coming up to speed, and not an efficiency core: the program was on a performance core in every run. It goes away when the program waits for about 70 microseconds between the setup and the walk (a loop that counts and touches no memory; 7 microseconds are not enough), and when it makes a system call every million steps. So it is a state of the processor or of the system after the setup that the shorter loop is more open to, and a benchmark of 60 ms shows it where a longer run does not. What that state is was not found; it cannot be read from a program without the counters of the processor, which need rights that these measurements did not have;
- so the change is right for the optimizer and mixed in what it gives today: a little on x86-64, where the program was outside the limit, and a loss on the one machine where it was well inside. It is kept, because a compiler that cannot say what a write leaves alone loses more as programs grow, and because the loss is in one loop of one program. The numbers of `graph` in `README.md` for Apple Silicon are from before it.

The rest of the stage: a run from `master` on Linux, values that come and go in an arena, a server, and the time to compile.

- **The five programs on Linux x86-64 from `master`** (commit `e857d6b`, AMD EPYC 7763, clang 21, 10 runs): against Rust, `parse` 0.98, `sort` 1.05, `hashmap` 0.82, `alloc` 0.63, `graph` 1.12. The results are in `benchmarks/results/linux-x86-64`, in place of those of the first run. The same workflow now runs on macOS too, where it had failed for want of Go;
- **`churn`, a sixth program**: 200,000 values stay in an arena while 5,000,000 times one is removed, another is read through its handle, and a new one is added in the slot that became free. The Rust program keeps its values in a vector of slots with a list of the free ones and uses an index, without a generation; the Go program uses pointers and its garbage collector. On the Apple M4 Max NEXUS took 50 ms against 22 ms for Rust, 2.25 times as long. The cause was that `arena_remove`, and `arena_add` when there is a free slot, were calls into the runtime; only adding at the end was inline. Both are inline now, with the same checks, and the program takes 29 ms, **1.31 times Rust**, and 0.47 times Go. What is left is the check for overflow and not the handle: the Rust program built with `-C overflow-checks=on` takes 28.2 ms and the NEXUS program 28.2 ms, medians of 25 runs each. So a generation in every slot, checked at every use and raised at every removal, costs nothing that can be measured here against an index that is checked against the length and the state of its slot. (Found on 2026-12-30: that the two took the same time was chance. It was not the check for overflow; see "Loops that compute" at the end of this document. The program takes 21 ms now);
- **the HTTP server** of `examples/http` (since moved to `std/net/http`, and measured again in "The production plan, third part" below) against a server in Rust written the same way (the standard library, a thread for every connection, the same headers) and one in Go with `net/http`. `benchmarks/http/load` asks for `/hello?name=NEXUS` from 16 connections on the same machine and checks every answer. Medians of 5 rounds on the Apple M4 Max:

| Server | Connections kept open | A new connection each | Memory after | Executable |
|---|---:|---:|---:|---:|
| NEXUS | 145,000 requests/s | 33,400 requests/s | 2.1 MB | 95 KB |
| Rust | 151,000 requests/s | 32,800 requests/s | 2.2 MB | 532 KB |
| Go | 113,000 requests/s | 31,200 requests/s | 21.2 MB | 8,074 KB |

  NEXUS is at 0.96 and 1.02 times Rust. Most of the time of so small a request is in the system and in the program that asks, so this says that the server is not behind, not how far ahead or behind the language is. `ab` was not used for the result: it works on one thread and was the limit itself;
- **the time to compile.** There is no large program in NEXUS, so `benchmarks/compile.py` writes the same program in the three languages, of 100, 1,000, and 5,000 units; a unit is a struct and five functions with a list, a string, an `Option`, and a `match`. Medians of three builds on the Apple M4 Max:

| Units | Lines of NEXUS | NEXUS, check only | NEXUS, to LLVM IR | NEXUS, whole build | Rust, no optimization | Rust, optimized | Go |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 5,216 | 0.03 s | 0.03 s | 0.47 s | 0.17 s | 0.57 s | 0.13 s |
| 1,000 | 52,124 | 0.23 s | 0.23 s | 3.73 s | 1.08 s | 5.07 s | 0.52 s |
| 5,000 | 260,604 | 1.17 s | 1.20 s | 18.90 s | 5.21 s | 25.75 s | 2.37 s |

  The compiler takes 1.2 s for 260,000 lines, and 94% of a whole build is `clang -O2` on the IR, as one module on one core. The measurement found a fault first: checking 800 units took 7 s, and four times as long for twice the size, because the lowering to NEXUS IR read the text from its start to find the line of every statement. It now builds a table of the lines once (`diag::Lines`), and the same check takes 0.17 s. There is no build without optimization and none of a part of a program; both would matter more than the speed of the compiler itself for a program of this size. (Since 2026-12-29 there are both: `--quick`, and a file this large is compiled in parts, several at once. The numbers of that day are in `README.md`.)

What this stage leaves open:
- on Apple Silicon NEXUS is behind Rust on `parse` (28%), `churn` (31%), and `sort` (8%). On the first two the cause was looked for and was the check for overflow both times; on `sort` it was not looked for. (Since 2026-12-30 it is 4 to 8% behind on `parse`, 7% on `churn`, and ahead on `sort`.) The handles are inside the limit of the kill criterion on the walk and on values that come and go, and outside it on `graph` as a whole on some x86-64 processors, where the setup touches 1.6 times the memory of Rust's;
- what state of the processor slows the first milliseconds of the walk on Apple Silicon;
- all of it is small programs and one small server, on machines that were at hand. No program in NEXUS is large enough to say how the language holds up there.

### After stage 8: one analysis for the borrows that a call returns

The first recommendation of `22-v0.3-evaluation.md`. Done:
- **the check is one analysis**, `compiler/src/borrow.rs`, over the control-flow graph of each function, after the IR is built and beside `own.rs`. For every local that holds a borrow that a call returned it computes the places the borrow may have been made from, on any path; where the local is still used later; and it rejects each statement that writes to, moves, ends, or mutably borrows a place that overlaps one of them while the local is still used, and each statement that reads one if the borrow is `&mut`. It also checks what a function returns: a place that starts at a `&` or `&mut` parameter, or a borrow that was made from such parameters only;
- **the list of locks for these borrows is gone** from `lower.rs`, 82 lines for 31. A lock had to be asked at each kind of statement that can change a value, and the eight holes of the two audits were statements that did not ask. The analysis reads the statements of the IR, also the ones that the compiler adds to end a value, so there is no such list to keep complete;
- **the rule did not change**, and no source has a lifetime. The result of a call is still taken to come from every borrowed argument. Of the 469 programs that were rejected before, all are rejected now, 1 of them with the other name in its message. No program of `tests/run` had to change;
- **what it relies on**, written at the top of the file: a borrow cannot be stored in a value, so these locals are the only addresses there are; two arguments of one call do not overlap if one is `&mut` (`own.rs`); and a name that a `let` or a pattern gives to a place is the place written out again at each use;
- **names from `let x = &place` and from patterns keep their lexical rule** in `lower.rs`. They are not addresses, and their rule is one sentence: what contains the place keeps its shape while the name can be used.

The third review, by a reader who was given the compiler and the tests and not the earlier holes, with about 130 programs written against the rule and run under the address and undefined-behaviour sanitizers:
- **it found one hole, and the new analysis had made it**: the compiler of the commit before rejects all of its programs. A part of a `str` is program text that nothing can change, so it borrows nothing. The test for "a part" was true for the whole of a `str` variable too, and a borrow of the whole is the address of the variable. `fn bad(d: &i32) -> &str { let s = "abc"; return &s }` was accepted and returned an address into its own frame, and `let r = id(&name); name = "xyz"; print(r)` printed the new text. The test is one function now, `is_text`, and asks for a part. 4 programs in `tests/errors` and 1 in `tests/run` keep it;
- no other program was accepted that should not be, none made the compiler fail, and none gave IR that clang refused;
- **programs that are safe and are rejected**, all by the coarse rule and none new: a borrow made from a `&mut` result has all of its places, so reading through `same(m)` while `m` is used later is rejected, as is a second `&mut` borrow that is finished before the first is used again, and a `&mut` borrow of another field of what a `&mut` result came from;
- one message says "this value" for a result of a call that has no name;
- a handle of one arena can read a value of another arena of the same type if the slot and the generation are the same. It reads a value of the right type, so it is not a hole in memory safety, and it is not what a handle should do.

What this does and does not show. It is one review, and what it found was a mistake of the change itself, not of the rule; the fix was a narrower exception and not a new case in a list, which is the difference that the recommendation was after. There is no proof. `own.rs` and the lexical rule for `let` and pattern names were in the scope of the review and nothing was found in them.

- Tests: 2 new programs in `tests/run` and 13 in `tests/errors`. The suite has 243, 482, and 58 of them, and the 243 run under the sanitizers and the check for memory that is not freed without a report.

### After stage 8, second part: a loop over a collection, and why there is no iterator

The second recommendation of `22-v0.3-evaluation.md`: design iterators under the rules, or show that a loop over a collection needs none. The answer is the second, with limits that are listed below.

Done:
- **`for`**, in three forms: `for x in &list { ... }`, where `x` is each element in place; `for i, x in &mut list { ... }`, with the index and with writes through `x`; and `for i in start..end { ... }` over numbers, the end not included. What is walked is a `List<T>` or a part of one: a variable, a field, an element, `&items[1..]`, or what a call returns, `for entry in &entries(&table)`. `break`, `continue`, and `return` work, and a function can return a borrow of the element it stopped at;
- **there is no value that walks a list.** The parser writes the loop out as the `while` with an index that it stands for, in which the name of the element is `let x = &list[index]`. Such a name is made again at each turn from the list and a number, so nothing holds an address between turns, and the rules of the loop are the rules that a borrow in a `let` already had. No rule about borrows was added. The compiler got one lock for the list of a loop, so that the list cannot grow, shrink, be replaced, or be mutably borrowed while the loop runs, and messages that speak of the loop. Elements can be read and assigned in the body, and a list from a call keeps the source of the call unchanged through `borrow.rs`;
- **it costs nothing that was measured**: one loop over 5,000,000 structs, 60 times, takes 0.13 s written with `for` and written with `while` (Apple M4, one program).

What it covers, measured on the programs that existed. The examples had 59 `while` loops:
- 36 became `for`: 15 over the elements of a list, 3 of them with the index; 1 over the indexes of a list; 9 over the bytes of a string, as `for i in 0..string_len(&text)`; 11 that only count. Every one compiled at the first try, and the 13 files are 74 lines shorter;
- 23 stay `while`: 13 move a cursor over text until a byte fails a test and use the cursor afterwards, which is what a parser does, and 1 does it backwards; 3 have a step that is not 1; 1 is a queue that grows while it is walked; 2 probe the slots of the map; 3 have a condition that is not a count (a size that fits, a socket that is read until a message is whole). None of these is a walk over a collection, and none would be an iterator in another language either, except the first group, which Rust would write with `position` or `take_while`.

What an iterator is used for elsewhere, each written in `tests/run/for_does_the_work_of_iterators.nx`: map and collect, filter, a sum, `find` that gives the element back as `Option<&T>`, `any`, two lists in step, windows of two, chunks as parts of the list, keeping some elements in place, the entries of a table through a function that returns `&List<Entry>`, a chain of nodes along its handles, every value of an arena through `arena_handles`, the lines of a text through a value that holds a position and takes the text at each step, and a loop inside a function that takes the body as a function value. The program was right at the first run except for one comparison of strings.

What cannot be written, which is the price of the rule and should be weighed as that:
- **a value that holds a borrow of a collection and a position**, the iterator of Rust, C++, and Go's `range` over a function. A position is a number or a handle, the collection is passed again at each step, and the two travel apart;
- **a chain that is not run until it is asked**, `filter(...).map(...).take(3)`. It is written as one loop with an `if`, which is longer by a few lines and cannot be passed on half done;
- **one function for every kind of collection.** A function takes `&List<T>`, or a function value to call for each element. A collection of the program gives out the list that it keeps, as the map does, or its handles; a tree has to choose an order and offer a function for it;
- **taking the elements out**, `for x in list`. A list is emptied from its end with `list_pop`;
- **text**: a `String` is walked by the index of its bytes. There is no `for` over bytes or characters.

Smaller things that the conversion asked for and that are not there: a range that includes its end (`..=` is refused with a message), a step other than 1, and a range walked from its end. The index of a `for` cannot be assigned, and the message for that speaks of `let mut`, which is not what the reader wrote.

The verdict for the first kill criterion: iterators as values are rejected by the rule, and there is a rewrite that is short enough to teach, `for` over a list and a position that the program keeps. Whether a Go developer finds it clear is the third recommendation and is still not tested. The lazy chain is the one loss that a program in Rust style would feel.

- Tests: 2 new programs in `tests/run` and 14 in `tests/errors`. The suite has 245, 496, and 58 of them; the 245 and the examples run under the sanitizers without a report.

### Packages: five steps

Asked for by the owner, outside the four recommendations: libraries that are installed, as in Go. Five steps were proposed: a file that makes a directory a package; imports by the path of a package; fetching a version with one command; documentation from the source; a site and a proxy. The code of all five is written. The fifth is a program that somebody has to run on a machine with a name, and that has not happened.

Done:
- **`nexus.mod`** makes a directory a package. `module github.com/someone/shop` is the path that others import it by, `main cmd/shop.nx` the file a build starts from (`main.nx` without the line), and `require github.com/someone/textkit v1.2.0` a package that this one imports, with its version, or with the directory it is in, `../textkit`. The format is lines of words, as in `go.mod`;
- **`import "github.com/someone/textkit/words"`**: the longest `module` path at the start says which package, this one or one it requires, and the rest is a file of it, `words.nx` or `words/lib.nx`. The path of a package alone is its `lib.nx`. The module is called by the last part of the path, or by the name after `as`. A package cannot import a package that its own `nexus.mod` does not require, also if another package of the program does;
- **`import a.b`** is, as before, the file `a/b.nx`, now of the package of the file that says it. For a program without a `nexus.mod` nothing changes;
- **commands without a file**: `nexus build`, `run`, `test`, `check`, `emit-ir`, and `emit-llvm` work on the package of the current directory, the nearest `nexus.mod` in it or above it, and a build is named after the last part of the path. `nexus new shop` makes a directory with a `nexus.mod` and a `main.nx` that runs;
- **`nexus get github.com/someone/textkit`** fetches a package and writes the `require` line. There is no registry: the path is the address of the repository, fetched with `git` over https, and a version is a tag of the form `v1.2.0`. Without `@v1.2.0` it is the highest such tag. If nothing answers at the whole path, the path is tried without its last part, so a package can be a directory of a repository. What the fetched package requires is fetched too. `nexus get` alone fetches everything that `nexus.mod` names, which is what a new copy of a program needs;
- **the cache**: a version that was fetched is kept without its history in `~/.nexus/pkg/<path>@<version>`, or under `$NEXUS_HOME`, and is not fetched again. A build reads from there and never from the network; if a version is missing it says to run `nexus get`;
- **`nexus.sum`** has a SHA-256 for each version over the names and the bytes of its files. `nexus get` refuses a package whose sum is not the one in the file, from the network or from the cache, so a tag that was moved and a cache that was changed are both noticed, and it leaves `nexus.mod` as it was when it fails. The file belongs in the repository of the program;
- **what the compiler cannot check is said**: `nexus get` and `nexus list` say for each package how many `unsafe` blocks it has and in which files, and which headers, libraries, and C files its `extern` lines name. The claim of the language is memory safety, and a package is where code that is outside it comes in unseen;
- in messages a module of another package is called by the path that was written, `github.com/someone/textkit`.
- **`nexus doc`** writes what a package declares with `pub`, as Markdown: for each file that can be imported, its constants, types, traits, and functions as they are written, a function without its body, each with the comment above it; the comment that opens a file as what the file says about itself; what the package requires; and its `unsafe` blocks and C code. `nexus doc <path>` does it for a package that this one requires, from the cache, and `nexus doc file.nx` for one file. It reads the text and not the checked program, so a package that does not compile has documentation too.
- **`nexus serve`** is the site and the proxy in one program, with the cache of `nexus get` as its store. `/<path>` shows the documentation of a package, with its versions, its sum, what it requires, and its `unsafe` blocks and C code; a version that is asked for and is not in the cache is fetched from its repository once and kept, so the site lists every package that anyone asked for, and still has a version after its repository is gone. `/<path>/@v/list`, `/<path>/@v/<version>.files`, and `/<path>/@v/<version>/file/<file>` are what `nexus get` reads when `NEXUS_PROXY` names the server: the versions, the list of files with the SHA-256 of each, and one file. The SHA-256 of that list is the sum of `nexus.sum`, so a client that has the sum can tell a proxy that sends something else, and each file is checked against the list as it arrives. `NEXUS_PROXY=https://host,direct` asks the repository if the proxy does not answer;
- **what the server guards against**: it fetches only from the hosts it is told to (`github.com`, `gitlab.com`, `codeberg.org`, and `bitbucket.org` unless `--hosts` says otherwise); a file is sent only if the list of the version names it, so no address leads out of the cache; everything that comes from a package is escaped in a page, and the pages carry a policy that lets no script run; it listens on `127.0.0.1` unless told otherwise.

What it is not, to be plain about it:
- **a package is not all the files of a directory**, as it is in Go. A module is still one file, with what it marks `pub`. The entry of a package or of a directory is `lib.nx`, which passes on what the other files export with `pub import`. This kept the compiler's idea of a module as it was; whether it should be Go's is for the owner;
- **one program has one version of a package.** If two packages require different versions of a third, `nexus get` and the build refuse, and say which. Go would take the higher one; that rule is not here;
- **a build does not check the sums**, only `nexus get` does, so a cache that is changed after the last `nexus get` is used as it is;
- **it was tried against repositories on this machine only**: `git` was told to read `https://example.test/` from a directory. No package was fetched from a real host, because none exists yet, and a repository that needs a password is treated as one that is not there;
- a tag is the only kind of version: no branch, no commit, no `v1.2.0-rc1`, and no range of versions;
- `nexus doc` shows a type with all its fields, also those that a user of the package has no reason to know, because a field cannot be marked `pub` (since the fifth part of the plan a field can be `private`, and `nexus doc` still shows it); it does not link a name to its declaration, does not say which trait a type implements, and writes one page and not a site;
- **`nexus serve` is not ready to stand on the internet by itself.** It speaks HTTP without TLS, so it belongs behind a server that adds it; it answers at most 64 requests at a time, fetches at most 30 new versions in a minute and 6 for one client, and refuses a version of more than 20 MB or 2000 files, but it learns the size after it has downloaded it, with only a limit on the time of a fetch before that; nothing removes old versions from its cache; and nobody has run it for more than a test. There is no search beyond a box that takes a path, and no page for a package that is not at one of its hosts;
- **the names are chosen, and nothing is there.** The owner chose `nexus-lang.dev` for the site of the language and `pkg.nexus-lang.dev` for `nexus serve`. `deploy/` has what the second needs: a unit for systemd, a file for Caddy, which adds TLS, and the steps. The compiler does not use that server unless `NEXUS_PROXY` names it (since then the names are `nexus-lang.co` for the website and `pkg.nexus-lang.co` in `deploy/`);
- **the first use of a package trusts where it comes from.** A sum protects every later fetch. There is no public record of sums, as Go has, to compare the first one with;
- what C code a package needs is what its `extern` lines say, as for any program. Nothing installs a C library, and nothing asks before a package with `unsafe` code is added: it is shown, not gated.

- Tests: 9 directories in `tests/modules`, 1 program in `tests/errors`, 4 tests of the commands, two of which make repositories and fetch from them, one through a server that the test starts and that refuses a version that is too large and a client that asks too often, and 8 unit tests (SHA-256 against its published values, versions, the repositories that a path is tried at, the paths a proxy may name, addresses, hosts, escaping, and fetches in a minute). The suite has 245, 497, and 67 programs, and 20 and 14 tests.

### The production plan, first part: operators on bits, and a standard library

`24-production-plan.md` lists what a service in production needs, in milestones. This is M0 and the part of M1 that needs no decision by the owner. The plan asked for a type for bytes and for arithmetic that wraps; what was built, and why:

- **Operators on the bits of a whole number**: `&`, `|`, `^`, `<<`, `>>`, and `>>>`, with `&=`, `|=`, `^=`. `>>` keeps the sign and `>>>` brings in zeros, because the language has no unsigned type to tell them apart by. They bind as in Go, not as in C: `&` and the shifts like `*`, `|` and `^` like `+`, so `a & mask == 0` compares the masked value, and `x << 32 - n` is `(x << 32) - n`. A shift by a negative amount or by the width of the type or more stops the program, like an overflow; a shift to the left drops the bits that leave. There is no operator for "not": `x ^ -1`.
- **Arithmetic that wraps**: `+%`, `-%`, `*%` give the low bits of the result where `+`, `-`, `*` stop the program. This is the "explicit operation" that the table of decisions of v0.1 names. In a constant, both sides written out have no width, and the compiler asks for `as i32` or `as i64`.
- **Numbers in base 16 and 2**: `0xff`, `0b1010`, with `_` between digits. Such a number names the bits of its type: `0xffffffff` is -1 as an `i32`, as in Java, because a table of 32-bit constants could not be written otherwise. A number in base 10 that does not fit is still an error.
- **No new type for bytes.** A `String` already is a sequence of any bytes with a length, as a string is in Go; `string_push` takes 0 to 255 and `string_spare` lets C code write into one without a copy. The library takes bytes as a `String`. What a separate type would add is a check that text is UTF-8, which nothing in the language does today. This is a decision the owner can take back; the cost of doing so grows with every module of `std`.
- **`import "std/..."` without a `require`.** The compiler looks for the package `std` where `NEXUS_STD` says, else in `std` or `lib/nexus/std` beside itself or above, which finds it in this repository and where an installation would put it. A program that is in no package can import from it too.

The library, in `std/`, each module with tests beside it in `*_test.nx`:

| Module | Contents | Checked against |
|---|---|---|
| `std/encoding/hex` | `encode`, `decode` | every byte value; odd lengths and bad digits refused |
| `std/encoding/base64` | `encode`, `decode`, `encode_url`, `decode_url` | the values of RFC 4648; every length to 600; text that has a second way to be written is refused |
| `std/crypto/sha256` | `new`, `write`, `finish`, `sum` | the sums NIST publishes, a million bytes, lengths at the edges of a block (from `shasum`), and the same input in parts of 1 to 130 bytes |
| `std/crypto/hmac` | `sum_sha256`, `equal` | RFC 4231, and keys of 64 and 65 bytes (from Python's `hmac`) |
| `std/io` | `Reader`, `Writer`, `Error`, `read_all`, a `String` as a `Reader` and as a `Writer` | — |
| `std/fs` | `open`, `create`, `append`, `close`, `remove`, `read_file`, `write_file`; a `File` is a `Reader` and a `Writer` | a file of 200,000 bytes written and read back |

The check that M0 set itself runs: a program reads a file of 123,457 random bytes through `Reader`, 1000 at a time, and prints the same sum as `shasum -a 256`. Its only `unsafe` is in `std/fs.nx`.

What it showed:

- **the language was enough.** SHA-256 is 150 lines with no `unsafe`, and the traits, generic functions over a trait, and `?` on `Result` worked across packages the first time they were tried there.
- **speed.** 200 MB through `sha256.write` took 0.52 s, 383 MB a second, the median of 7 runs on an Apple M4 Max with the release compiler. That is plain code against plain code; Go and OpenSSL use the SHA instructions of the processor and are several times faster, which was not measured here. The inner loop reads its words from a `List<i32>` with a check of every index.
- **a file is not closed by itself.** A struct cannot say what happens when its owner ends, so `fs.close` is called by hand, and a forgotten call leaks the file until the program ends. Connections and locks will need the same. This is the first gap of the language that the library found. (Closed since: `Drop`, in the third part below.)
- **no value that every hasher has.** A program has no global values, so each `Hasher` builds its table of 64 constants when it is made. HMAC of a short message makes two.
- **`hmac.equal` has no early return**, and nothing in the language promises that the compiler keeps it that way.
- **a constant and a variable differ in one case.** `1 << 31` in a constant is refused as a value that does not fit, where the same in a function gives the lowest `i32`.
- **module names collide with functions.** `hmac` could not call its function `sha256`, because it imports a module of that name; it is `sum_sha256`.

Not done from M0 and M1: a common error type beyond `io.Error`; `sha1` and `sha512`; random bytes; JSON as a module of `std` (it is still `examples/json`); and `jwt`, which the plan puts in a repository of its own.

- Tests: 5 programs in `tests/run`, 15 in `tests/errors`, 19 tests in `std/`, which one new test of the suite runs, with a program in no package that imports `std`, and with `NEXUS_STD`. The suite has 250, 512, and 67 programs, and 20 and 15 tests. The tests of `std` and the new programs run under the sanitizers without a report.

### The production plan, second part: the rest of M1, and a guide

- **`std/crypto/sha1`, `std/crypto/sha512`** (with SHA-384), in the shape of `sha256`. The tables of SHA-512 are checked against their definition, the roots of the first primes, by the script that wrote them. `hmac` now has `sum_sha1`, `sum_sha384`, `sum_sha512`: one function that takes the hash as a function value does the work for all four.
- **`std/crypto/rand`**: `bytes` and `below`, over `getentropy` of the system. A system that gives no random bytes stops the program.
- **`std/collections/map` and `std/encoding/json`**: the code of `examples/json`, with the names a module of a library has (`json.parse`, `map.insert`), and with `at`, `int_at`, `object`, `set`, `text` for objects. `examples/json` stays as it is: the suite and a benchmark read it, and it is what v0.2 showed. The two copies will drift; the one in `std` is the one that is kept up.
- **`std/time`**: `unix()`, the one thing `jwt` needs from a clock. The rest of `time` came with M2.
- **`packages/jwt`**: `sign` and `verify` for HS256, HS384, HS512. It is a package of its own with its own `nexus.mod`, in this repository until it has one. The one who verifies names the algorithm, so a token that says `none` or names another is refused; the signature is compared before anything of the claims is read; `exp`, `nbf`, `iss`, `aud`, and a leeway are checked; a `crit` header is refused.
- **A guide**: `std/README.md` and `packages/jwt/README.md` say what each module is for, with an example and its output. A test of the suite runs every example and compares what it prints, so the guides cannot fall behind the code without the suite failing.

How they were checked. Each expected value comes from outside the code under test:

| Module | Against |
|---|---|
| `sha1`, `sha512` | the sums NIST publishes; 13 lengths around the edges of a block for each of SHA-1, SHA-384, SHA-512, from `shasum`; the same input in parts of every size up to two blocks |
| `hmac` | RFC 4231 and RFC 2202, and keys of exactly one block and one byte more, from Python's `hmac` |
| `rand` | lengths, two draws that differ, every byte value in 100,000 bytes within 7 standard deviations of its share |
| `json` | RFC 8259: values, escapes, pairs of escapes, 26 texts that are not JSON, bytes that are not UTF-8, 200 levels and 201 |
| `jwt` | the example of RFC 7515, the token that jwt.io shows, tokens signed by Python for each algorithm, which `sign` must write byte for byte; then one character changed at each of the 127 places of a token, and 28 other checks of a token that must be refused, each for its own reason |

The lengths at the edges of a block found a fault: SHA-512 was wrong for 112 to 119 bytes past a block, where the padding needs another block. The published sums of "abc" did not show it. Two faults were then put into `jwt` on purpose, a comparison that always agrees and `>` for `>=` at the time of expiry, and the tests failed both times.

What it showed:

- **a `require` cannot name a directory with a space in its path.** `nexus.mod` splits its lines at spaces. The test of the guides works around it with a path relative to the package.
- **a function that returns a borrow that may be absent cannot pass on one that it got from a call**: `json.at` could not be `map.get(...)`, and looks the entry up itself. (The limit is narrower than this says: it holds where an argument of the call is made inside the function, as the key is here; otherwise `return map.get(...)` works.)
- **a list written out needs its type said** when the numbers are in base 16: `let mut k: List<i64> = list_new()`.
- **`jwt.verify` takes the time from the caller.** It is right for tests, and one more thing to get wrong in a server; a `verify_now` waits for a decision on whether a package may read the clock by itself.
- still true from the first part: a `Hasher` builds its table when it is made, so an HMAC builds two; nothing closes a file (closed in the third part, below).

Not done: tokens signed with a public key, which wait for TLS in M5 (since then: the eighth part); a struct filled from JSON by its field names; a common error type across modules.

- Tests: 45 in `std/` and 8 in `packages/jwt`, and 13 examples in the two guides, run by two tests of the suite. The suite has 250, 512, and 67 programs, and 20 and 16 tests. Every test of `std` and of `jwt` runs under the sanitizers without a report.

### The production plan, third part: a destructor, ML-DSA, and M2

Three things, in the order the owner asked for them: a file that closes by itself, tokens signed with ML-DSA, and the second milestone of `24-production-plan.md`.

**A destructor.** `Drop` is a trait the compiler knows, with one method, `fn drop(self: &mut Self)`. A struct with an `impl Drop` has that method called once, when its owner ends: at the end of a block, at an early `return`, at `?`, when a list, an arena, or an enum that holds it is released, and when a value is assigned over. `fs.File`, `net.Listener`, `net.Conn`, and `net.Udp` close this way; `fs.close` is still there for the one who wants to see the error.

The rules, each with a program in `tests/errors`:

- only a struct can have one, and the signature is fixed;
- a struct with `Drop` is one value to the ownership check: no field can be moved out of it, by `let`, by `match`, or by a call. `exchange` on a field is allowed, because something is left in its place;
- `drop` cannot be called by a program, so it cannot run twice;
- such a value cannot be cloned, alone or inside a list, an arena, a struct, or an enum, and cannot be a `const`: there would be two values to close one resource;
- it cannot be written through a `Shared`, and cannot cross to C by value.

What a program has to know:

- a value made inside an expression and not given a name lives to the end of its block. `net.listen(...)` written as an argument keeps the port until the block ends;
- a `panic` ends the program without running destructors. The system closes the descriptors; a file half written stays half written (changed since: inside `task.attempt` and in a task the destructors run, `26-failure-isolation.md`);
- an instance of a generic struct can have a `Drop` (`impl Drop for Box<File>`); there is no `impl<T> Drop`.

A review by a second agent found four faults before this was called done, all fixed, each with a test: a field of a moved value assigned again released it twice; a `const` and a `clone` made a second owner; a C function could take the struct by value; and, older than `Drop`, `list_remove` on a list of lists used the size of the wrong type.

**ML-DSA** (FIPS 204), in `std/crypto/mldsa`, on a new `std/crypto/sha3` (SHA3-256, SHA3-512, SHAKE128, SHAKE256). The three levels, 44, 65, and 87; a key pair from a seed of 32 bytes; signing with and without fresh random bytes; a context. `packages/jwt` signs and verifies with it under the names `ML-DSA-44`, `ML-DSA-65`, `ML-DSA-87`, and refuses a key of the wrong length before it looks at the token.

It was checked against OpenSSL 4.1.1: the public and the private key from a seed, and the signature without random bytes, are the same bytes for the three levels; signatures made by OpenSSL verify; OpenSSL verifies signatures made here with random bytes. The tests keep these as fixed values, because the Linux of CI has no ML-DSA. Three checks of `verify` and the signature check of `jwt` were each taken out in turn, and each time a test failed.

Two limits, said in the code and in the guides: **signing has not been reviewed for timing that depends on the key**, and nobody outside this project has reviewed the code. `24-production-plan.md` says to wrap a reviewed library for signatures; this one is written because it had to work before TLS exists, and it should be replaced or reviewed before a key that matters is used with it.

**M2.** In `std/`:

| Module | What it has |
|---|---|
| `time` | the clock of the wall and one that never goes back, `sleep`, durations, a date from a count of seconds and back, RFC 3339 and HTTP dates written and read |
| `os` | arguments, the environment, `exit`, writing to the two outputs, and `load_env` for a file of `NAME=value` lines, which does not replace what the environment already has |
| `fs` | besides files: directories made, removed, listed; `rename`, `exists`, `is_file`, `is_dir`, `size` |
| `log` | four levels, fields with a type, lines as text or as JSON |
| `net` | TCP listener and connection, UDP, name lookup, a time limit on every read, write, accept, and connect; `serve` starts a thread for a connection, up to a limit |
| `net/http` | the server of `examples/http` moved: keep-alive, chunked bodies both ways, limits on the head and the body, time limits; a router with `:name` and `*rest`, 404, 405 with `Allow`, `HEAD` through `GET`; a client with `get`, `post_json`, `fetch` |
| `net/http/middleware` | request id, access log, security headers, CORS, a limit on the body, a bearer token checked by a function the caller gives, a rate limit for each client |

`examples/http/server.nx` is now 131 lines on these modules, with no C of its own, and `examples/service` is the service the plan names without its database: `POST /login` gives a JWT, signed with HMAC or with ML-DSA-65 by what the environment has; `GET /me` and `POST /sum` need it; the log is JSON lines; the settings come from `.env`.

A chain of middleware reads as calls inside calls, `mw.access_log(mw.request_id(handler), logger)`. Each is `bind(state, function)`. It works without closures; the state of each has to be a struct with a name, which is more to write than in Go.

Measured as in stage 7, medians of 5 rounds, 16 connections, Apple M4 Max:

| Server | Connections kept open | A new connection each | Memory after | Executable |
|---|---:|---:|---:|---:|
| NEXUS, `hello` | 146,600 requests/s | 34,000 requests/s | 2.1 MB | 187 KB |
| Rust, `hello` | 154,300 requests/s | 30,700 requests/s | 2.2 MB | 532 KB |
| Go, `hello` | 115,600 requests/s | 31,100 requests/s | 20.9 MB | 8,074 KB |
| NEXUS, `/me` with a JWT | 134,400 requests/s | 32,000 requests/s | 2.8 MB | 296 KB |
| Go, `/me` with a JWT | 91,600 requests/s | 29,900 requests/s | 23.3 MB | 9,108 KB |

The server on `std` is as fast as the one written by hand for stage 7 (0.95 times Rust now, 0.96 then), and twice the size. The service checks an HS256 token on every request and is at 1.47 times the one in Go with `net/http` and a JWT checked by hand on its standard library. The first measurement was 0.61: every allocation and release added to one counter shared by all threads, kept for the leak check. The counter is now kept only when `NEXUS_LEAK_CHECK` is set.

What the compiler needed:

- `value.method(args)` now prefers a method of a trait of the value's type to a free function of that name; `conn.write(bytes)` had found `json.write` from an import;
- the size of an element for a list of lists, above;
- the counter of live blocks, above.

What it showed:

- **there is no state that threads share and change, in NEXUS.** The state of a `Bound` handler is read only. The table of the rate limit is in C behind a lock, and the count of open connections is atomic in C. This is M4, and it is the largest thing missing for a real service: a cache, a pool of database connections, and a counter all need it (built since: the fifth part, below);
- **a handler that fails ends the server.** A `panic` ends the program, so there is no middleware for recovery. It needs a decision about what a panic is (decided since: `26-failure-isolation.md`);
- **a C file named by `extern` from two modules of one program is compiled twice** and does not link. `net_test.nx` reaches a helper through `net` because of it (today it links if both write the same path from the same directory). Fixed later: two paths of one file are one file;
- **a mistake in a destructor can hang a test instead of failing it.** With the close of `Conn` taken out, the test of the server waited for ever;
- not built of M2's list: gzip, a time limit on a handler, a response sent in parts as it is made, and recovery, above.

Not checked when this was written: the new C code on Linux, and the service under the sanitizers with many connections. Both were done after: CI ran the suite on Linux x86-64 at commit `65e15eb`, and the fourth part, below, loads the service under the thread and the address sanitizer.

- Tests: 101 in `std/` and 13 in `packages/jwt`, and 22 examples in the two guides. The suite has 262, 526, and 68 programs, and 20 and 15 tests; the test of the reader and writer of `examples/http` went with those files, and its cases are in `std/net/http_test.nx`. Every test of `std` and of `jwt` runs under the sanitizers and the leak check without a report.

### The production plan, fourth part: M3, a database

`std/database/sql` is the interface, `packages/sqlite` the first driver, and `examples/service` keeps its users and their notes in a SQLite file.

**The interface.** A driver gives a type with the trait `Connection`: `execute(statement, &params)` for a statement that gives no rows and `query(statement, &params)` for one that does. `Params` holds the parameters in the order of the `?` marks; `Rows` holds every row, read before `query` returns; a value is `Null`, `Int`, `Real`, `Text`, or `Blob`, and each function that reads one gives an `Option`, so a null is never a zero. `begin`, `commit`, `rollback`, and `transaction(&mut db, &work)` are generic over the driver. An `Error` has a `kind` (`Constraint`, `Busy`, `Other`; since then, also `Lost`), the code of the driver, and its message.

Two questions of the plan are answered by it:

- **"A statement can only be built with parameters and not by joining text."** The text of a statement is a `str`, text written in the source, and the language has no way to make a `str` from a `String`. So `db.execute(built, ...)` with a `String` is an error of the compiler, `expected str, found String`, and nothing is checked at run time. The driver adds two rules: the text is exactly one statement, and the count of parameters is the count of marks. The price was that a statement could not be put together at run time at all, which a search with optional filters wants; `sql.Statement`, a list of `str` pieces, came after (see "continued", below).
- **Whether a database interface needs dynamic dispatch** (open since M0). Not for this: a function over any database is generic, `fn f<C: sql.Connection>(db: &mut C)`, and the program names its driver where it opens the connection. A program that picks its driver from a setting at run time cannot be written; no program here needs to.

**The driver.** `sqlite.c` is 225 lines over the SQLite of the system, and `lib.nx` 305 lines: `open`, `open_existing`, `open_to_read`, `memory`, `close`, `wait`, and the `Connection`. A `Database` and each statement inside a call are closed by `Drop`, so every path out of a function, a `?` included, leaves nothing open; SQLite itself confirms it, because it refuses to close a connection with a statement open, and a test closes one after each kind of failure.

A server needs more than one connection and NEXUS has no value that threads change together, so the connections that wait are kept in C behind a lock, as the table of the rate limit is (both are NEXUS since the fifth part, below): `sqlite.pool(&path, most)`, `sqlite.take(&pool)`, and the connection goes back when its owner ends. A transaction left open is undone before the next user gets the connection. The pool is not what the plan expected ("SQLite needs no pool"): with a connection opened for each request the service read a row 40,000 times a second, because every new connection reads the schema again; with the pool, 127,000.

**The service.** `store.nx` has every statement; `main.nx` knows users and notes. `POST /notes`, `GET /notes`, `GET /notes/:id`, `DELETE /notes/:id`, each for the user of the token, and `/login` now checks a password against a key stored in the database. For that, `std/crypto/pbkdf2` (PBKDF2 with HMAC-SHA-256, checked against Python's `hashlib`): the first form, on `hmac.sum_sha256`, took 288 ms for 100,000 rounds; the one that is there keeps the two states of the key and runs two steps of SHA-256 a round with no allocation, 57 ms. The 600,000 rounds that the service uses take 0.21 seconds, against 0.14 for OpenSSL.

How it was checked:

| What | Against |
|---|---|
| `sql` | a connection that writes down what it is asked: the order of `BEGIN`, the work, and `COMMIT` or `ROLLBACK`; the error that comes back |
| `sqlite` | values of every kind in and out, the two ends of `i64`, a 0 byte in text, every byte value in a blob; text that would change a statement if joined in; the codes SQLite documents for each failure (2067, 1299, 14, 8, 5, 1); a transaction that a `CHECK` breaks half way; two connections on one file; the pool |
| `pbkdf2` | seven values from Python, with lengths that cut a block and a password longer than a block of the hash |
| the service | requests by `curl`, the file read back with the `sqlite3` program; then 16 clients reading and writing, built with `-fsanitize=thread` and with `-fsanitize=address,undefined`: no report |

Fifteen checks of the driver were taken out one at a time; a test failed for thirteen. The two that no test can see guard paths that cannot be reached today: an empty blob whose address is null, and a connection that goes back to its pool after `close` refused it.

Measured as before, medians of 5 rounds, 16 connections, Apple M4 Max. The service in Go uses `database/sql` with `github.com/mattn/go-sqlite3`, the driver most Go programs use, with its pool and with statements prepared once; both have the same tables and settings (WAL, `synchronous = NORMAL`):

| Service | `GET /me`, token only | A row read | A row added | Memory after | Executable |
|---|---:|---:|---:|---:|---:|
| NEXUS | 132,000 requests/s | 126,700 requests/s | 26,200 requests/s | 7.7 MB | 339 KB |
| Go | 88,800 requests/s | 64,200 requests/s | 24,900 requests/s | 28.7 MB | 13,035 KB |

What limits each number: a read in NEXUS is almost the cost of the request without the database, so the program that asks is the limit; in Go each statement crosses from Go to C and back through `database/sql`. A write is limited by SQLite, which lets one connection write at a time, in both. The Go driver brings SQLite 3.55 and NEXUS uses the 3.54 of the system. The memory of the NEXUS service grew from 2.8 MB to 7.7 MB with the connections the pool keeps.

What it found outside the database:

- **A race in the runtime.** `string_cstr` wrote the 0 byte after the text each time a string was given to C, through a shared borrow. The path of the database is a `String` in the state of a handler, which every thread borrows, so two threads wrote the same byte at once: the thread sanitizer reported it on the first run. It was the one thing stage 4 of v0.3 had marked "to be looked at again before strings are shared between threads". Now everything that changes a string writes the byte, and giving a string to C writes nothing. The size of a string's block did not change. The six programs of the benchmarks moved by no more than runs differ: `alloc`, which makes 4,000,000 strings, from 0.89 to 0.94 times Rust, and `graph`, which has no strings, from 0.89 to 0.95 in the same run.
- **A 204 answer had a body.** `http.status_only(204)` sent "No Content" and a `Content-Length`, which a client may read as the start of the next answer. `write_response` now leaves the body and the length out for 204, 304, and 1xx. M2's tests had not asked.
- **A private function of an imported package hides a built-in.** The driver had a private `bind`; a program that imported the driver could not call the built-in `bind`, and was told that `bind` is private. The driver's function has another name now; the compiler still does this.
- **`benchmarks/http.py` hides Python's `http`** from any script beside it, so `urllib` cannot be imported there. `service.py` uses `curl`.

Not done, and why:

- rows one at a time, and statements kept prepared between calls. (Both done since; see "continued", below.)
- a driver for a database across a network. That is M5, after TLS (since then: the eighth part);
- `nexus get` of `sqlite` from a git host: like `jwt`, it is in this repository;
- migrations of a schema. The service makes its tables with `IF NOT EXISTS`.

- Tests: 110 in `std/`, 13 in `packages/jwt`, 16 in `packages/sqlite`, and 25 examples in the three guides. The suite has 263, 526, and 68 programs, and 20 and 15 tests. Every test of `std` and of the packages runs under the sanitizers and the leak check without a report. CI installs `libsqlite3-dev` on Linux for the driver.

### The production plan, fourth part, continued: what M3 left

The owner asked for the four things the report of M3 named as not done.

- **Rows one at a time.** The trait `Connection` has four more methods, `start`, `columns`, `next`, `end`, and `sql.each(&mut db, &statement, &with, &mut state, row)` is written on them once for every driver: it calls `row` for each row and ends the statement on every path, a row that fails and a `row` that says stop included. There is no cursor that a program holds: a struct cannot keep a borrow of its connection, and while `each` runs the connection is lent to it, so the compiler refuses a second statement on it from inside `row`.
- **A statement put together at run time.** `sql.Statement` is a list of `str`; `sql.statement(first)` and `sql.add(&mut statement, part)` are the only way to fill it that a program would write, and the type keeps the rule even against a struct written out by hand, because a `List<str>` holds nothing but source text. `sql.run` and `sql.rows` are `execute` and `query` for it. `GET /notes?before=<number>` of the service is such a statement.
- **Statements kept ready.** A connection of `sqlite` keeps the last 32 statements it ran, by their text, in `sqlite.c`. A query by key takes 0.54 microseconds with it and 1.32 without (200,000 runs in one thread, three times each, Apple M4 Max). The service did not move: 124,000 reads a second against 126,700 before, inside what runs differ, because a microsecond is little of a request and the program that asks is the limit. The test for it found a fault of its own making: a kept `SELECT *` gave the old names of its columns after `ALTER TABLE`, because SQLite reads a kept statement again only when it is first stepped. The names are now asked after the first row.
- **A built-in name hidden by an import.** A name of the language now means the language's unless the module itself declares it; a function of an import with that name, with `pub` or without, is written with its module, `hmac.equal`. Before, `equal(...)` in a program that imported `hmac` meant `hmac.equal`, without a word. No program in the repository relied on it.
- **CI on Linux with `libsqlite3-dev`** ran at commit `8d52e61` and passed.

Seven more checks were taken out of the driver one at a time, and a test failed for each.

- Tests: 114 in `std/`, 13 in `packages/jwt`, 21 in `packages/sqlite`, and 26 examples in the three guides. The suite has 263, 526, and 69 programs, and 20 and 15 tests.

### The production plan, fifth part: M4, first stage, threads

The plan says M4 waits for Go developers to try the tutorial and for the owner to confirm the target user and the thesis. The owner ordered it to start with both open. `25-concurrency-threads.md` is its design document; this is what was built and what building it showed. Passages above that say NEXUS has no value that threads change together, that the table of the rate limit and the pool of SQLite are in C behind a lock, and that `net.serve` takes addresses, describe the state before this part.

**Built.**

- `std/task`: `group()`, `start(&group, work)`, `wait`, `running`. A task is a `Bound<fn()>` on a thread of the system; a `Group` waits for its tasks in its `Drop`.
- `std/sync`: `Mutex<T>` with `with`, `when`, `when_within`, `into_value`; `Atomic` with `load`, `store`, `add`, `swap_if`; `Channel<T>` with `send`, `receive`, `receive_within`, `close`.
- `net.serve(listener, handler, most)` takes a `Bound<fn(Conn)>` and is a loop in NEXUS on a group. `std/net/http/middleware.c` is gone: the table of a rate limit is a `sync.Mutex<List<Slot>>` in the state of that limit, so two limits no longer count together and `forget_counts` is gone with the one table. The pool of `packages/sqlite` is a `Shared<sync.Mutex<Idle>>`. `std/net_test.c` is gone: the tests start their server with `task.start` and hand it the listener on a channel.

**The language got four things.**

- `mut_of(&place)`, in `unsafe`, as an argument for a `&mut` parameter: the one place where a writer vouches for a `&mut` borrow that the checker cannot see. `sync.nx` has it seven times, each between taking a lock and letting go of it.
- `bound_into_ptr(bound)` and `ptr_into_bound(address)`: an owner of a bound function goes into an address and is taken back once, which is how a task reaches its thread. `ptr_to_bound`, which was there, makes one more owner and leaves the first.
- `private` fields. Every field of a struct could be read from any module, so the value of a mutex could be read with the lock not held. A field declared `private name: T` is named only in the module of its struct, and `equal`, `hash`, `compare`, `to_string`, `print`, `clone`, and the copy for a write through a `Shared` are refused for a type that holds such a struct. This was not in the plan; the mutex is unsound without it.
- A name of the language means the language's unless the module declares it (from the fourth part, continued), which `bind` in the driver had needed.

Since then, in the sixth part: `sync.nx` uses `mut_of` three times, `Channel` is written on `when_within`, a generic function can be a value, and tasks can be stopped.

**The rule for what crosses threads** is that everything may: a task reaches a value only through the state of its bound function, which it gets as `&State`, and no value can be written through a `&` borrow. No type is marked as safe to send or to share.

**What the review found.** An agent was asked to write a program without `unsafe` that a sanitizer reports. The rules of the language held against about ninety forms. Three programs got through, all by way of the library: `os.env` beside `os.set_env` (a use after free in the C library's table), a second `sqlite.Database` made from the public `handle` of the first (a double free, and a race in SQLite), and a `sql.Cursor` cloned and used after its statement ended (a crash). The first has a lock in `os.c` now; the fields are private; and the driver looks a cursor up among its open statements before it follows the address. The same pass made the number of a file, a socket, and a listener private, and removed `net.listener_of` and the public `net.conn_of`, which made owners from numbers.

**What it showed.**

- **The thesis held where it was tested, and the test was narrow.** No hole needed a marker on types. But tasks are threads that own their state; the hard case, a borrow that crosses into a group of tasks, was not built.
- **Safe code is only as safe as the `unsafe` behind it.** All three findings were a safe function or a public field over something of C. The compiler cannot see them, and a review found them. Each package that wraps a C library needs the same review.
- **Private fields were missing from the language**, and nothing before a mutex had asked for them. Handles and file numbers had been open to forgery since M2.
- **No closures and no generic function as a value cost the most here.** `with` takes a plain function and one argument, so three values going in need a struct; `Channel` repeats by hand what `when` does; there is no `spawn` that gives back a result, and no way to move a value into a task except on a channel.
- **Speed did not change.** The HTTP server: 145,268 requests a second on kept connections against 144,994 with the threads in C; a row read by the service: 127,831 against 124,025. Starting a task and waiting for it takes 12 microseconds, a `with` on a free mutex 8 nanoseconds, `add` on an atomic 1.

Not done, with the reason in `25-concurrency-threads.md`: a scheduler with non-blocking I/O, cancellation and deadlines, a borrow that crosses into a scope, a check for deadlock. Not checked: this part on Linux, which CI does at the next push. (It did, at `346e344`, and passed.)

- Tests: 128 in `std/`, 13 in `packages/jwt`, 23 in `packages/sqlite`, and 28 examples in the three guides. The suite has 265, 544, and 69 programs, and 20 and 15 tests. Every test of `std` and of the packages runs under the address sanitizer with the leak check and under the thread sanitizer without a report.

### The production plan, sixth part: M4, second stage, stopping and waiting

What the first stage left, except the borrow that crosses into a scope. The design and the measurements are in `25-concurrency-threads.md`, sections 6 and 7.

**Built.**

- `task.stop`, `stop_after`, `stop_asked`, `stopped`. A task is asked to stop, never made to: every wait that can answer "nothing" answers so at once, and the task leaves by its ordinary ways out.
- `net.serve_turns(listener, turn, fresh, most, idle)`: a connection holds a thread only while it has something to say, and waits in `kqueue` or `epoll` otherwise, in the middle of a request too. `std/net/http` is built on it.
- `nexus test --timeout <seconds>`: a test that runs longer, 10 minutes if nothing is said, is ended and counts as failed. A test that hung was found while breaking the stop on purpose.
- `task.start_with`, `spawn` and `join`, and `map` over a list on several threads, in NEXUS with no `unsafe` of their own.

**The language got one thing.** A generic function is a value where its type arguments are known: from the wanted function type, from parameters that earlier arguments decide, or from the state given to `bind`. This removes the first limit that the first stage recorded, and with it the hand-written lock code of `Channel`.

**What it showed.**

- **A benchmark found what the tests did not.** One pipe for all the tasks of a group cost 12% of the requests of the server. On macOS, `poll` costs more for every socket that the process holds, so 10,000 parked connections halved the rate until each thread had a `kqueue`.
- **Not made: a scheduler of green threads.** A handler that waits holds its thread. (Made since: `31-light-tasks.md`.)
- **A slow client costs CPU instead of a thread.** A thread is started for every arrival of its bytes. Keeping threads waiting for the next turn was tried, measured, and taken out. (Since then: the third stage.)
- **Linux found a race that macOS had not:** a socket was watched after the lock under which it was stored had been let go.
- **A second review found six faults**, the worst a stop time that a sleeping task never learned of. All are fixed; `25-concurrency-threads.md`, section 8, lists them.

- Tests: 149 in `std/`, 13 in `packages/jwt`, 23 in `packages/sqlite`. The suite has 266, 550, and 70 programs, and 20 and 15 tests.

### The production plan, seventh part: M4, third stage, lending and slow clients

Three limits that the second stage recorded. The design and the measurements are in `25-concurrency-threads.md`, sections 3 and 7.

**Built.**

- `task.each(&mut items, tasks, state, work)`: the elements of a borrowed list, changed where they are by up to `tasks` threads. It needs two functions of the compiler that only `std` can call.
- A turn of `net.serve_turns` runs on the thread that watches the sockets first (`On.Loop`), and takes a thread only when there is work (`Turn.Thread`). An answer that the socket does not take waits without a thread (`Turn.WaitToWrite`). `net.write_part` writes what fits.

**What it showed.**

- **`write_time` had never worked on macOS.** `send` does not follow `MSG_DONTWAIT` there, so a client that did not read held a thread for good. Sockets are non-blocking now.
- **The cost of slow clients was in starting threads.** 1,000 of them cost 6.6 seconds of CPU in 5 before, and 0.3 now.
- **A review found two faults**: requests that waited for a thread were closed by a stop, and a full read was taken to mean more was behind it.
- **A test can pass for the wrong reason.** "No connection has a thread" was also true before the threads had started, and an answer of 4 MB could be swallowed whole by the buffers of a connection.
- **Still not built:** a borrow held by a task of its own. Tasks that share threads were built later (`31-light-tasks.md`).

- Tests: 160 in `std/`, 13 in `packages/jwt`, 23 in `packages/sqlite`. The suite has 266, 553, and 70 programs, and 20 and 15 tests.


### The production plan, eighth part: M5, TLS and the databases across a network

**Built.**

- `std/crypto/tls`: TLS 1.2 and 1.3, client and server, on OpenSSL 3.0 or later, with certificates, the check of the name, and ALPN. It is a layer under `net.Conn`, so what reads and writes a connection did not change, and only a program that imports it is linked with OpenSSL. A connection that ends without the closing message of TLS is an error.
- `std/crypto/pkey`, `rsa`, `ecdsa`, `ed25519`, `x509`: keys, signatures, and certificates of the same library. `pkey.c` and `tls.c` are the C; every `unsafe` block is a call of them.
- `std/net/https`: the server and the client of `std/net/http` over TLS. A handshake must be done within the time for the headers.
- `packages/jwt/pk`: RS256, ES256, EdDSA, and key sets.
- `packages/postgres` and `packages/mysql`: the two protocols written in NEXUS, with no `unsafe`. SCRAM-SHA-256, where the server has to prove that it knows the password too; `caching_sha2_password` and `mysql_native_password`; parameters sent apart from the text; TLS unless it is turned off; a pool.
- `sql.Kind.Lost`: the connection failed, or the server is stopping or not ready. The statement may or may not have taken effect.
- `examples/service` runs on SQLite, PostgreSQL, or MySQL, chosen by `DATABASE_KIND`.
- `scripts/test-databases.sh`: both servers in containers that take only TLS from the network, the tests of the two drivers, and `service-restart.py`, which restarts each database under load. CI runs it on Linux.

**How it was checked.**

| What | Against |
|---|---|
| `tls`, `https` | a client and a server of `std` against each other: the name, the root, ALPN, a plaintext client, a handshake that never ends, and 50 quiet connections that hold no thread |
| `pkey` and what is on it, `jwt/pk` | keys, signatures, tokens, and key sets made with the `openssl` command; test 1 of RFC 8032; HS256 made from the text of a public key, refused |
| the drivers | PostgreSQL 17 and MySQL 8.4 over TLS, and servers that answer with what is not the protocol; connections that the server ended, idle and in use |
| the service | 16 clients adding and reading notes while the database is restarted |
| every test of `std` and of the packages | the address and undefined-behavior sanitizers and the leak check, on Linux arm64 with OpenSSL 3.0; the tests of the drivers against the servers from there too. The suite itself also on macOS with OpenSSL 4.1, in both modes of the cache, and the tests of TLS and of the drivers with OpenSSL 3.5. Since then: the address sanitizer of these runs did not check the code generated from NEXUS; see the ninth part |

The last one is the "done when" of the plan. On an Apple M4 Max, PostgreSQL was away for 0.2 seconds and 48 requests got 503; MySQL was away for 3.6 to 3.8 seconds and about 2,000 did. No request went unanswered, none failed from two seconds after the database was back, every note answered with 201 was there, and the service held 16 connections of the 20 it may. It did the same built with the address and undefined-behavior sanitizers. With connections that failed returned to the pool on purpose, the test fails.

**What it showed.**

- **A bug of the compiler.** A function of the main file with the name of a method of a trait, `execute` say, made `value.execute(...)` in other modules call an unknown function. It is fixed, with a test in `tests/modules`.
- **Bytes that TLS has taken from a socket do not wake a set that watches the socket.** The loop of `net.serve_turns` asks the layer for what it holds (`25-concurrency-threads.md`, section 7); without that, a test of quiet connections times out.
- **The pool recovers from a restart even without looking first.** A connection that the server closed fails at its first use and is not returned. Looking when it is taken saves that one request.
- **A fault older than this stage, not fixed.** The runtime calls destructors through a pointer of another type than theirs, `void (*)(void *)`. `clang` 18 on Linux reports it as undefined behavior in `std/task` and in the middleware, with the code of the commit before M5 too. The sanitizer run above has that one check off (`-fno-sanitize=function`).
- **Linux x86-64** was not run before the commit. Since then CI ran it at `01a3456` and passed, the tests against the two databases and the restarts among them.
- **Not built:** statements kept prepared in `postgres`; rows of PostgreSQL types beyond numbers, `bool`, and `bytea` as anything but text; `COPY`; a client certificate from files; MySQL authentication by the public key of the server; a fuzzer (the ninth part, since); a review by anyone outside the project.

- Tests: 176 in `std/`, 17 in `packages/jwt`, 23 in `packages/sqlite`, 10 in `packages/postgres`, 13 in `packages/mysql`, and 35 examples in the six guides. The suite has 266, 553, and 71 programs, and 20 and 15 tests.


### The production plan, ninth part: a fuzzer

**Built.**

- `scripts/fuzz.sh` and `fuzz/`: a fuzzer that keeps the inputs that reach new code, on the coverage counters and the address sanitizer of `clang`. It is its own, about 400 lines of C, because the `clang` of Apple has no libFuzzer. Six targets: JSON, HTTP requests, HTTP answers, JWT, and what a server of PostgreSQL or of MySQL sends to its driver.
- An input that failed is kept in `fuzz/found/`, and every run begins with it.
- CI runs each target for 20 seconds on Linux.
- With `-fsanitize=` in `NEXUS_CLANG_FLAGS`, the compiler now marks its functions for the sanitizer.

**What it showed.**

- **The sanitizers had not checked the code generated from NEXUS.** `clang` instruments a function of IR only when the function carries an attribute, and the compiler gave none. The server stage said so (above: "the sanitizers see the runtime and the C layer"), and every later "under the sanitizers without a report" forgot it. Those runs did check the runtime, the C files, and every allocation and release. With the attribute, every test of `std` and of the packages and every program of `tests/run` ran under the address sanitizer and under the thread sanitizer with no report. (The undefined-behavior sanitizer does its checks when `clang` reads C, so it has never checked the generated code and still does not.) A test of the suite reads past a list and expects the report.
- **Three faults in what reads a server**, each with a test that fails without the fix:

| Fault | What a server had to send |
|---|---|
| `packages/mysql` stopped the program | a prepared statement whose number does not fit in `i32` |
| `packages/postgres` stopped the program | an error whose code is a long number |
| the client of `std/net/http` took it for an answer | a status below 100 |

  The first two were in the drivers that the eighth part added.
- Two more failures were faults of the targets themselves: they read a column that the result did not have.
- **A fault older than this stage.** A task takes itself off the count of its group before it releases its share of what the group holds, so `wait` could return, the group could end, and a program that ended right then could fail the leak check with one block not released. With `NEXUS_LEAK_CHECK` set, two tests of `std/task` did so once each, in some hundreds of runs under the address sanitizer. CI on Linux x86-64 failed on it too, in a test of `std/sync`, at the commit of this stage. Fixed after that commit: a group that ends waits until it is the only owner. A sleep after the count, in a copy of `std` and the packages, made tests of nine test files fail the leak check before the fix, all 21 of `std/task` among them, and none after it.

**How far it goes.** Five minutes for each target on an Apple M4 Max, 4.4 million inputs in all, ended with no failure. That is a short time for a fuzzer, and a target reaches a part of what is linked into it, not all. The server side of `std/net/http` is run only as far as the functions that read a request, without a socket. SQLite, TLS, and the certificates are libraries in C that are not fuzzed here.

- Tests: 177 in `std/`, 17 in `packages/jwt`, 23 in `packages/sqlite`, 11 in `packages/postgres`, 14 in `packages/mysql`, and 35 examples in the six guides. The suite has 266, 553, and 71 programs, and 20 and 16 tests.

### The production plan, tenth part: MySQL, Redis, and AWS in `std`

The owner asked for connections to MySQL, Redis, and the most used services of AWS in the standard library.

**Built.**

- `std/database/mysql`: the driver of the eighth part, moved from `packages/mysql`, with `from_env`. A program that required the package imports `std/database/mysql` instead and drops the `require`.
- `std/database/redis`: RESP2 written in NEXUS, TLS, a password or a user of the access lists, a pool, and functions for keys, hashes, lists, sets, and messages.
- `std/aws`: Signature Version 4, credentials from the environment, ECS, EKS Pod Identity, or the role of an EC2 instance, and modules for S3, SQS, SNS, SES, DynamoDB, Secrets Manager, Parameter Store, and Lambda.
- `std/encoding/json` got `at_mut`.

**How it was checked.**

| What | Against what |
|---|---|
| `redis` | Redis 7 over TLS with a password, and servers that answer with what is not Redis |
| `mysql` | MySQL 8.4 over TLS, as before the move |
| the signing | four published examples of AWS; `botocore`, once by hand, on 12 requests that the modules sent, keys with every kind of character among them |
| the services | moto in a container (`scripts/test-aws.sh`), once without the check of signatures and once with it for what moto can check |
| the readers of a server | the fuzzer, 60 seconds each on `redis_server` and `aws_answer`, no failure |

- **moto cannot check every signature.** With the check on, it refuses a key with `+`, a listing whose prefix has `/`, a signed URL, a form, and `PutItem` of DynamoDB also when the `aws` command of AWS asks, since it signs the decoded request again. Those are not checked by it in CI; the published examples and the one run against `botocore` are what stands for them.
- **Nothing has been run against AWS itself**, and Lambda not against moto, which would need to run the function.
- The restart test of MySQL failed once in seven runs after the move, on a machine that was running other work, and not in six runs of the code before it. The driver's code did not change apart from `from_env`, which the service does not call.
- **Not built:** connections kept open to AWS, so every request pays for a TLS handshake; upload of S3 in parts; `~/.aws/credentials`; the web identity of EKS (IRSA); pipelines, the cluster protocol, and Sentinel of Redis; a review by anyone outside the project.
- Tests: 222 in `std/`, 17 in `packages/jwt`, 23 in `packages/sqlite`, 11 in `packages/postgres`, and 39 examples in the four guides.

### Loops that compute

The third part of the tuning of speed, on 2026-12-30. `parse`, `churn`, and `sort` were the programs on which NEXUS was behind Rust. No check was taken out: a program that went over the largest number, past the end of a list, or to a value that is gone still stops at the same line.

**What was wrong in the account above.** Rust with its own checks for overflow took as long as NEXUS on `churn`, and that was read as "the gap is the checks". With the checks taken out of the IR of NEXUS by hand, `churn` was no faster and `parse` twice as slow, because clang then wrote its loop without branches. So what was left to gain was not the price of a check, but what the optimizer did not know.

**What was changed.**

- **A length is from 0 to 2147483647.** The loads of a length say so, and the runtime keeps it: a string or a list that would become longer ends the program. With it, a comparison that the program does before an index takes the place of the check of the index. Until then a string of 2^31 bytes had a negative length, which was a fault. The test is in a function of its own that is hardly ever called; inside the function that makes a string larger it cost `alloc` 4 to 5%.
- **A product with a positive constant** is one comparison as unsigned numbers for all that is from 0 to the largest that fits. Only what is outside is looked at again, for negative numbers. Those cost what they did.
- **A value that goes into a list or an arena stays in registers.** The slow way, where the runtime makes room, got the address of the value, so the value had to be in memory on the fast way too. It gets the address of a copy now.
- **What cannot overlap is said.** The two words in front of a value in an arena are not the head of the arena, and a value that holds no list, string, or arena is no length.

**What it gave.** Medians of 25 runs in turns on the Apple M4 Max, and as many in Docker on it (Linux arm64, clang 19), against Rust:

| Program | macOS, before | macOS, now | Linux arm64, before | Linux arm64, now |
|---|---:|---:|---:|---:|
| `parse` | 1.23x | 1.04x | 1.38x | 1.17x |
| `sort` | 1.07x | 0.96x | 1.08x | 0.93x |
| `churn` | 1.33x | 1.07x | 1.38x | 1.11x |
| `hashmap` | 0.78x | 0.74x | 0.79x | 0.74x |
| `alloc` | 0.82x | 0.82x | 0.79x | 0.79x |
| `graph` | 0.91x | 0.90x | 0.88x | 0.88x |

The numbers of Linux are from just before the copy of a value moved to its caller (below); on macOS that move changed none of the six. The HTTP server answers as many requests as before, 145,000 a second. The time to compile did not change, and the executable of `examples/http2/grpc.nx` is 2.3% smaller. x86-64 was not measured.

**A fault that the tests found.** The copy was first made with an `alloca` in the function that is put inline. In a build with `--quick` its size is no constant, and programs that caught a failure crashed on macOS. The room for the copy is now a slot of the function that adds the value.

**How it was checked.** Four programs in `tests/run`: products at both ends of what fits, for `i32` and `i64`; indexes next to the ends; the limit of a string; a slot of an arena that is used again at once. The suite in both modes of tasks on macOS, Debian 13, and Ubuntu 26.04; every program of `tests/run` under AddressSanitizer, optimized and with `--quick`; the tests of the standard library under both sanitizers; the eight targets of the fuzzer for 15 seconds each. The tests of the library under the sanitizers ran before the copy moved, and those of `std/net` once more after it.

**What is left.** `nexus build` compiles every file of a program as a part of its own, so a small function of another file is not put inline. On `hashmap` that costs 12%. To change it has a price in the time to compile, which was not measured.

---

# 21 — Competitive Assessment

**Status:** initial assessment, written before any implementation. The v0.3 evaluation is now in `22-v0.3-evaluation.md`; this document has not been revisited in its light yet.

## 1. Summary

NEXUS cannot compete head-on with Rust or Go as a general-purpose language. It has a narrow chance in a specific niche if the thesis in `00-positioning.md` holds up at v0.3. The probability of becoming a mainstream language is very low regardless of design quality.

## 2. Why head-on competition is not realistic

- **Languages do not win on design alone.** Languages that reached wide adoption usually had a large sponsor (Go and Google, Swift and Apple, Rust and Mozilla) or a driving application (Ruby and Rails, Elixir and Phoenix). NEXUS has neither.
- **The ecosystem is the real barrier.** Developers choose a language for its libraries, tools, hiring pool, and searchable answers. These take years and many contributors to build.
- **The niche is already contested.** "Rust-level safety without lifetime annotations" is being pursued by Hylo, Vale, Mojo, Austral, and recent versions of Swift. None has reached the mainstream, which shows that the problem is hard and also that there is no winner yet.
- **AI-assisted coding is a new headwind.** Models write Rust and Go well because of the volume of existing code; a new language has none. AI assistance also reduces the cost of writing lifetime annotations in Rust, which weakens the main selling point of NEXUS.

## 3. Realistic outcomes

| Outcome | Likelihood | Requires |
|---|---|---|
| Mainstream language | very low | a large sponsor or a driving application |
| Niche language with a few thousand real users | possible, difficult | v0.3 validates the thesis, plus one kind of work where NEXUS is clearly better |
| Research result or reference implementation that others cite | realistic | complete v0.3 and publish the measurements |
| Skills and portfolio value for the author | near certain | complete v0.1 |

## 4. Ways to improve the odds

1. **Pick one narrow job to win**, not "general purpose". Example: small network services that are memory-safe and compile much faster than the Rust equivalent.
2. **Make calling C libraries easy from the start**, so the ecosystem does not have to be built from nothing.
3. **Use it for real work early**, for example one component of an existing internal system. A language with no real users attracts none.

## 5. Recommendation

If the goal is to win against established languages, do not invest. If the bottom two rows of the table in section 3 are an acceptable result, the work up to v0.3 is worth doing, and the decision to continue should be made from the measured results at that point.

---

# 22 — Evaluation of v0.3 against the kill criteria

**Status:** written at the end of v0.3 (2026-12-26), by the same hand that wrote the compiler. The decision that follows from it is the project owner's. It describes the language as it was then: where it says "there is no" or "the language has no", that was so at the end of v0.3. What is built now is in `24-production-plan.md`, "Where it stands".

## 1. The answer first

| Kill criterion in `00-positioning.md` | Result |
|---|---|
| The second-class borrow rule rejects common service code without a clear, teachable rewrite | **Not triggered as written, but the rule did not survive as written.** A parser, a hash map, and an HTTP server were written. The rule that a borrow can only be an argument rejected them often enough that it was widened three times. No lifetime appears in any source. Iterators were not tried. |
| Handles cost more than about 10 to 15% against equivalent Rust | **Not triggered for the handle itself; triggered for one whole program on some processors.** Reading through a handle and removing through one are inside the limit wherever they were measured apart. The program `graph` as a whole is 8 to 24% slower than Rust on x86-64, because an arena uses 1.6 times the memory. |
| The rules cannot be explained to a Go developer in a short tutorial | **Not tested.** No tutorial was written and nobody was asked. |

The second half of the thesis, freedom from data races through structured concurrency, was outside v0.3 and nothing in this document speaks for or against it.

The recommendation is in section 7: the criteria do not say stop, but two things have to be done before the runtime work of Phase 4 is started, and one of them is a risk to the thesis itself.

## 2. What the evidence is

- A bootstrap compiler of 13,400 lines of Rust and a runtime of 1,160 lines of C, with no dependencies, on macOS Apple Silicon and Linux x86-64.
- 768 test programs: 241 that must run and print the right text, each also checked for memory that is not freed, 469 that the compiler must reject, and 58 that are split into modules.
- Programs written in NEXUS: a JSON parser and writer and a generic hash map (`examples/json`), and an HTTP/1.1 server with a thread for every connection (`examples/http`). Together with the smaller examples they are about 3,000 lines. Nothing larger exists.
- Six benchmark programs in NEXUS, Rust, and Go, a benchmark of the server, and a measurement of the time to compile, all with their sources in `benchmarks/` and described in `20-v0.1-scope.md`, stage 7.
- Two reviews of the borrow rules that tried to write programs the compiler accepts and that read freed memory.

The three exit criteria of v0.3 in `20-v0.1-scope.md` are met. The server is safe NEXUS except for the layer that meets C: `server.nx` has no `unsafe`, `http.nx` has one block, where the handler comes back from the C code that starts a thread, and `net.nx`, the FFI layer, has the rest. The benchmark results are published with source and with every run of the six programs; the server and the time to compile have their tables only. This document is the third.

## 3. First criterion: does the borrow rule reject common service code?

The criterion names four kinds of code. Three were written.

- **Parsers.** The JSON parser needed no rule to be bent. It reads bytes by index and builds owned values.
- **Collections.** The hash map and the list work. A lookup wants to hand back a borrow of the value it found, and under the first rule it could not: `map_get` had to copy the value or the caller had to know the layout of the map.
- **Request handlers.** The HTTP server could not be written well under the first rule. It showed four gaps: there was no constant, a borrow could not be given a name, a part of a string could not be borrowed without a copy, and a function could not be a value. Later it showed two more: a function could not return a borrow, and a handler could have no state.
- **Iterators.** Not tried. The language has `while` and an index, and no value that walks a collection. An iterator is the plainest case of a borrow stored in a value, which the rule forbids, so this is the kind of code most likely to trigger the criterion, and it is the one with no evidence.

What was changed to make the three work, in the order it happened:

1. a borrow can be kept in a `let`, for the rest of its block, and a part of a string or a list can be borrowed (`&text[a..b]`);
2. a function can return a borrow of what a borrowed parameter refers to (`fn name_of(user: &User) -> &String`). The caller treats the result as a borrow of every borrowed argument of the call;
3. a function can return a borrow that may be absent (`-> Option<&T>`), which the caller must take apart where the call stands;
4. a function can be bound to one value that it reads (`bind(state, function)`), in place of a closure.

So the sentence in `00-positioning.md`, that a borrow "cannot be stored in a struct field, returned beyond its source, or held across a suspension point", is no longer the rule: a borrow can now be returned. What held is the claim behind it. No source file has a lifetime, and a borrow still cannot be a field, an element, or a parameter of a type.

Was each rewrite clear and teachable, as the criterion asks? For the cases above, yes: each has one form and the server and the map read plainly with it. For what is still refused, the rewrites exist but nobody outside has judged them:

- a struct cannot hold a borrow. The rewrite is a handle into an arena, an index, or a copy;
- a function written where it is used, with what it captures, does not exist. The rewrite is a named function and `bind` with a struct;
- `Result<&T, E>` and a borrow that may be absent kept in a `let` do not exist. The rewrite is a `match` at the call.

**The risk that this criterion did not name is soundness.** The widened rules are checked by a list of locks that grew one case at a time. The two reviews found eight programs that the compiler accepted and that read freed memory, four each time, the second review after the first four were closed and without knowing them. All eight are closed and have tests. Nothing says that a third review would find none. Moves are checked by one flow analysis over the IR (`own.rs`); the borrows that a call returns and that a pattern binds are checked by locks that were added case by case. A language whose whole claim is memory safety cannot rest on a list that was wrong eight times.

Verdict: not triggered, with two open ends. Iterators have to be tried, and the check of borrows has to become one analysis that can be argued to be complete.

## 4. Second criterion: what do handles cost against Rust?

The criterion points at the benchmark set of `15-testing-and-benchmarks.md`. That set is much wider than what was measured: there is no database client, no file processing, no latency, and nothing with tasks, because the language has none. What was measured is six small programs and one small server.

Two of the six programs test handles. Times are against the Rust program, which uses an index into a vector and has no generation to check.

| What | Apple M4 Max | x86-64, four processors |
|---|---:|---:|
| `graph`, the whole program: build 1,000,000 nodes, walk 20,000,000 links | 0.89x | 1.08x to 1.24x |
| the walk alone (`graph_long`, a walk ten times as long) | 0.81x | 0.95x to 1.11x |
| `churn`: remove and add in an arena, 5,000,000 times | 1.31x | not measured |
| `churn` against Rust built with its own overflow checks | 1.00x | not measured |
| peak memory of `graph` | 1.6x | 1.6x |

- **Reading through a handle is inside the limit.** On the walk alone NEXUS is between 19% faster and 11% slower. The check of a generation at every step did not show as a cost on any machine once the memory of an arena was aligned to the lines of the cache.
- **Removing and adding through handles is inside the limit once the same checks are compared.** `churn` is 31% slower than Rust, and the whole of that is the check for integer overflow, which NEXUS makes and Rust in release mode does not: with the checks turned on in Rust the two programs take the same time, to a tenth of a millisecond. The generation that is raised at every removal costs nothing that could be measured. (Found on 2026-12-30: the gap was not the check for overflow but how a value and the head of the arena went through memory. `churn` takes 1.07 times as long as Rust now, checks and all: "Loops that compute" in `20-v0.1-scope.md`.)
- **The whole `graph` program is outside the limit on some x86-64 processors**, at 1.23 and 1.24 times Rust on two of four. About half of the program is its setup, which is 2.6 to 3.0 times as slow as Rust's because it touches 40 MB where Rust touches 24: a slot has 8 bytes in front of the value, and the program keeps a list of handles where Rust works an index out.

So the answer depends on what "handle-based regions cost" means. If it is the price of using a handle, the criterion is met. If it is the price of a program that keeps its data in an arena, the criterion is met on Apple Silicon and on two of four x86-64 processors, and missed by up to 9 points on the other two, for a reason that is memory and not checking. The header of a slot could be made smaller (4 bytes would do for a generation and a state), and that was not tried.

Three more things belong here though the criterion does not ask for them:
- the checks for integer overflow cost more than the handles do: 28% on `parse` and 31% on `churn`. That is a choice of the language, not of the memory model, and it can be revisited apart from the thesis. (Since 2026-12-30 it is 4 to 8% on `parse` and 7% on `churn`, with every check still there);
- the server answers as many requests as one in Rust written the same way (0.96 and 1.02 times), with the same memory;
- every number is from a program of some tens of lines or from one small server. They say that nothing is badly wrong. They do not say how a program of real size behaves.

Verdict: not triggered for the use of a handle. For whole programs it is at the edge, by memory, on x86-64.

## 5. Third criterion: can the rules be taught to a Go developer in a short tutorial?

There is no evidence. No tutorial exists, and the only user so far is the author of the compiler.

What can be said is how much there is to teach. These are the rules of memory that a user meets, as the compiler has them today:

1. A value that owns memory has one owner. Assigning it, passing it, and returning it move it, and the old name cannot be used after that.
2. A value is freed where its owner ends. Nothing is freed by hand.
3. `&x` lends a value for reading and `&mut x` for writing. While it is lent for writing, nothing else may use it.
4. A borrow can be an argument, a `let`, or the result of a function. It cannot be a field, an element, or a type parameter.
5. The result of a function that returns a borrow counts as a borrow of every borrowed argument of the call.
6. A borrow that may be absent, `Option<&T>`, is taken apart with `match` where the call stands.
7. A value is taken out of something borrowed with `exchange`, which puts another in its place.
8. Values that refer to each other live in an `Arena<T>` and are named by `Handle<T>`. A handle is an ordinary value. Using one whose value is gone stops the program.
9. `Shared<T>` has several owners of one value. A write gives the writer its own copy first if there are other owners.
10. Two elements of one list may be lent to one call; if they turn out to be the same element the program stops.

Ten rules are a short tutorial on paper. Three of them have no counterpart in Go and are the ones a reader will stumble on: rule 1 (a move makes a name unusable), rule 4 (where a borrow cannot be), and rule 5 (why a borrow from a call locks all its arguments). The number of error tests, 469, is a measure of how many ways there are to get them wrong.

Verdict: not tested. It cannot be answered from inside the project.

## 6. What v0.3 did not test at all

- **Data-race freedom and structured concurrency**, the second half of the thesis. The server uses threads through C, and its handler is safe to share because its state cannot be changed. That is one case, made by hand; the language has no tasks and no rule about threads.

*Done after this document was written:* tasks on threads, and one rule for what crosses to them, in `25-concurrency-threads.md`.
- **Iterators and closures that capture**, as said above.
- **A program of real size**, in the language or in compile time. A whole build of 260,000 generated lines takes 19 s, almost all of it in `clang`, and there is no build without optimization and none of a part.
- **A user.** The target user in `00-positioning.md`, the thesis, and every name and piece of syntax that was chosen along the way (`const`, a borrow in a `let`, `&s[a..b]`, `fn(...)` types, `-> &T`, `-> Option<&T>`, `Bound`, `bind`) were proposed by the author and have not been confirmed by the owner.

## 7. Recommendation

The kill criteria were written to say "stop" early if the idea did not work. None of them says stop. The idea worked far enough to write a parser, a map, and a server without a lifetime in the source, at about the speed of Rust.

But "not triggered" is weaker here than it sounds, because one criterion was not tested, one was met only after the rule was changed, and the changed rule is checked in a way that has already been wrong eight times. Section 7 of `20-v0.1-scope.md` offers two ways on: continue with Phase 4, or change the memory model and repeat. The honest reading is a third: **continue, but not yet to Phase 4.** Before the runtime and concurrency work, which will lean on the borrow rules harder than anything so far, do these, in this order:

1. **Replace the list of locks with one analysis of returned borrows**, in the manner of `own.rs`, and state what it guarantees. Then have it reviewed a third time by someone who has not seen the first two. If such an analysis cannot be written without lifetimes in the source, that is the thesis failing, and it is better to learn it here than under a scheduler.
   *Done after this document was written.* The check is `compiler/src/borrow.rs`, one flow analysis; the third review found one hole, which the new analysis itself had made, and it is closed. The details are in `20-v0.1-scope.md`, "After stage 8". The names of a `let` and of a pattern keep their lexical rule.
2. **Design iterators under the rules, or show that a loop over a collection needs none.** This is the untested fourth of the first criterion.
   *Done after this document was written.* There is no iterator and the language has `for` over a list and over a range of numbers, written out by the parser as a `while` with a borrow in a `let`. Of the 59 `while` loops of the examples 36 became `for`; the 23 that stayed are cursors over text, queues, and probes. What is lost is a value that walks a collection and a chain that is not run until asked. The details are in `20-v0.1-scope.md`, "After stage 8, second part".
3. **Write the tutorial and give it to two or three Go developers** with a small task, and write down where they stop. This is the third criterion, and it needs people outside the project.
   *Half done after this document was written.* The tutorial is `23-tutorial-for-go-developers.md`, with a task and a sheet for the person who runs a session in `tutorial/`. Nobody outside the project has read it, so the criterion is still not tested.
4. **The owner confirms or replaces** the target user, the thesis, and the names, which `00-positioning.md` has asked for since before v0.1.

Smaller, and able to wait: a slot header of 4 bytes, to bring `graph` inside the limit everywhere; whether integer overflow should stop the program in every build; a build without optimization.

If the first of these fails, the project should take the other branch of section 7: change the model, or close as a completed exercise that showed how far second-class borrows reach.

---

# 23 — NEXUS for Go developers

**Status:** a first draft, not yet read by a Go developer. It exists to test the third kill criterion of `00-positioning.md`: can the rules be explained to a Go developer in a short tutorial? Every program in it was run with the compiler of this repository, and every error message is the one the compiler prints.

You know Go. This takes about twenty minutes to read, and then there is a task of about an hour in `tutorial/inventory.nx`.

NEXUS is an experiment: a compiled language with no garbage collector, in which the compiler frees memory for you and refuses programs that could use memory after it is freed. Rust does the same and asks you to write lifetimes for it. NEXUS has no lifetimes to write. It pays for that with rules about where a reference may be, and those rules are what this tutorial is about.

## 1. Setup

You need `cargo` and `clang`. From the root of the repository:

```bash
cargo build
cargo run -- run examples/hello.nx          # compile and run
cargo run -- test tutorial/inventory.nx     # run the test_... functions of a file
```

## 2. What you already know

Most of the language reads like Go with other spelling.

```nexus
struct User {
    name: String,
    age: i32,
}

enum Lookup {
    Found(i32),
    Missing,
}

fn describe(user: &User) -> String {
    let mut out = string_clone(&user.name)
    string_push_str(&mut out, " is ")
    string_push_int(&mut out, user.age as i64)
    out
}

fn parse_age(text: &String) -> Result<i32, String> {
    match string_to_int(text) {
        Option.Some(n) => Result.Ok(n as i32),
        Option.None => Result.Err(string_from("not a number")),
    }
}

fn next_year(text: &String) -> Result<i32, String> {
    let age = parse_age(text)?
    Result.Ok(age + 1)
}

fn main() {
    let ann = User { name: string_from("Ann"), age: 31 }
    print(&describe(&ann))

    let mut total = 0
    for i in 0..5 {
        if i % 2 == 0 { continue }
        total += i
    }
    print(total)

    match next_year(&string_from("old")) {
        Result.Ok(age) => print(age),
        Result.Err(why) => print(&why),
    }
}
```

It prints `Ann is 31`, `4`, and `not a number`.

| Go | NEXUS |
|---|---|
| `x := 1`, then `x = 2` | `let mut x = 1`, then `x = 2`. A plain `let` cannot be assigned again |
| `[]T`, `append(s, v)`, `len(s)`, `s[i]` | `List<T>`, `list_push(&mut s, v)`, `list_len(&s)`, `s[i]` |
| `string` | `String` for text that the program builds, `str` for text written in the source |
| `switch` | `match`, which must cover every case; the arms are separated by `,` |
| `nil` | there is none. A value that may be absent is `Option<T>`: `Option.Some(v)` or `Option.None` |
| `v, err := f()` and `if err != nil { return err }` | `f()` returns `Result<T, E>`, and `f()?` returns the error to the caller |
| `return x` at the end | the last expression of a function, without `return`, is its value |
| methods | functions that take the value first: `describe(&ann)` |
| `defer f.Close()` | nothing to write: a file or a connection closes when its owner ends. Your own struct gets the same with `impl Drop for S` |
| an index out of range panics | the same. Integer overflow also stops the program |
| `map[K]V` | `Map<K, V>` of `std/collections/map` |
| `interface` | `trait`, with `impl Trait for Type`. The methods of a trait are called with a dot, and there are no other methods |
| `s[a:b]` | `&s[a..b]` |

There is no `go` statement: `std/task` runs a function beside the others, much as a goroutine, owned by a group that waits for it, and `std/sync` has a mutex, an atomic number, and a channel. Where this text says that the program stops, it speaks of `main`: inside such a task, the failure ends the task and not the program. Packages are named in `nexus.mod` and fetched with `nexus get`. None of that is needed here, and it is not what is being tested.

## 3. One owner

In Go, `b := a` for a slice, a map, or a pointer gives two names for one thing, and the garbage collector frees it after both are gone. In NEXUS a value that owns memory, such as a `String`, a `List`, or a struct that holds one, has **one owner**. Assigning it, passing it to a function, and returning it **move** it, and the name it came from cannot be used any more. The value is freed where its owner ends, and you never free anything yourself.

```nexus
fn shout(text: String) -> String {
    let mut out = text
    string_push(&mut out, '!')
    out
}

fn main() {
    let greeting = string_from("hello")
    let loud = shout(greeting)
    print(&loud)
    print(&greeting)
}
```

```
error: `greeting` was moved on line 9 and cannot be used here
  --> shout.nx:11:5
   |
11 |     print(&greeting)
```

`shout` took the text, so `main` no longer has it. Numbers, `bool`, and handles (section 8) are copied instead, as in Go.

When you see this error, ask which of these you meant:

- the function only needs to look at the value: lend it (next section);
- you need two separate values: `string_clone(&greeting)`;
- the function should give it back: return it, as `shout` does.

## 4. Lending

`&x` lends a value for reading. `&mut x` lends it for writing, and `x` must be `let mut`. The function says which one it wants in the type of its parameter, and the caller writes the same `&` or `&mut`, so you can see at the call what may change.

```nexus
struct Account { owner: String, balance: i64 }

fn report(account: &Account) {
    print(&account.owner)
    print(account.balance)
}

fn deposit(account: &mut Account, amount: i64) {
    account.balance += amount
}

fn main() {
    let mut account = Account { owner: string_from("Ann"), balance: 100 }
    deposit(&mut account, 50)
    report(&account)
}
```

This is a Go pointer parameter with two differences. Inside the function you write `account.balance`, with no `*`. And a function that got `&Account` cannot change it and cannot keep it, which leads to the rule that Go does not have.

## 5. Where a borrow can be

**A borrow can be an argument, the value of a `let`, or the result of a function. It cannot be a field of a struct, an element of a list, or anything else that is stored.**

In Go you would write a struct that holds a pointer to a slice and a position. Here that does not compile:

```nexus
struct Cursor { words: &List<String>, at: i32 }
```

```
error: expected a type, found `&`
```

This rule is the reason there are no lifetimes: a borrow never outlives the statement or the block it was made in, so the compiler has nothing to track across the program. What you do instead:

- **keep a position, not a pointer.** A struct holds `at: i32`, and the function that uses it takes the list as another parameter each time;
- **own it**, if the struct is the natural owner: `words: List<String>`;
- **use a handle** when values must refer to each other (section 8);
- **share it** when several owners need the same value (section 9).

A borrow in a `let` is another name for a place, good until the end of its block:

```nexus
let name = &user.name        // read through `name`
let balance = &mut account.balance
balance += 10                // writes account.balance
```

## 6. A function that returns a borrow

A function can return a borrow of something that it was lent:

```nexus
fn name_of(user: &User) -> &String {
    return &user.name
}
```

The signature does not say which parameter the result comes from, so the compiler assumes the result may borrow from **every** argument that was lent to the call. While you still use the result, none of them can be changed:

```nexus
fn main() {
    let mut user = User { name: string_from("Ann"), age: 31 }
    let name = name_of(&user)
    user.age = 32
    print(name)
}
```

```
error: cannot assign to `user` here, because `name` borrows from it and is used later
```

Changing the age would not hurt the name, and the compiler does not know that. Move the last use of `name` before the change, or copy what you need: `let name = string_clone(name_of(&user))`.

A borrow that may be absent is `Option<&T>`. It is the result of a function only, and you take it apart with `match` where the call stands:

```nexus
fn find(users: &List<User>, age: i32) -> Option<&User> {
    for user in &users {
        if user.age == age { return Option.Some(user) }
    }
    return Option.None
}

match find(&users, 12) {
    Option.Some(user) => print(&user.name),
    Option.None => print("nobody"),
}
```

A borrow that a branch gives needs `return`; as the last expression of the function it does not.

## 7. Taking a value out of something you were lent

You cannot move a field out of a value that is only lent to you, because the owner would be left with a hole:

```nexus
fn take_title(job: &mut Job) -> String {
    job.title
}
```

```
error: cannot move out of `job` because it is borrowed; pass it on with `&`, or copy the data you need
```

`exchange` takes the value and puts another in its place:

```nexus
fn take_title(job: &mut Job) -> String {
    exchange(&mut job.title, string_new())
}
```

For a list, `list_pop(&mut list)` takes the last element out and `list_remove(&mut list, index)` takes the one at an index.

## 8. Values that point at each other: arenas and handles

A graph, a tree with parent links, a list of tasks that depend on each other: in Go these are structs with pointers. With one owner per value and no stored borrows, they are written with an `Arena<T>`, which owns all the values, and `Handle<T>`, which names one of them. A handle is a small value that is copied like a number and can be stored anywhere.

```nexus
struct Task {
    title: String,
    needs: List<Handle<Task>>,
}

fn main() {
    let mut tasks: Arena<Task> = arena_new()
    let design = arena_add(&mut tasks, Task { title: string_from("design"), needs: list_new() })
    let build = arena_add(&mut tasks, Task { title: string_from("build"), needs: list_new() })
    list_push(&mut tasks[build].needs, design)

    for need in &tasks[build].needs {
        print(&tasks[need].title)
    }

    let gone = arena_remove(&mut tasks, design)
    print(arena_has(&tasks, design))
    print(&tasks[design].title)
}
```

It prints `design`, then `false`, and then stops:

```
panic: the value of this handle is not in the arena (line 18)
```

A handle whose value was removed is the dangling pointer of this language. It is caught when it is used, at run time, and the program stops instead of reading other memory. Ask with `arena_has` when a value may be gone.

## 9. Several owners: `Shared<T>`

When several parts of a program need the same value and none is the natural owner, such as a configuration, `shared_new(value)` makes a value that is counted, and `clone` makes another owner of it. It is freed with its last owner. A write through one owner does not show through the others: the writer gets its own copy first.

```nexus
let first = shared_new(Config { name: string_from("default"), retries: 3 })
let mut second = clone(&first)
second.retries = 5
print(first.retries)     // 3
print(second.retries)    // 5
```

This is the opposite of a Go pointer, where the change would show through both.

## 10. Loops over a list

```nexus
for score in &scores { print(score) }            // each element, to read
for i, score in &mut scores { score += i }       // with the index, to change
for i in 0..list_len(&scores) { print(scores[i]) }   // numbers; the end is not included
```

As in Go's `range`, but `score` is the element itself and not a copy of it, and the `&` or `&mut` says whether the loop may change it. While a `for` walks a list, the list cannot grow, shrink, or be replaced:

```nexus
for score in &scores {
    if score > 30 { list_push(&mut scores, 0) }
}
```

```
error: cannot mutably borrow `scores` here, because a `for` loop is walking it, or a list inside it
```

To change a list while you walk it, loop over numbers with `for i in 0..n` or `while`, and index.

There is no iterator value and no `filter(...).map(...)`. A loop with an `if` in it is how it is written.

One thing can stop a program at run time that Go has no word for. Two elements of one list may be lent to one call, and if one of them is lent for writing and they turn out to be the same element, the program stops:

```
panic: two arguments of a call are the same list element (line 11)
```

## 11. The ten rules on one page

1. A value that owns memory has one owner. Assigning, passing, and returning move it, and the old name is gone.
2. A value is freed where its owner ends. You free nothing.
3. `&x` lends for reading, `&mut x` for writing. While it is lent for writing, nothing else uses it.
4. A borrow can be an argument, a `let`, or a result. It cannot be stored.
5. The result of a function that returns a borrow counts as a borrow of every argument that was lent to the call.
6. `Option<&T>` is taken apart with `match` where the call stands.
7. `exchange` takes a value out of something borrowed and puts another in.
8. Values that refer to each other live in an `Arena<T>` and are named by `Handle<T>`. A handle whose value is gone stops the program when it is used.
9. `Shared<T>` has several owners. A write gives the writer its own copy.
10. Two elements of one list lent to one call must not be the same element.

## 12. When the compiler says no

| Message | What it means | What to do |
|---|---|---|
| `` `x` was moved on line N and cannot be used here `` | you gave `x` away | lend it with `&`, clone it, or get it back as a result |
| `cannot move out of ... because it is borrowed` | you tried to take a part of something lent to you | `exchange`, `list_pop`, `list_remove`, or clone |
| `cannot assign to ... because ... borrows from it and is used later` | you still hold a borrow into it | finish using the borrow first, or copy what you need |
| `cannot mutably borrow ... because a for loop is walking it` | the list would change under the loop | loop over numbers and index |
| `this parameter is a borrow; write & before the argument` | the call must show that it lends | write `&x` or `&mut x` |
| `cannot assign to ... because it is not declared with let mut` | the name cannot change | `let mut` |
| `expected a type, found &` in a struct | a borrow cannot be stored | a position, a handle, an owned value, or `Shared` |

## 13. The task

Open `tutorial/inventory.nx`. It is the stock of a small shop, with six functions to fill in and four tests, in four steps:

1. add an item to a list, and sum the list;
2. find an item and give it back as a borrow, and change one in place;
3. take an item out of the list and give it to the caller;
4. the price of a bundle whose parts are named by handles, some of which may be gone.

Run `cargo run -- test tutorial/inventory.nx` until the four tests pass. `tutorial/inventory_solution.nx` is one way to do it; look at it afterwards.

While you work, please write down every point where you stopped for more than a minute: what you were trying to write, what the compiler said, and whether this tutorial told you what to do. Those notes are the result of the experiment. There is no wrong way to get stuck.

---

# 24 — Plan: the packages a production service needs

**Status:** a plan, written 2026-12-26 at the request of the project owner. M0 to M6 and M8 to M11 are built, and three of four stages of M12; M7 is not started. M8 to M12 were added 2026-12-27, from a comparison with Erlang/Elixir. It names what is missing between the language as it stands and a service that someone could run in production, and the order to build it in. The sizes are estimates by the hand that wrote the compiler, not measurements.

It does not replace `16-roadmap-and-team.md`. It fills in Phases 4 to 6 of that document with the packages by name.

## Where it stands

As of 2026-12-28. "Built" means the code is in this repository and its tests pass in CI; nobody outside the project has reviewed any of it.

| Step | What | State | Left to do |
|---|---|---|---|
| M0 | What the language needs for the rest | built | nothing; errors of several kinds have a convention and no common type (`std/README.md`) |
| M1 | Encodings, hashes, `jwt` | built | `jwt` in a repository of its own |
| M2 | Time, files, network, HTTP/1.1 | built | nothing |
| M3 | SQL interface and SQLite | built | `sqlite` in a repository of its own |
| M4 | Concurrency | built, three stages | a borrow held by any task of a group (sketched in `31-light-tasks.md`, section 10, not checked); tasks that are not threads are M11 |
| M5 | TLS, PostgreSQL, MySQL | built | a review of the two protocols and of the use of OpenSSL by someone outside; `postgres` in a repository of its own |
| M6 | HTTP/2 | built, five stages, the measurement among them: a server on nghttp2 that speaks HTTP/1.1 too, and a client, both with and without TLS and with what gRPC needs (`33-http2.md`) | a review from outside; the speed of a gRPC call by the client (section 8 there) |
| M7 | HTTP/3 | not started | all of it, and only if a user needs it |
| M8 | A failure that does not end the program | built, reviewed inside the project | a review from outside; what `26-failure-isolation.md`, section 17, still lists as not covered, x86-64 among it |
| M9 | A connection another task can write to | built, four stages, the measurement among them (`29-waiting-connections.md`) | a review from outside |
| M10 | WebSocket, publish and subscribe | built, four stages, the measurement among them (`30-websocket-pubsub.md`) | a review from outside |
| M11 | Tasks that cost little | built: tasks that share threads are the default, in four stages, and the kill criterion is met; `NEXUS_TASKS=0` gives each task a thread again (`31-light-tasks.md`) | a review from outside; a borrow held by any task of a group, and closures |
| M12 | Running it, several machines | built, three of four stages: a look into the running program, tracing of one request, and a new version of a server without a dropped connection (`34-running-it.md`) | several machines, after 1.0; a review from outside |

**Next, in the order that the owner gave on 2026-12-30:**

1. The speed of what is there. The first part is done: tasks stay with their workers, and a server answers up to 52% more small requests than before (`31-light-tasks.md`, section 7.5). So is the second: a gRPC server answers 2.2 times as many messages in 512 open calls, which is what Go does (section 7.6 there). And the third, loops that compute: against Rust `parse` went from 1.23 to 1.04 times, `churn` from 1.33 to 1.07, and `sort` from 1.07 to 0.96, with every check still there (`20-v0.1-scope.md`, "Loops that compute"). What is left to look at: small functions of other files, which are not put inline and cost `hashmap` 12%, and a gRPC call by the client, which is at 0.7 to 0.9 times Go.
2. After 1.0: stage 4 of M12, several machines, as `08-distributed-systems.md` says. The owner decided this on 2026-12-30.
3. M7, once a user needs it. The owner confirmed this on the same day.

Until M7 is there, a proxy in front speaks HTTP/3 to browsers. The owner had put the milestones before the tuning of speed.

**Open beside the milestones.** None of these is code of a milestone, and several can change what the milestones should be.

- No Go developer has tried the tutorial (`22-v0.3-evaluation.md`, the third kill criterion).
- The owner has not confirmed the target user, the thesis, or the names (`00-positioning.md`), or questions 1 to 4 of section 11.
- There is no license file, and the name NEXUS has not been checked for availability or trademarks.
- Nothing is released: the download page of the website has no files. The one tag, `v0.3.0`, is there for `nexus get`.
- There is no formatter or language server, sums are not checked at every build, and `nexus serve` runs on no public machine.
- Windows is not supported.
- `27-cognitive-standard.md` and `28-teacher-system.md` are proposals that wait for the owner's answers; nothing in them is built.

## 1. Where the language stands

| There is | There is not |
|---|---|
| A compiler for macOS Apple Silicon and Linux x86-64, with ownership, borrows, arenas, generics, traits with static dispatch, `Option`/`Result`, `for`, C FFI, operators on bits, and a destructor (`Drop`) | Tasks that are not threads. Since M4 there are threads owned by a group and asked to stop by it, a mutex that owns its value, an atomic number, a channel, and connections that wait without a thread (`std/task`, `std/sync`, `std/net`, `25-concurrency-threads.md`) |
| Packages: `nexus.mod`, `nexus get`, `nexus.sum`, `nexus doc`, `nexus serve` | A package in a repository of its own: `jwt`, `sqlite`, and `postgres` are fetched from this one |
| A standard library, `std/`, that a program imports without a `require`: encodings, gzip, JSON, a hash map, SHA-1, SHA-2, SHA-3, HMAC, ML-DSA, random bytes, `io`, `fs`, `os`, `time`, `log` | Bytes as a type, a common error type, a struct filled from JSON by its field names |
| `std/net`, `std/net/http`, and `std/net/https`: TCP, UDP, name lookup; an HTTP/1.1 server with a router and middleware; a client; TLS 1.2 and 1.3 for both. `std/net/http2` and `std/net/https2`: the same handlers over HTTP/2 and HTTP/1.1 on one port, and a client, without TLS and with it | HTTP/3, zstd and brotli, gzip of a body as it is made |
| `std/crypto/tls`, `rsa`, `ecdsa`, `ed25519`, `x509`, on OpenSSL | |
| `packages/jwt`: HS256, HS384, HS512, ML-DSA-44, 65, 87, RS256, ES256, EdDSA, JWKS | A review of the ML-DSA code by anyone outside the project |
| `std/database/sql`, a database interface, and drivers with pools: `packages/sqlite`, `packages/postgres`, `std/database/mysql`; `std/database/redis` and `std/aws` | Migrations |
| `examples/service`: a REST service with JSON, JWT, and its data in SQLite, PostgreSQL, or MySQL, measured against Go on SQLite | A cache or a session in the service; what its threads change together so far is the rate limit and the pools |
| A test runner (`nexus test`), and guides whose examples the suite runs | |
| A failure that ends one task and not the program, an answer of 500 for a handler that failed, and `task.supervise` (`26-failure-isolation.md`) | |
| A look into the running program, one request followed through its tasks and on to other programs, and a new version of a server put into place without a dropped request (`34-running-it.md`) | Metrics |
| A message from any task to a waiting connection, server-sent events, WebSocket as server and client, and publish and subscribe (`29-waiting-connections.md`, `30-websocket-pubsub.md`) | What else Erlang/Elixir have for a server that runs for long: several machines (M12) |

This table was written with the plan and brought up to date after the third stage of M12.

## 2. The target

A plan for "every package" has no end. This one has a target that can be run:

> A REST service with JSON bodies, tokens signed as JWT, and a SQL database, behind a reverse proxy that speaks TLS, HTTP/2, and HTTP/3 to the world.

Each milestone below ends with a part of that service running. A package that the service does not need is in section 7, after the ones it does.

## 3. Before and beside this plan

Two things from `22-v0.3-evaluation.md` are still open, and both can change the language under these packages:

- Go developers have not tried the tutorial (recommendation 3). If the borrow rules cannot be taught, the packages are written for a language that has to change.
- The owner has not confirmed the target user, the thesis, and the names (recommendation 4).

Milestones 1 to 3 are safe to start now: they are small, they are the first real users of the package commands, and writing them is itself evidence for the first kill criterion. Milestone 4, concurrency, should not start before the two points above are settled, because it is the second half of the thesis and the most expensive part to redo.

It did start before: the owner ordered it, with both points still open. The first stage is built (section 5, M4), and the risk named here stands: if the borrow rules change after Go developers have tried them, that stage is redone with them.

## 4. Decisions to make first

1. **Where the packages live.** Go keeps `net/http` and `crypto` in the standard library and `mysql` and `jwt` outside it. Proposed here: one package `std`, shipped with the compiler and versioned with it, for milestones 1 to 6; separate repositories with their own versions for drivers and everything in section 7. The compiler could not find a package that is not in `nexus.mod` when this was written; since M0 it finds `std` without a line there. The drivers and `jwt` are in `packages/` until they have repositories of their own. Changed 2026-12-27: the owner asked for connections to MySQL, Redis, and the services of AWS in the standard library, so `mysql` moved to `std/database/mysql`, and `redis` and `aws` were written in `std`; `jwt`, `sqlite`, and `postgres` stay in `packages/`.
2. **Write or wrap.** Proposed rule: write in NEXUS what has published test values and no secret-dependent timing that matters (encodings, hashes, HMAC, protocols); wrap a reviewed C library for everything else in cryptography (TLS, RSA, ECDSA, password hashing). `11-standard-library.md` already says not to invent cryptography. (As built, `std/crypto/pbkdf2`, a password hash added with M3, is written here, against this rule.)
3. **What a package may do.** Every wrapped C library is `unsafe` and `extern`, which `nexus get` already reports. Proposed: a package in `std` keeps `unsafe` in one file per C library, as `examples/http/net.nx` did and `std/net.nx` does.

## 5. Milestones

### M0 — What the language needs for the rest

**Done, with one change:** no new type for bytes; a `String` is the bytes. See "The production plan, first part" in `20-v0.1-scope.md`. Whether a database interface needs dynamic dispatch was answered in M3: it does not. For errors of several kinds a convention was written 2026-12-28 (`std/README.md`, "Errors of several kinds"): an `enum` of the program that holds them, which `?` fills. There is no common type.

To be checked or added before the first package, because every later one leans on them:

- a type for bytes, apart from `String`, that the runtime can read into and write from without a copy;
- arithmetic that wraps and bit rotation for unsigned 32- and 64-bit numbers, for hashes. Overflow stops the program, and `+%`, `-%`, `*%` wrap;
- `import "std/..."` without a line in `nexus.mod`;
- a common error type, or a convention for one, so that `?` works across packages;
- traits `Reader` and `Writer`. Traits have static dispatch only; a database interface that picks a driver at run time needs either dynamic dispatch or a design that does without it. Decide which.

Done when: a program reads bytes from a file through `Reader`, hashes them, and prints the hex, with no `unsafe` outside `std`.

### M1 — Encodings and hashes, and the first package outside `std`

**Done:** `hex`, `base64`, `json`, `sha1`, `sha256`, `sha512`, `hmac`, `rand` are in `std/`, and `jwt` is in `packages/jwt` until it has a repository of its own. The "done when" below was met 2026-12-28: with an empty cache, `nexus get` fetched `jwt` at the tag `v0.3.0` from GitHub, its tests passed as fetched, and a `nexus.sum` with another sum was refused. `sqlite` and `postgres` were fetched the same way. See "The production plan, second part" in `20-v0.1-scope.md`, and the guides `std/README.md` and `packages/jwt/README.md`. Added with M2: `std/crypto/sha3` and `std/crypto/mldsa` (ML-DSA, FIPS 204), and `jwt` signs with `ML-DSA-44`, `ML-DSA-65`, `ML-DSA-87`. That is a signature written here and not a reviewed library wrapped, against decision 2 of section 4; it is checked against OpenSSL and not reviewed for timing, and the third part of `20-v0.1-scope.md` says so.

| Package | Contents | Write or wrap |
|---|---|---|
| `std/encoding/hex` | encode, decode | write |
| `std/encoding/base64` | standard and URL alphabets, with and without padding | write |
| `std/encoding/json` | `examples/json` moved, with numbers, escapes, and limits on depth and size reviewed | write |
| `std/crypto/sha256`, `sha1`, `sha512` | hashes, checked against the published values | write |
| `std/crypto/hmac` | HMAC over any of the hashes, and a comparison in constant time | write |
| `std/crypto/rand` | random bytes from the operating system (`getrandom`, `arc4random_buf`) | wrap |
| `jwt` (own repository) | sign and verify HS256/HS384/HS512; claims `exp`, `nbf`, `iat`, `aud`, `iss`; refuses `alg: none` and an algorithm the caller did not name | write |

Size: small. About 2,000 lines with tests.

Done when: `nexus get` fetches `jwt` from a real git host, which had not been done with any package before 2026-12-28, and a test verifies tokens made by another implementation.

### M2 — Time, files, the network, and HTTP/1.1 as a package

**Done:** every row below is in `std/`, with `examples/service` as the service of section 2, which got its database with M3. It answers about 132,000 requests a second with a JWT checked on each, 1.50 times the same service in Go (`benchmarks/results/service.md`). gzip came 2026-12-28: `std/compress/gzip` on zlib, and the middleware `std/net/http/compress`, apart from the others so that a program without it needs no zlib. A limit on the time of a handler came with M8, and a response sent in parts with M9. A file, a listener, and a connection close by themselves, through `Drop`, which the language got for this. See "The production plan, third part" in `20-v0.1-scope.md`.

| Package | Contents | Write or wrap |
|---|---|---|
| `std/time` | wall clock, monotonic clock, durations, RFC 3339 and HTTP dates | wrap the clock, write the rest |
| `std/os`, `std/fs` | arguments, environment, exit, files, directories; settings from a `.env` file (`os.load_env`, what godotenv does for Go) | wrap libc |
| `std/log` | levels, structured fields, JSON lines | write |
| `std/net` | TCP listener and connection, UDP, name lookup, deadlines on read and write | wrap sockets |
| `std/net/http` | `examples/http` moved: server with keep-alive, chunked bodies, limits on header and body size, timeouts; a router; a client | write |
| `std/net/http/middleware` | a handler wrapped by another: request log, request id, recovery from a failed handler, limits on body size and time, CORS, security headers, checking a JWT, a rate limit per client, gzip when `compress/gzip` exists | write |

A middleware is a function that takes a handler and returns one. The language has functions as values and `bind(state, function)` for a function with state, which the server already uses for its handler; whether a chain of them reads well without closures is one of the things this milestone finds out.

Size: medium. About 4,000 lines.

Done when: the service of section 2 answers requests with JSON and checks a JWT, with one thread per connection, as the server then had, and is measured again against Go as in `20-v0.1-scope.md`, stage 7.

### M3 — A database

**Done.** `std/database/sql` and `packages/sqlite` are there, and `examples/service` stores its users and notes. A statement is a `str`, which a program cannot build, so the compiler keeps the rule of the "done when" below. The service, with the thread sanitizer and with the address sanitizer, takes reads and writes from 16 clients without a report. (Since then: those runs checked the C code and the runtime, not the code generated from NEXUS. That was closed after M5, and the tests of `std` and of the packages ran clean with it checked; see "the ninth part" in `20-v0.1-scope.md`.) One thing is not as planned: SQLite did need a pool, kept in C behind a lock then and in NEXUS since M4. `sqlite` is in this repository, like `jwt`. See "The production plan, fourth part" in `20-v0.1-scope.md`.

| Package | Contents | Write or wrap |
|---|---|---|
| `std/database/sql` | connection, statement with parameters, rows, transactions, null values; the interface a driver implements | write |
| `sqlite` (own repository) | driver over `sqlite3` | wrap |

SQLite comes first because it needs no network, no TLS, and no pool, so the interface can be designed against a real driver before the hard ones.

Size: medium. About 2,500 lines.

Done when: the service stores and reads its data, a statement can only be built with parameters and not by joining text, and every test runs clean under the address sanitizer.

### M4 — Concurrency (Phase 4 of the roadmap)

The largest step, and the one the thesis is about. `05-concurrency.md` has the model; none of it is designed in detail.

- tasks that belong to a scope, and a scope that ends when its tasks have;
- the rule for what may cross to another task: owned values move, `Shared` needs a count that is atomic or a type of its own, borrows cross only into a scope that ends before they do;
- channels, a mutex that owns what it guards, atomics;
- a scheduler: threads first, then non-blocking I/O with `kqueue` and `epoll`;
- cancellation and deadlines that reach into `std/net`.

Size: large. It changes the compiler, the runtime, and `std/net`. It needs its own design document, its own kill criterion, and a review that tries to write a data race the compiler accepts, as the three reviews of borrows did.

Done when: the HTTP server has no thread in C, a connection pool is written in safe NEXUS, and the review finds no accepted race.

**First stage done: threads.** `std/task` and `std/sync` are there; the loop that accepts and the threads of `std/net` are NEXUS; the table of the rate limit and the pool of `packages/sqlite` are each a value in a `sync.Mutex`, and their C is gone. The language got `private` fields, without which a mutex could be read around its lock, and three built-ins for `unsafe` code. `25-concurrency-threads.md` has the design, the rule for what crosses threads (every value may, because no value can be written through a `&` borrow), the kill criterion, and the review. 

**Second stage done: stopping, and connections without a thread.** A task is asked to stop and every wait that can answer "nothing" observes it, deadlines included; `net.serve_turns` keeps a quiet connection in `kqueue` or `epoll` without a thread, and `std/net/http` is built on it. A generic function became a value where its type arguments are known, which gave `task.spawn`, `join`, `start_with`, and `map`. **Third stage done: lending, and slow clients.** `task.each` lends the elements of a borrowed list to several threads, and a client that sends or reads slowly costs no thread and little of a processor. Of the list above, what is left is a borrow held by any task of a scope; `each` covers the elements of a list. A scheduler of green threads is not built: a handler holds its thread while it runs.

### M5 — TLS, and the databases across a network

**Done.** `examples/service` runs on PostgreSQL 17 and on MySQL 8.4 over TLS with a pool of at most 20 connections, and `scripts/test-databases.sh` restarts each database under the load of 16 clients: the answers are 503 while it is away, every request succeeds again within two seconds of its return, and every note answered with 201 is there. Not as planned: the library is OpenSSL (question 3 of section 11); HTTPS is `std/net/https` and not a part of `std/net/http`, so that plain HTTP needs no OpenSSL; the signatures with a public key are `jwt/pk`, beside `jwt`, for the same reason; `postgres` and `mysql` are in `packages/` and not in repositories of their own, like `jwt` and `sqlite`; and `postgres` prepares each statement as it sends it and keeps none, where `mysql` keeps 32. Nobody outside the project has reviewed the two protocols or the use of OpenSSL. A fuzzer has run since against what a server sends to the two drivers and found one fault in each, both fixed (the ninth part of `20-v0.1-scope.md`); OpenSSL is not fuzzed here. See "The production plan, eighth part" in `20-v0.1-scope.md`. (Since then: `mysql` is `std/database/mysql`; see the tenth part there.)

| Package | Contents | Write or wrap |
|---|---|---|
| `std/crypto/tls` | client and server, certificates, ALPN, TLS 1.2 and 1.3 only | wrap OpenSSL or BoringSSL |
| `std/crypto/rsa`, `ecdsa`, `ed25519`, `x509` | sign and verify, read keys and certificates | wrap the same library |
| `std/net/http` | HTTPS for client and server | write over `tls` |
| `jwt` | RS256, ES256, EdDSA, JWKS | write over the above |
| `mysql` (own repository) | the protocol, `caching_sha2_password` and `mysql_native_password`, prepared statements, TLS, pool | write |
| `postgres` (own repository) | the protocol, SCRAM-SHA-256, prepared statements, TLS, pool | write |

Size: large. About 8,000 lines, most of it the two protocols.

Done when: the service of section 2 runs against MySQL and against PostgreSQL over TLS with a pool, and survives the database being restarted under load.

### M6 — HTTP/2

Needs M4, because one connection carries many requests at once, and M5, because browsers speak HTTP/2 only over TLS with ALPN.

- frames, HPACK, flow control for the connection and for each stream, priorities ignored, `GOAWAY`, limits against the known floods (reset, settings, ping, continuation);
- server first, then client; `h2c` for traffic behind a proxy;
- the same handler serves HTTP/1.1 and HTTP/2.

Write or wrap: either. Writing it is about 5,000 lines and has a public conformance tool (`h2spec`) to test against. Wrapping `nghttp2` is quicker and adds a C library to every server. (The owner chose to wrap it; only a program that imports `std/net/http2` needs the library.)

Built, five stages. First a server without TLS and with it (`33-http2.md`), which answers HTTP/1.1 on the same port, and what gRPC needs of it: a body that a handler reads as it comes, and header fields after the body of an answer. The gRPC library of Go gets what it expects from `examples/http2/grpc.nx`. Of the 146 cases of `h2spec`, 144 or 145 pass over TLS, by the version of nghttp2, and one fewer without it; the document says why the others do not. Then a client that sends the requests of many tasks on one connection, and that the gRPC library and `net/http` of Go answer as they answer their own. Last the measurement beside Go: the server answers 1.4 to 8.3 times as many small requests, and with tasks 0.9 to 1.4 times as many gRPC calls and messages as the library of Go. The client makes 0.7 to 0.9 times as many gRPC calls.

Done when: `h2spec` passes, and gRPC becomes possible (section 7).

### M7 — HTTP/3

HTTP/3 is HTTP over QUIC: UDP, TLS 1.3 inside the transport, loss recovery, congestion control, connection migration. It is larger than HTTP/2 and TLS together. Go itself has no HTTP/3 server in its standard library.

Plan: wrap a C library (`ngtcp2` with `nghttp3`, or `quiche`, or `msquic`), after M6, and only if a user needs a NEXUS process to end QUIC itself.

### M8 to M12 — Beside Erlang/Elixir

A server on the BEAM outlives the failure of one request, holds very many connections that all take part, and can be looked into while it runs. NEXUS holds quiet connections without a thread (`25-concurrency-threads.md`, section 7) and has the compiler against data races. The rest of that list it does not have. These five milestones are the rest. They need M4 and M5, and neither M6 nor M7. (This was written before M8. M8 to M11 and three stages of M12 are built since.)

**Before them, a baseline.** Measured 2026-12-27 by `benchmarks/beam.py`: the server of the HTTP benchmark in NEXUS, one in Elixir on Bandit, and those in Rust and Go, on Linux arm64 in Docker with 16 processors. The first of two runs:

| Server | Connections kept open (requests/s) | A new connection each (requests/s) | Memory with 10,000 idle connections (MB) | Requests/s beside them |
|---|---:|---:|---:|---:|
| NEXUS | 158,179 | 54,239 | 49.1 | 158,333 |
| Elixir | 130,838 | 66,079 | 494.8 | 129,147 |
| Rust | 162,059 | 31,327 | 138.4 | 163,375 |
| Go | 87,701 | 58,445 | 209.0 | 100,481 |

NEXUS is ahead of Elixir on kept connections and in memory, and behind it where every request has a connection of its own, by 18 to 20% in the two runs. A new connection gets its first turn on a thread that is started for it (`std/net.nx`, `serve_turns`); how much of the difference that was is measured with the first item of M11, which has since taken part of it away. The load is made on the same machine, so it shares the processors with the server. Not measured then: a chat, which NEXUS could not write well before M9 (rooms over WebSocket were measured with M10, `30-websocket-pubsub.md`, section 10); x86-64; processor time and latency. The tables are in `benchmarks/results/linux-arm64-docker/beam.md`.

### M8 — A failure that does not end the program

Before M8, a failed `assert`, or an index out of range, in any task ended the whole program, and no destructor ran. One bad request took down every connection of the server. This was the widest gap of the five.

- a failure ends the task, and what the task owned is released;
- what a failed task held a lock on is marked, so that the next to lock it learns that the value may be half changed;
- the server answers 500 and goes on (the "recovery from a failed handler" that M2 left out, and the limit on the time of a handler);
- supervisors: a group that is told when one of its tasks failed, and starts it again within a limit of restarts.

Ending a task from outside is not in the list. The BEAM can, because a process shares no memory; here a task ended from outside would leave its locks held and its values unended, so a task is asked to stop (`25-concurrency-threads.md`, section 6). The owner confirmed this (section 11).

This needs a design document first: it changes what the compiler generates for every path that can fail. That is `26-failure-isolation.md`; its eight stages are built: a failure returns to `task.attempt` or ends its task, a mutex held by a failed call is marked, the HTTP server answers 500 for a failed handler, `task.supervise` runs a failed task again, a handler can be given a limit on its time, and what the review of stage 8 found is fixed or listed there. Size: large.

Done when: a handler that fails on purpose answers 500, 10,000 such requests leave no memory and no lock behind under the sanitizers, and the requests beside them are answered.

### M9 — A connection that another task can write to

Before M9, a connection of `serve_turns` got a turn when bytes came, when there was room to write, or when its time had come. Another task had no way to wake it, so a server could not send to a client that said nothing, except by looking on a timer, or by keeping a thread for that connection that waited on a channel (`net.serve`), which is what `serve_turns` is there to avoid.

- a handle of a connection that any task can send to, with a limit on what waits to be sent;
- the loop wakes for it, as it does for a socket;
- an answer sent in parts (another of the things M2 left out; gzip, the last of them, came after M10), and server-sent events on it;
- in passing: `sync.when` and `task.join` that can say they were stopped, and a listener made from a socket that the parent program passed on, for a restart that drops no connection (`25-concurrency-threads.md`, section 10).

Size: medium. The design is `29-waiting-connections.md`, with the owner's decisions of 2026-12-28. It is built: a mailbox of a connection of `net.serve_turns` that any task can post to; answers of `std/net/http` sent as they are made, server-sent events among them; the measurement below, 16.4 ms to the last of 10,000 streams against 16.9 for Elixir in the same Docker (section 13 there); and `sync.when` and `task.join_or_stopped` that say they were stopped, with `net.inherited_listener` (section 14).

Done when: one task sends a message to 10,000 connections that wait, with no thread for each, and the time until the last has it is measured beside Elixir.

### M10 — WebSocket, and publish and subscribe

| Package | Contents | Write or wrap |
|---|---|---|
| `std/net/websocket` | the handshake, frames, ping and pong, closing, limits on the size of a message; on `serve_turns` and over TLS | write, over `http`, `sha1`, `base64` |
| `pubsub` | topics that connections subscribe to, a send to a topic, and who is there now (what Phoenix calls Channels and Presence) | write |

The wire protocol of Socket.IO is a package of its own in section 7, for a user whose clients speak it.

Size: medium. The design and what was built are `30-websocket-pubsub.md`, 2026-12-28: `std/net/websocket`, `std/net/pubsub` (in `std`, not a package), and `examples/chat`; the defaults for safety are in its section 6, Autobahn in its section 9, and the measurement beside Elixir in its section 10. A client was added after the stages, the same day (section 13 there).

Done when: a chat server passes the Autobahn test suite, and holds 10,000 clients in rooms with a message to a room as the measurement of M9 has it.

### M11 — Tasks that cost little

When this was planned a task was a thread of the system with 8 MB of stack reserved, and every turn of `serve_turns` that had work took one. An Erlang process is a few kilobytes, and its scheduler takes the processor from one that runs long.

- **first, threads that are kept.** Done 2026-12-27: a thread that has done a task waits a second for the next (`25-concurrency-threads.md`, section 3). On Linux in Docker, starting a thread cost 18 microseconds and waking one 10. A connection of its own for each request is now answered 7.5% faster with 21% less processor, which leaves it behind Elixir still; what is left is mostly the system waking threads;
- **then, tasks that are not threads**: a task that is put down where it waits and taken up again, worker threads with their queues, and a scheduler that no task can hold for ever. This was expected to change how the compiler builds every function that waits; the design gave each task a stack of its own, so it does not. What `extern` C that blocks does to a worker stays a question;
- mailboxes for a task, or actors (`05-concurrency.md`, section 5), if channels turn out not to be enough;
- beside it, from `25-concurrency-threads.md`, section 10: a borrow held by any task of a group, and closures.

Size: the pool is small. The rest is the largest item of this plan after M7, may fail, and needs its own design document and kill criterion.

The design is `31-light-tasks.md`, 2026-12-28, with measurements of a prototype and a kill criterion. Its four stages are built (2026-12-28 to 30). The kill criterion was measured after the third and is met (section 8 there), and with the fourth, which the owner ordered, tasks are the default.

Done when: 100,000 tasks that each wait on a connection run in one program, and one that computes without waiting does not stop the others.

### M12 — Running it, and several machines

- a look into the running program: the tasks, what each waits for, how long the queues are, memory, asked for over a socket (the `observer` of Erlang). Built: `std/inspect`;
- tracing of one request through the tasks it passes, and on to other programs. Built: `std/trace`, with OTLP in `std/trace/otlp`;
- a new version of a server without a dropped connection. The BEAM replaces code in the running program; compiled ahead of time, NEXUS starts the new program, hands it the listener (M9), and lets the old one finish its connections. Replacing code in place is not planned. Built: `std/service`;
- several machines: membership, messages between them, and publish and subscribe across them. `08-distributed-systems.md` puts this after 1.0, and this plan does not move it.

Size: the first three are medium; several machines is large. What is built, and what several machines would take, is `34-running-it.md`.

Done when: a server is replaced under load without a failed request, and the look into it shows which tasks a slow request waits for. Both are met: `scripts/test-replace.py` replaces a server under load, and `std/inspect` is the look.

### What works for all three versions before M5

A reverse proxy in front. Caddy, nginx, or a cloud load balancer speaks TLS, HTTP/2, and HTTP/3 to clients and HTTP/1.1 to the service on the same machine. `deploy/Caddyfile` does this for `nexus serve`. Most services in production in any language run this way, so after M2 a NEXUS service can be reached over all three versions, and M6 and M7 are about ending those protocols in the process itself. Since M5 the process can end TLS itself, with `std/net/https`; HTTP/2 to browsers and HTTP/3 are still the proxy's.

## 6. Order and what depends on what

```text
M0 language ─► M1 encodings, hashes, jwt(HS) ─► M2 time, net, http/1.1 ─► M3 sql, sqlite
                                                        │
                                   (evaluation 3 and 4) ▼
                                                 M4 concurrency ─► M5 tls, mysql, postgres, jwt(RS/ES)
                                                                        │
                                                                        ▼
                                                                   M6 http/2 ─► M7 http/3
```

M1 to M3 need no decision beyond section 4. From M4 on, every milestone of the diagram needs the one before it.

M8 to M12 branch off after M5 and run beside M6 and M7:

```text
M5 ─► baseline against Elixir ─► M8 failure ─► M9 push to a connection ─► M10 websocket, pubsub
                                      │
                                      └─► M11 light tasks ─► M12 running it, several machines
```

The order, which the owner confirmed for M8 to M10 ahead of M6 and M7, is M8, M9, M10, then M11, and M12 last. The pool of threads at the start of M11 needs none of the others and can be taken whenever the measurement asks for it. M12 also needs M9, for the listener that is handed on, and its last item needs M10.

The owner decided 2026-12-27 that the milestones are built first and speed is tuned, to compete with the others, afterwards. Each stage is still measured against its criterion, and what cannot be tuned in later, as the tasks of M11, is designed for speed from the start.

## 7. Packages after the target

In their own repositories, in the rough order that services ask for them:

| Package | Needs | Write or wrap |
|---|---|---|
| `uuid` (v4, v7) | `crypto/rand` | write |
| `bcrypt`, `argon2` | — | wrap |
| config: flags, TOML, YAML. The environment and a `.env` file are in `std/os` since M2 | `os` | write |
| `validate` for request bodies | `json` | write |
| `compress/gzip` (since 2026-12-28 `std/compress/gzip`), `zstd` | — | wrap zlib, zstd |
| `redis` (since 2026-12-27 `std/database/redis`) | `net`, M4 for the pool | write |
| `migrate` for database schemas | `database/sql` | write |
| `socketio` (the server side of Socket.IO) | `websocket` (M10) | write |
| `html/template`, `text/template` | — | write |
| metrics (Prometheus text); tracing (OpenTelemetry over HTTP) is `std/trace` since 2026-12-30 | `http` | write |
| `smtp` | `net`, `tls` | write |
| `oauth2`, OpenID Connect client | `http` client, `jwt` | write |
| `s3` and other signed HTTP APIs (since 2026-12-27 those of AWS are `std/aws`) | `http` client, `hmac` | write |
| `protobuf`, then `grpc` | M6 | write |
| `mongodb`, `kafka`, `nats`, `amqp` | `net`, `tls`, M4 | write |
| `csv`, `xml`, `msgpack` | — | write |
| `cron`, rate limiter, retry with backoff | `time`, M4 | write |

## 8. Rules for every package

- Tests against published values or another implementation where one exists: hash vectors, RFC examples, `h2spec`, tokens and database traffic from the reference implementations.
- Every test program runs under the leak check, which the suite sets, and under the address and thread sanitizers, by hand (`NEXUS_CLANG_FLAGS`), before a stage is called done. The undefined-behavior sanitizer checks only the C code.
- Everything that reads bytes from outside (JSON, HTTP, the database protocols, JWT) has limits on size and depth and is run against malformed input, and against the fuzzer of `fuzz/` (`scripts/fuzz.sh`).
- `unsafe` only in the file that meets C. `nexus get` shows the user what remains.
- Secrets are compared in constant time and are not written to logs.
- A version is a tag `vX.Y.Z`. Before `v1.0.0` an interface may change; after it, it does not without a new major version.
- Documentation comments on everything `pub`, so that `nexus doc` and `nexus serve` have something to show.

## 9. What the tools need along the way

- `nexus get` against a real host, and `nexus serve` on a real machine (`deploy/README.md`): by M1. The first was done 2026-12-28; `nexus serve` runs on no public machine.
- Sums checked when building, not only when fetching; a choice of version when two packages need different ones: by M3, when programs have more than a few packages. Not done yet, after M5.
- A formatter and a language server (Phase 5): before asking other people to write packages.
- A fuzzer, and a way to run a package's tests under sanitizers with one command: by M2. Both came after M5: `scripts/fuzz.sh`, and `NEXUS_CLANG_FLAGS=-fsanitize=address nexus test`.
- More platforms. Linux arm64 is where most services are heading, and Windows is not supported at all.

## 10. Size, honestly

M0 to M3 are work for one person: on the order of 10,000 lines of NEXUS, most of it tests. M4 was a redesign of a part of the language and could have failed; M8 and M11 are the next of that kind. M5 to M12 and section 7 are what `16-roadmap-and-team.md` calls a multi-year effort with a small team, and what in every other language was written by a community over years. (M5, M6, and M8 to M11 of these are built since.) A language is used in production when other people write its packages, so the plan after M3 is as much about people as about code: the tutorial, the package site, and a first user with a real service.

## 11. Open questions for the owner

1. Is the service of section 2 the right target, or is there a real service waiting that should be the target instead?
2. `std` shipped with the compiler, and drivers outside it: accepted?
3. OpenSSL or BoringSSL for TLS? M5 took OpenSSL 3.0 or later, which systems already have; the owner has not confirmed it.
4. Answered: the owner chose to wrap `nghttp2`.
5. Answered: M4 did not wait for Go developers to try the tutorial; the owner ordered it. Still open is whether they try it before more is built on the borrow rules.
6. Answered 2026-12-27: M8 to M10 come before M6 and M7. A proxy already speaks HTTP/2 and HTTP/3 (section 5); nothing in front of a server gives it M8 to M10.
7. Answered 2026-12-27: a task is only asked to stop. M8 does not end one from outside.

---

# 25 — Concurrency: threads, stopping, and connections without a thread

Status: built in three stages. Since 2026-12-30 a task is no longer a thread unless `NEXUS_TASKS=0` is set (`31-light-tasks.md`); what this document says of threads is how it was built and measured, and the rules for what crosses from one to another are the same for tasks. This is the design of milestone M4 of `24-production-plan.md` as far as it went, what was checked, and what is left. `05-concurrency.md` is the proposal it started from.

## 1. What this stage is, and what it is not

The second half of the thesis in `00-positioning.md` is that the ownership rules which make memory safe also keep threads from racing, without a second set of rules. The first stage (sections 1 to 5) tests that claim with the simplest thing that can test it: threads of the system, and the smallest set of types that a server needs on them.

Built:

- a task is a function with state that runs on a thread, and belongs to a group that waits for it;
- a mutex that owns what it guards, an atomic number, a channel;
- the HTTP server, the rate limit, and the connection pool of the SQLite driver are NEXUS on these, where each had a part in C before.

The second stage (sections 6 and 7) added what stops a task and what keeps a quiet connection from holding a thread. The third (sections 3 and 7) added `task.each`, which lends the elements of a list to several threads, and keeps a connection that reads or sends slowly from costing a thread or much of a processor.

**How it started.** `24-production-plan.md` says M4 should not start before Go developers have tried the tutorial and the owner has confirmed the target user and the thesis. Neither had happened. The owner ordered M4 to start, and it did. The risk that section 3 of the plan names is still there: if the borrow rules have to change, this stage is redone with them.

## 2. The rule for what crosses to another thread

There is one rule, and the language had it before threads:

> A thread reaches a value only through the state of the bound function it runs. That state is owned, and the function gets it as `&State`.

What follows from it, with what the compiler already checked:

| What a task holds | Why two threads cannot race on it |
|---|---|
| A value moved into its state | One owner. The thread that made it no longer has it |
| A `Shared<T>` in its state | Every owner reads. An owner that writes gets a copy of its own first, so no other owner sees the write. The count is atomic |
| A `Bound<fn>` in its state | Its state is only read |
| A borrow | Cannot be put there: a borrow cannot be stored in a field, and the state of `bind` is a value |
| A `Ptr` | An address; using it needs `unsafe` |

So there is no `Send` and no `Sync`, no marker on a type that says whether it may cross. Every type may, because no type can be written through a `&` borrow by safe code. That last clause is the whole of the argument, and it has to be kept true by the runtime as well: a function of the runtime that writes through a shared borrow is a race. One was found in M3 (`string_cstr` wrote the 0 byte after the text) and removed.

To change a value that several threads hold, the value goes into a `sync.Mutex`, an `Atomic`, or a `Channel`. These are the only types whose functions write through a `&` borrow, and section 4 says what makes that right.

## 3. Tasks belong to a group

```nexus
{
    let group = task.group()
    task.start(&group, bind(state, work))
    task.start(&group, bind(other, work))
}   // the end of the group waits for both
```

`Group` has a `Drop` that waits until its count of running tasks is zero. So structure comes from ownership and needs no syntax of its own: the tasks of a group have ended when the block that holds the group ends, on every path out, a `?` included. A task takes itself off the count after its state has ended, so a group that has waited finds every file, connection, and `Shared` of its tasks released. A group that ends also waits until every task has let go of its share of the group itself.

What runs is a `Bound<fn()>`: no arguments, no result. Three functions are built on it in NEXUS, with no `unsafe` of their own:

- `start_with(group, value, work)` moves `value` into the task, which owns it. The state of a bound function is only read, so the value goes in a list behind a mutex and the task takes it out.
- `spawn(group, value, work)` gives a `Task<R>`, and `join` waits for the result of `work`.
- `map(items, tasks, state, work)` calls `work(&state, item)` for every item of a list on up to `tasks` threads and gives the results in order. The items are moved into the calls; `state` is what all of them read.

A fourth was added in the third stage:

- `each(&mut items, tasks, state, work)` is `map` for a list that stays where it is: `work(&state, &mut item)` is called for every element, on up to `tasks` threads, and may change it. The list is borrowed, not moved, which `start` and `map` cannot do.

```nexus
let mut prices: List<i64> = list_new()
// ...
task.each(&mut prices, 8, rate, raise)   // `prices` is the caller's again here
```

The first three needed one change to the language: **a generic function is a value where its type arguments are known**, from the function type that is wanted there (`let work: fn(i64) -> i64 = same`), from the parameters that the arguments before it decide (`sync.when(&mutex, has_one, 0, pop_one)`), or from the state given to `bind`. Before, it could not be passed at all, and `Channel<T>` did by hand what `when_within` does. It does not any more, and the hand-written `unsafe` blocks of `send`, `receive`, and `close` are gone.

A failed `assert` in a task ends the task and not the program: what it held is released, and its group, or who waits for its result, is told (`26-failure-isolation.md`, section 13).

**Threads are kept** (added with the first item of M11). A thread that has done its task waits one second for another, and at most 64 wait. A task never waits for a thread: it takes one of those, or a new one is started, so tasks that wait for one another cannot hold each other up. What a task was asked (`task.stop`) is cleared with it; two tests hold both. What C code of a program keeps in a variable of the thread stays for the next task on that thread. Before this, every task started a thread. Measured on Linux arm64 in Docker, ten rounds in turns: 54,298 requests a second with a connection each against 50,266 before, 44.9 microseconds of processor for each against 57.1, and no difference on connections that stay open beyond the difference between runs. Two other things were tried and not taken: waiting awake for 30 microseconds before sleeping was slower and used more processor, and `accept4` in place of `accept` and two `fcntl` gave about 4% more, which is inside the spread of the runs.

## 4. What is unsafe, and why it is right

Five additions to the compiler, all but `bound_into_ptr` refused outside `unsafe`, and the last two outside `std` as well:

| Addition | What it does | Used by |
|---|---|---|
| `mut_of(&place)` | As an argument for a `&mut` parameter: a `&mut` borrow of a place that the function only holds a `&` borrow of. The writer vouches that nothing else uses the value meanwhile | `std/sync`, three places (`with`, the wait that `when` and `when_within` share, and `repair`), each between the lock and the release |
| `bound_into_ptr(bound)` | Moves a bound function into an address. Safe by itself; taking it back is not | `std/task`, to hand a task to its thread |
| `ptr_into_bound(address)` | Takes that owner back, once | `std/task`, on the new thread |
| `list_data(&mut list)` | The address of the elements of a list of any type | `std/task`, in `each` |
| `list_lend(address, index, &work)` | Calls a function with a `&mut` borrow of the element at that index | `std/task`, in `each` |

`sync.with` is the whole of the argument for `mut_of`:

```nexus
pub fn with<T, A, R>(mutex: &Mutex<T>, with: A, work: fn(&mut T, A) -> R) -> R {
    unsafe { nxsync_acquire(mutex.lock.handle) }
    let result = unsafe { work(mut_of(&mutex.value), with) }
    unsafe { nxsync_release(mutex.lock.handle) }
    result
}
```

This is the code as it was built. Since M8 a value whose `Drop` lets go of the lock stands for the second call, so that a failure inside `work` releases the lock and marks the mutex (`26-failure-isolation.md`, section 4). The argument is the same.

Between the two calls this thread is the only one inside, so the `&mut` borrow is the only borrow of the value. `work` is a plain function, so it has no state to keep the borrow in; a borrow cannot be stored or sent; and `R` cannot be a borrow of the value that outlives the call. If any of these three turns out false, the mutex is unsound, and that is what the review in section 8 attacked first.

**`each`.** The second stage left this out, because a form that turned an address into a borrow would have put the proof on every writer of an `unsafe` block. The form that was built keeps the proof in one place: the two functions can be called from `std` only, and `each` is their one caller. What it rests on:

- `each` holds the `&mut` borrow of the list for the whole call, so the checker lets nothing else reach the list meanwhile;
- it does not return before every call has: it waits for its group, a wait that a request to stop does not end, and the group would wait again as it is dropped;
- an index is taken under a mutex, so two calls never have the same element;
- `work` is a plain function, which has nowhere to keep the borrow, and `state` is only read.

Trying to get at the list by another way is refused or harmless: moving it into `state` is an error, borrowing an element of it across the call is an error, and another owner of a `Shared` that holds it sees a copy, since the write makes the borrowed one unique first. Three programs in `tests/errors` and `std` tests under both sanitizers hold this.

**Private fields.** One thing was missing for this to hold: every field of a struct could be read from any module, so `mutex.value` read the value with the lock not held. A field can now be declared `private name: T`, and then only the module of the struct names it: reading, writing, borrowing, and making the struct with a literal are refused elsewhere. The functions that the language writes for every type (`equal`, `hash`, `compare`, `to_string` and so `print`, `clone`, and the copy that a write through a `Shared` makes) read every field, so they are refused for a type that holds a struct with a private field. `Mutex.value`, `Atomic.cell`, `Channel.line`, `Group.core`, and `Pool.idle` are private, and so is every field that holds something of the system: the number of a file, a socket, or a listener, the handle of a database connection, and the handle of a cursor. A second owner of one of those could be written out as a literal before, in safe code.

A call that fails inside `task.attempt` while it holds a mutex marks it, and the next to lock it fails until the value is repaired (`26-failure-isolation.md`, section 4).

The lock is a `pthread` mutex that reports a thread taking it twice, and the call fails with a message. (Before M8 that stopped the program; it still does outside every boundary.) Without that, `work` calling `with` on the same mutex would wait for itself for ever, or, with a lock that allows it, would hold two `&mut` borrows of one value.

## 5. What moved from C to NEXUS

| Before | Now |
|---|---|
| `net.c`: the loop that accepts, a thread for every connection, the count | `net.serve(listener, handler, most)` in `net.nx`, on a `task.Group`. `net.c` keeps the flag that `stop` sets and the count that `open_connections` gives, since NEXUS has no value outside a function |
| `net.serve` took two addresses, a function and its context | It takes a `Bound<fn(Conn)>`, which the compiler checks |
| `middleware.c`: the table of the rate limit, behind a lock, one for the program | A `sync.Mutex<List<Slot>>` in the state of each `rate_limit`. The C file is gone |
| `sqlite.c`: the connections that wait, behind a lock | `Pool` holds a `Shared<sync.Mutex<Idle>>`; a `Database` goes back by `Drop`; the idle ones close when the last owner of the pool ends |

The plan's test for M4 was: "the HTTP server has no thread in C, a connection pool is written in safe NEXUS, and the review finds no accepted race." The first two hold with one qualification each: the thread is started by a C file, `task.c` (46 lines then, 171 today with the calls for stopping and for waiting and the threads that are kept), that knows nothing of HTTP, and the pool has no `unsafe` of its own beyond the calls of SQLite that it had.

## 6. Asking a task to stop

A task is asked to stop, never made to. Ending a thread from outside would leave its values unended and its locks held, so nothing does it. Instead every group has a flag, and every wait that can answer "nothing" looks at it:

| The wait | What it answers when the task was asked to stop |
|---|---|
| a read or a write of a connection, `connect` | an error for which `net.stopped` is true |
| `accept`, and the loop of `serve` | an error; the loop ends |
| `sync.receive`, `receive_within`, `when`, `when_within`, `task.join_or_stopped` | nothing, unless what was waited for is there |
| `sync.send` to a full channel | false |
| `time.sleep` | returns early |
| `task.wait`, `task.join`, the end of a group | they wait on: what they wait for has to happen |

So a task leaves by the ways out it already has, and `Drop` runs as always. `stop(&group)` and `stop_after(&group, time)` reach the tasks of the group and of every group made inside those tasks. The flag is never cleared. A request to stop is therefore as strong as the loop that looks at it: a task that computes without waiting goes on until it asks `task.stopped()`.

The same waits look at a second thing, a time that belongs to the thread and not to a group: the limit of one call, which `middleware.time_limit` sets around a handler and takes away when the call ends (`26-failure-isolation.md`, section 16). A group made under it has the time as its own.

**How a wait hears it.** Each thread that waits on a socket in a task has a queue of its own (`kqueue` on macOS, with a user event that `stop` triggers) or a pipe of its own (elsewhere, joined to the `poll` after the first 10 milliseconds of a wait). A wait on a condition of `std/sync` is cut into slices of 20 milliseconds instead, which is the bound on how late it notices. `stop_after` wakes the waiting tasks too: a task that already sleeps has to learn the new time.

The first design gave a group one pipe that all its tasks polled. The benchmark fell from 145,000 requests a second on kept connections to 128,000; with a pipe for each task it was 132,000, and with the pipe joined only after 10 milliseconds 142,000.

## 7. Connections that wait without a thread

`net.serve` gives a connection a thread for as long as it is open. `net.serve_turns` gives it one only while there is work for it. The server keeps for each connection a value of its own, and the handler is called for a turn with both, and with where the turn runs.

- **`On.Loop`** is the thread that accepts and watches all the sockets, in one `kqueue` or `epoll` set. A turn there follows bytes that came, room to write, or a time of the connection. It reads what is there or writes what fits, never waits, and runs nothing of the program. (Since M9, when many connections have mail at once their turns on `On.Loop` run on a few threads beside the loop: `29-waiting-connections.md`, section 13.)
- **`On.Thread`** is a task of its own. A new connection gets one at once, and a turn on the loop asks for one (`Turn.Thread`) when there is work.

A turn says what is to become of the connection: `Wait`, `WaitUntil(time)`, `WaitToWrite(time)`, `Thread`, or `Close`. One that waits is put into a table behind a mutex and its socket into the set, for one event. Ten times a second the loop closes those that waited longer than the time allowed, and gives a turn to those whose own time has come.

`std/net/http` is built on it, and its turn is one function for both places. A connection that sends nothing for `park_after` (5 milliseconds) after an answer is set aside. A request that has come in part is set aside at once, with the head that was read, how far the chunks have been taken, and the time by which the rest must be here. The loop reads what arrives for such a request, once for each arrival, and gives it a thread only when it is whole, for the handler; or when 4,096 bytes came with more behind them, so that a large upload is not the loop's work. An answer that the socket does not take is kept with the connection and sent as room appears, under `write_time`; the handler's thread waits for room `park_after` at a time first. So a client that sends or reads slowly holds no thread, and a byte now and then does not begin its time again.

**With a layer such as TLS (M5).** A connection whose handshake is not done gets its turn on a thread and not on the loop, because the steps of a handshake are work, and the handshake must be done within `head_time`. A layer can hold bytes that it has already taken from the socket, and the set does not wake for those, so after a turn that says to wait the loop gives another while the layer still has bytes and each turn takes some. A layer can also have to write before it can read; the socket is then watched for room as well.

**Since M9 and M10.** A message posted to the mailbox of a connection also gives it a turn, and HTTP can send an answer in parts without a thread (`29-waiting-connections.md`). HTTP can hand a connection to another protocol, such as WebSocket. A connection that the loop closes, for its time or for `net.stop`, is dropped on a thread, and after `net.stop` one that comes to wait to read is closed (`30-websocket-pubsub.md`, sections 3 and 5). HTTP and WebSocket do not leave it at that since stage 3 of M12: they answer what was asked before they close (`34-running-it.md`, section 7).

This is not a scheduler of green threads, which came later (`31-light-tasks.md`). In this stage a handler that waits, for a database or another server, holds its thread while it does. What is taken away is the cost of the connections that say nothing, or say or take it slowly.

**What the first shape cost, and what changed.** In the second stage the loop did nothing but start a task for every arrival, and a thread wrote its answer until the client had taken it. Measured on an Apple M4 Max, one run each:

| | Second stage | Third stage | A thread for every connection |
|---|---:|---:|---:|
| CPU in 5 seconds, 1,000 clients sending 1 byte ten times a second | 6.6 s | 0.31 s | 0.73 s, 1,001 threads |
| Threads with 200 clients that do not read a 900 KB answer | 201 | 1 | 201 |

**A send that did not return.** macOS follows `MSG_DONTWAIT` in `recv` and not in `send`. A `send` on a blocking socket stayed in the system until the other side read, so `write_time` and `write_within` had no effect there, in every version of `std/net` before this one: a client that asked for a large answer and did not read it held a thread of the server for good. Every socket of a connection is non-blocking now. It was found when the loop, which was to write without waiting, waited.

**What the measurement found.** With 10,000 idle connections parked, requests from 16 other connections fell from 145,000 a second to 67,000, although the idle ones had no thread. `sample` showed the time in `poll`, `recvfrom`, and `send`: on macOS, `poll` costs more for every socket that the process holds, even those it is not asked about. With a `kqueue` for each thread the server answers 147,103 requests a second with no idle connection and 144,255 beside 10,000, with one thread while they are idle (Apple M4 Max; measured again with M5: 147,188 and 142,774). On Linux a task waits with `poll` on its own socket and its pipe, and the parked connections are in `epoll`; that was measured later, beside Elixir (`benchmarks/results/linux-arm64-docker/beam.md`). `benchmarks/idle.py` writes the numbers for the three languages to `benchmarks/results/idle.md`.

## 8. How it was checked

**Tests.** `std/sync_test.nx` (8) and `std/task_test.nx` (5): eight tasks adding to one value through a mutex, four senders and three receivers on a channel with room for two, `when` woken by another task, a group that waits at its end, tasks that start tasks. Every test file of `std` (128 tests) and of the two packages (13 and 23) runs under the address sanitizer with the leak check and under the thread sanitizer, without a report. `examples/service`, built with each sanitizer and asked by 16 clients that read and write, gives none either. 19 programs in `tests/errors` hold the misuses that the compiler refuses.

**A review that tried to break it.** An agent was given the claim "a program with no `unsafe` block of its own cannot have a data race or a memory error caused by threads", and was asked to write a program that the compiler accepts and a sanitizer reports. It did not get through the rules of the language: the forms its report lists as refused or clean add up to about ninety, among them a `work` that returns a borrow of the guarded value, a borrow as the argument of `with`, a borrow in the state of a task, 17 ways to the private fields of a mutex, 20 ways to write through a `Shared` that holds a mutex, 29 ways to write through the state of a bound function, and a stress test of 18 tasks on copy-on-write values, nested `Shared`, a channel of values with `Drop`, and one bound function shared by six tasks.

It broke the claim three times, each time in the library and not in the checker:

| Finding | Shown by | Cause | Fix |
|---|---|---|---|
| `os.set_env` on one thread and `os.env` on another | Address sanitizer: use after free. Without it, torn values | `getenv` hands out memory that `setenv` moves. Both were safe functions | One lock in `os.c` around both; the value is copied while it is held. A test fails without the lock |
| Two owners of one database connection | Address sanitizer: double free. Thread sanitizer: a race in SQLite, with two mutexes around one connection | `sqlite.Database.handle` was a public field, so `Database { handle: other.handle, .. }` compiled | The fields are private |
| A cursor used after its statement, or on another connection | A crash in `sqlite3_step` | `sql.Cursor.handle` was public, and a cursor could be cloned | The field is private, so a cursor cannot be cloned. Since a driver must be able to make one from an address, the driver also checks: `sqlite.c` looks for the address among the statements the connection has open, and never follows one it does not find. Two tests |

All three have one shape: a value that stands for something outside NEXUS (a table of the C library, a handle) and that safe code could copy or reach around. None needed a marker on types, so the kill criterion below is not triggered. But the lesson is not small: **the rule of section 2 is only as good as every `unsafe` block behind a safe function**, and the three were found by a reviewer, not by the compiler. Every `pub struct` in `std` and the packages that holds an address or a number of the system was looked at after, and has private fields now.

The review also found, and these are fixed: a task had the 512 KB stack of a thread on macOS where `main` has 8 MB, so a function that ran in `main` stopped the program in a task (a task has 8 MB now); a wait in `when_within` long enough to overflow the clock became a wait without end.

Found and not fixed:

- **A program with no `unsafe` block can still bring C code.** An `extern "mine.c" fn ...` that is never called needs no `unsafe`, and its file is compiled and linked, constructors included. The claim is for a program with no `unsafe` and no `extern`; `nexus get` reports both for a package.
- **`strerror`** is called by `std/fs` and `std/net` and is not required to be safe between threads. 200,000 calls from two threads gave no wrong message on macOS; another C library may differ.
- **A C library that reads the environment by itself**, as the lookup of a name may, does not take the lock of `os.c`.
- **Not run at the first stage:** Linux (see the end of this section), and `nexus test` with tests that leave tasks running.

**The second stage.** `std/task_test.nx` has 17 tests and `std/sync_test.nx` 8; the 144 tests that `std` had then and the 13 and 23 of the packages run under both sanitizers without a report, as does `examples/service` under load. Five mechanisms were broken one at a time (the wake on a stop, the stop check of a condition wait, the second watch of a parked connection, the helper threads of `map`, the wake for a new stop time), and a test failed or hung each time. The waits with `poll`, which Linux uses, were run on macOS with `kqueue` switched off; the `epoll` set of the parked connections ran on Linux later (end of this section).

A second agent was asked to break what the stage added. The stress of parked connections held: 40 clients, random pauses around parking and expiry, no report and no wrong answer. It found these, which are fixed and have tests:

| Finding | Cause |
|---|---|
| A stop time set while a task slept already was missed: a sleep of a minute ran the whole minute | `stop_after` stored the time and woke nobody |
| `park_after = 0` kept a thread with every quiet connection, and `idle_time` no longer closed them | 0 means "no end" to `read_within` |
| `idle_time = 0`, which was no limit, closed every waiting connection within a second | the new look at who has waited took 0 as no time |
| A sleep of the longest `i64` returned at once in a task | the end of the wait overflowed |
| `task.spawn` or `task.map` with work that returns nothing crashed the compiler | a type parameter that stood for nothing was given a place to be kept. It is an error at the call now |
| `let f: Bound<fn(i64) -> i64> = bound(same)` was refused | `bound` did not read the written type |

Reading the code for the fix of the first found one more: with `poll`, a wait of more than 2,000 seconds asked for 23 days.

Fixed after the review, and each with tests:

- `Option.Some(f())` and `Box { value: f() }`, where `f` returns nothing, crashed the compiler, as before this stage. They are errors now.
- A request that had come in part held its thread until the rest came. It waits without one now (section 7); three tests, each of which fails with its part taken out.
- A test that hung had to be ended from outside, which left its process behind. `nexus test` ends it itself (`--timeout`).

**On Linux.** The stage was run on Linux arm64 (kernel 7.0 in Docker, clang 19): the whole suite passed, and then the 147 tests of `std` and the 13 and 23 of the packages ran under the address and the thread sanitizer. The thread sanitizer found one more fault, which macOS had not shown: a turn put its connection into the table, let go of the lock, and then asked for the socket to be watched. In between, another thread could close the socket, and the number could already be a new connection's. Both are done inside the lock now, and 15 runs of the HTTP tests gave no report where the first run had. x86-64 was not run here, since the emulation crashed the Rust compiler; CI ran it at the next push, at `346e344`, and passed.

**A third review** was given the resumable reader. About 2,350 ways of splitting requests gave no different answer and no way to read another request than the one sent; 60 clients that reset and closed at random gave no report from the sanitizers. It found:

| Finding | Cause | What was done |
|---|---|---|
| `head_time = 0` or `body_time = 0`, which were no limit, answered 408 to a request in two parts | the time was added to now | 0 or less is no limit again; a very long time no longer overflows, in `net.read_within` either |
| Lines after the last chunk had no total limit: one connection took the server to 1.1 GB in a second. The committed server did the same | each line was limited, not their number | 8 KiB of trailers (431), and framing held to 16 KiB and 8 bytes for each byte of body (413) |
| `nexus test --timeout` waited as long as a program that the test had started | that program holds the output pipes open | the runner takes what is there after a second |
| Slow clients cost several times the CPU | a thread for every arrival | not fixed then; the third stage did (section 7) |

With these fixes in, Linux arm64 was run again: the suite passed, the 149 tests of `std` and the 13 and 23 of the packages gave no report under either sanitizer, and neither did 10 more runs of the HTTP tests under the thread sanitizer.

**The third stage.** `std/net/http_test.nx` has 23 tests, `std/net_test.nx` 9, `std/task_test.nx` 21; the 160 tests of `std` and the 13 and 23 of the packages run under both sanitizers without a report. Each new mechanism was broken and a test failed: the socket left blocking, the handler run on the loop, writers closed by a stop, requests waiting for a thread closed by a stop, the chunk reader run twice, the set watching the wrong direction, and both checks of the time for an answer. One test failed now and then on a busy machine because its answer of 4 MB fit into the buffers of a connection after all; it sends 16 MB now.

A review of the loop ran about 500 random pipelines with slow reads and half-closes, and 200 clients that did not read, without a sanitizer report. It found:

| Finding | Cause | What was done |
|---|---|---|
| After `stop`, requests already sent were not answered, and an answer on its way could be cut off | a connection that waited for its thread looked like one with nothing to do | marked, and left by `stop`; a test |
| Pieces of exactly 4,096 bytes cost a thread each | a full read was taken to mean that more was behind it | the loop looks first |

It was run on Linux arm64 as the second stage was: the suite passed, the 160 tests of `std` and the 13 and 23 of the packages ran under both sanitizers without a report, and so did 10 more runs each of the HTTP, net, and task tests under the thread sanitizer. x86-64 was not run here; CI ran it at `f5cff57` and passed.

**What the sanitizers of these three stages saw** was the runtime, the C files of the libraries, and every allocation and release of memory, but not the reads, the writes, and the data of the code generated from NEXUS: the compiler did not mark its functions for them. It does since the ninth part of the plan (`20-v0.1-scope.md`), and all tests of `std` and of the packages then ran clean under the address and the thread sanitizer on macOS.

## 9. Kill criterion

The plan asked for one. For this stage:

> If safe code (no `unsafe` block and no `extern` of its own) that imports `std` can be made to race, and closing the hole needs a marker on types for what may cross threads (`Send`/`Sync` in Rust), or a lifetime in the source, then the claim "one set of rules" is false for threads, and the model in section 2 is replaced, not patched.

A hole that is closed by making a runtime function stop writing through a shared borrow, or by a private field, does not trigger it: that is the rule of section 2 being enforced. A hole that needs the type system to tell types apart does.

A second, softer criterion: if a server written this way is slower than the one with threads in C by more than the run-to-run difference, the abstraction costs too much. Measured after the move (Apple M4 Max, medians of 5): the HTTP server answers 145,268 requests a second on kept connections, against 144,994 before; the service reads a row 127,831 times a second, against 124,025. Both are inside the run-to-run difference. After the second stage: 146,576 and 128,199. After the third: 147,103 and 126,673.

## 10. What is left, and why it waits

- **More than one element for each borrower.** `each` lends elements one by one. Two tasks that each work on a half of one list, as two slices, still cannot be written: a part of a list can only be read, not lent with `&mut`, and `start` takes owned values. A borrow held by any task of a group, as `std::thread::scope` of Rust allows, needs the checker to know that a group ends before a borrow does.
- **Tasks that are not threads.** Done since, with M11: `31-light-tasks.md`.
- **Closures.** `work` gets what it needs from outside as one argument, moved in. Three values need a struct. This is the cost of having no closures, and it is paid at every `with`.
- **Deadlock.** Two mutexes taken in two orders wait for ever, and nothing checks it. Go and Rust do not either.
- **A wait that a failed task was to end.** A task that fails ends alone (`26-failure-isolation.md`). A receiver of a channel, or a `when`, that counts on it waits until the channel is closed or it is asked to stop.

---

# 26 — A failure that does not end the program (M8)

Status: written 2026-12-27; the owner has answered its two questions (section 7). All eight stages are done (sections 9 to 17): `task.attempt` works, a mutex held by a call that failed is marked, a task that fails ends alone, the HTTP server answers 500 for a handler that failed, `task.supervise` runs a failed task again, and what the review of stage 8 found is fixed or written down. A handler can be given a limit on its time (section 16). It is the design that `24-production-plan.md` asks for before M8 starts. What it says about the code as it stands was read from the code; what it says about cost is not measured.

## 1. What happens today

"Today" is the day before the stages below were built; sections 9 to 17 say what happens now.

Every check that fails ends in one function, `nxrt_panic` of `compiler/src/runtime.c`: it prints the reason and calls `exit(101)`. It is reached from the checks that the compiler writes into the program (`assert`, an index, arithmetic that overflows, a handle of an arena), from the runtime, and from the C of `std`. No destructor runs, in the failed function or in any other. A server with a thousand connections loses all of them for one bad request.

Three things in the language help.

- **The compiler knows what is held.** `own.rs` decides at every point of a function which values are held, and drops each exactly once on every path, with no flag at run time. What has to be released when a call fails is the same question, asked at one more point.
- **A task shares little.** Its state is its own or only read. What it shares with others and changes is in a `sync.Mutex`, an `Atomic`, or a `Channel` (`25-concurrency-threads.md`, section 2).
- **A borrow is a call argument.** Nothing that a failed call borrowed lives on after it.

## 2. What a failure should do

A **boundary** is a call that returns when what it ran has failed. Everything between the failure and the boundary is left by the way out that a `return` takes: each held value is dropped, innermost call first.

```nexus
// What `work` returned, or why it failed.
pub fn attempt<S, R>(state: &S, work: fn(&S) -> R) -> Result<R, Failure>
```

Every task has a boundary around it, and `task.attempt` makes one inside a task. `std/net/http` puts one around each call of a handler and answers 500. Outside every boundary, as in `main`, a failure ends the program as it does today.

A `Failure` is the text that `nxrt_panic` prints today, with the file and the line.

These still end the program, because no boundary can be trusted after them:

- out of memory, a string or a list that would be longer than 2147483647, a stack that overflows, and a system that gives no random bytes (`std/crypto/rand.c` calls `abort`);
- a failure inside a `Drop`, on the way out of another failure or not (stage 3 widened this: a value is never left half destroyed);
- a failure in NEXUS code that C called back, since the C in between cannot be left this way;
- a failure in `main`, outside `attempt`.

Ending a task from outside is not part of this (section 11 of the plan, answered 2026-12-27). So the limit on the time of a handler is what `task.stop_after` gives: every wait ends, and a handler that computes without waiting has to ask `task.stopped()`.

## 3. What has to change in `std`

A destructor runs on the way out. A statement after a call does not. So every place of `std` that calls a function of the program and then has something to do has to do it in a `Drop`.

| Place | What is after the call today | What a failure would leave |
|---|---|---|
| `sync.with`, `when`, `when_within` | the lock is let go | a mutex that stays locked |
| `net.serve`, `hand` | the count of connections | a connection counted for ever |
| `net.serve_turns`, `take_turn` | the count of busy threads | the same |
| `task`, `enter` | the task is taken off its group | a group that waits for ever |

The list is from reading `std/sync.nx`, `std/net.nx`, and `std/task.nx`. Making it complete, the packages and the functions of the runtime that call back into NEXUS included, is part of stage 3.

Three functions would be wrong, and not only leak:

- `task.join` waits for a result. A task that failed gives none, so the wait has no end.
- `task.map` leaves out a place that no call filled, so a failed call gives a **shorter list** with no error.
- `task.each` returns as if every element had been worked on.

Proposed: each of the three fails in the caller, after every call it started has ended. `join` could have returned a `Result` instead; the owner chose not to change its signature (section 7).

A group keeps the first failure of its tasks, and `task.failed(&group)` gives it. Each failure that goes on without ending the program also writes a line with its reason to stderr, `task failed:`, `turn failed:`, `handler failed:`, or `supervised task failed:`, so that one that nobody asks about is still seen (added when stages 5 and 6 were built). M10 added two: `socket failed:`, for a function of a WebSocket, which closes that socket, and `room failed:`, for a member of a room, which is taken out (`30-websocket-pubsub.md`). A supervisor is NEXUS code on that: it starts the task again, at most `n` times within a time.

A channel is left as it is. A receiver waits until the channel is closed or it is asked to stop, whether its sender failed or forgot.

## 4. A mutex that was held

A failure inside `sync.with` leaves a value that may be half changed. The mutex is marked, and the next `with`, `when`, or `when_within` fails in turn, naming the first failure. To go on, the owner of the program calls a function that is given the value to repair, and the mark goes. The mark does not stop a `Drop`: that of a value inside a marked mutex runs when the mutex ends, and sees the value as the failed call left it.

The other choice is to say nothing and hand out the value. It keeps a server answering, and it hands a half-changed cache or account to the next request, which nobody is told of. Not proposed.

## 5. How the code can do it

| Way | On the path with no failure | What it costs to build |
|---|---|---|
| **Unwinding by tables.** A call that can fail becomes `invoke`, with a landing block that drops what is held. It is what Rust does | no instructions added; fewer chances for the optimizer, and a larger binary | the landing blocks from `own.rs`; a way to end the unwinding at the boundary; unwind tables for the C that is in between |
| **A flag that every call checks.** A failed function returns, and each caller looks | a test after every call that can fail | the same drop lists, as ordinary blocks; nothing of the platform |
| **A jump to the boundary**, with a list kept at run time of what to release | work for every value that owns something | a second account, at run time, of what `own.rs` knows |
| **A process for each request** | none | no memory shared between requests, which the server and its pool are built on |

Proposed: unwinding by tables, if a prototype bears it out. The open points are how the unwinding ends at the boundary (a personality routine of our own, or a forced unwind with the one that C uses for `__attribute__((cleanup))`), and that it works the same from the textual LLVM IR on macOS and Linux. The third way is out. The fourth does not meet the plan.

## 6. Stages, each checked before the next

| Stage | What | Checked by |
|---|---|---|
| 1 | A prototype by hand of the first two ways, on the six programs of `benchmarks/` and the HTTP server | the numbers, against section 8 |
| 2 | `own.rs` gives for every call that can fail what is held there | tests on NIR: each held value once, moved values never |
| 3 | The code generator and the runtime; `task.attempt`; the guards of section 3 | programs that fail at each kind of check, under the address sanitizer with the leak check |
| 4 | The mark on a mutex | a failure inside `with`, then a second user, under the thread sanitizer |
| 5 | Groups, `join`, `map`, `each` | tests in which the failing call is the first, the last, and one of many |
| 6 | 500 from `std/net/http` | the "done when" of the plan: 10,000 failing requests leave no memory and no lock, and the requests beside them are answered |
| 7 | Supervisors | a task that fails more often than its limit |
| 8 | A review that tries to make a program leak, hang, or see a half-changed value | what it finds is written here |

## 7. Decided by the owner (2026-12-27)

1. A mutex held by a failed task is marked, and the next user fails, until the value is repaired (section 4).
2. `task.join` of a failed task fails the caller; its signature stays.

## 8. Kill criterion

The way chosen in stage 1 is given up if, on macOS or Linux, it makes any of the six programs or the HTTP server slower by more than 5% and by more than the difference between two runs. If both of the first two ways do, M8 goes back to the owner with what was measured: isolation is then bought with speed, or a supervisor restarts the whole process and that is what NEXUS offers.

## 9. Stage 1: unwinding by tables is taken

Measured 2026-12-27 with a throwaway rewrite of the LLVM IR of NEXUS functions, in a copy of the repository. **Unwinding:** a call that can fail became `invoke`, with a landing block that hands each owning slot of the function to an opaque C function. **Flag:** a thread-local flag is read after each call of a NEXUS function. The six programs, a seventh that is mostly calls, and the HTTP server, ten rounds in turns; the change in time against the same compiler without the rewrite, the median over the rounds:

| Program | Unwinding, macOS | Unwinding, Linux | Flag, macOS | Flag, Linux |
|---|---:|---:|---:|---:|
| parse | +2.5% | +1.6% | +1.9% | +0.1% |
| sort | +0.5% | +0.1% | +0.7% | +0.5% |
| hashmap | -0.4% | -2.7% | +14.2% | +4.8% |
| alloc | +0.5% | -1.9% | +0.1% | +0.2% |
| graph | -0.3% | -0.8% | -1.1% | -1.7% |
| churn | -0.4% | +1.5% | +0.5% | -1.5% |
| calls | +2.0% | +0.5% | +14.6% | +12.3% |
| HTTP server | +0.9% | +0.6% | +1.0% | +1.0% |

macOS is Apple Silicon, Linux is arm64 in Docker. Runs of the same build differ by 2 to 24%, and one run of `parse` on Linux by 64%, so the small numbers say "no difference seen" and not a size. Unwinding is inside section 8; the flag is not. A flag that is returned in a register could cost less than one in thread-local storage; it was not measured, since the other way passes.

**How the unwinding ends at a boundary** (the open point of section 5) was shown to work: the failure starts a forced unwind (`_Unwind_ForcedUnwind`), the landing blocks use the personality routine of C (`__gcc_personality_v0`), and the function that stops the unwind jumps back to the frame of the boundary. A program that failed three calls deep 10,000 times in a row came back each time, ran 40,000 cleanups, four for each failure, and went on, on macOS and on Linux, both arm64.

What the prototype does not show: the landing blocks release nothing, so no leak check says anything yet; they name every owning slot and not what `own.rs` knows to be held; functions of the runtime that call back into NEXUS were not rewritten; the sanitizers were not run; x86-64 was not tried. The server came out 3% smaller with unwinding and 6% larger with the flag.

## 10. Stage 2: what is held is written down

Done 2026-12-27. After it has placed the drops, `own.rs` records for every statement what is held while its operands are worked out (an index, a handle, or arithmetic can fail there), and what is held while what it calls runs (a value moved into the call is the callee's). The sets are in `Cleanups` of `nir.rs`, in the order they are dropped. Sets with the same end share it: a set is one value and the set that follows it, so that stage 3 can make one landing block for each and jump from one to the next.

A value that a part was taken or dropped out of is left out of the sets until it is whole again or gone, so that no part is dropped twice.

Checked by tests on NIR in `own.rs`; by `verify.rs`, on every program that is compiled, which refuses a set that names a value twice or a thing with nothing to drop; and on every test file and example of the repository, where no function may still hold anything at a `return`. Compiling `examples/service` takes 213 ms instead of 207 without the `clang` step. A function with 10,000 values that own memory takes 2.1 s instead of 0.17, since each statement is compared with each value.

Left for stage 3, and closed there by ending the program on a failure inside a `Drop`:

- An assignment destroys the old value and then stores the new one. If the `Drop` of the old one fails while the value around it belongs to a caller, through `&mut`, the caller would destroy it a second time. Storing first and destroying after closes this.
- The functions that destroy a list, an arena or a struct must go on with the rest when one `Drop` fails, or what is left leaks.
- `arena_add` to a full arena (2^30 values) loses the value that it was given; it should end the program, as out of memory does.

## 11. Stage 3: a failure returns to `task.attempt`

Done 2026-12-27.

- A call that has something to drop on the way out is an `invoke`, with a landing block for each set of stage 2. A call with nothing held stays a call, and a function with none of them is as it was.
- `nxrt_panic` inside a boundary starts a forced unwind that stops there (`nxrt_attempt` in `runtime.c`). Outside every boundary it prints and exits with 101, as before. The reason is the text that was printed, without `panic: `.
- A failure inside a `Drop` of the program, or in a function that C called, ends the program: the call of each is wrapped in a landing block that does. Out of memory and a full arena end it too.
- `task.attempt` is NEXUS on a built-in that only `std` can call. `sync.with`, `when`, and `when_within` let go of the lock with a `Drop`.

Checked by four programs in `tests/run`, with the leak check: each kind of check, boundaries inside boundaries, a lock, 1,000 failures in a row, failures while tasks run (the way out waits for them), and the three cases that end the program. The tests pass on macOS arm64 and Linux arm64, under the address sanitizer and under the thread sanitizer on both, and the four programs give the same output built for x86-64 Linux and run in an emulator. CI runs x86-64 natively when this is pushed.

Not guarded yet, and reached only above any boundary a program can set: the counts of `net.serve` and `net.serve_turns`, and the count of a group. They get theirs with the boundary of a task (stage 5, section 13).

**The cost, measured on the compiler itself** (section 8), against the compiler before stage 2, ten rounds in turns, the median change in time. `mutex` is 20 million calls of `sync.with`, which now goes through a guard with a `Drop`.

| Program | macOS | Linux |
|---|---:|---:|
| parse | -0.5% | +0.3% |
| sort | +0.2% | +0.3% |
| hashmap | -0.9% | -3.4% |
| alloc | +0.8% | -1.0% |
| graph | -1.5% | -0.8% |
| churn | +1.0% | +3.5% |
| mutex | +1.4% | -12.3% |
| HTTP server | -0.5% | +0.6% |

Runs of the same build differ by 4 to 18%. None is beyond section 8. The HTTP server is 5% larger on macOS and 2% on Linux.

## 12. Stage 4: the mark on a mutex

Done 2026-12-27.

- A failure while `work` runs marks the mutex with its reason, the first one only. The guard of `with`, `when`, and `when_within` does it, while it still holds the lock. A failure in `ready`, which only reads the value, marks nothing.
- A marked mutex refuses `with`, `when`, `when_within`, and `into_value`. A thread that waited in `when` is woken by the release, looks at the mark before it looks at the value, and fails.
- `sync.repair(&mutex, argument, work)` is the function of section 4. It calls `work` only on a marked mutex and gives `Option.None` otherwise, so it can be called whenever the program likes. A `work` that fails in it leaves the mark and the first reason.
- A reason from the C of `std` no longer ends in `(line 0)`.

Checked by `tests/run/failure_marks_mutex.nx`, with the leak check, the address sanitizer, and the thread sanitizer on macOS and Linux, and 50 runs in a row under the thread sanitizer, with a thread waiting in `when` while another fails. The case where a function asks for a mutex that it holds is in it, which also unwinds through a frame of C.

Against the commit before, ten rounds in turns: the six programs and the HTTP server differ by at most 2.2%, and 20 million calls of `sync.with` take 2.8% longer on macOS and 3.6% on Linux. The first version, which looked at the mark in a call of its own, took 12% longer on macOS.

The mutexes that `std` keeps for itself are marked the same way. A failure there would be a defect of `std`, and nothing repairs it.

## 13. Stage 5: a task that fails ends alone

Done 2026-12-27.

- Every task runs inside a boundary, the same as that of `task.attempt`. Its group counts it off as for one that returned.
- The group keeps the first failure, and `task.failed(&group)` gives it. Each failure of a task also writes the line of section 3 to stderr: a group that nobody asks would otherwise lose a failure without a word, where until now the whole program ended with one.
- `join` of a failed task fails the caller with the reason of the task.
- `map` and `each` fail in the caller after every call that was started has ended. Once a call has failed, no thread takes another value, as none does on one thread. A borrowed list of `each` is not the caller's again before that.
- `net.serve` and a turn of `net.serve_turns` on a thread of its own close the connection of a failed call, take it off the count of open connections and the thread off the count of busy ones, and go on.

Not covered, then: a turn on `On.Loop` (closed in section 14). A wait that counts on a task that failed, a receive on a channel or a `when`, waits on (section 3).

Checked by three programs in `tests/run`, with the leak check: a failing task and its group, `join`, and a task that joins one; `map` and `each` with the first, the last, and one of many values failing, on one thread and on four, and with the failure on other threads than the caller's; and both servers with a connection that fails.

**The cost**, against the commit before, ten rounds in turns, the median change in time. `tasks` is 100,000 times `spawn` and `join`, `maps` is 2,000 times `map` of 1,000 values on 4 threads, and `new` has a connection for every request.

| Program | macOS | Linux |
|---|---:|---:|
| parse | +0.8% | -1.2% |
| sort | -0.3% | +0.2% |
| hashmap | +0.6% | +0.2% |
| alloc | +1.3% | +0.3% |
| graph | -0.4% | -0.7% |
| churn | +0.2% | -0.2% |
| mutex | -0.5% | +0.3% |
| tasks | +0.9% | +1.3% |
| maps | +2.2% | +1.3% |
| HTTP server | +0.2% | +0.5% |
| HTTP server, new | -0.4% | -1.2% |

None is beyond section 8. The first version looked, before it took each value, whether a call had failed, and `maps` was 9% slower on macOS. Now the call that fails takes the values that are left out of the pile, and the other threads find it empty.

Also checked: the tests pass on macOS arm64 and Linux arm64. Under the address and the thread sanitizer there is no report on macOS, and none from the thread sanitizer on Linux; the undefined-behaviour sanitizer on Linux reports the same five programs as before this stage.

## 14. Stage 6: 500 from the HTTP server, and what stage 5 left

Done 2026-12-27.

- `std/net/http` calls the handler inside a boundary. A handler that fails is answered with 500, without the reason, which goes to stderr. The connection goes on to the next request, since the request had been read whole.
- A turn of `net.serve_turns` on `On.Loop`, and the `fresh` that it calls for a new connection, run inside a boundary as well. One that fails closes its connection, and the thread that serves goes on.
- Both need to call a function that changes what it is given, which `task.attempt` does not allow. A second built-in, `catch_call_with`, does it, and only `std` can call it: what was changed is thrown away with the connection or the request.
- `net.serve` counted the threads that were running against `most`, so a connection that came just after one was closed could be refused while the thread of the old one was on its way out. It now counts connections that are not closed, and takes one off before the other side can see it closed. While `most` calls of the handler run although fewer connections are open, the next one waits, so there are never more than `most` threads.

Checked by `tests/run/failure_in_handler.nx`: 10,000 requests that fail, on four connections, with 400 that do not among them, `HEAD`, a `POST` with a body, and a mutex held by a failing handler, with the leak check. `tests/run/failure_in_connection.nx` has a turn on the loop that fails, a `fresh` that fails, the connection past the most, and 20 connections each made while the call of the one before goes on: the library before this served 1 of the 20.

Not done, although the plan names it under M8: a limit on the time of a handler. `task.stop_after` sets one on a group (section 2), and the server makes no group for a request, so nothing sets it for a handler. (Built the same day in another way, section 16.)

**The cost**, measured as in section 13 against the commit of stage 5:

| Program | macOS | Linux |
|---|---:|---:|
| parse | +1.5% | -1.6% |
| sort | +0.1% | +0.7% |
| hashmap | +1.2% | +0.4% |
| alloc | +1.2% | +1.2% |
| graph | -0.4% | -1.3% |
| churn | +1.0% | +0.9% |
| mutex | -0.9% | +1.7% |
| tasks | -1.3% | +1.5% |
| maps | +0.0% | +1.2% |
| HTTP server | +0.0% | -1.2% |
| HTTP server, new | -1.5% | +3.0% |

None is beyond section 8. Runs of the same build differ by 3 to 22% on macOS and by 8 to 150% on Linux, where other work shared the machine. The HTTP server is 7% larger on macOS and 1% on Linux.

The tests pass on macOS arm64 and Linux arm64, with the reports of the sanitizers as in section 13.

## 15. Stage 7: a task that is run again

Done 2026-12-27.

- `task.supervise(&group, work, most, within)` is `start` for work that is run again when it fails: on the same thread, from its beginning and the same state, until a run returns. What a failed run held, the groups of its own tasks included, has ended before the next begins.
- It is given up after more than `most` failures within `within` nanoseconds, or at all when `within` is 0 or less, and when the group was asked to stop. The task then fails as one of `start` does, and the group keeps the last reason. A failure that another run follows is written to stderr and not kept.
- It is NEXUS in `std/task` on the boundary of `task.attempt`, as section 3 asked, with no change to the compiler or the runtime.

Two choices that section 3 did not make. A task that is given up does not stop the others of its group: a program that wants that asks `task.failed` while they run and calls `task.stop`, which the guide says and the test does. And there is no wait before another run: the limit is what ends a task that fails at once.

Not built: starting several tasks again together when one of them fails, and a supervisor of supervisors other than by calling `supervise` on a group inside a supervised task.

Checked by `tests/run/failure_supervised.nx`, with the leak check: work that succeeds at its fourth run, work that never does, a limit of none, failures spread out beyond the time the limit looks back, a stop, a mutex that the failed run held, and a group that stops its other tasks when one is given up. It ran 30 times each as built, under the address sanitizer, and under the thread sanitizer on macOS, with the same output every time.

**The cost**, measured as in section 13 against the commit of stage 6, the server and the programs compiled by the same compiler with the two libraries: the largest change is +1.2% on macOS and +0.9% on Linux, and no path that was there before has changed. The tests pass on macOS arm64 and Linux arm64. The sanitizers report nothing on macOS and, on Linux, only the five programs of section 13.

## 16. A limit on the time of a handler

Done 2026-12-27. `middleware.time_limit(next, most)` of `std/net/http/middleware` limits one call. Section 2 does not let a task be ended from outside, so this does not end a handler: it makes the waits of the handler give up.

- The runtime keeps for each thread the time at which the waits of the call it runs give up. Every wait that looks for a request to stop looks at it too (`25-concurrency-threads.md`, section 6), and a group made under it takes it as its own, so tasks that the handler starts see it.
- The middleware sets the time in a value whose `Drop` puts back the one before, so it is taken away when the handler returns and when it fails, and of two limits the one that ends first holds.
- The server sends what the handler answers. It does not answer 503 in its place: the handler may have changed something, and a client told otherwise would ask again.

What it does not reach: a handler that computes without asking `task.stopped()`, `sync.when` (reached since M9, `29-waiting-connections.md`, section 14) and `task.join`, and C that waits on its own, as SQLite does for a lock. After the limit every wait of the handler gives up, those of its cleaning up too.

Checked by `tests/run/handler_time_limit.nx`, with the leak check: a sleep, a channel, a read of a connection, a task started by the handler, a handler that fails under a limit, two limits in both orders, no limit, and requests after each on the same connection that are not limited. The test fails with the limit taken out. It ran 10 times each under the address and the thread sanitizer on macOS with no report, and in the suite on macOS arm64 and Linux arm64.

## 17. Stage 8: the review

Done 2026-12-27. Two reviewers that had not written the code, each another session of the model that did, tried to make a program leak, hang, or see a half-changed value. Nobody outside the project has reviewed it.

**What held.** A copy of the compiler that can fail before every statement of NIR was run over the programs of `tests/run` and over tests of `std`, with 21,032 failures under the leak check and 12,929 under the address sanitizer: no leak and no report. The reviewer found no leak, double release, or use after free in the code generator, the runtime, `std/task`, or `std/sync`.

**What was found, and fixed.** All but the last two were cases that section 3 did not list: a function that calls the program's code, or sends something, and has work left to do after it.

| Found | What a program saw | Fix |
|---|---|---|
| a `row` of `sql.each` that failed left its statement open | SQLite locked against every other writer, also after the pool had ended | `each` ends the statement before the failure goes on; a pool closes what its last user left open |
| work of `sql.transaction` that failed was not undone | a connection kept in a mutex and repaired wrote everything after into a transaction that was never committed | `transaction` rolls back before the failure goes on |
| a failure between a Redis command and its answer (an overflow in `pop_front_wait` with a very long wait) | the next user of the pool got the answer to that command | a connection that owes an answer is not put back; the overflow is gone |
| a failure while a pool opened a connection | the place in the pool was lost | the place is given back by a `Drop`, in the Redis, MySQL, and PostgreSQL pools |
| a call that failed while it owned tasks that waited for it | the group waited for ever and the reason was never printed; a few such requests stopped the HTTP server | a group that ends because of a failure asks its tasks to stop |
| the 500 of a failed handler did not pass the middleware | no line in the access log, and none of the headers | the router has a boundary of its own around each route |
| `catch_call_with` in `sql.transaction` made a name of more than 200 characters | a program with a package of a long path did not compile | the limit that stops instantiation without end is 2,000 characters |

**What is written down and not changed.**

- A `Drop` inside a marked mutex sees the value half changed (section 4).
- A task that waits with `sync.when` does not hear that its group asks it to stop, so a call that fails while it owns one still waits for ever. `receive`, `send`, and `when_within` hear it. (Closed by M9, `29-waiting-connections.md`, section 14: `when` hears it too.)
- A value behind a `Shared` is ended after the `Drop` of the value that holds it has returned (the runtime releases one inside another by a queue, so that a long chain does not run out of stack). A `Drop` that waits for what such a value would do waits for ever. This is not about failures.

**What was left, and was done on 2026-12-28.** The fault injection had run on macOS only, and without the tests that need a network. It was done again on Linux arm64 (Debian 13, OpenSSL 3.5, in Docker), with those tests: the HTTP, HTTPS, WebSocket, and stream servers and clients, the drivers against servers that the tests play, and the drivers over TLS against a real Redis, PostgreSQL, and MySQL. Each place a run reaches failed at its first, its middle, and its last pass, one failure in each process.

| Run | Failures |
|---|---|
| `tests/run`, `tests/modules`, and the tests of `std` and `packages`, under the address sanitizer with its leak check | 298,124 |
| the Redis, PostgreSQL, and MySQL tests against real servers, under the same | 36,586 |
| the AWS clients against a stand-in for AWS, one place in 15, under the same | 1,412 |
| the network, driver, and package tests and the programs named `failure_` and `handler_`, with the runtime's own leak check and a count of the open file descriptors | 153,305 |
| the Redis, MySQL, TLS, and key tests again, with the fixes below | 20,748 |

About four in five of these fail at a statement that cannot fail in a program, such as a move. At a statement that can fail by itself they showed two faults, both in the table below: the end of the program inside OpenSSL, and the descriptor that `net.serve_turns` left open. All other reports are at places where a program has no failure, unless it is out of memory:

- between a call in C that returns a handle and the struct with a `Drop` that takes it, where there are only moves, the test for null, and an `assert` that holds. `tls.client`, `tls.server`, the keys of `pkey`, `task.group`, `sync.mutex`, `sync.atomic`, `os.env`, the other descriptors of `std/net`, and the pool of `packages/sqlite` are built like this. A check, a call of the program's code, or anything else that can fail must not be added there;
- between the release of an old value and the store of the new one, which is one assignment, and whose index was checked before the release;
- in `tests/run/ffi_memory.nx`, `ffi_header.nx`, and `tests/modules/ffi_c_structs`, which hold memory of C by hand.

Runs that did not end, looked at by the function that failed and, for one of each kind, in a debugger, were of three kinds: a task or a handler failed that another waits for without a limit (section 3); the failure was put between the count of a new task and its start, or between `accept` and the boundary of the connection; or it was put inside the code of `std/task` that hands the failure on. The last two have no statement that can fail by itself.

`std/crypto/tls.nx` and `pkey.nx` were read as a whole. No failure is possible while one of their handles is a bare `Ptr`, and they were not changed.

**What this found, and fixed.**

| Found | What a program saw | Fix |
|---|---|---|
| a failure that ends the program while tasks are inside OpenSSL | OpenSSL cleaned up at `exit` while the tasks still used it: on Linux the program ended by signal 11 and not with 101, in 66 of 100 runs with 8 tasks that make keys and in 97 of 100 with 32 | OpenSSL is told not to clean up at the end (`tls.c`, `pkey.c`): 0 of 100 and 0 of 100 |
| a call that failed between a Redis command and its answer, on a connection that the program keeps in a mutex and repairs | the next command took the answer to the one before | a connection that owes an answer refuses the next command, and is broken |
| a call that failed between MySQL's request to prepare a statement and its answer | the connection went back to the pool with an answer on its way | it is not given back until that answer is read |
| a root certificate that OpenSSL refused, which happens only without memory | the certificate was released twice | it is released once |
| `net.serve_turns` in a program with one file descriptor left, on Linux | it failed, as it must, and left the set of sockets that it watches open | the set has its owner before the waker is made (`net.nx`) |

**The tests.** Each fix but that of the limit of instantiation, that of the root certificate, and that of `net.serve_turns` has a test that fails without it: `tests/run/failure_owner_of_tasks.nx`, `failure_through_middleware.nx`, `failure_beside_openssl.nx` (it fails on Linux, and not on macOS, where all of 60 runs ended with 101 before the fix too), and tests in `packages/sqlite/lib_test.nx`, `packages/postgres/lib_test.nx`, `std/database/redis_test.nx`, and `std/database/mysql_test.nx`. No failure is known that a program can cause between a command and its answer, so the tests of the drivers make one: `std/database/link_test.c` puts a layer on the socket of the client, as TLS does, whose first read fails as a call in NEXUS does.

**Not covered.** The fault injection has not run on Linux x86-64. A failure inside a `Drop` or in a call from C ends the program and was not injected, nor were two failures in one run, nor a failure inside C code. Of the places in the AWS clients one in 15 was tried. The real servers and AWS were not part of the run that counts file descriptors. The end of a program still runs what a C library registered for `exit` while tasks run: that is closed for OpenSSL only, and a library that a program brings itself can crash there.

**What the fixes cost (section 8).** The first fix of `sql.each` set a boundary around each row, and 20,000,000 rows read from SQLite in memory took 0.96 s where they had taken 0.51 s. With the list that each row allocated taken out of the loop it was 0.59 s against 0.48 s. `each` now sets one boundary around all the rows, through a built-in that only `std` can call, `catch_call_both`, which takes two things to change, the connection and the caller's state: 0.48 s against 0.48 s (medians of 20 runs on macOS). The six programs compile to the same code as before, but for the path of the file. The HTTP server with kept connections, which now has a boundary around each route, answered 0.4% more requests a second on macOS, within the 1% between two runs; this was not measured on Linux.

---

# 27 — A cognitive standard on NEXUS (NCI)

**Status:** a proposal, written 2026-12-27 at the request of the project owner. Nothing in it is built in this repository. The code blocks pass `nexus check`. The measurements come from small probe programs that are not kept in the repository. The starting point is the owner's specification "NEXUS Cognitive Intelligence, version 1.0", which is not in this repository either. `28-teacher-system.md` is the second half: what tunes a learner.

## 1. The question

Can the architecture of the specification become a standard that NEXUS programs use?

Yes, as a standard of **data shapes, traits, and tests**: what an observation is, what a world and a learner must offer, and what an implementation must pass. A program written against them can change its learner or its world without being rewritten.

A standard cannot promise the intelligence. The specification says itself that nothing shows that these parts together give general intelligence. What can be promised is that each part is measured against a simple alternative.

## 2. Where it lives

Proposed: a package `packages/nci` with its own version, not a part of `std`.

- `std` ships with the compiler and takes its version (`24-production-plan.md`, section 4).
- `11-standard-library.md` keeps fast-moving things in separate packages. These traits will change as the first experiments run.

Two general pieces that NCI needs do belong in `std`, because any program can use them:

| Module | Holds | Why it is needed |
|---|---|---|
| `std/math` | `sqrt`, `exp`, `log`, `pow`, `sin`, `cos` over the C library | there is no math module; each program declares `extern` and writes `unsafe` itself |
| `std/math/random` | a generator that gives the same numbers for the same seed | lessons and exams must repeat; `std/crypto/rand` cannot be seeded |

A trait of `nci` moves to `std` when two implementations that do not share code pass its tests, and it has not changed over two releases of the package.

## 3. From nine engines to a first version

The specification has nine engines and a directory for each. A directory with one implementation behind an interface nobody else uses is only a layer to read through. Proposed: three traits (`World`, `Learner`, `Teacher`), plain functions for the rest, and a new trait when a second implementation exists.

| Engine of the specification | First version | Built from | Left out |
|---|---|---|---|
| Perception | an observation is a list of numbers given by the world | — | images, sound, video, text |
| Knowledge | facts in an arena, linked by handles | arenas (`examples/graph.nx`) | a graph database |
| World model | `Learner.guess`: the next observation for an action | — | latent states |
| Reasoning | rules applied to the facts until nothing new follows | — | first-order logic, SAT and SMT, Bayesian inference |
| Memory | section 6 | `packages/sqlite` | a vector index |
| Planning | try actions on `guess`, keep the best sequence within a limit | — | MCTS, hierarchical plans |
| Learning | `Learner.learn`, and the teacher of document 28 | — | neural networks, meta-learning |
| Action | `World.step` | — | tools of the real system |
| Cognitive core | one loop in a function | — | a scheduler, a message bus |

## 4. The data shapes

Two shapes were considered.

| Shape | For | Against |
|---|---|---|
| Each engine is a trait, and they talk over a message bus | close to the drawing of the specification | every message is one enum that all engines must know; state is copied between them; traits have static dispatch only, so the bus cannot hold engines of unknown types |
| Data types, three traits, and plain functions that call them | each piece of state has one owner; the compiler checks who may change it | adding a part means changing a function |

Proposed: the second.

```nexus
pub struct Lesson { level: i32, seed: i64 }

pub struct Step { seen: List<f64>, action: i32, next: List<f64>, reward: f64, done: bool }

// What the teacher may change in the way a learner learns.
pub struct Knobs { rate: f64, explore: f64 }

// The result of one exam lesson.
pub struct Report { level: i32, error: f64, baseline: f64, reward: f64 }

pub trait World {
    fn reset(self: &mut Self, lesson: &Lesson)
    fn observe(self: &Self) -> List<f64>
    fn actions(self: &Self) -> i32
    fn step(self: &mut Self, action: i32) -> Step
}

pub trait Learner {
    fn guess(self: &Self, seen: &List<f64>, action: i32) -> List<f64>
    fn choose(self: &Self, seen: &List<f64>, actions: i32, draw: i64) -> i32
    fn learn(self: &mut Self, step: &Step)
    fn tune(self: &mut Self, knobs: &Knobs)
    fn save(self: &Self) -> String
    fn restore(self: &mut Self, saved: &String) -> bool
}
```

Three points of this shape are deliberate.

- `guess` and `choose` take `&Self`. An examiner that holds a `&` borrow of a learner cannot call `learn`: the compiler refuses it. This was tried. It does not stop a learner that changes itself through `unsafe`, a `Shared`, or a mutex.
- Chance is passed in (`draw`), so a run can be repeated.
- A learner saves and restores itself. `clone` is refused for a value that holds a struct with a `Drop`, which a learner with its weights in C memory would be.

## 5. What the language limits today

| Limit | What follows | Way through |
|---|---|---|
| The number types are `i32`, `i64`, `f64` | no `f32` tensors in NEXUS values | keep them in C memory, read with `ptr_read_f32` |
| Traits have static dispatch, no types of their own, no type parameters | the learner is chosen when the program is compiled; an observation is always `List<f64>` and an action an `i32` | an `enum` of learners; continuous actions wait |
| No closures, no loading of code | a lesson cannot carry a function | `bind`, or a number that the world reads |
| No struct filled from JSON by field names | `save` and `restore` are written by hand | write them per learner |
| No GPU (`09-gpu-and-simd.md`) | no training of large networks | call a library, or train outside and bring the weights |

On numbers, measured on an Apple M4 Max with Apple clang 21, five runs of each, multiplying two 1024 by 1024 matrices of `f64`:

| Program | Work in one run | Time of one run |
|---|---|---|
| A triple loop in NEXUS | one product | 0.13 to 0.14 s |
| The same loop in C, `clang -O2` | one product | 0.12 to 0.13 s |
| `cblas_dgemm` of Apple Accelerate, from C, about three cores | 200 products | 0.51 to 0.52 s, about 2.6 ms each |

NEXUS and C show no measurable difference: the ranges meet, both binaries use vector instructions on two numbers at once, and one core limits them. Accelerate is more than ten times faster per product. A NEXUS program calls it with `extern "framework:Accelerate"`, which was tried. So: write the logic in NEXUS, and give matrix work to a BLAS library. On Linux that would be OpenBLAS or another; it was not tried.

## 6. Memory

| Kind | Holds | Stored as |
|---|---|---|
| Working | the lesson or task at hand | ordinary values, gone at its end |
| Episodic | each `Step` that happened, in order | a table in SQLite, appended to |
| Semantic | facts and rules found, each with where it came from, when, and how sure | an arena while running, SQLite between runs |
| Procedural | sequences of actions that reached a goal | SQLite |

Two facts that disagree are both kept, each with its source. A rule is that sure as its share of right guesses on steps it has not been made from. Old episodes are removed by age, but not those kept for review by the teacher. These are choices to test, not findings.

## 7. Safety

In the first version a learner gets numbers and gives back an action number. Only the world acts, and the first worlds are simulations in the same process.

This is a property of the design and not a sandbox. NEXUS code can declare any C function and call it in `unsafe`. A learner from someone else is run in a process of its own with the limits of the operating system, which is not designed here. An action on a real system needs a list of what is allowed and a person's approval for what cannot be undone. The learner has no operation that changes its goal or its source.

## 8. Evaluation

Every claim is compared with these on the same exam lessons:

1. "nothing changes": the next observation is the last one;
2. a table of the steps already seen;
3. a linear model.

An implementation passes a world when it beats all three on seeds it never learned from, and on a level it was never taught. A language model as an agent can be added as a fourth comparison later.

## 9. Stages

Each ends with something that runs, and each is removed by deleting what it added.

| Stage | Builds | Passes when |
|---|---|---|
| N0 | `std/math`, `std/math/random` | values match the C library; one seed gives one sequence on macOS and Linux |
| N1 | `packages/nci`: the types and traits; a 2D world with motion, collision, gravity; the three comparisons | the same program and seed give the same reports twice |
| N2 | the teacher of document 28 | a learner that is made to blow up is returned to its last good state |
| N3 | memory in SQLite, facts and rules | a rule found in one run is used in the next |
| N4 | planning on `guess` | goals reached more often than by random actions, on unseen seeds |
| N5 | unseen worlds (the alpha test of the specification: three kinds of object in a place not seen) | the comparisons of section 8 are beaten without learning the exam by heart |

## 10. Order against the plan, and open questions

This work is not in `24-production-plan.md`. When this was written, M8 was part built. Today M6 and M8 to M11 are built, M12 in part, and M7 is not started. Proposed: N0 to N2 next, which are small beside M11 and give the language a user that does numeric work.

1. Is the order above accepted, or does NCI come before or after the whole plan?
2. Is the first learner to stay small and written in NEXUS (proposed), or is a neural network trained outside needed from the start?
3. Is `packages/nci` here, or a repository of its own? Proposed: here until N2 passes.
4. The website publishes every document in `docs/`, this one included, at its next deploy. Is that wanted?

---

# 28 — A teacher that tunes a learner

**Status:** a proposal, written 2026-12-27 at the request of the project owner, who asked for a way to tune an AI "like a teacher". Nothing in it is built in this repository. The code passes `nexus check`, and a version of it with a small world and learner ran; section 6 says what happened. It builds on the types and traits of `27-cognitive-standard.md`.

## 1. What a teacher does here

A teacher chooses what is studied next and how fast the learner changes. It does not write into what the learner knows. An examiner, apart from the teacher, asks questions the learner never studied, and what was lost is taken back.

A **subject teacher** is one teacher for one subject: a world that gives its lessons, its own exam, and its own passing mark.

## 2. Who may do what

| Part | Does | May not |
|---|---|---|
| Learner | studies steps, guesses, chooses actions | see exam seeds during study |
| Teacher | picks the lesson and the `Knobs` (rate, exploration), moves the level up | change what the learner knows; write or read the exam |
| Examiner | runs the exam on a `&` borrow of the learner | teach |
| Gate | compares the exams before and after a lesson, restores the saved learner | be skipped by the teacher |
| Gradebook | keeps one record for each lesson: lesson, knobs, reports, kept or not | be rewritten |

The gate is a function and not part of the teacher. A teacher that is wrong, or that is itself learned, cannot then accept a loss.

Seeds below zero belong to the exams, and a lesson with one stops the program. A second set of exams that the gate never sees is kept for the final result: a gate that is asked hundreds of times lets the learner fit its questions.

## 3. One lesson

1. The teacher picks a lesson.
2. The learner is saved.
3. It takes the exam.
4. It studies the lesson.
5. It takes the same exam.
6. If something was lost, it is restored.
7. The teacher hears the result.

```nexus
pub trait Teacher {
    fn next_lesson(self: &mut Self) -> Lesson
    fn knobs(self: &Self) -> Knobs
    fn heard(self: &mut Self, lesson: &Lesson, kept: bool, after: &List<Report>)
}

// The actions of an exam come from the seed, so that two learners are
// asked the same questions.
fn draw(state: &mut i64) -> i64 {
    state = (state *% 6364136223846793005) +% 1442695040888963407
    (state >> 33) & 1073741823
}

// The learner is a `&` borrow here: an exam cannot teach it.
fn examine<W: World, L: Learner>(world: &mut W, learner: &L, exam: &List<Lesson>) -> List<Report> {
    let mut reports: List<Report> = list_new()
    for lesson in &exam {
        let mut error = 0.0
        let mut baseline = 0.0
        let mut dice = lesson.seed
        world.reset(&lesson)
        for t in 0..100 {
            let seen = world.observe()
            let action = (draw(&mut dice) % world.actions() as i64) as i32
            let guess = learner.guess(&seen, action)
            let step = world.step(action)
            for i in 0..list_len(&step.next) {
                error += (step.next[i] - guess[i]) * (step.next[i] - guess[i])
                baseline += (step.next[i] - seen[i]) * (step.next[i] - seen[i])
            }
            if step.done { break }
        }
        // A second run of the same lesson, where the learner chooses.
        let mut reward = 0.0
        world.reset(&lesson)
        for t in 0..100 {
            let seen = world.observe()
            let step = world.step(learner.choose(&seen, world.actions(), draw(&mut dice)))
            reward += step.reward
            if step.done { break }
        }
        reports.list_push(Report { level: lesson.level, error: error, baseline: baseline, reward: reward })
    }
    reports
}

// Whether something was lost. A level that was passed may get 5% worse.
// The level being taught may move, but not blow up. `!(a <= b)` also
// catches an error that is not a number.
fn worse(before: &List<Report>, after: &List<Report>, level: i32) -> bool {
    for i in 0..list_len(before) {
        let room = if before[i].level < level { 1.05 } else { 10.0 }
        if before[i].level <= level && !(after[i].error <= before[i].error * room + 0.000001) {
            return true
        }
    }
    false
}

// One round: keep, teach, examine, and go back if something was lost.
pub fn lesson_round<W: World, L: Learner, T: Teacher>(world: &mut W, learner: &mut L, teacher: &mut T, exam: &List<Lesson>) -> bool {
    let lesson = teacher.next_lesson()
    // Seeds below zero belong to the exams: no lesson may use one.
    assert(lesson.seed >= 0)
    let kept = learner.save()
    let before = examine(world, learner, exam)
    learner.tune(&teacher.knobs())
    let mut dice = lesson.seed
    world.reset(&lesson)
    for t in 0..1000 {
        let seen = world.observe()
        let step = world.step(learner.choose(&seen, world.actions(), draw(&mut dice)))
        learner.learn(&step)
        if step.done { break }
    }
    let after = examine(world, learner, exam)
    let lost = worse(&before, &after, lesson.level)
    if lost { assert(learner.restore(&kept)) }
    teacher.heard(&lesson, !lost, &after)
    !lost
}
```

## 4. Choosing lessons

The first teacher is a ladder:

- levels from easy to hard;
- one lesson in five from an earlier level, so that it is not forgotten;
- the next level when the error of this one is under its passing mark, given as a share of the error of "nothing changes";
- after a refused lesson, a lower rate;
- after several refusals in a row, stop and report that the learner is stuck. Without this the rate falls towards nothing and the run looks busy while it learns nothing.

A second teacher to try, once the ladder works, picks the level where the error fell fastest lately. It is compared with the ladder on the number of lessons to the passing mark. Work to read before it is built: curriculum learning, prioritized level replay, and POET.

## 5. Subjects

| Subject | Lessons vary | The exam asks | Passes when it beats |
|---|---|---|---|
| Motion | speed, push, gravity | the next position and speed | "nothing changes" and the table |
| Collision | number, size, weight of objects | positions after a hit | the linear model |
| Cause and effect | which switch moves which door | the result of an action never tried in that place | a model that only counts what was seen together |
| Planning | where the goal is | the goal reached within a limit of steps | random actions |

Cause and effect needs the difference between watching and doing: the learner must choose the action itself in some lessons, or it can only learn what goes together.

## 6. What the probes showed

Both probes used one world, a block on a line that is pushed left, right, or not at all, with three levels of push strength, and a linear learner. They show that the parts fit in NEXUS and what a gate can do. They say nothing about harder worlds.

**First probe, an earlier shape of the interface, lessons with no end to the line.** The values grow and the learner's steps become too large for them (the cause is inferred).

| | Worst exam error after 30 rounds |
|---|---|
| No gate | 5.6 x 10^28 |
| Gate: refuse 5% worse on any level taught, halve the rate | 0.041 |

**Second probe, the interface above, lessons of 20 steps, 200 rounds.** Here study is stable. Error is given as a share of the error of "nothing changes"; smaller is better.

| Rule | Level 1 | Level 2 | Level 3 |
|---|---:|---:|---:|
| No gate, rate fixed | 0.13 | 0.19 | 0.22 |
| Passed levels held to 5%, the taught one to ten times (the code above); rate halved on refusal | 0.24 | 0.64 | 0.49 |
| Every taught level held to 5%; rate halved on refusal | 1.36 | 6.78 | 2.69 |

The gate is protection with a price. It saved the learner where study blew up. Where study was stable it did harm, mostly through the halved rate, and the strict form left the learner worse than guessing that nothing changes. No rule passed level 1 at a mark of 0.01. In this probe no level was ever passed, so the 5% rule for passed levels has not been exercised.

So the thresholds, and what the rate does after a refusal, are settings to measure for each subject, with "no gate" always run beside them.

## 7. If the learner is a language model

The roles stay: a teacher that picks the data, an exam the model never studied, a gate that compares and keeps the old version, a gradebook. The study step is different. It is fine-tuning by an outside tool or a provider, and `save` and `restore` mean choosing which version is in use. A language model can also be the teacher that writes lessons, as long as the exam is checked by code that it cannot change.

This is not part of the first version. The specification asks for intelligence that does not rest on a language model, and NEXUS has no way to train one.

## 8. What this does not solve

- The exam bounds everything. A skill it does not ask about can be lost without notice.
- The gate keeps what was learned. It does not make a learner able to learn more.
- Two exams a lesson cost more than the lesson in the probes. The exam after one lesson can serve as the exam before the next; the code above does not do that yet.
- The gradebook and the final exam set are described here and not written.

---

# NEXUS — Sending to a Waiting Connection

Status: proposed 2026-12-28, and the three points of section 9 decided by the owner the same day. The four stages of section 7 are built (sections 11 to 14). This is the design of M9 in `24-production-plan.md`.

## 1. What cannot be written today

A connection of `net.serve_turns` gets a turn when bytes come, when there is room to write, or when its time has come. No other task can wake it. A server therefore cannot push a chat message, a price, or the progress of a long job to a client that says nothing. It has two ways around: look on a timer (`Turn.WaitUntil`), which is late by up to the timer and costs a turn for every connection that has nothing to say, or give the connection a thread that waits on a channel (`net.serve`), which is what `serve_turns` is there to avoid.

## 2. What a program writes

A **mailbox** holds what is to be sent on one connection. The connection owns it; any number of tasks hold a **sender** to it.

```nexus
// std/net
pub fn mailbox(most: i32) -> Mailbox                      // at most `most` bytes may wait
pub fn sender(box: &Mailbox) -> Sender
pub fn same(to: &Sender) -> Sender                        // one more, for another task
pub fn post(to: &Sender, message: String) -> bool         // never waits; false: not queued
pub fn post_shared(to: &Sender, message: &Shared<String>) -> bool   // one copy for many
pub fn finish(to: &Sender)                                // no more will come
pub fn attach(conn: &mut Conn, box: Mailbox) -> bool      // false: no loop serves it
pub fn take_mail(conn: &mut Conn) -> List<Shared<String>> // in a turn
pub fn mail_ended(conn: &Conn) -> bool                    // finished, and all of it taken
```

A turn of `serve_turns` attaches a mailbox, gives the sender to whoever is to write (a list of subscribers in a `sync.Mutex`, for one), and from then on calls `take_mail` and writes what it gets. The loop does not write the messages itself: only the turn knows where its own output stands and how its protocol frames a message.

In the HTTP server a handler answers with a response whose body comes later:

```nexus
fn prices(feed: &Feed, request: &mut http.Request) -> http.Response {
    let box = net.mailbox(64 * 1024)
    subscribe(feed, net.sender(&box))
    http.events(box)                 // 200, text/event-stream
}

// in any task
net.post(&subscriber, http.event("price", &string_from("101.5")))
```

`http.events(box)` is `http.streamed(200, "text/event-stream", box)` with what server-sent events need. `http.event(name, data)` gives the text of one event.

## 3. How it works

**Data.** A mailbox is a `Shared<sync.Mutex<Mail>>`: the messages, their bytes, the limit, whether it is closed or finished, whether something has arrived since the last turn began, and the bell of the loop that serves the connection, once it is attached. A bell is a `Shared<sync.Mutex<Bell>>`: the numbers of the connections that have mail, and the descriptor that wakes the loop (`EVFILT_USER` of the loop's `kqueue`; an `eventfd` in its `epoll` set). The bell does not refer back to the server, so nothing holds itself.

**A post** appends the message and, if nothing had arrived yet, rings: it puts the number of the connection on the bell and wakes the loop. Posts that follow before the turn ring nothing. A mailbox that has mail when it is attached rings when the turn that attached it has ended, unless that turn took the mail.

**A task that has the connection may wait for it itself.** Since 2026-12-30 a task whose connection has had mail waits for the socket and for more mail for up to 5 ms after its turn, before the loop has the connection again. A post then wakes that task and rings nothing (`31-light-tasks.md`, section 7.6). With `NEXUS_TASKS=0` it is always the loop that waits.

**A turn** starts by marking the mail as seen, inside the lock, and then runs. After the connection is parked again, the loop or the thread looks once more: if something arrived meanwhile, it rings. Both the append and the mark happen under one lock, so a message is either there when the turn takes the mail or rings after it. A turn that does not take its mail gets no further turn for it until another post, so there is no spinning.

**The ring does not take a connection that waits for its thread.** Such a connection is in the table and is marked `handed`; the turn its thread is about to get takes the mail.

**A connection that waits for room to write** is woken by a ring, cannot write, and waits again. That costs one turn for each burst of posts, and nothing is lost: the turn after the room comes takes the mail.

**The limit.** `post` refuses a message that would put more than `most` bytes in the queue. A turn takes mail only when it has sent what it had, so a connection holds about twice `most` at the most.

**The end.** A mailbox that is dropped, attached or not, is closed: `post` returns false from then on, and a program uses that to drop the subscriber. A connection closes its mailbox when it ends, whatever ended it. A handler that fails after it has given away a sender drops its mailbox on the way out. When the loop ends, the bell is closed, so that a late post does not write to a descriptor number that has another owner.

**A ring that comes late.** The number of a closed connection can be given to a new one while its ring is still on the bell. The new connection then gets one turn with nothing to do.

**What does not change.** A program that attaches nothing gets the turns it gets today. A connection with a TLS layer is written by its turns as now, so no layer is touched from two threads. `net.serve`, with its thread for each connection, keeps using channels; `attach` returns false there.

## 4. An answer in parts

`std/net/http` sends the head of a streamed response with `Transfer-Encoding: chunked`, attaches the mailbox, and sends each message as one chunk. `finish` sends the last chunk, and the connection goes on to its next request.

| Matter | What happens |
|---|---|
| A client that does not read | `write_time` applies to what is being sent, as to any answer; then the connection is closed |
| A quiet stream | it is not closed for being idle; `http.events` sends a comment line after `beat_time` of silence (30 s), so that a dead client is found and a proxy keeps the connection |
| A client that closes | the read gives the end, or the write fails; the connection and its mailbox close |
| A request sent while the stream runs | it waits in the buffer; beyond the limit of a head the connection is closed |
| `net.stop` | `http.events` ends with its last chunk, and the client asks again; any other stream has `write_time` to come to its end and is then closed without a last chunk, so the client sees that it was cut (since M12, stage 3; before, both were cut at once) |
| HTTP/1.0 | no chunks; the end of the connection is the end of the body |
| `HEAD` | the head only; the mailbox is dropped |
| Middleware | a streamed response is a `Response`: headers can be added. A time limit covers the handler, not the stream; the access log has its line when the handler returns |
| `limits.connections` | a stream counts as a connection like any other; the default of 1,024 is to be raised by who serves many |
| `http.serve`, one connection on the caller's thread | has no loop: a streamed response is answered with 500 |

No code outside `std/net/http` makes a `Response` with its fields today (searched in the repository), so a new field breaks none of it.

## 5. The two smaller items of M9

**A wait that says it was stopped.** `sync.when` waits on when its task is asked to stop, which is what M8 left open: a call that fails while it owns such a task waits for ever (`26-failure-isolation.md`, section 17). The proposal is that `when` returns `Option<R>`, nothing when the task was asked to stop, as `receive` and `when_within` do. It breaks code that calls `when`; in the repository that is three calls in tests. `std/task` uses `when` to wait for its own groups and must keep waiting, so it gets a private form. For `join`, which twelve calls use for its result, a second function is added, `task.join_or_stopped`, and `join` stays.

**A listener that the parent passed on.** `net.inherited_listener() -> Option<Listener>` takes the socket that systemd, or another parent that sets `LISTEN_FDS` and `LISTEN_PID`, has opened. It checks that the descriptor is a listening socket and gives it out once in a process, so safe code cannot make two owners of one socket. The parent keeps the socket while the program is restarted, and no connection is refused.

## 6. What was measured before this design

A throwaway C program on macOS arm64, loopback, 10,000 connections that wait, 100 bytes to each, 21 rounds: the time from the first post until a second thread had received the last message.

| Way | Median | Range |
|---|---:|---:|
| One thread posts, one loop is woken, writes, and watches again | 38 ms | 30 to 42 ms |
| One thread writes to the sockets itself | 45 ms | 32 to 54 ms |

Both figures include the thread that receives, and nothing of NEXUS: no turn, no boundary around it, no framing. They say that handing the writing to one loop is not what will limit this, and they give no figure for NEXUS itself.

Also tried: a `Shared<sync.Mutex<...>>` in a struct, cloned into two tasks that each put 1,000 messages in it, with the thread sanitizer and the leak check. 2,000 arrived, no report.

## 7. Stages, each checked before the next

| Stage | What | Checked by |
|---:|---|---|
| 1 | Mailbox, sender, bell, and the loop that wakes, in `std/net` | tests on raw `serve_turns`: full, closed, finished, a failed turn, `stop`; many tasks posting while turns run, with every message counted; leak check and both sanitizers, macOS and Linux |
| 2 | Streamed responses and server-sent events in `std/net/http` | a client that reads the chunks; a slow one, one that closes, one over TLS; the service example |
| 3 | The measurement | one message to 10,000 waiting clients, NEXUS beside Elixir in the same Docker environment: time to the last, memory, threads; the HTTP server again, for section 8 |
| 4 | `when`, `join_or_stopped`, `inherited_listener` | a failed task that owns a waiting one now ends; a restart under a parent that holds the socket refuses no connection |

Each stage is a commit of its own, with its documents.

## 8. Done when, and when to stop

Done when one task sends a message to 10,000 connections that wait, with no thread for any of them, every one arrives, and the time to the last is written down beside that of Elixir.

The design goes back to the owner if the HTTP server answers more than 5% fewer requests a second and more than the difference between two runs, as in M8, or if the broadcast takes more than twice the time of Elixir and the time cannot be found and removed.

## 9. Decided by the owner (2026-12-28)

| Question | Decision | The way not taken |
|---|---|---|
| A post to a full mailbox | `post` returns false and the message is not queued; the program decides what to do with a slow client | close the connection, so that no client gets a stream with a hole in it |
| `sync.when` for a task that is asked to stop | returns `Option<R>`, which changes programs that call it | a new function beside it, with `when` and the wait for ever that M8 found left as they are |
| The bar of the measurement | no slower than twice Elixir | no bar: write the figure down and judge it then |

## 10. What this does not do

No WebSocket and no publish and subscribe: M10 is built on the sender (it has been built since: `30-websocket-pubsub.md`). No message to a task, only to a connection; a channel does that. No delivery to another machine (M12). Nothing tells a sender that the client has received a message, only that it was queued.

## 11. Stage 1: the mailbox and the loop that wakes

Done 2026-12-28, in `std/net.nx` and `std/net.c`. Nothing in the compiler changed.

**As designed**, with two differences. One more sender is made with `net.same(&sender)`, as `same(&pool)` does for a database: a value with a `private` field cannot be cloned outside its module. `mail_ended` was added, without which a turn could not tell that `finish` was called.

**Checked** by nine tests in `std/net_test.nx`: a post to a connection that waits; a post while its turn runs; eight tasks posting 4,000 numbered messages to one connection, each of which arrived once and in the order of its task; 20 messages to 100 connections; a client that does not read, which fills its mailbox and costs fewer than 5 turns in 300 ms; `finish`; a client that goes and a turn that fails; a connection that only gets messages under an idle limit; and mailboxes that no connection holds. Taking out the look after a connection is parked makes the second fail, and taking out the mark at the start of a turn makes the fifth fail.

The tests of `std`, of the packages, and of `tests/run` passed on macOS arm64 and Linux arm64, with the address and the thread sanitizer; on Linux the address sanitizer reports the same six programs of `tests/run` as before this stage. `net_test` was also run many times over, eight at a time, with no failure left: on macOS, 80 runs in a row use up the ports of the machine, so the address sanitizer run there was repeated in batches of 24, 96 runs in all.

**Cost.** The HTTP server, which does not use mail yet, answered 0.2% fewer requests a second on kept connections, within the 2% between two runs (macOS, 10 rounds in turns). Its figure for a new connection for each request varied too much between runs to say anything (47%). Not measured on Linux.

**Not yet there.** No program outside the tests uses a mailbox, `std/net/http` does not know of one, and the broadcast to 10,000 connections has not been measured. That the ring leaves alone a connection that waits for its thread has no test of its own. A turn on the loop that is woken for a message runs on the loop, so one post to very many connections holds the loop until all their turns have run; how long that is came with stage 3, which changed it (section 13).

## 12. Stage 2: answers in parts and server-sent events

Done 2026-12-28, in `std/net/http.nx`.

**As section 4 says**, with these differences. `streamed` takes a content type, as `respond` does, and not a list of headers; more are added with `add_header`. The silence before a comment line is a field of `Limits`, `beat_time`, so that it can be set, and tested. A program that writes all the fields of `Limits` itself would have to name it; none in the repository does. An empty message is not sent, because a chunk of no bytes ends a body. The example is in `std/README.md`, where the test suite runs it; `examples/service` was not extended.

**Checked** by 13 tests in `std/net/stream_test.nx` and one in `https_test.nx`: the head and the chunks of a stream, and the next request after it; the client of the module reading a whole stream; HTTP/1.0; `HEAD`; a request sent while a stream runs; a client that leaves, one that talks on, and one that does not read; comment lines, and a stream that stays past the idle time; `net.stop`; one event to 100 clients; `serve`, which answers 500; and a stream over TLS that is posted after its handler has returned. `curl` read a stream of events over HTTP/1.1, over HTTP/1.0, and twice on one connection.

The tests of `std`, of the packages, and of `tests/run` passed on macOS arm64 and Linux arm64, with the address and the thread sanitizer; on Linux the address sanitizer reports the same six programs as before. The three test files of the server were run 24 times each, eight at a time, under each sanitizer on both, with no failure.

**Cost.** The server of `examples/http` answered 0.2% more requests a second on kept connections than before this stage, within the 2% between two runs (macOS, 10 rounds in turns); the figure for new connections varied too much to say anything (52%). Not measured on Linux.

**Not yet there.** No browser has read a stream of these, only `curl` and programs in NEXUS. What a waiting stream costs in memory, and a broadcast to 10,000 of them, come with stage 3.

## 13. Stage 3: the measurement

Done 2026-12-28. `python3 benchmarks/broadcast.py` holds 10,000 streams of server-sent events, asks the server to publish, and takes the time until the last stream has the event; the server in Elixir is `benchmarks/beam` on Bandit, with its processes in a `Registry`. Both send the same bytes in an event. In Docker on the Apple M4 Max, Linux arm64, 16 processors, the client in the same container; 5 runs of each in turns, 20 messages a run (`benchmarks/results/linux-arm64-docker/broadcast.md`):

| | NEXUS | Elixir |
|---|---:|---:|
| To the last of 10,000, ms (median, range of the runs) | 16.4 (16.1 to 17.1) | 16.9 (16.1 to 17.0) |
| A request on another connection, 2 ms after the publish, ms | 7.2 | 5.6 |
| Memory with the streams, MB (a stream, KB) | 50.9 (5.0) | 355.7 (17.9) |
| Threads with the streams, and after the messages | 3, then 37 | 48, 48 |

That is 0.97 times the time of Elixir, within the bar of section 9. The first run of the measurement gave 209 ms. Two things made the difference.

**A wait of no time slept.** To read what is there and no more, a turn of the loop gives `read_within` 1 nanosecond. The clock often reads the same again when the wait is worked out, and the system was then asked to wait that nanosecond: a millisecond or more with `poll` on Linux (590 of 60,000 such reads in one profile, 1.4 ms each, which was most of the time the loop was not on the processor), and on macOS, whose clock has steps of a microsecond, nearly every one of them, 25 µs on average. It was so since M4, for every request that the loop read. Now a wait of less than a microsecond is none (`std/net.nx`), and a read with no time to wait does not ask the system a second time (`std/net.c`). 20,000 such reads on macOS took 500 ms and take 5. The broadcast went from about 230 ms to 48.

**One thread wrote to all.** What was left was processor time of the loop, most of it `send`. Threads beside the loop alone helped little, 48 to 41 ms with 8: they waited for one another at the lock of the table of waiting connections. With each thread taking its connections out of the table at once and putting them back at once, 8 threads wrote in 17 ms.

**What differs from the design.** When 256 connections or more have mail at once, their turns are shared by up to 8 threads, or as many as there are processors, and the loop only hands the shares out. So turns on `On.Loop` can run beside one another and beside the loop; they could already run beside turns on threads, and share nothing that they could change. Fewer than 256 are written by the loop, as before. Had the loop taken a share itself, a request on another connection would have waited for the whole broadcast (99th of 100 such requests: 23 ms, against 10 to 14 without). A part of a share that was put back in pieces of 128, to hold the lock for less, was slower (20 ms against 15 in that sitting) and was not kept.

**Checked** by a new test in `std/net_test.nx`: 600 connections get 20 messages each while one of the threads is held up, with connections among them that ask for a thread and others whose turn fails; every one gets all of its own in order, and a `stop` in the middle of a broadcast leaves none behind. It fails if a share is not written, and if the second look after a batch (section 3) is left out. Also, by a script that is not in the repository: 200 events in a row to 10,000 streams, of which every stream got all in order, 0.5 to 0.6 s in all against 1.85 for Elixir, with at most 25 threads in the server.

**Cost, for section 8.** The server of `examples/http`, against the last commit before M9, medians of 10 runs in turns: on Linux arm64 in Docker 0.4% more requests a second on kept connections and 1.2% fewer with a new connection for each; on macOS 1.2% and 0.6% fewer. All within the difference between two runs.

**Not measured.** x86-64, and a network between client and server: over loopback a `send` includes the work of the receiving side. A broadcast to fewer than 256, which the loop writes alone. After the messages the server holds 82 MB, 31 more than before them: the threads are kept for the next time.

## 14. Stage 4: the two smaller items

Done 2026-12-28.

**A wait that says it was stopped.** `sync.when` returns `Option<R>`: nothing, with `work` not called, when the task was asked to stop and the value is not ready. It is `when_within` with no end of time, and the two share their loop; in a task, a long wait in it looks every 20 milliseconds whether the task was asked to stop, as `receive` does. `task.join_or_stopped` is the second function beside `join`. The case that M8 left open, a call that fails while it owns a task in `when`, now ends (`std/task_test.nx`).

**What `std/task` needed.** The end of a group, `wait`, and `join` must go on waiting. A private function of another module cannot be called, so the private form of section 5 is in `std/task`: a shield that the runtime counts for the thread (`compiler/src/runtime.c`), behind which no wait gives up. It is taken away by a `Drop`, so a failure inside takes it away too.

**Programs that call `when` change**, as section 9 decided: they now take the value out of an `Option`. A `work` that returned nothing no longer compiles with `when`, because an `Option` holds a value; `std/task` had one, and it returns a number now.

**A listener that the parent passed on.** `net.inherited_listener()` gave the socket number 3 if `LISTEN_PID` names this process, `LISTEN_FDS` is at least 1, and it is a TCP socket that listens. It is looked at before `main`: a number that is open then cannot be taken by anything the program opens later, so safe code cannot make two owners of one socket. macOS has no answer to `SO_ACCEPTCONN`, and the state of TCP is asked there instead.

**What differs from the design.**

- Only the first socket was given when the stage was done. Since 2026-12-28 each call gives the next passed socket, so a program with two, such as HTTP and HTTPS, gets both; one that is no TCP listener is passed over. The test passes two, and a local socket before a TCP one.
- A socket that is not TCP, such as a local one, is not taken: `std/net` has no listener of that kind.
- The passed socket is set not to block. Two programs may wait on it while one takes over from the other, and `accept` would otherwise hold the one that comes second.
- `serve_turns`, and so `net/http`, stops watching a passed socket when `stop` is called. It used to accept a connection while stopping and close it at once, which for a socket that the next program will serve is a refusal. A listener that the program opened itself is treated as before.

**Checked** by `a_listener_passed_on_by_the_parent_is_served` in `compiler/tests/suite.rs`: a server on a socket that the test holds is stopped while a request runs, and started again. A connection made while it stopped and five made while no server ran are all answered by the second one. It fails if the stopping server still watches the socket. A socket named for another process, a connection, a local socket, and a file are not taken.

**Not covered.** No signal is handled: how a running server is told to stop is the program's own matter, a request as in the test. Tried by hand, and not part of the tests: behind `systemd-socket-activate` of systemd 257 on Linux arm64, an IPv4 and an IPv6 socket were served, and a local one was not taken. Not tried: a socket unit under a running `systemd`.

---

# NEXUS — WebSocket, and Publish and Subscribe

Status: built 2026-12-28: `std/net/websocket`, `std/net/pubsub`, `http.switch_protocols`, `examples/chat`. This is M10 in `24-production-plan.md`. Its defaults follow RFC 6455 and the WebSocket Security Cheat Sheet of OWASP, and take the safer way where they leave a choice (section 6). Sections 1 to 8 say what it is; section 9 what was checked; section 10 the measurement; section 11 what differs from the design; section 12 what it does not do; section 13 the client, added after the four stages.

## 1. What could not be written before

Since M9 a server can send to a client that waits, as server-sent events, which go one way. A chat, a game, or an editor that several people share needs both ways on one connection, and browsers do that with WebSocket (RFC 6455). `std/net/http` could not switch a connection to another protocol: a request had one answer, and the next bytes were read as the next request. And every program that sends one message to many kept its own list of senders, with its own removal of those that had gone.

## 2. What a program writes

A handler of `std/net/http` answers a request with a socket. What the program keeps for it is a value of its own type, and each event is given to a function that may change it. In short, from `examples/chat/server.nx`:

```
struct Member {
    chat: Shared<Chat>,
    name: String,
    room: String,
    place: Option<pubsub.Subscription>,   // left when this is dropped
}

// Once, when the server starts.
let sockets = websocket.sockets(websocket.options(origins), bind(sessions, signed_in))
let rooms: Shared<pubsub.Topics<websocket.Message>> = pubsub.topics(bind(0, may))

// The handler.
websocket.accept(&chat.sockets, request, member, hear)

fn hear(member: &mut Member, socket: &mut websocket.Socket, event: websocket.Event) {
    match event {
        websocket.Event.Open => member.place = pubsub.join(&member.chat.rooms, &member.room, &member.name, websocket.delivery(socket)),
        websocket.Event.Text(line) => pubsub.publish(&*member.chat.rooms, &member.room, &member.name, websocket.text(&line)),
        websocket.Event.Binary(_) => websocket.close(socket, 1003, "text only"),
    }
}
```

There is no event for the end. A connection can end without a turn: its time runs out, or the server stops. What runs however it ends is the `Drop` of what the program keeps: there the place leaves its room, and a program that says "Ann left" says it there.

The functions:

```
// std/net/websocket
pub enum Event { Open, Text(String), Binary(String) }
pub fn options(origins: List<String>) -> Options         // the pages that may connect; the rest as section 6
pub fn sockets(options, authenticate: Bound<fn(&http.Request) -> Option<String>>) -> Shared<Sockets>
pub fn accept<S>(sockets, request, state: S, on: fn(&mut S, &mut Socket, Event)) -> http.Response
pub fn user(socket) -> String
pub fn send(socket, message: Message)                    // to this client, when the function returns
pub fn close(socket, code: i32, reason: str)
pub fn text(line: &String) -> Message
pub fn binary(bytes: &String) -> Message
pub fn sender(socket) -> Sender                          // for other tasks
pub fn same(to: &Sender) -> Sender
pub fn post(to: &Sender, message: &Message) -> bool      // never waits; false: not queued
pub fn shut(to: &Sender, code: i32)                      // close one socket from another task
pub fn shut_user(sockets: &Sockets, user: &String) -> i32   // every socket of a user, as at a logout
pub fn delivery(socket) -> Bound<fn(&Message) -> bool>   // for a room

// std/net/pubsub
pub enum Act { Join, Publish }
pub fn topics<M>(may: Bound<fn(&String, &String, Act) -> bool>) -> Shared<Topics<M>>
pub fn join<M>(topics, topic, name, deliver: Bound<fn(&M) -> bool>) -> Option<Subscription>
pub fn publish<M>(topics, topic, name, message: M) -> Option<i32>   // how many took it
pub fn announce<M>(topics, topic, message: M) -> i32               // the server itself
pub fn members<M>(topics, topic) -> List<String>
pub fn expel<M>(topics, topic, name) -> i32
```

Only `websocket.text` and `websocket.binary` make a `websocket.Message`, and a socket takes nothing else. A string that a user of a chat typed cannot reach another client as bytes of the protocol by a mistake of the program: it does not compile. The frames of a server are the same for every client, so one copy serves a whole room.

## 3. How it works

**Switching.** `http.switch_protocols(response, turn)` holds a `Bound<fn(&mut net.Conn, &mut String, net.On) -> net.Turn>`. The server writes the head of the answer with status 101, and from then on every turn of that connection is a call of `turn`. `std/net/websocket` is built on it and imports `http`; `http` does not know WebSocket. `http.secure(request)` says whether a request came over TLS, and `net.encrypted(conn)` the same of a connection.

**The state.** `accept<S>` puts `state` and `on` behind that `Bound`, whose type does not name `S`. A turn takes the state out, calls `on` with `&mut`, and puts it back; turns of one connection never run at once. The program writes no lock for it.

**Turns.** The thread that watches the sockets does what cannot wait, and a thread is taken for the program's code:

| On the loop | On a thread |
|---|---|
| writing what was posted and what is left over; reading; unmasking a message as its bytes come; answering a ping; the close handshake | every call of `on`, with each whole message in order; `authenticate` again |

The time that `on` takes is not counted in the times of the client (the ping, a message that has begun). While something waits to be sent to a client, nothing more is read from it.

**What is refused**, each with its close code: a frame of a client without a mask, a bit or an opcode that means nothing here, a control frame that is split or longer than 125 bytes, a part of a message where none was started, a new message before the last one has ended, a close with a code that may not be sent (1002); text that is not UTF-8, as soon as the wrong byte comes (1007); a message larger than the limit, seen from the head of a frame before its bytes are kept (1009); more messages than the rate, a message in too many pieces (more than 128 of them, and one for every 16 bytes it has so far), a message that does not come whole in time (1008); a function of the program that fails (1011, with a line on stderr). Messages that came whole before the fault are given to the program first, and its answers sent before the close.

**The handshake** is refused with 400 if it is not one, 426 (with `Sec-WebSocket-Version: 13`) for another version, 403 for an origin that is not in the list or a connection that may have come in the clear (section 6), 401 for no user or one who was signed out while the handshake was under way, and 429 when the user or the address has its most sockets. No extension is ever agreed to. The body of the request is not kept for the life of the socket.

**The end.** A close from the client is answered and the connection closed at once. When the server ends a socket for a fault, it sends the close, ends its side of the connection, and reads and drops what still comes until the client has ended its own, for `write_time` and 1 MiB at most: to close at once with bytes unread would reset the connection, and the frame of close could be lost. `close` and `shut` send their frame after what was sent or posted before it, wait for the client's for `write_time`, and close; from then on `post` says `false`. A socket that another task has shut is told no more of the messages that its client sent. `net.stop` closes each socket with 1001 and gives its client two seconds to end its side; before stage 3 of M12 it cut the socket off without a close frame, and a browser saw code 1006. The client may connect again.

## 4. Publish and subscribe

`std/net/pubsub` keeps rooms by name. It knows no protocol: `Topics<M>` holds rooms of one kind of message, and a member is its name and the function that gets a message to it. `websocket.delivery(socket)` is that function for a socket; a program makes its own for server-sent events (`M` is then `String`, as `http.event` gives it) or for a task of its own.

The rooms are made with `may(name, topic, act)`, and there are none without it. It is asked at every join and every publish, with no lock held. `announce` is for the server itself, and `expel` takes out a user who may not be there any more.

`publish` calls each member while it holds the room, so every member gets the messages of a room in one order. `join` gives a `Subscription`, whose `Drop` leaves the room, and a room without members is gone. The lock of the list of rooms and that of a room are never held together: a room that has lost its last member is marked dead, and another of its name takes its place.

A member that says it could not take a message is taken out. For a socket, that is when more than `waiting` bytes wait for it; `delivery` then lets it have all that waited and closes it with 1008: it connects again and asks for what it missed, and no client is left with a room that has a hole in it. A function of a member that fails takes that member out, with a line on stderr, and the room goes on: the others get the message, and who published it does not fail.

It is on one machine. Several are M12.

## 5. Two changes to `std/net`

A connection that the loop closes, because its time ran out or the server stops, was dropped by the loop while it held the lock of its table of connections. What the program keeps is dropped with it, and with WebSocket that `Drop` is the program's code, which leaves rooms and may publish. The loop now takes such connections out and drops them on a thread, so that a `Drop` that takes long holds up nothing else.

And after `net.stop`, a connection that comes to wait to read is closed. Before, one that always had something to read was handed from turn to turn, and `serve_turns` did not return until the client stopped: with a socket, a client decided when the server stopped. Since stage 3 of M12 each socket is closed with 1001 at a stop and has two seconds for the client to end its side (`34-running-it.md`, section 7).

## 6. Safety: the defaults, and where they come from

Every value can be changed in `Options`, or in `http.Limits` where it is the server's.

| Matter | Default | From |
|---|---|---|
| `Origin`, which a browser sends and a page cannot forge. A browser sends the cookies of a site with a socket that another site opens | one of the list that `options` is given, whole; no list, no page. `Host` is not compared, so a name that is made to point at the server gains nothing (DNS rebinding) | RFC 6455, 10.2: verify it, answer 403. OWASP: an explicit allowlist |
| No `Origin`, or `null` | refused. A program with clients that are not browsers says so (`without_origin`), which lets in a request with none; `null` is never let in | RFC 6455, 10.2 and 4.2.1: a request without one is not from a browser |
| Who it is | `sockets` is not made without `authenticate`, which every handshake is asked of; nothing means 401. An empty name is a socket with no user, which a program says on purpose | RFC 6455, 10.5: left to the server. OWASP: authenticate at the handshake |
| Still signed in | `authenticate` is asked again every 30 minutes with the same request (`recheck`); a socket whose user it no longer names is closed with 1008 | OWASP: check the session again, every 30 minutes commonly |
| A logout | `shut_user` closes every socket of the user, and refuses a handshake that had asked `authenticate` before the call (remembered for 10 minutes). The program ends the session first. What the client had sent and the program had not been told of is not told | OWASP: close them at once, with 1008 |
| What a user may do | rooms are not made without `may`, asked at every join and publish | OWASP: authorize each action |
| TLS | a connection from another machine must have it, or 403. One from this machine passes without, unless the request says it was passed on (`X-Forwarded-For`, `X-Forwarded-Proto`, `Forwarded`): then it is a proxy, which has to be named. Behind a proxy that `proxies` names, `X-Forwarded-Proto: https` is believed. `without_tls` turns it off | RFC 6455, 10.6: should. OWASP: always in production |
| Sockets of one user | 10; beyond that 429 | OWASP: a limit for each user, preferred; no number |
| Sockets of one address | 100; beyond that 429. For a connection from a named proxy, the address is the last of `X-Forwarded-For` that is not such a proxy; from anyone else the header is not read | OWASP: a limit for each address; no number |
| Sockets and connections in all | 1,024 (`limits.connections`) | — |
| Size of a message, after its parts are put together | 64 KiB | RFC 6455, 10.4: limit it; no number. OWASP: 64 KB or less |
| Messages from one user, on all their sockets together (from one address for sockets with no user) | 100 at once, 100 more each minute; beyond that 1008. A message counts as one, and one more for every 4 KiB after the first; a frame of control counts as one, but not the close, nor the pong to the server's ping. Connecting again starts nothing anew | OWASP: 100 a minute as a starting point |
| Masks, control frames, UTF-8, bad input | refused as in section 3 | RFC 6455, 5.1, 5.5, 8.1, 10.7: must |
| Compression | none | OWASP: off unless needed. RFC 6455, 9: no extension that was not asked for |
| A silent client | a ping after 30 seconds, closed 30 seconds later | OWASP: heartbeat and idle limit; no number |
| A message that has begun | whole within 30 seconds | none of the two; so that a slow client cannot hold memory |
| A slow reader | 1 MiB waiting (more than one user can send at once at the default rate), `write_time` for what is being sent, nothing read meanwhile | OWASP: backpressure; no number |
| What is logged | a line for each socket closed for what its client did, for each that the server shuts with 1008 or whose user is no longer signed in, and for each handshake refused for who asks: the code, the address, and the user, never a message or a token. An ordinary opening and closing get none; the access log has the handshake | OWASP: log these, never contents or tokens |

The numbers that neither gives (10, 100, 30 seconds, 4 KiB, 1 MiB) are a choice made here.

**What this costs a program.** It names its origins before any browser gets in, and writes `authenticate`, and `may` if it has rooms. Behind a proxy it names the proxy, or no connection counts as one with TLS, and all its clients together have the 100 sockets of one address. A game or an editor raises the rate, and a program whose users send large messages fast raises `waiting` with it.

**What stays with the program**, since a library cannot know it: whether a password, cookie, or token is right; what a user may do with each message beyond rooms; the shape of what it parses; not putting a token in the query, which ends up in logs.

## 7. What was looked at before the design

- A throwaway program: a value that holds a `Bound` made from a generic state and a function `fn(&mut S, ...)`, called twice. The state changed between the calls, the program's code had no lock, the `Drop` of the state ran when the value ended, and the leak check passed.
- Another: rooms of `Topics<M>` whose members are `Bound<fn(&M) -> bool>`, with a `Message` made only by its module. Publishing a `String`, and making a `Message` outside the module, are both refused by the compiler.
- RFC 6455 was read in its text for the sentences named in section 6. The cheat sheet of OWASP was read as published on 2026-12-28.

## 8. Stages

| Stage | What | Checked by |
|---:|---|---|
| 1 | Connections dropped on a thread, and `http.switch_protocols` | a protocol of lines on a switched connection (`std/net/http_test.nx`), and one over TLS (`std/net/https_test.nx`) |
| 2 | `std/net/websocket` | `std/net/websocket_test.nx`, a WebSocket over TLS in `std/net/https_test.nx`, Autobahn |
| 3 | `std/net/pubsub` | `std/net/pubsub_test.nx` |
| 4 | `examples/chat`, and the measurement | a test in the suite that runs the chat; a try in Chrome; section 10 |

## 9. What was checked

- **Two reviews that tried to break it**, one as a hostile client and one with many things happening at once. They proved 13 faults, which were reproduced, fixed, and are now tested. Among them: the function of one member of a room, failing while another left, ended the program; the rate could be started anew by connecting again; a client that never stopped sending kept `net.stop` from returning; what was posted to a closing socket was said to be taken and was thrown away; a proxy on the same machine that was not named got past the rule of TLS.
- **Autobahn** (`tests/autobahn/run.sh`, `crossbario/autobahn-testsuite`, sections 1 to 7, 9, and 10; 12 and 13 are of compression): 301 cases, 298 OK and 3 that have no right answer, none failed. It is not run in CI: the image is for x86-64 alone and large.
- **The tests of `websocket`** (23) speak the protocol byte by byte: every refusal of section 3 and every row of section 6 that a test can see, a slow handler, messages before a close, text refused before its frame is whole, a stop while a client keeps sending.
- **The tests of `pubsub`** (7): permissions; 8 tasks publishing 1,600 messages while others join and leave, where two members heard the same in the same order; a full member; functions that fail, also while others come and go, and one that publishes to its own room.
- **The chat in Chrome** (a try, not a test in the repository, before the reviews): two users, Thai text and an emoji, the cookie unreadable by the page's script, and a sign out that closed the socket with 1008.
- **On macOS and on Linux arm64**: `cargo test` with and without the cache; the 36 test files of `std` and the packages and the 285 programs of `tests/run` and `tests/modules` under AddressSanitizer with UndefinedBehaviorSanitizer and under ThreadSanitizer, with the leak check; the tests of the servers 20 times each. No failure and no report. On Linux the programs are checked with `-fno-sanitize=function`, for the older fault that `20-v0.1-scope.md` records: without it six of them report it.

## 10. The measurement

Done 2026-12-28. `python3 benchmarks/broadcast.py --websocket` holds 10,000 sockets in rooms, asks the server to publish to a room, and takes the time until the last of the room has the message. NEXUS is `benchmarks/rooms/server.nx` on `websocket` and `pubsub`; Elixir is `benchmarks/beam` on Bandit, a `WebSock` process for each socket, found in a `Registry`. A message has the same bytes in both. In Docker on the Apple M4 Max, Linux arm64, 16 processors, the client in the same container; 5 runs of each in turns, 20 messages a run (`benchmarks/results/linux-arm64-docker/websocket.md`):

| | NEXUS | Elixir |
|---|---:|---:|
| One room of 10,000: to the last, ms (median, range of the runs) | 14.6 (13.9 to 15.8) | 14.4 (13.9 to 14.8) |
| The same: processor time of the server for a message, ms | 86.5 | 168.3 |
| The same: a request on another connection, 2 ms after the publish, ms | 6.3 | 6.0 |
| The same: memory with the sockets, MB (a socket, KB) | 98.1 (9.8) | 431.1 (24.8) |
| 100 rooms of 100, a message to one: to the last, ms | 4.0 (3.5 to 4.5) | 4.7 (3.5 to 6.1) |
| The same: a request on another connection, ms | 1.8 | 0.9 |
| The same: memory with the sockets, MB (a socket, KB) | 69.2 (6.9) | 285.7 (10.3) |

To the last, NEXUS takes 1.02 times the time of Elixir for the room of 10,000 and 0.85 times for a room of 100, within the bar of twice. The ranges of the runs overlap in both, so neither is shown to be the sooner.

**Not explained.** Why a socket costs 9.8 KB in one room and 6.9 KB in rooms of 100, and what sets the 4.0 ms of a room of 100, whose first has the message after 0.7 ms: the client, which runs on the same processors, was not ruled out.

**HTTP that was there.** `examples/http` built with the `std` of before M10 and with this one, asked in turns by 16 clients, medians. On Linux arm64 (in Docker, 9 runs of each): connections that are kept, -0.3% requests a second; a new connection for each, +0.5%. On macOS: +0.7% (9 runs) and -0.5% (15 runs, with a pause before each, without which the ports that closed connections still hold make the runs differ by a third). The criterion of the plan is no more than 5% slower.

**Not measured.** x86-64, and a network between client and server. Messages from the clients, so neither the reading of frames under load nor the rate. TLS.

## 11. What differs from the design

- `sockets` takes `authenticate`, and `accept` no longer takes the user. The design had the handler check the user, which left the check after the handshake to a socket's age: closed after 30 minutes. Now the function is asked again, and a user who is still signed in stays.
- `topics` takes `may`, and `publish` and `join` take the name of who asks. `announce` and `expel` were added.
- TLS is required from other machines; the design only said that `https.run` serves `wss`.
- 1 MiB may wait for a client, not 64 KiB. A message of 64 KiB and its frame is more than 64 KiB; and with 128 KiB, which was tried first, two large messages of one user could close others in the room as slow readers.
- A close from the server for a fault reads on until the client ends (section 3).

## 12. What this does not do

No compression (section 6). The client (section 13) does not connect again by itself, follow a redirect, or offer a subprotocol. No WebSocket over HTTP/2. No Socket.IO, which is a package of its own (section 7 of the plan). No history: a client that connects again gets what is published from then on. No rooms across machines.

A fault older than M10, seen in the review: in a program with two servers, one `net.stop` could end only one of them. It is fixed since stage 3 of M12: the servers are counted, and `net.stop` is for all of them.

## 13. The client

Added 2026-12-28, so that a NEXUS program can connect to another server this way. `std/README.md` has the guide, with a program that the suite runs.

`websocket.connect(url, options)` opens a `ws://` socket for the task that calls it, and `websocket.receive`, `client_send`, and `client_close` use it. The calls wait, as those of `std/net` do. `wss://` is opened by `std/net/wss`, a module of its own, so that a program without it needs no OpenSSL; the certificate of the server and its name are checked. `websocket.open_over` does the handshake on a connection that is there, and refuses `wss://` on one without TLS.

**The server is not trusted.** The handshake is refused for a status other than 101, HTTP other than 1.1, no `Upgrade: websocket` or `Connection: upgrade`, a missing, wrong, or second `Sec-WebSocket-Accept`, an extension or a protocol that nobody asked for, and a head over 16 KiB. A header of the program that is one of the handshake itself, or has a control byte in it, is refused before anything is sent. Frames are refused with the codes of section 3: a mask, a reserved bit, an opcode that means nothing, a control frame that is split or too long, parts out of order, and a bad close (1002); text that is not UTF-8, at the first wrong byte (1007); a message over the limit, 1 MiB, seen from the head of a frame (1009). A connection that ends without a close is an error, and so is a stop of the task, also while the server never stops sending.

**Checked** on macOS arm64 and on Linux arm64 in Docker: the 20 tests of `websocket_client_test.nx` and the one of `wss_test.nx`, and on macOS with the address sanitizer, without a report. 31 checks were taken out of a copy of the client one at a time, and the tests failed for each. The Autobahn test suite as a server against the client (`tests/autobahn/run-client.sh`, sections 1 to 7, 9, and 10): 301 cases, 298 passed, 3 informational, none failed, and the same for how the connections close. Sections 12 and 13 are of compression and were left out.

**Not measured, not checked.** Its speed; x86-64 by hand (CI runs the tests there once they are committed); the thread sanitizer. There is no limit on the number of parts of a message of the server, which the server side has.

---

# 31 — Tasks that cost little

**Status:** built, all four stages of section 7 (2026-12-28 to 30), and the default: tasks share a few threads unless the environment variable `NEXUS_TASKS` is `0`, which gives each a thread of its own, as before. The kill criterion (section 8) was measured after stage 3 and is met. The design was written on the first of these days and rests on a prototype (section 2); what the stages are as built is in sections 7.1 to 7.4, and section 7.5 is the first tuning after them. Sections 1 to 7.3 were written while threads were the default; "with `NEXUS_TASKS`" means there what is the default now. This is the second item of milestone M11 of `24-production-plan.md`; the first, threads that are kept, is built (`25-concurrency-threads.md`, section 3).

## 1. What there is with threads

A task is a thread of the system, with 8 MB of stack reserved. A thread that has done its task is kept for a second for the next. A connection that waits for its client holds no thread (`net.serve_turns`), so a quiet server is cheap. A task that waits *inside* a function, for a database, another service, a lock, or a channel, holds its thread for as long.

What that costs:

- memory for each task that waits: 29 KB on Linux, the kernel's part included (section 2);
- time: starting a thread cost 18 microseconds and waking one 10, on Linux in Docker (M11, first item). A server that answers one request for each connection is behind Elixir for that reason in the main;
- a limit of the system. On a Mac with macOS 27.3 (Apple M4 Max) a C program with 10,000 threads made the kernel panic and the machine restart. This was the prototype of section 2, not a NEXUS program, but a NEXUS program that starts that many tasks which wait would ask the same of the system. `http.Limits` allows 1,024 connections unless a program says more.

Done when, as the plan has it: 100,000 tasks that each wait on a connection run in one program, and one that computes without waiting does not stop the others.

## 2. What was measured

A prototype in C and 40 lines of arm64 assembly: tasks with a stack of their own, switched without the system. It is thrown away; it has no scheduler, and its tasks wait for nothing but a switch.

**Memory and time for each task that waits**, Linux arm64 in Docker (kernel 7.0.14), 2 KB of stack used:

| | thread | task of the prototype |
|---|---:|---:|
| memory, the kernel's included | 29 KB (10,000 threads, 3 runs) | 5.2 KB (100,000 tasks) |
| made and run to its wait | 8 to 10 µs | 0.7 to 2 µs |
| there and back between two, without a scheduler | | 11 to 13 ns |

On macOS arm64 a waiting task holds 16.2 KB, which is one page there, and a switch there and back 11 to 15 ns. Tried there with 10,000 tasks and no more.

**A failure on such a stack.** The unwinding of `26-failure-isolation.md` returned to its boundary on a stack that the program made itself, twice in one task, on macOS and on Linux.

**Stacks of 100,000 tasks.** A guard page under each stack, made as usual, splits the mapping: 200,023 mappings. A Linux system allows 65,530 of them unless it is told otherwise (the Docker used here allows 262,144, which is why it worked). `MADV_GUARD_INSTALL`, of Linux 6.13 and later, guards a page without a mapping of its own: 100,000 stacks of 8 MB each, with their guards, in 19 mappings, and a write into a guard was a fault.

**Checks in the compiled code**, which is how a scheduler takes the processor from a task that computes. A copy of the compiler was changed to read a flag before every jump back in a loop, or to compare the stack on entry to every function, or both. Six programs of the benchmarks and a loop that adds up a list; macOS, 21 runs of each in random order, medians:

| Program | flag in loops | check on entry | both |
|---|---:|---:|---:|
| sum of a list | +421% | +0.8% | +435% |
| parse | +26% | -0.3% | +26% |
| hashmap | +10% | +14% | +29% |
| sort | +3.9% | +1.9% | +5.6% |
| alloc, graph, churn | -7% to +0.4% | -3.5% to +0.1% | -6.5% to +0.8% |

The sum loop was slowed five times over because a read that may change on the way keeps LLVM from adding several numbers at once. (The gain of `graph` is not explained; it is the size of a change in where code lands.)

## 3. The design

**Tasks with stacks of their own, not functions rebuilt into state machines.** A task is put down by saving its registers and taken up by restoring them, in the runtime, from any depth of calls. The compiler builds a function that waits as it builds any other, and C code called from a task may wait too. The plan expected that this milestone "changes how the compiler builds every function that waits"; with this choice it does not.

**What a task holds:** its stack, its saved registers, its place in a queue, and what the runtime now keeps for each thread: the boundary of a failure and whether one is on its way, the queue of values that wait to be ended, what asks it to stop, its limit of time, and its shields. There are about ten such variables, in `runtime.c`.

**The scheduler:** as many worker threads as there are processors, one queue of tasks that can run, one poller (`kqueue` or `epoll`) that puts a task back into the queue when its socket is ready or its time has come. Work stealing and a queue for each worker were not to be in the first version; stage 3 has both, and a poller for each worker (section 7.3). `main` stays on the first thread of the program.

**What each wait becomes:**

| A task waits for | Today | Then |
|---|---|---|
| a socket (`std/net`, TLS) | the thread sleeps in `kevent` or `poll` | the task is put down; the poller wakes it |
| time (`time.sleep`, a limit) | the same | the same, with a timer |
| `sync.Mutex` | a lock of pthread | a lock that a task owns. A lock of pthread must be released by the thread that took it, and a task may go on on another |
| `sync.when`, a channel, the end of a group, `join` | a condition of pthread | a list of the tasks that wait |
| name lookup, files, SQLite, `extern` C that blocks | the thread blocks | the worker blocks; see section 4 |

## 4. A task that computes

No check is put into the code; section 2 shows what one costs. Instead, one thread watches the workers. If a worker has run the same task for 10 milliseconds while others are ready, another worker is started, and the system divides the processors between them, as it does between threads today. When the long task ends, the extra worker ends too. The same covers a C call that blocks.

What this gives up: there is a most number of workers (256 is proposed, well below what the Mac did not survive). With that many tasks that compute or block in C, the rest wait. A computing task still cannot be stopped, as today.

## 5. The stack

8 MB of addresses for each task, as a thread has now, so that what runs in `main` runs in a task. The system gives memory only for the pages a task has used. The guard is `MADV_GUARD_INSTALL` where the system has it and a protected page where it has not; on Linux before 6.13 with the usual limit on mappings that allows about 30,000 tasks. A function whose frame is larger than a page can step over a guard of one page, which is so for threads today as well: the generated code and the C code are compiled with stack probes, as they already were for threads. A stack that was used deep keeps its pages until it is given back with `madvise`, which is not built: at most 64 stacks of tasks that ended are kept, with their pages.

On Linux with `vm.overcommit_memory` set to 2 the reservations count as used, and far fewer tasks fit.

## 6. What can go wrong

- **A variable of a thread, read across a switch.** A C compiler may keep the address of a `_Thread_local` variable, or of `errno`, from before a call that moved the task to another thread. Every such read in the runtime goes through a function that is not inlined.
- **`extern` C that expects one thread.** A library that keeps something for each thread sees a task change threads between two waits. Such a library is used without a wait between, or from `main`.
- **The sanitizers** must be told of each switch (`__sanitizer_start_switch_fiber`, `__tsan_switch_to_fiber`), or they report faults that are not there.
- **A deadlock in C.** If every worker blocks in C and waits for what a queued task would do, and no more workers may be started, nothing moves.
- **The x86-64 switch** is a second piece of assembly. It was not written for the prototype.

## 7. Stages

Each ends with the whole suite, the address and thread sanitizers, and on both Linux and macOS.

1. **Built.** The switch for arm64 and x86-64, stacks with guards, what a thread keeps moved into a task, one worker, and every wait of the library putting its task down: sockets, time, locks, conditions, groups, channels. Threads stay the default; an environment variable runs the tests with tasks. The first form of this section had the waits in stage 2. With one worker, a task that waits for what a queued task is to do would then never go on, and the tests could not have been run with tasks.
2. **Built.** What the waits cost with many tasks: the poller of the system (`kqueue` or `epoll`) in place of `poll`, times that are not searched one by one, and waking only the tasks that a request to stop or a change is for.
3. **Built.** Several workers and the thread that watches them. The measurement of section 8 was made after it.
4. **Built**, but for the loop, which was measured and stays where it was (section 7.4). Tasks become the default, and `serve_turns` uses them for its loop too. The measurement of HTTP/2 (`33-http2.md`, section 8) speaks for it: with threads, a server on 4 processors let some of 1,000 connections that opened together wait for 1.5 s, and with tasks for no more than 7 ms; and a gRPC server with 512 open calls answers 3 to 5 times as much with tasks. Against it: with small requests on 4 processors, tasks answered 13 to 27% fewer in most cases.

### 7.1 Stage 1 as built

`compiler/src/tasks.c` has the switch, the stacks, the worker, and a place where tasks and threads wait for a change. `runtime.c` keeps what was a variable of each thread in one structure for each thread and each task. The compiler compiles both files with every program and builds the program as before; nothing is recompiled to change from one to the other.

- **Waits.** A task that waits on a socket or for time is put down in `nxrt_wait_fd`, where every such wait of the library already ended. A `sync.Mutex` of a program with tasks is a field that says who holds it, not a lock of pthread, so that a task can wait while it holds one; `when`, channels, `join`, and the end of a group wait through it. It is taken in the order it was asked for: a task goes on until it waits, so one that let go of a lock and asked again would else have it for ever. (Stage 3 changed this.) `serve_turns` waits for its set of sockets as for one socket.
- **Turns.** A wait lets the tasks that can run go first, also when what it waits for is there already, so that a listener that can never be emptied does not keep the worker.
- **A request to stop** wakes every task, and each looks again at what it waits for. (Stage 2 changed this.)
- **What holds the worker, and every task with it** until stage 3: a task that computes without waiting; one that reads a connection that never runs dry, or writes to one that never fills, since neither waits; a name lookup; reading a file or a pipe; `extern` C that blocks, among it the wait of SQLite for a locked database. A program whose task computes until another task has done something does not end.
- **One test of the library was changed**: it had a task that was to be slow compute for 100 ms; it now sleeps for them.
- **Tried**: a test of the suite runs a program that waits in every way with tasks and with threads and compares what they print, and counts the threads of 500 tasks that sleep, which are 2. A second program is run with tasks only, with 64 descriptors allowed: a lock that is taken again at once is handed on, 100 tasks on one socket all receive, and a task whose socket always has something lets another run. CI runs the suite a second time with `NEXUS_TASKS` set.

**Measured**, Linux arm64 in Docker (kernel 7.0.14, 16 processors), the same program with and without `NEXUS_TASKS`, medians of 5 runs:

| | threads | tasks of stage 1 |
|---|---:|---:|
| memory for each of 10,000 tasks that sleep, the kernel's included | 40 KB | 9 KB |
| to start and end those 10,000, beyond the time they sleep | 138 ms | 1,199 ms |
| there and back between two tasks over channels | 10.2 µs | 0.93 µs |

The second row is worse, and grows with the square of the number of tasks: 65 ms for 2,500, 232 ms for 5,000, 1.2 s for 10,000, and 6.8 s for 20,000 (medians of 3 runs). The worker looked through every task that was put down in every round. Stage 2 ended that.

### 7.2 Stage 2 as built

The worker no longer keeps one list of the tasks that are put down and looks through it.

- **Sockets** are watched by the poller of the system, `epoll` on Linux and `kqueue` on macOS, which tells which of them are ready. It is asked about a socket anew for each wait, since a socket that was closed and whose number was given out again is not the one it knew.
- **Times** are in a binary heap: the soonest is at the top, and a task is put in and taken out in as many steps as the heap is deep.
- **A change** to a lock, a channel, or a group is told to the tasks that wait at that place, not to all. A lock that is let go of wakes the one task whose turn it is. (Stage 3 changed this.)
- **A request to stop** wakes the tasks of the group that is asked to, and of the groups inside it.
- **One change to the library** that is not about tasks: a UDP socket no longer asks to share its address. On Linux that let two sockets have one port, also two that each asked for any free one, and one of the two then received nothing. The measurement below found it, with threads as with tasks.

**Measured** as in 7.1, medians of 5 runs:

| | threads | tasks of stage 2 |
|---|---:|---:|
| memory for each of 10,000 tasks that sleep, the kernel's included | 40 KB | 9 KB |
| to start and end those 10,000, beyond the time they sleep | 134 ms | 82 ms |
| there and back between two tasks over channels | 9.5 µs | 0.71 µs |

Starting and ending now grows with the number of tasks and not with its square: 36 ms for 2,500, 81 ms for 10,000, 134 ms for 20,000, 218 ms for 40,000, and 515 ms for 100,000 (medians of 3 runs). With a UDP socket for each task, each waiting for one packet, the program took 206 ms beyond its sleep with 10,000 tasks and 367 ms with 20,000; with threads it took 2.7 s with 10,000 (medians of 3 runs).

**A review that tried to break it** found that stage 2 had made one case slow: after a request to stop, tasks that waited for a lock went to the end of the line, and letting go of the lock then searched all of it each time, 2 s for 8,000 tasks against about 50 ms. They keep their places now. It found three hangs as well, which stage 1 had already: a task that was asked to stop and went on calling `receive`, and one that read again and again with no time to wait, never gave the worker up; and a worker that could not be started once, for want of a descriptor, was never tried again. A test holds each of the four.

What stage 2 leaves: a change to a channel wakes every task that waits for that channel, so many that receive from one channel are all woken by each value.

### 7.3 Stage 3 as built

- **Workers.** One for each processor that the program may use, or as many as `NEXUS_TASK_WORKERS` says. They are started as there is work for them. Each has a *seat*: a queue of the tasks that can run and a poller for the sockets of the tasks that were put down there. One poller for all was measured first; the workers spent a quarter of their time waiting for the lock that the system has on it. One more queue takes the tasks that no worker has woken, such as those that `main` starts.
- **Sharing.** A worker with nothing to do takes from that queue, then half of what another worker has, and then sleeps at its poller. Who puts a task into a queue wakes one worker that sleeps, and that one wakes the next if there is more than it takes. A worker with work at all times looks at its sockets, the times, and the common queue after 64 tasks or a millisecond.
- **A task that computes, or blocks in C.** One thread looks at the workers every 5 ms. The tasks behind one that has not changed its task since the last look go to the others, and after 10 to 15 ms its seat goes to a new worker, up to 256 threads. The old worker ends with its task. The thread that looks sleeps while nothing runs. A worker that the system stops between two tasks loses its queue to the others in the same way, and keeps its seat; until 2026-12-30 it kept the queue too. With one worker held for 0.9 seconds there on purpose, a client waited 1,010 ms for its first answer before that, 156 ms after it, and 170 ms with nobody held.
- **A task may go on on another thread** after every wait. Each variable of the thread in the runtime and in the C of `std` is read through a function that is not inlined, `errno` among them.
- **A lock** (`sync.Mutex`) goes to whoever asks when it is free, also before those that wait in line. One that waited and was woken for nothing for more than a millisecond is handed it. So the order in which it was asked for no longer holds, except with one worker and no wait inside the lock. Each time it is let go of, the next in line is woken, and goes before the other tasks that wait for a worker.

**What the measurement named.** At first some of 1,000 connections waited for one or two seconds, and 32 requests at once on each gave 1.2 million answers a second against 3.3 with threads. The cause was the lock, in four steps, each of which made a line that had once formed go on for ever: it was handed to those in line, who first had to wake; only one of them was on its way at a time; the lock beside it, which guards the line, was held while a worker was woken, which is a call of the system; and it had to be had before the lock could be let go of. While the line lasted, requests took more than a millisecond, for which `serve_turns` took their connections away from their tasks and served them itself, one after the other. In numbers, of 1,000 connections with one request each: 80,000 tasks stood in line in half a second, and now 4,000.

**Measured**, Linux arm64 in Docker (kernel 7.0.14, 16 processors, shared with the clients and an ordinary desktop), stage 2 and threads beside it, `examples/http` and `examples/http2`, `h2load` for 1.5 seconds, medians of 3 runs, thousands of requests a second:

| | threads | stage 2 | stage 3 |
|---|---:|---:|---:|
| HTTP/1.1, 16 connections | 384 | 191 | 487 |
| HTTP/1.1, 1,000 connections | 970 | 154 | 1,016 |
| HTTP/2, 16 connections | 331 | 133 | 389 |
| HTTP/2, 64 connections | 831 | 139 | 673 |
| HTTP/2, 1,000 connections | 683 | 100 | 696 |
| HTTP/2, 16 connections, 32 requests at once on each | 2,762 | 441 | 2,953 |
| HTTP/2, 64 connections, 32 at once | 3,993 | 444 | 3,579 |
| HTTP/2, 1,000 connections, 32 at once | 3,007 | 410 | 3,402 |

The longest wait of a request among 1,000 connections was 15 ms with one request at a time (stage 2: 1.5 s, threads: 25 ms) and 88 ms with 32 (stage 2: 2 s, threads: 121 ms). **With 64 and 256 connections tasks are 2 to 20% behind threads**, over HTTP/1.1 as over HTTP/2 (the table in section 8 of `33-http2.md`); the cause was not looked for then (section 7.5).

Between two tasks over channels, there and back takes 1.02 µs (stage 2: 0.70, threads: 8.9). To start and end 10,000 tasks takes 107 ms beyond their sleep (stage 2: 79).

**Checked:** the whole suite with threads and with tasks on macOS arm64, Debian 13, and Ubuntu 26.04 (Linux arm64); the tests of `sync`, `task`, `net`, HTTP, HTTP/2, and HTTPS, and three programs that wait in every way, compute, and fight for one lock, with tasks under AddressSanitizer and ThreadSanitizer on Linux arm64, with as many workers as processors, with 2, and the programs with 1. On x86-64 the same tests and programs ran without the sanitizers, under emulation. One test of HTTP/2 fails there with threads, in this version and in the one before it, which passes on a real x86-64 in CI.

ThreadSanitizer reports one thing, in about one of five runs of the tests of HTTP/2 over TLS, with threads (6 of 36 runs) as with tasks (7 of 36): two threads make a TLS context at the same time, and one reads in OpenSSL what the other has written there. OpenSSL is not built with the sanitizer, so its locks are not seen. With what OpenSSL itself does left out (`ignore_noninstrumented_modules=1`), 36 runs reported nothing.

ThreadSanitizer is told that a worker and its tasks are not in order with each other, so that it sees where two tasks need a lock. The variables of the thread, which they share for that reason alone, are left out of its checks (`OF_THREAD`).

**What stage 3 leaves:** a change to a channel still wakes every task that waits for it; a name lookup, a file, and SQLite hold a worker for as long as they take, and get the others another after 10 ms; the loop of `serve_turns` is a thread of its own if `main` calls it. A program that starts more tasks that compute than there are processors gets as many threads, up to 256.

### 7.4 Stage 4 as built

- **The default.** A program uses tasks when `NEXUS_TASKS` is unset or anything but `0`. With `0` each task is a thread, by the code that was there before stage 1. On a system or a processor other than macOS and Linux on arm64 and x86-64, tasks are threads whatever the variable says.
- **What a program may notice.** After a wait a task may be on another thread, so a C library that keeps something for each thread must not be left in the middle by a wait. `main` stays on the first thread. This is in `std/README.md`, with the way back.
- **The checks have changed sides.** `cargo test` runs with tasks, and CI runs it a second time with `NEXUS_TASKS=0`. The scripts for h2spec and gRPC run both ways too.

**The loop of `serve_turns` stays on the thread that calls it.** The plan was to put it on a task. Measured on Linux arm64 in Docker, `examples/http` and `examples/http2`, `h2load`, one request at a time on each connection, 3 runs, thousands of requests a second:

| | threads | tasks, loop on `main` | tasks, loop on a task |
|---|---:|---:|---:|
| 4 processors, HTTP/2, 16 connections | 342 to 348 | 250 | 246 to 255 |
| 4 processors, HTTP/2, 256 connections | 323 | 282 | 282 |
| 4 processors, HTTP/2, 1,000 connections | 325 | 283 | 283 |
| the same, the longest wait | 1,067 to 1,246 ms | 6 to 7 ms | 36 to 46 ms |
| 4 processors, HTTP/1.1, 256 connections | 452 | 442 | 430 |
| 16 processors, HTTP/2, 16 connections | 281 to 310 | 344 to 364 | 329 to 355 |
| 16 processors, HTTP/2, 256 connections | 705 | 612 | 608 |

On a task it answers no more, and among 1,000 connections the longest wait is six times as long.

**What the new default costs.** Small requests over HTTP/2 on few processors: up to 28% fewer than with threads (first row; 15.2 µs of processor time for each against 11.5). The cause was not looked for then; section 7.5 has it, and the numbers since.

**What it gives**, beside the table and the gRPC numbers of `33-http2.md`: to start a task from another and wait for it takes 1.2 µs on macOS (Apple M4 Max; threads 5.6), and from `main` 6.0 to 6.4 (threads 5.6 to 5.8). `task.map` over 2,000 times 4 short tasks took 48.6 ms on Linux (threads 54.6 to 66), and computing in it is as fast as before. The HTTP server and the service with SQLite of `benchmarks/http.py` and `service.py`, asked from 16 connections on macOS, answer as many requests as with threads, within 4% on connections kept open (2 runs each way, in turns).

**Checked**, with the default and with `NEXUS_TASKS=0`: the whole suite on macOS arm64, Debian 13, and Ubuntu 26.04 (Linux arm64); h2spec and gRPC, with the results of before; the tests of the packages `jwt` and `sqlite`. With the default: the tests against PostgreSQL, MySQL, Redis, and a stand-in for AWS, and the service of `examples/service` while its database restarts. The tests of `task`, `sync`, `net`, HTTP, HTTP/2, WebSocket, and publish and subscribe under AddressSanitizer and ThreadSanitizer, both ways: nothing but the report from inside OpenSSL that section 7.3 describes. With threads it now comes in most runs of the tests of HTTP/2 over TLS (9 of 12, and 8 of 12 before stage 4), and never with what OpenSSL itself does left out (0 of 12).

### 7.5 Tuning: a task stays with its worker

The first tuning of speed, begun 2026-12-30, after the milestones. It started from what stage 4 had cost: small requests on 4 processors, up to 28% fewer than with threads.

**The cause**, counted for each request of HTTP/2 with 16 connections: threads made 3.5 calls of the system and tasks 5.6. Of those, 1.55 were `epoll_ctl` and 0.62 `futex`. The first is the question to the poller, asked anew for each wait, and more than one because the task had moved to another worker, whose poller had to take the socket over. The second is `malloc` and `free` waiting for each other: what one thread has allocated another one freed. Both come from tasks that move. As soon as two sockets were ready at once, a second worker was woken for one of them.

**What changed**, all in `compiler/src/tasks.c`:

- **A connection is watched once**, from its first wait to its end, and the poller tells of whatever is new (`EPOLLET`, `EV_CLEAR`). This is right only because every read and write of a connection, also under TLS, is tried before it waits. A listener and a UDP socket wait first, and are asked about each time as before. While `serve_turns` watches a quiet connection, the poller of the tasks does not.
- **A task whose socket is ready stays in the queue where it was found.** Another worker takes it only once it has waited for 0.1 ms. A task that was started, or woken by a lock or a channel, can be taken at once, as before (section 7.6 changed this for channels), so a program that computes in many tasks spreads as fast as it did.
- **One idle worker looks at the queues of the others** every 0.1 ms, as long as there is something in them.
- **A worker that was idle for 0.1 ms in all, while others had tasks waiting, takes over a connection for good.** Without this, 16 connections on 16 workers stayed as they had fallen, two or three on some and none on others, and there were 30% fewer requests than before the change.
- **A worker whose task goes on for more than a millisecond** does not come to its sockets. Another one that is at work looks at them, and the thread that watches the workers does so every millisecond instead of every five.

**Measured**, Linux arm64 in Docker, `examples/http` and `examples/http2`, `h2load` for a second, medians of 5 runs that take turns, thousands of requests a second:

| | threads | tasks before | tasks now |
|---|---:|---:|---:|
| 4 processors, HTTP/2, 16 connections | 344 | 248 | 349 |
| 4 processors, HTTP/2, 256 | 324 | 272 | 380 |
| 4 processors, HTTP/2, 1,000 | 315 | 268 | 352 |
| 4 processors, HTTP/2, 16, 32 at once on each | 1,584 | 1,367 | 1,605 |
| 4 processors, HTTP/1.1, 16 | 445 | 363 | 511 |
| 4 processors, HTTP/1.1, 256 | 444 | 434 | 631 |
| 4 processors, HTTP/1.1, 1,000 | 422 | 437 | 625 |
| 16 processors, HTTP/2, 1 | 59 | 60 | 59 |
| 16 processors, HTTP/2, 16 | 316 | 380 | 432 |
| 16 processors, HTTP/2, 64 | 812 | 661 | 773 |
| 16 processors, HTTP/2, 256 | 756 | 633 | 964 |
| 16 processors, HTTP/2, 1,000 | 690 | 677 | 928 |
| 16 processors, HTTP/2, 16, 32 at once | 3,003 | 2,945 | 2,910 |
| 16 processors, HTTP/2, 256, 32 at once | 3,768 | 3,634 | 3,750 |
| 16 processors, HTTP/1.1, 16 | 421 | 518 | 502 |
| 16 processors, HTTP/1.1, 64 | 1,201 | 964 | 1,105 |
| 16 processors, HTTP/1.1, 256 | 1,146 | 1,008 | 1,399 |
| 16 processors, HTTP/1.1, 1,000 | 987 | 1,048 | 1,514 |

With 4 processors the server had them to itself; with 16 it shared them with `h2load`. The rows that are 1 to 3% lower are within the spread of the runs. The longest wait among 1,000 connections stayed between 5 and 13 ms; with threads and 4 processors it is over a second. 1,000 connections that ask 20 times a second each cost 5 to 8% less processor time. Quick requests beside three connections whose handlers compute for 2 or 20 ms: the slowest 1% took 1.8 and 1.4 ms, against 2.2 and 3.3 before. `task.map` over 64 pieces of 2 µs to 1 ms takes as long as it did.

**What it leaves:** 64 connections on 16 processors are 5 to 8% behind threads. gRPC did not change (section 7.6).

**Checked:** the whole suite both ways on macOS arm64, Debian 13, and Ubuntu 26.04; a new test for the numbers of closed connections, which fails if a close is not told to the poller; the tests of tasks and of the network under AddressSanitizer and ThreadSanitizer. ThreadSanitizer found one flag of a task that two sides wrote; it is atomic now, and 56 runs of the test that showed it reported nothing.

### 7.6 Tuning: a task waits for its connection and its mail

The second tuning, 2026-12-30, for what section 7.5 left: messages in gRPC calls that stay open. With 512 of them on 8 connections the server answered 0.46 times as many as Go.

**The cause.** A message comes on the connection, goes to the task of its call, and the answer comes back as mail for the connection (`29-waiting-connections.md`). Only the loop of `serve_turns` could wait for both the socket and the mail, so its one thread read and wrote for every connection with open calls. It was busy 96% of the time, and the other processors waited for it.

**What changed:**

- **A task that has a connection with mail keeps it** (`std/net.nx`). After its turn it waits itself, for the socket and for mail, for up to 5 ms, and only then gives the connection to the loop. Who posts wakes the task and not the loop. A connection without mail goes to the loop at once, as before, and so does every connection with `NEXUS_TASKS=0`: a thread cannot wait for both.
- **The loop hands parts of bodies over too** (`std/net/http2.nx`), from 256 bytes on, as it did with requests. It read them itself before, since a task would have given the connection back at once.
- **A task that a channel or a change under a lock wakes goes behind those that can run on the same worker** (`compiler/src/tasks.c`). Another worker takes it only once it has waited for 0.1 ms. Who sends mostly waits soon for the answer, and then the two pass one processor to each other in place of waking a second one.

**Measured**, Linux arm64 in Docker with 16 processors, `examples/http2/grpc.nx` asked by the gRPC library of Go, medians of 4 runs of a second that take turns:

| | before | now | Go |
|---|---:|---:|---:|
| messages in 512 open calls on 8 connections, thousands a second | 650 | 1,462 | 1,394 |
| the 99th of 100 (ms) | 3.9 | 0.8 | 2.4 |
| messages in 64 open calls on 1 connection, thousands a second | 508 | 540 | 583 |
| processor time of the server for each (µs) | 3.8 | 1.4 | 2.1 |
| calls, 512 at once on 8, thousands a second | 426 | 434 | 298 |
| calls, 64 at once on 1, thousands a second | 132 | 131 | 128 |

Two tasks that send a value to and fro over two channels take 0.46 µs for the way there and back, and took 1.1. What has no mail did not change: HTTP/1.1 and HTTP/2 with 16 to 256 connections, on 4 and on 16 processors, are within 3% of before, and so is a message to 10,000 streams or WebSockets, within 5%.

In the whole benchmark (`33-http2.md`, section 8), which ran after it, the first row is 1,400 against 1,360 of Go.

**What it leaves:** 64 open calls on one connection are 7 to 9% behind Go. The client of `std/net/http2` with 64 open calls on one connection sends 10% fewer messages than in the benchmark before the tuning (488,000 a second against 545,000), for half the processor time (1.6 µs against 3.4): the task that reads and the tasks of the calls now share one processor. A task that keeps its connection holds its stack for up to 5 ms after the last message.

**Checked:** the whole suite both ways on Debian 13, Ubuntu 26.04, and macOS arm64; h2spec and gRPC, both ways; the tests of tasks and of the network under AddressSanitizer and ThreadSanitizer, 96 runs without a report. Two new tests in `std/net_test.nx`: one posts and writes about when the task gives its connection to the loop, and one ends 60 connections while 180 tasks go on posting to them. The first fails if the task never keeps its connection, and if it is not forgotten when it lets go.

## 8. When to give it up

Decided before stage 1, measured after stage 3 on Linux arm64 in Docker, against the threads of the same build:

- 100,000 tasks, each waiting on a connection of its own, in one program, in at most 16 KB each with the kernel's memory;
- the server of the HTTP benchmark answers at least 10% more requests a second with a connection for each, and no more than 5% fewer with kept connections;
- the six programs are no more than 2% slower;
- with one computing task for each processor, a task that was waiting answers within 50 ms;
- the suite and the sanitizers report nothing.

If one of these is not met after one round of work on what the measurement names, the tasks are taken out and threads stay. The pool of kept threads remains the result of M11.

**Measured 2026-12-30**, after stage 3 and one round of work on the lock (section 7.3), Linux arm64 in Docker, kernel 7.0.14, 16 processors:

| | Asked for | Measured | Met |
|---|---|---|---|
| 100,000 tasks, each on a TCP connection of its own | at most 16 KB each | 13.1 KB each, of which 8 KB the kernel's; 7 threads; each received what was sent to it | yes |
| HTTP benchmark, a connection for each request | at least 10% more | 78,000 against 59,000 a second, 32% more (7 runs) | yes |
| HTTP benchmark, kept connections | at most 5% fewer | 167,000 against 161,000, 4% more (7 runs) | yes |
| the six programs | at most 2% slower | at most 1.0% slower than before M11 (15 runs); `alloc` 6% faster | yes |
| a waiting task beside 16 that compute | within 50 ms | 5.9 ms at worst, in 20 runs of 300 waits | yes |
| the suite and the sanitizers | nothing | the suite: nothing. AddressSanitizer: nothing. ThreadSanitizer: nothing but one report from inside OpenSSL, which comes as often with threads (section 7.3) | yes |

The memory is that of the container of the server; the clients were in another. The 16 KB are for tasks that do no more than read: a handler that uses more of its stack holds more.

## 9. What the owner decided

On 2026-12-28:

1. **Build it**, and not stop at kept threads, which are simpler, one kind of task, and 29 KB and a thread for each task that waits.
2. **No checks in the code** (section 4), against the design that Go has, for the numbers of section 2.
3. **Linux before 6.13:** about 30,000 tasks and no more.
4. **Stage 1, then look again** before the others.

On 2026-12-30, with the measurements of sections 7.3 and 8 at hand: **stage 4**, tasks as the default.

## 10. Beside it: a borrow that the tasks of a group hold

M4 left open that `task.start` takes owned values only (`25-concurrency-threads.md`, section 10). This does not need light tasks and is not part of the stages above.

A sketch, for which the borrow checker was not read and which no review has seen: a call such as `task.lend(&group, &value, work)` that takes a loan on `value` which lasts as long as `group`. The end of a group waits for its tasks, so the value outlives them. The checker would need a rule it does not have: a value that holds a loan, and may therefore not be moved out of the scope of what it has lent. Reading only (`&`) could come first, since no value can be written through a `&` borrow and nothing new can race.

## 11. Not measured

A real handler on a task, and how much stack it uses: the 5.2 KB are for 2 KB of stack. The memory of a task with more stack in use than a read needs. More than 10,000 tasks on macOS, and there none of the speeds of section 7.3. A Linux before 6.13. The speed on a real x86-64, and on a machine with more than 16 processors. A service with a database or another service behind it.

---

# NEXUS — HTTP/2

Status: built, five stages, 2026-12-29 and 2026-12-30: `std/net/http2`, a server that takes the handlers of `std/net/http` and answers HTTP/2 and HTTP/1.1 on one port; `std/net/https2`, the same over TLS, which browsers speak; what gRPC needs of a server, a body that is read as it comes and header fields after the body of an answer; and a client, over TLS and without it. This is M6 in `24-production-plan.md`. The frames are read and written by the C library nghttp2, which the owner chose over writing the protocol. Sections 1 to 6 say what it is and why; section 7 what was checked, with the result of h2spec; section 8 its speed beside Go and beside HTTP/1.1, and where the time goes; section 9 the stages; section 10 what it does not do. The measurements were made while a task was a thread unless `NEXUS_TASKS` was set. Since then tasks that share threads are the default (`31-light-tasks.md`): what is said here of `NEXUS_TASKS` is what a program does now, and what is said of threads is what it does with `NEXUS_TASKS=0`.

## 1. What is missing without it

A proxy in front of a NEXUS service speaks HTTP/2 to browsers, and HTTP/1.1 to the service. That is enough for a site. It is not enough for a service that is asked by other services over HTTP/2 without a proxy, for gRPC, which has no other form, or for a program that is to be reached by browsers with nothing in front of it. In HTTP/1.1 one connection answers one request at a time; in HTTP/2 it answers many beside one another. The same holds for a program that asks others: `http.get` opens a connection for every request, and a service that has only HTTP/2, as every gRPC service, could not be asked at all.

## 2. What a program writes

The same handler, given to another `run`:

```
import "std/net/http"
import "std/net/http2"

fn hello(request: &mut http.Request) -> http.Response {
    http.text(200, "hello")
}

let mut router = http.router()
http.route(&mut router, "GET", "/hello", bound(hello))
http2.run(listener, http.handler(router), http2.limits())
```

Over TLS, with the settings that `tls.server` of `std/crypto/tls` made from a certificate and its key:

```
https2.run(listener, http.handler(router), http2.limits(), config)
```

Both answer HTTP/1.1 on the same port, as `http.run` and `https.run` do. The router, the middleware, gzip, `http.streamed`, and `http.events` work the same in both versions. `examples/http2/server.nx` is a whole server, and `examples/http2/tls.nx` one over TLS.

What a handler can tell apart:

- the header `host` is what the client sent as `:authority`, and header names are in small letters, as HTTP/2 has them. `http.header` never looked at capitals;
- `cookie` that came in several parts is one header, joined with `; ` (RFC 9113, 8.2.3);
- `http.switch_protocols`, and so WebSocket, is answered with 500 and a line on stderr over HTTP/2, which has no status 101. Over HTTP/1.1 it works on the same port, and a browser opens a connection of HTTP/1.1 for a WebSocket by itself;
- header fields of an answer that HTTP/2 does not have (`Connection`, `Keep-Alive`, `Transfer-Encoding`, `Upgrade`, `Proxy-Connection`) are left out, and the names of the others are written in small letters.

**A body that is read as it comes.** A handler gets its request when all of it is here. A server can ask for some requests earlier, as soon as their header fields are here, and the handler then reads the body while the client sends it:

```
fn is_upload(request: &http.Request) -> bool {
    string_eq(&request.path, &string_from("/upload"))
}

fn upload(request: &mut http.Request) -> http.Response {
    let mut body = http.body(request)
    let mut piece = string_new()
    let mut length: i64 = 0
    loop {
        match body.read(&mut piece, 65536) {
            Result.Ok(count) => {
                if count == 0 {
                    break
                }
                length += count as i64
                piece = string_new()
            },
            Result.Err(_) => return http.status_only(400),
        }
    }
    let mut answer = string_new()
    string_push_int(&mut answer, length)
    http.respond(200, "text/plain", answer)
}

let mut limits = http2.limits()
limits.early = Option.Some(bound(is_upload))
```

`http.body` gives an `io.Reader` for any request, one that came whole and one of HTTP/1.1 too, so such a handler works for all of them. A read waits for `each.body_time` at most, or as `http.body_within` says, and its error tells a wait that was too long (`net.timed_out`) from a rest that will not come. The reader may be moved to a task that reads on after the handler has given its answer, and so a client and a server can talk both ways at once.

**Header fields after the body of an answer**, for what is known only at the end:

```
let mut response = http.streamed(200, "text/plain", box)
let after = http.trailers(&mut response)
// later, in the task that posts the body
http.add_trailer(&after, "checksum", &sum)
net.finish(&to)
```

Over HTTP/1.1 the body then goes in chunks and the fields after the last one, where many clients and proxies drop them. HTTP/1.0, the answer to `HEAD`, and a status without a body have no place for them.

**gRPC** is these two together. `examples/http2/grpc.nx` answers its four kinds of calls. It gives messages back as they came: there is no protobuf in the standard library and no code made from a `.proto` file, so a real service has to read and write its messages itself.

**The client.** One `Client` for a program, shared by its tasks:

```
import "std/net/http2"
import "std/net/https2"

let client = shared_new(https2.client(http2.client_options()))
let answer = http2.get(&*client, &string_from("https://example.com/"))?
```

It keeps one connection to each server, opened when first needed, and the requests of all tasks go beside one another on it. `get` and `fetch` take and give what `http.get` and `http.fetch` do, with the whole answer. `https2.client` offers both versions in the handshake, and a server that has only HTTP/1.1 is asked in that, with a connection for each request. `http2.client` is for servers without TLS, which have to be known to speak HTTP/2; it needs no OpenSSL, and refuses a URL of `https://`. `https2.client_with` takes a `tls.Config`, for a root of one's own or a certificate to show. `examples/http2/client.nx` asks for several pages at once.

For a body that is sent as it is made and an answer that is read as it comes there is `open`:

```
let box = net.mailbox(65536)
let to = net.sender(&box)
let call = http2.open(&*client, "POST", &url, &headers, box)?
net.post_within(&to, message, 10 * time.SECOND)
net.finish(&to)
let mut response = http2.answer(call)?
let after = http.trailers(&mut response)
let mut body = http.answer_body(&mut response)
// read `body` to its end, and then
let fields = http.trailer_fields(&after)
```

Both sides can go on at once, which is what a call of gRPC is. Even a request without a body is sent whole only with `net.finish`. Whoever lets go of the call, of its answer, or of the body before the end ends it, and the server is told. `tests/grpc/client.nx` makes the four kinds of calls of gRPC this way, by hand as the server above.

An error says whether the server has done nothing with the request (`http2.untouched`): it was refused, or came after the last one that the server took before it closed the connection. Such a request may be sent again whatever it asks for. `fetch` does so by itself, up to nine times: at once, and then after pauses that grow from 5 milliseconds, together one to three seconds. Any other request is sent once.

## 3. Why a library, and how it is held

nghttp2 is the library that curl and the HTTP/2 of Apache use. It keeps the states of the streams, HPACK, and flow control, which is where a first version of our own would have its faults. What it costs is a library to install: a program that imports `std/net/http2` needs nghttp2 with its header and `pkg-config` to build, and no other program does.

It is used in memory: bytes go in (`nghttp2_session_mem_recv`) and bytes come out (`nghttp2_session_mem_send`). It never sees a socket, never waits, and starts no thread. So the waits are those of `std/net`, a connection waits as one of HTTP/1.1 does, and all of it works the same with tasks that share threads, where a C call that blocks holds the thread of other tasks.

| Where | What |
|---|---|
| `std/net/http2.c`, about 880 lines | what nghttp2 leaves to a server: the header fields and the body of each request, what is still to be sent of each answer, and the limits of section 5 |
| `std/net/http2_client.c`, about 450 lines | the same for a client: requests, answers, and what is new of them |
| `std/net/http2.h`, about 100 lines | what both use: a buffer that grows, a list of header fields, and frames as bytes to send |
| `std/net/http2.nx`, about 3,000 lines | the server: the version of a connection, its turns, the handlers and their queue, requests and answers; and from line 1,670 on the client: its connections, the tasks that carry them, and those who wait |
| `std/net/https2.nx`, about 70 lines | TLS on the connections. It is a module of its own so that only a program that uses both needs OpenSSL and nghttp2 |

nghttp2 lets pass a frame for a stream that has closed, because it does not keep who closed it. `http2.c` reads the head of each frame as well and remembers the last 128 streams, so that a client that goes on after its own end is told `STREAM_CLOSED`, one that uses a stream it has passed over `PROTOCOL_ERROR`, and one that has not yet seen the server's end of a stream nothing. The same place counts `CONTINUATION` frames, which nghttp2 before 1.61 does not.

The functions of nghttp2 with `ssize_t` are used, which newer versions mark as old and still have: the ones that replace them are not in the nghttp2 of Ubuntu 24.04.

## 4. How it works

**A connection** is one of `net.serve_turns`. A turn does everything that can be done now, in rounds: it takes the answers that handlers have given and what was posted to answers that are sent as they are made, writes, reads what has come, and gives requests to handlers. On the loop it never waits, reads 16 KiB and writes four times 64 KiB at most, and then asks for a thread, so that no client holds the others. On a thread it waits only when every request is answered: for the next one, for `park_after` (5 ms), as HTTP/1.1 does.

**Which version** a connection speaks is settled once, before its first request.

- *Over TLS* by the handshake (ALPN): the server has `h2`, `http/1.1`, and `http/1.0`, in this order, and takes the first that the client offers too. A client that offers nothing gets HTTP/1.1, and one that offers only others is refused in the handshake. With a cipher of TLS 1.2 that RFC 9113 rules out (9.2.2: no key made for the connection, or no AEAD) `h2` is passed over, and the client gets HTTP/1.1 instead of a connection that it may end. TLS 1.3 has no such ciphers.
- *Without TLS* by the first bytes. A client of HTTP/2 starts with 24 fixed bytes (RFC 9113, 3.4), and anything else is HTTP/1.1. The bytes may come one at a time; as long as they could be either, the server waits, for `head_time`. The connection then keeps the state of one of the two, and the code of HTTP/1.1 is that of `http.run` (`http.talk`, `http.talk_on`).

A connection that is opened before there is a request for it, as browsers and proxies do, may stay quiet for `idle_time`, as under `http.run`. Over TLS with `h2` a client says its first bytes with the handshake, and has `head_time` for them.

**A request** is given to its handler once it is whole, its body among it, as in HTTP/1.1. A handler that fails is answered with 500, on its stream alone.

**An early request.** When the header fields of a request are here and its body is not, `early` of the limits is asked, if the program gave one. If it says yes, the handler is called now, in a task of its own, because it will wait for its client. The function gets the request without its body and runs on the thread that reads for every connection, so it only looks. If it fails, that is said on stderr and the request comes whole.

What comes of an early body goes into a buffer between the connection and the reader, and the client gets room for more only as that is read (section 5). A reader that has taken 16 KiB wakes the connection for it. A body whose reader is dropped is thrown away as it comes. When the client resets the request or goes, the next read is an error, after what had come before is read. When the answer has been sent whole and the body has not ended, the client is told that the rest is not wanted, and reads fail.

**Quick handlers cost no second thread.** The thread that has read requests lets go of the connection (`Turn.Beside` of `std/net`), calls their handlers one after the other, takes the connection back, and writes all the answers at once. If it is not back within a millisecond or two, the loop takes the connection: each request that no handler has yet gets a task of its own, and the connection reads and writes on. So a slow handler delays the other requests of its connection by a millisecond or two, and those of other connections not at all: a quick request that came 300 times right behind one of 10 ms was answered after 0.3 ms (median), 1 ms (99 of 100), and 4.3 ms at worst. While most handlers of a connection take longer than a millisecond, the thread is not tried first, and each request has a task at once.

**The queue.** There are never more handlers at once than `handlers`, those on the threads of connections among them. What goes beyond that waits in one queue for the whole server, and whoever has answered takes the next request from it. Where tasks share a few threads, one that has called handlers for a millisecond lets the others run before the next. A request whose client goes, or resets it, before its turn came leaves the queue with its body at that moment.

**An answer** goes into a list of the connection. If the connection has gone on without the thread, an empty message to its mailbox wakes it. No thread waits for a handler.

**An answer that is sent as it is posted** (`streamed`, `events`) has a mailbox of its own, and a connection may have as many of them as it has streams. `std/net` had one mailbox for a connection; `net.also_wake(conn, &box)` ties more to it. A mailbox is emptied only when its client has taken what was there before, so what waits for a slow reader is bounded by the mailbox, and `net.post` says no when it is full.

**Priorities.** The streams of a connection get its room in turns, a frame each. What a client says of priorities is not followed: the scheme of RFC 7540 is gone from RFC 9113, and the server says so with `SETTINGS_NO_RFC7540_PRIORITIES`; that of RFC 9218 would let a client name one stream before the others.

**The end.** After `net.stop` each connection sends two `GOAWAY`, since stage 3 of M12: the first only says to ask no more, and the second, when the client has shown with the answer to a `PING` that it knows, or after `drain_time`, names the last stream that is served (`34-running-it.md`, section 7). What has come until then is answered, and a request that has begun to come may come to its end. `http.events` end. An answer of `streamed`, and an early request whose body has not ended, have `write_time` and are then cut with `CANCEL`, since a handler may have done a part of the work. A request that comes after the second `GOAWAY` is not read, since the client will send it to another server. Then the server ends its side and reads what still comes until the client has closed, for one second at most: to close at once with bytes unread would reset the connection, and `GOAWAY` could be lost. For this `std/net` has `Turn.WaitOrStop`: a connection that `net.stop` does not close but gives a turn. A server that ends because its task was asked to stop (`task.stop`) closes its connections at once, as that of HTTP/1.1 does.

**The client** has one task for each connection, and that task alone touches the socket and nghttp2. It has to be one: OpenSSL does not let one task read a connection while another writes it, and nghttp2 is not made for two either. Whoever asks puts an order on a list, wakes the task by its mailbox, and waits for a reply of its own. No lock is held while anybody waits for the network. The task is `net.drive`, the turns of `serve_turns` for a connection that the program opened. It reads also while the server takes nothing of what it is sent, because a server may wait for that before it takes more.

- *Tasks that ask a new server at the same moment* open one connection: the first connects, the others wait for it, and if it fails all of them get its error. The next request tries anew.
- *More requests than the server takes at once* (`SETTINGS_MAX_CONCURRENT_STREAMS`) wait in the client, in their order. nghttp2 would take them and keep them for itself, where they could not be told that they were never sent.
- *The first request goes out with the first bytes* and does not wait for the settings of the server. One that the server has no place for is then refused, and sent again.
- *When the server says `GOAWAY`*, the requests that it still answers go on, those after the last one that it names are sent again on a new connection, and the old one is closed after its last answer.
- *When the time of a request is over* and the server has said nothing at all since it was sent, the connection may lead nowhere, as after a firewall has forgotten it. New requests get a new connection, and those that are on the old one may still be answered.
- *`100 Continue`, `103 Early Hints`*, and other answers before the answer are passed over.

## 5. The limits, and where they come from

### Of the server

Every value is a field of `http2.Limits`, except where the table says "fixed". `streams` and `handlers` below 1 are 1. Those of `http.Limits` are in the field `each` and mean the same as for HTTP/1.1.

| Against | Limit | Value | What happens | From |
|---|---|---|---|---|
| Many requests at once | `streams` | 100 | nghttp2 refuses the stream (`REFUSED_STREAM`), or ends the connection if the client knew | RFC 9113, 6.5.2: not below 100. nginx has 128, Go 250 |
| Rapid reset (CVE-2023-44487): a request is reset as soon as it is sent, so it never counts as open while its handler works | `streams`, also for the handlers | 100 | a request beyond 100 handlers of the connection that still run is refused, whatever became of their streams | Go, since the CVE: no more handlers than streams |
| The same, and resets that a client provokes from the server (CVE-2025-8671) | `resets`, `resets_second` | 1000, and 33 more each second | `GOAWAY` with `ENHANCE_YOUR_CALM` | the numbers of nghttp2, whose own limit is switched off so that this one holds; here both sides count, and every error code. 0 is no limit |
| Handlers of all connections together | `handlers` | 1024 | a request waits for its turn | the 1024 of HTTP/1.1, where a connection has one handler |
| Header fields that are too long | `each.head` | 8 KiB, and 32 bytes for each field | 431; the server says the limit in `SETTINGS_MAX_HEADER_LIST_SIZE` | RFC 9113, 6.5.2, for the count; 8 KiB as in HTTP/1.1. Go has 1 MiB |
| A few bytes that stand for long header fields (HPACK) | fixed | 8 times `each.head` | `ENHANCE_YOUR_CALM`; what is over the limit is never kept | Go closes when a block is far over its limit |
| `CONTINUATION` without end (CVE-2024-27316, CVE-2024-28182) | fixed | 8 frames | `ENHANCE_YOUR_CALM` | nghttp2 since 1.61 |
| A body that is too long | `each.body` | 1 MiB | 413, when `content-length` says so or as it comes; the rest is not wanted (`RST_STREAM` with `NO_ERROR`). It does not hold for an early body, whose handler stops reading when it has had enough | as in HTTP/1.1 |
| Many bodies at once | `bodies` | 8 MiB for a connection | `REFUSED_STREAM`: nothing was done, the client may send it again. Early bodies count with what of them is not read; near the limit the client gets no more room instead | a choice made here: 8 bodies of the most size |
| `PING`, `SETTINGS`, `PRIORITY`, `WINDOW_UPDATE`, empty `DATA` without end | `overhead` | 1 MiB: the bytes that came may be 8 times what was of use and this together | `ENHANCE_YOUR_CALM`, after 8 MiB of nothing else | nginx, the same rule and number |
| Answers to those that are not read | fixed, in nghttp2 | 1000 | the connection is closed. Nothing is read either while a client does not take what it is sent | nghttp2's default; Go has 10,000 |
| Small faults and frames without use, such as those of an unknown kind | fixed, in nghttp2, newer versions | 10,000, and 330 more each second | the connection is closed | nghttp2's default (seen in 1.71; 1.59 has none) |
| Settings in one frame | fixed, in nghttp2 | 32 | the connection is closed | nghttp2's default |
| A client that stops inside its header fields, or after the first bytes of HTTP/2 | `each.head_time` | 10 s | `GOAWAY`, closed | as in HTTP/1.1. Go waits 10 s for the first bytes |
| A handshake of TLS that does not end, or first bytes that could still be either version | `each.head_time` | 10 s | closed | as in `https.run` |
| A client that says nothing at all | `each.idle_time` | 60 s | closed | as in HTTP/1.1 |
| A body that does not come | `each.body_time` | 30 s, for an early body for each read | 408; for an early body the read gives an error, and the handler says the answer | as in HTTP/1.1 |
| A client that does not read, or gives no window | `each.write_time` | 30 s for each answer that waits, and as long again while the connection took 1 MiB or more in that time (fixed): about 35 KB in a second | the answers are given up, each with `CANCEL`, and the connection is closed; if the system took the last bytes into its own buffer, the connection is a quiet one from then on and ends by `idle_time` | 30 s as in HTTP/1.1; the 1 MiB is a choice made here, the window of a stream |
| A connection with no request on it | `each.idle_time` | 60 s; `PING` does not lengthen it | `GOAWAY`, closed | as in HTTP/1.1 |
| Connections | `each.connections` | 1024 | closed at once | as in HTTP/1.1 |

The windows of flow control are 1 MiB for the connection and as much as a body may be, 1 MiB at most, for a stream, the numbers of Go. They do not limit memory, because a body is kept until it is whole: `bodies` does. HPACK has the table of 4 KiB that RFC 9113 starts with, on both sides.

**Early bodies are held by the windows.** The window of the stream is given back only as the handler reads, so what waits of one body is at most its window. The window of the connection is given back at once, so that a handler that does not read stops its own request and no other, for as long as `bodies` has place for one more full window of the connection. Beyond that it too is given back only as handlers read. Then one slow handler can hold up the other bodies of its connection, and the memory stays within `bodies`.

**What one connection can hold in memory** at the defaults: 8 MiB of bodies, 100 heads of 8 KiB, and the answers that its client has asked for and not taken. The size of an answer is the program's: a handler that gives 10 MiB lets one connection hold 1,000 MiB. A client that takes nothing holds them for 30 seconds. One that takes 1 MiB in each 30 seconds, on purpose, holds them for as long as that lasts, about 8 hours for these 1,000 MiB: that is the price of not cutting a client that reads steadily, of whom 100 answers of 1 MB at 3 MB in a second used to be reset. After `net.stop` nobody gets more time, so that the server ends. A program with large answers lowers `streams` or sends them with `http.streamed`.

### Of the client

A client chooses whom it asks, but a server may be broken, or not the one that was meant. The first five are fields of `http2.ClientOptions`.

| Against | Limit | Value | What happens |
|---|---|---|---|
| A server that does not answer | `wait` | 30 s for connecting with the handshake, and again for a request with its answer; with `open` for the header fields, and then for each read | an error (`net.timed_out`), and the server is told that the answer is not wanted (`CANCEL`) |
| An answer that is too long | `most` | 16 MiB, for `get` and `fetch` | an error; the other requests go on |
| Header fields that are too long | `head` | 64 KiB, with 32 bytes for each field, those before and after the body together; the server is told | an error; with 8 times as much the connection ends |
| A connection that nobody uses | `idle_time` | 45 s, less than the 60 s of our server and the 75 s of nginx, so that the client closes first as a rule | closed |
| A server that is gone while calls stay open | `ping_after` | off | `PING` after so long without a word, and without an answer in the same time again the connection ends |
| An answer that is not read | fixed | 4 MiB for each call of `open`, the window of its stream, as in Go | the server has to wait. The connection has a window of 1 GiB, given back at once, so a call that nobody reads holds no other |
| A server that takes nothing of what it is sent | fixed | 30 s | the connection ends |
| `CONTINUATION` without end, and frames of no use | fixed | 8 frames; 8 times what was of use and 1 MiB together | the connection ends, as in the server |
| A push | fixed | not allowed (`SETTINGS_ENABLE_PUSH` 0) | the connection ends, with `PROTOCOL_ERROR` |

What one connection can hold in memory is so 16 MiB for each `fetch` that runs and 4 MiB for each call of `open`.

## 6. Changes to `std/net` and `std/net/http`

- `net.also_wake`, `take_from`, `box_ended`: more than one mailbox for a connection.
- `Turn.Beside(work)`: a thread that does short work for its connection without holding it (section 4). While a thread uses it, the loop looks every millisecond instead of every 50; a server that does not is not changed.
- `Turn.WaitOrStop(time)` and `net.stopping()`: a connection that has something to finish when the server stops.
- `http.received`, `answer_to`, `take_stream`, `beats`: what a server of another version of HTTP needs to call a handler and to send what it gives. Targets are read by the same code as in HTTP/1.1, so a path means the same in both.

- `http.talk`, `talk_on`: a connection of HTTP/1.1 in a server that speaks another version too.
- `net.post_within(&to, message, wait)`: a `post` that waits for room, for a task that makes messages faster than its client reads them.
- `http.body`, `body_within`, `trailers`, `add_trailer`: section 2. For a server of another version of HTTP: `inflow`, `comes_by`, `pour`, `break_off`, `drained`, the end of a body that the server fills, and `take_trailers`, `trailer_fields`.
- `net.drive`: the turns of one connection that the program opened, for a client that carries the requests of many tasks.
- `http.answer_body`: the body of an answer that comes as it is read. For a client of another version of HTTP: `answered`, `answer_comes_by`, `put_trailers`, `is_method`, and `authority`, the host of a URL as a request names it. `http.fetch` uses the last one now too: it named an address of version 6 without its brackets.
- A handler that gives on an answer of the client that is still coming is answered with 502, and stderr says why: its body has to be read and sent.
- `nxnet_arrived`, inside the module: how many bytes wait unread, by which the loop leaves a connection to a thread (section 8).

The server of HTTP/1.1 does what it did, and its speed did not change: 306,000 requests a second at 16 connections, 308,000 before.

## 7. What was checked

**h2spec** 2.6.0 (`scripts/test-h2spec.sh`, which CI runs on Linux, without TLS and with it, with tasks that share threads and with `NEXUS_TASKS=0`) has 146 cases. Over TLS, and in stage 1 also without it:

| nghttp2 | Where | Passed | Failed |
|---|---|---:|---|
| 1.68.0 | Ubuntu 26.04, arm64 | 144 | the two below |
| 1.71.0 | macOS arm64 | 144 | the two below |
| 1.64.0 | Debian 13, arm64 | 145 | the first |
| 1.59.0 | Ubuntu 24.04, arm64 | 145 | the first |

1. *5.3.1, case 2: a `PRIORITY` frame that makes a stream depend on itself* is to be answered with `PROTOCOL_ERROR`. The rule is in RFC 7540; RFC 9113 took it out with the scheme of priorities, and says of the fields of this frame only what they are (6.3). The frame is ignored.
2. *6.9.1, case 3: `WINDOW_UPDATE` frames that take the window of a stream above 2^31-1* are to be answered with `RST_STREAM`. nghttp2 1.68 and 1.71 end the connection, with `GOAWAY`. RFC 9113 has a server end "either the stream or the connection" there (6.9.1), and lets it treat any error of a stream as one of the connection (5.4.1).

The tool goes by the older RFC in the first, and in the second asks for one of two ways that are allowed. Neither is worked around.

Without TLS one more fails since stage 2: *3.5, case 2, an invalid connection preface*. The port speaks HTTP/1.1 too, so a client that starts with neither is answered with a 400 of HTTP/1.1 and closed. RFC 9113 asks for the end of the connection and lets `GOAWAY` be left out, since such a client is not speaking HTTP/2 (3.4). The tool reads the 400 as a frame and does not see that the connection ends; a test of the module does.

The first run had 9 failures; the other 7 were frames after the end of a stream, a `PRIORITY` frame on stream 0, and a stream below one that was open, which `http2.c` now sees for itself (section 3).

**nghttp2 1.67 and 1.68**, the second of which is the one of Ubuntu 26.04, also end the connection for a request with a `connection` field, or any other field that is not allowed, where the versions before and after them reset its stream only. The other requests of that connection end with it. RFC 9113 allows both, since a malformed request is an error of a stream (8.1.1) that may be treated as one of the connection (5.4.1). It matters behind a proxy that sends the requests of many clients on one connection and forwards such a field. It cannot be changed from here: these two versions end the session (`nghttp2_session_terminate_session` in `inflate_header_block`) without asking the program first, and the only way around it is to switch off the checks of nghttp2 and write them again. Version 1.69 went back to an error of the stream, so the way out is a newer nghttp2.

**The tests of the module** (`std/net/http2_test.nx`, 41, which `cargo test` runs) speak the protocol frame by frame: every row of section 5 but the three that are fixed in nghttp2 and the count of connections; requests, answers, `HEAD`, trailers, `100-continue`; handlers beside one another, slow ones among quick ones; two large answers that share a connection; the window; two streams of events on one connection; a stop with a handler that runs, half a request, and a quiet client; both versions on one port, with the first bytes one at a time, connections opened ahead, and a stop before the version is known. Nine are of stage 3: a body that is answered as it comes, fields after a body in both versions, a body that nobody reads beside others that go on, the limit that early bodies have together, a body that does not end, a handler that answers without reading, what is not early, many that talk at once, and padding. Each read has an end of 10 seconds and each test one of 60.

Over TLS (`std/net/https2_test.nx`, 5): each list of protocols that a client may offer, and none; three ciphers of TLS 1.2, one of them ruled out; bodies longer than a record in both versions; a WebSocket on the same port; the time of a handshake, quiet connections without a thread, and a stop.

One more test is in `cargo test` (`connections_get_their_turn_when_handlers_share_a_thread`): clients that never stop asking a server whose tasks share a thread, where a task that did not let go of its thread once left 62 of 64 connections without an answer.

**The tests of the client** (`std/net/http2_client_test.nx`, 24) ask the server of this module and one that is written there frame by frame, so that it can be a bad one. With the first: whole answers and what a request has in it; bodies of 5 MB both ways; 1,000 requests of 40 tasks on one connection that takes 8 at once; a call where both sides talk; times; a connection that goes quiet, a server that stops and starts again, and a client that ends while calls wait. With the second: requests that are refused, reset, or cut, and which of them are sent again; `GOAWAY` with a request before and one after the last; header fields that are too long; floods; seven answers that break the protocol; `103`; an answer before the body is sent; a server that says nothing; `PING`; calls that are let go; and the windows in both directions. Three more are over TLS (`https2_test.nx`): one connection for all, a certificate that nobody has signed, and a server that has only HTTP/1.1.

They found three faults: requests that waited to the end of their time after the client itself had ended the connection, because the server broke the protocol; a silent server that was now and then taken for one that had answered, because the clock was read twice; and requests that were refused together and came back together, until their tries were used up.

They pass with the leak check, with AddressSanitizer, and with ThreadSanitizer, each with threads and with `NEXUS_TASKS`, on Linux arm64 (with TLS, ThreadSanitizer reports a race inside `libcrypto`, which is not built with it, when two threads make TLS contexts at the same time; with what OpenSSL itself does left out it reported nothing in 8 runs of 8); on macOS arm64 the sanitizers ran for stage 1, and the leak check for both. nghttp2 itself is not built with the sanitizers. On x86-64 they had not run when this was written; CI does.

**gRPC** (`scripts/test-grpc.sh`, which CI runs on Linux, with tasks that share threads and with `NEXUS_TASKS=0`): `examples/http2/grpc.nx` against version 1.86.0 of the gRPC library of Go, which nobody of this project wrote. The four kinds of calls, empty messages and one of 3 MB; one of 5 MB, which is refused with its status; a method that is not there; 10,000 messages one way, 100 MB each way in one call, 360 calls at once on 4 connections; calls that are given up and calls with a deadline; a call that is not read beside others that are; and a server that stops while calls run. All of it is as the library expects. h2spec has the same result with every request early as with none.

**The client against servers of Go** (the same script; `tests/grpc/client.nx` and `tests/grpc/server`): the gRPC library, with the four kinds of calls and what is said above of the server, 300 calls at once on one connection, 200 that are let go, and one that is not read beside others; and `net/http` over TLS and without it, with bodies of 5 and 10 MB, header fields after a body, `HEAD`, an answer before the body is sent, `103`, an answer that is cut, 400 requests at once where Go takes 250, and 400 to a server that ends its connection after every answer. In that last one, with 20 tasks at once, one request of 8,000 used up its ten tries and got the error that says that it may be sent again; the script has 8 tasks. Four sites of the web, with OpenSSL and the roots of the system, answered over HTTP/2 too.

**Other clients.** Chrome: a page and 30 requests of its script over `h2` on one connection, and a WebSocket on the same port. `curl` over TLS in both versions, and with TLS 1.2 and a cipher that is ruled out, where it gets HTTP/1.1. `curl --http2-prior-knowledge`, alone and with 20 requests of a second each on one connection, which were answered in 2 seconds; `h2load`, 1,800,000 requests with no failure.

What the tests found in this code, among others: a turn that ended while there was more to send and room for it, so that the rest never went; a time that had passed and whose answer waited for the next bytes of the client; and with nghttp2 1.59 a connection that ended without `GOAWAY`.

**A review that tried to break it** found six more, each held by a test now: requests of clients that had left stayed in the queue with their bodies (866 MB after 120 connections); handlers ran for requests after the last one that `GOAWAY` names; an answer sent as it is posted could stop for good when a turn used up its rounds; `streams` of 0 refused everything; nghttp2's own limit on resets came before that of the program, and resets with the code 0 were not counted; and two failed starts of a thread could leave a request with nobody to answer it. The last cannot be brought about from outside any more, and its test holds only that requests are answered when the system has no thread.

**A second review**, of the faster form of section 8, checked that each answer belongs to its request, in millions of them, and found none wrong, missing, or given twice. It found one fault, held by a test now: a request whose client closed right after sending it was not run.

## 8. Its speed, and where the time goes

**Beside Go**, stage 5, measured again on 2026-12-30 after the tuning of tasks (`31-light-tasks.md`, sections 7.5 and 7.6) by `benchmarks/http2.py`: Go 1.27.5 with `net/http` and version 1.86 of the gRPC library, everything with the settings it has when nobody sets any, in one container on Linux arm64 (Apple M4 Max, 16 processors). Each number is the median of 5 runs of a second that take turns, after half a second to warm up. Who asks runs on the same machine. All numbers, with TLS, the slowest and fastest runs, and memory, are in `benchmarks/results/linux-arm64-docker/http2.md`.

The server without TLS, asked by `h2load`:

| Connections × at once on each | Threads, a second | Tasks, the default | Go | Processor time for each: threads, tasks, Go (µs) | 99th of 100: threads, tasks, Go (ms) |
|---|---:|---:|---:|---:|---:|
| 1 × 1 | 59,000 | 59,000 | 39,000 | 8.9, 8.9, 21 | 0.03, 0.03, 0.06 |
| 16 × 1 | 329,000 | 419,000 | 73,000 | 16, 15, 53 | 0.14, 0.10, 1.7 |
| 256 × 1 | 700,000 | 886,000 | 310,000 | 13, 12, 27 | 0.84, 1.7, 4.9 |
| 1,000 × 1 | 644,000 | 849,000 | 408,000 | 15, 11, 25 | 2.0, 4.9, 11 |
| 16 × 32 | 1,559,000 | 1,673,000 | 264,000 | 3.2, 3.3, 31 | 0.49, 0.46, 9.9 |
| 256 × 32 | 1,753,000 | 1,742,000 | 520,000 | 3.5, 3.5, 23 | 4.0, 4.0, 203 |
| 16 × 1, 100 kB there and back | 116,000 | 115,000 | 7,300 | 56, 61, 351 | 0.43, 0.34, 5.8 |

So it answers 1.5 to 6.3 times as many small requests as Go. Over TLS 1.3 it is 1.4 to 6.3 times, and with the server on 4 processors 1.5 to 8.3 times. With bodies of 100 kB it is 16 times without TLS, and 7 times over it. Why Go is that far behind there was not looked for.

gRPC is closer. The server of `examples/http2/grpc.nx`, asked by the client of the Go library, and the client of `std/net/http2`, asking the servers of Go, beside what Go does in its place:

| Against Go (1.00x) | Server, threads | Server, tasks | Client, threads | Client, tasks |
|---|---:|---:|---:|---:|
| `GET`, 1 at once | | | 0.85x | 1.25x |
| `GET`, 64 on 1 connection | | | 0.82x | 0.97x |
| `GET`, 512 on 8 | | | 0.81x | 1.02x |
| a gRPC call, 1 at once | 0.88x | 0.91x | 0.82x | 0.94x |
| a gRPC call, 64 on 1 | 0.57x | 1.02x | 0.46x | 0.82x |
| a gRPC call, 512 on 8 | 0.27x | 1.40x | 0.61x | 0.70x |
| a message in an open call, 1 at once | 1.03x | 0.99x | 1.09x | 1.10x |
| a message in an open call, 64 on 1 | 0.27x | 0.91x | 0.29x | 0.83x |
| a message in an open call, 512 on 8 | 0.16x | 1.03x | 0.60x | 0.92x |

The work is not the same: the library of Go reads and writes protobuf, and NEXUS, which has none, gives the bytes back as they came. That is in favour of NEXUS.

**What the measurement names.**

- *gRPC with threads.* Every open call is a thread, and at 512 calls the server does 16 to 27% of what Go does. With tasks it is 103 to 140%.
- *gRPC messages at 512 calls* were the one place where the server with tasks was far behind, at 0.46x: the one thread of `serve_turns` read every message and wrote every answer of all connections. Since then a task that has a connection waits for its messages itself (`31-light-tasks.md`, section 7.6), and it is 1.03x.
- *Many calls on one connection* have one task that reads and writes for all of them. There the server is at 0.91x with messages and the client at 0.83x, with less processor time for each than Go (1.5 and 1.6 µs against 2.1 and 2.2). The client had 0.95x before the tuning, for twice the processor time.
- *A gRPC call by the client* is at 0.70x to 0.94x with tasks. Its processor time is that of Go or less with up to 64 calls at once, and 20 µs against 13 with 512 on 8 connections. What holds it up was not looked for.
- *Few processors and many connections at once, with threads.* With the server on 4 processors and 1,000 connections that open together, the longest wait was 1.4 s, and 0.6 s with 256 connections of 32 requests; Go had 22 and 172 ms, and tasks 7 and 12. HTTP/1.1 has it too (0.9 to 1.4 s). It does not come with 16 processors (18 ms). The slowest requests are those from the time when the connections open: 600 to 1,000 threads, each with a connection whose client goes on asking, share the processors with the one thread that takes new connections. That is the likely cause. Threads that do not wait for the next request once there are many of them were tried: with 4 of them for each processor the longest wait was 19 to 31 ms, but the 99th of 100 went from 5 to 17 to 28 ms and there were 9 to 20% fewer requests, and with 16 the 99th was 65 to 125 ms. So it was not taken. Tasks have become the default since, with stage 4 of `31-light-tasks.md`, and with them this does not come.

**Beside HTTP/1.1**, stages 1 to 4. `h2load` and the servers of `examples/http` and `examples/http2` in one container, Linux arm64 on an Apple M4 Max with 16 processors, `GET /hello?name=NEXUS`, on a desktop with other programs open. Each number is the median of 12 runs (HTTP/2) or 8 (HTTP/1.1) of 2 seconds, each with a server of its own. "32" is 32 requests at once on a connection: streams of HTTP/2, and for HTTP/1.1 pipelining (`h2load --h1 -m 32`), which browsers do not use.

| Thousands of requests a second, with threads | 1 connection | 16 | 64 | 256 | 1000 |
|---|---:|---:|---:|---:|---:|
| HTTP/1.1, one at a time | 79 | 305 | 1,113 | 1,114 | 950 |
| HTTP/2, one at a time | 66 | 297 | 803 | 769 | 695 |
| HTTP/1.1, 32 | 368 | 3,312 | 3,825 | 3,854 | 3,696 |
| HTTP/2, 32 | 310 | 2,558 | 3,873 | 3,642 | 3,000 |

| With `NEXUS_TASKS` | 1 connection | 16 | 64 | 256 | 1000 |
|---|---:|---:|---:|---:|---:|
| HTTP/1.1, one at a time | 80 | 540 | 986 | 1,016 | 1,027 |
| HTTP/2, one at a time | 60 | 392 | 670 | 650 | 702 |
| HTTP/1.1, 32 | 380 | 3,003 | 3,537 | 3,636 | 3,613 |
| HTTP/2, 32 | 298 | 3,018 | 3,676 | 3,818 | 3,346 |

The second table is of 2026-12-30, after stage 3 of `31-light-tasks.md` gave the tasks several threads: medians of 3 runs of 1.5 seconds. Threads were measured in turns with them and gave the numbers of the first table within 14%. Beside those, tasks do 58% more one at a time over HTTP/1.1 at 16 connections and 17% more over HTTP/2, and 2 to 20% fewer at 64 and 256 connections.

So HTTP/2 is not faster than HTTP/1.1 for the same number of requests at once. With threads it does 69 to 97% as many one at a time, and 77 to 101% as many at 32. What it gains over a client that sends one request at a time on each connection is that 32 share a connection, and over pipelining, that a slow one holds none of those that came after it.

**No collapse.** In the 12 runs of each HTTP/2 number the slowest was within 13% of the median. With 8 busy loops beside the server the slowest of 8 runs was within 17%. With 16, one for each processor, the runs spread widely for one connection (31,000 to 189,000 a second at 32), and from 16 connections on the slowest was within 17%. A server that was disturbed for 1.3 of 6 seconds, by handlers that burn the processor and by a stop of the whole program for 100 milliseconds, still answered 79 to 84% of what it does undisturbed (medians of 5 runs, 16 to 1000 connections).

An earlier form of this did collapse, to a tenth: with 64 connections and 32 streams, runs of the same program gave from 390,000 to 3,700,000 requests a second. A thread was not allowed to call the handlers of its own connection while anything waited in the queue of the server. So one full queue, after one short delay, sent the requests of every connection there, each with a task to start, and it never emptied. In a second of a slow run 150,000 requests went through the queue, and in a fast one none. Now only the limit `handlers` keeps a thread from working.

**The first form** handed every request to another thread, and at 16 connections made 65,000 requests a second one at a time and 95,000 at 32. Its loop thread was busy all the time and the others hardly, since every answer went through it; at 32, 61% of the time was in the kernel. **Now** the threads share the work, and at 16 connections and 32 streams the kernel has 7% of the time, the C library with `malloc` and `free` 41%, the code of NEXUS 26%, and nghttp2 25%. For one request at a time the kernel has 47%: a read and a write for each request, as in HTTP/1.1.

**Why HTTP/2 is behind HTTP/1.1** with one request at a time is the work for a request: 6.4 microseconds against 3.9, measured with one thread. The difference is the frames and HPACK, and the copies between nghttp2 and the program.

**Other handlers**, with threads, beside the first form, at 16, 256, and 1000 connections. One that waits 1 or 10 milliseconds is answered as fast as it was or faster. One that burns 100 microseconds of a processor is answered 1.4 to 2.5 times as fast. One that burns 2 milliseconds is answered up to a fifth slower, but for 1000 connections with 32 streams, where the first form was not steady.

**Where the waits are long.** With `NEXUS_TASKS` and hundreds of connections some requests waited for one or two seconds until stage 3 of `31-light-tasks.md`. Of 1000 connections the longest is now 8 ms with one request at a time (threads: 16) and 89 ms with 32 (threads: 82); over HTTP/1.1 with 32 it is 151 ms against 71 (medians of the longest of 3 runs).

With threads the waits have two causes, found with `perf` by following each batch of requests from the client's write to its read:

- *Up to 64 connections*, the server is not the cause. The longest of 2,000,000 requests waited 5 to 12 ms on a quiet machine and 19 to 43 ms while 8 busy loops ran beside it: the threads that had to read were ready and waited for a processor.
- *With 1000 connections and 32 streams*, the slowest 1% were all read by the loop, which reads for one connection after the other, about 0.1 ms each. Since 2026-12-30 the loop leaves a connection to a thread, unread, when 256 bytes or more have come. In 7 runs of each form, taking turns, the 99th percentile went from 100 to 25 ms and the longest wait from 116 to 58 ms; requests a second did not change, there or at 16, 64, and 256 connections.

**Over TLS** (2026-12-30, the same machine, `h2load` with TLS 1.3, threads, medians of 5 runs of about 1.5 seconds):

| Thousands of requests a second | 1 connection | 16 | 64 | 256 | 1000 |
|---|---:|---:|---:|---:|---:|
| HTTP/2, one at a time | 53 | 280 | 542 | 504 | 452 |
| HTTP/2, 32 | 249 | 1,131 | 1,117 | 1,211 | 786 |

`h2load` encrypts and decrypts on the same processors, so a part of the difference to the table above is its own. HTTP/1.1 on this port is as fast as under `https.run`: 299,000 beside 304,000 requests a second at 16 connections, 645,000 beside 586,000 at 64, 538,000 beside 540,000 at 1000. The loop counts the bytes that wait before they are decrypted: when it did not, the slowest 1% of 1000 connections with 32 streams waited for 90 ms, and now for 23.

**What two versions on one port cost** without TLS: nothing that can be measured in requests a second (681 and 667 thousand at 64 connections, 1,109 and 1,100 thousand at 1000 with 32 streams). When 1000 connections are opened at once, the slowest 1%, which are the first requests of each, wait for 36 ms instead of 28; the longest wait is the same.

**Memory.** After 900,000 requests the server held 7 MB. 1,000 connections that had asked once and were quiet held 19 KB each, and no thread.

**What stage 3 cost.** Medians of 4 runs each, beside the version before it, in the same container, in thousands of requests a second. All of these requests come whole.

| | Before | After |
|---|---:|---:|
| Threads, HTTP/1.1, 16 connections | 361 | 388 |
| Threads, HTTP/1.1, 256 | 1,109 | 1,126 |
| Threads, HTTP/2, one at a time, 16 | 320 | 314 |
| Threads, HTTP/2, one at a time, 64 | 813 | 815 |
| Threads, HTTP/2, 32 | 2,738 | 2,677 |
| Tasks, HTTP/1.1, 16 | 508 | 507 |
| Tasks, HTTP/2, one at a time | 377 | 374 |
| Tasks, HTTP/2, 32, two numbers of connections | 2,894 and 3,590 | 2,824 and 3,543 |

With 32 at once it is 1 to 2% less, and the rest is within the noise. The cause of the 2% was not looked for.

**gRPC**, the client of Go in Docker and the server on macOS on the same machine, 64 calls at once on 8 connections, 2 seconds, one run: a call with one message each way 102,000 to 105,000 times a second with threads and 159,000 with `NEXUS_TASKS`; messages there and back in calls that stay open 186,000 and 269,000 a second. The medians were 0.2 to 0.6 ms and the longest 2 to 4 ms. One call carried 100 MB each way at 372 to 400 MB a second. The client has a part in all of these.

**The client**, on macOS on the same machine, one connection to the gRPC server of Go, 2 seconds, one run each:

| Thousands a second | 1 task | 64 tasks |
|---|---:|---:|
| Calls with one message each way, threads | 20 | 91 to 94 |
| The same, `NEXUS_TASKS` | 20 | 96 |
| Messages there and back in calls that stay open, threads | 26 | 292 |
| The same, `NEXUS_TASKS` | 25 | 492 to 505 |

One call carried 100 MB each way at 304 to 321 MB a second. The server has a part in all of these. One connection has one task that reads and writes, so a program that has to ask for more makes more clients.

**What stage 4 cost the server**, whose C code now shares a file with the client: nothing that was seen. In turns with the version before it, 307,000 beside 306,000 requests a second at 16 connections with one request at a time (medians of 14 runs), and within 3% at 64 connections and with 32 at once.

**What did not help.** Fewer locks, fewer looks at the clock, and a `date` that is made once a second gave nothing that can be told from the noise with one request at a time, and about 7% with 32; they stayed.

## 9. The stages

| Stage | What | State |
|---:|---|---|
| 1 | A server without TLS, the limits, h2spec | built |
| 2 | Over TLS with ALPN, one server that speaks HTTP/1.1 or HTTP/2 as the client asks; without TLS, the two told apart by the first bytes | built |
| 3 | What gRPC needs of a server: header fields after the body of an answer, and a body that a handler reads as it comes | built |
| 4 | The client: requests of many tasks on one connection, over TLS and without it, with the calls of gRPC | built |
| 5 | The measurement, beside Go (section 8) | built; the first two parts of the tuning that it names are done too (`31-light-tasks.md`, sections 7.5 and 7.6) |

Stage 3 was not in the plan by name. The plan has "gRPC becomes possible" as part of being done, and a `http.Response` had no place for the status of a gRPC answer, which comes after its body. With stage 3 that part is met for a server, and with stage 4 for a client.

## 10. What it does not do

- **HTTP/2 without TLS is only for clients that know.** `Upgrade: h2c`, which RFC 9113 took out, is not followed: such a request is answered in HTTP/1.1. No browser speaks HTTP/2 without TLS.
- **One certificate for a server.** `tls.Config` holds one, whatever name the client asks for (SNI), and a new one needs a new start of the server. That is so for `https.run` too.
- **A client that shuts its sending side gets no answer.** The end of what it sends ends the connection. HTTP/1.1 answers such a client. A request whose client has gone may also not be run at all, above all when the server is busy: a client that has to know that its message arrived waits for the answer.
- **Without a thread, a connection is lost without a word.** When the system has no thread for a turn, `serve_turns` closes the connection. Over HTTP/2 that drops all its requests, and no `GOAWAY` says which of them were answered.
- **A handler is not told that its client has gone**, but for one that reads an early body, whose next read is an error, and one that posts to an answer, whose `net.post` is false. Any other runs to its end, or to the limit of time of the middleware, and its answer is thrown away. The same is so for HTTP/1.1.
- **No limit for each address.** A client that is cut off for a flood can connect again, as many times as `connections` allows. A proxy or a firewall is where that belongs.
- **One client can fill the queue.** `handlers` is for the whole server and first come, first served: 11 connections with 100 slow requests each hold all 1024.
- **A body is kept whole** before the handler is called, as in HTTP/1.1, unless `early` says otherwise. Over HTTP/1.1 there is no `early`.
- **An early request holds a task**, and one of `handlers`, for as long as its handler runs. A handler that gives its answer at once and leaves the rest to a task of its own, as the gRPC example does, is out of that count, and only `streams` and `connections` bound those tasks.
- **No protobuf** and no code from `.proto` files, no gRPC compression, and no health or reflection service.
- **The client opens one connection to a server**, whatever the server takes at once, and none ahead of time. It does not spread requests over the addresses of a name: it takes the first that answers.
- **The client follows no redirect** and keeps no cookies, as `http.fetch`. It knows no proxy.
- **A server that has only HTTP/1.1 costs a connection for each request**, as with `http.fetch`: none is kept for the next.
- **No push**, which browsers have dropped; no WebSocket over a stream (RFC 8441); no priorities; no `CONNECT`, which is answered with 400.
- **Nobody outside the project has reviewed it**, and neither `http2.c` nor `http2_client.c` is among the targets of `scripts/fuzz.sh`.

---

# NEXUS — Running it

Status: three stages of four are built, 2026-12-30: `std/inspect`, a look into the running program; `std/trace`, which follows one request through its tasks and on to other programs; and `std/service`, which puts a new version of a server into place without a dropped request. The fourth, several machines, waits for the owner's decision. This is M12 in `24-production-plan.md`. Sections 1 to 5 are the look, section 6 is tracing, and section 7 the new version; section 8 is what several machines would take; section 9 the stages; sections 10 to 12 what is not done.

## 1. What is missing without it

A server that is slow at three in the morning has to be asked what it does, and until now a NEXUS program had no answer. `top` shows a processor that is not busy, a debugger stops the program and shows threads, and since tasks share threads (`31-light-tasks.md`) a thread says nothing of the task that waits. The log says what has ended, and what is slow has not ended. The BEAM has `observer`, Go has the list of its goroutines in `net/http/pprof`.

The question to be answered is one: **this request is slow, what does it wait for?**

## 2. What a program writes

```
let inspector = inspect.open(&string_from("/run/app/look"))?
```

From then on, until `inspector` ends, `curl --unix-socket /run/app/look http://app/` gives lines for a person and `/json` the same for a program. `std/README.md` has the chapter, with what an answer looks like. `examples/service` opens one if `LOOK` is set.

A task is described by what it does (`task.label`; a server of HTTP does it for each request), how long it has been there, which task started it, and what it waits for: to read or to write, and with whom; a time; a lock, and which task had it; a change behind a lock; the tasks of a group; the result of a task; a value from a channel, or room in one; the addresses of a name; a connection to be made; the connections of a server.

So the question is answered by going from line to line: the request waits for its tasks, which are named; one of them waits for a lock that another had; that one waits to read from the database at this address since four seconds.

## 3. How it works

**Each task notes its own waits.** The state that the runtime keeps for a task or a thread (`NxFlow` in `runtime.c`) has a reason, the time when the wait began, and what is waited for: a descriptor, a lock, a group. The task writes them before it waits, and takes the reason away after. They are atomic numbers without an order between them: who looks may see the reason of a wait with the time of the one before, for some nanoseconds. That is the price for a wait that costs one look at the clock and four writes to memory that only this task writes.

**The tree was there.** Groups form a tree, so that a request to stop reaches every task below. The look walks the same tree. What was added is a list of the groups that no task made, and that threads are linked into their groups as tasks are. The lock of a group is held while its tasks are looked at, so none of them can end meanwhile; its tasks cannot begin or end for that time.

**The oldest are kept.** A look at 100,000 tasks must not become an answer of 10 MB. The tasks go through a heap of the size that was asked for, and what is left are the oldest, sorted. All are counted.

**Labels are said only while somebody can look.** A server that has no inspector does not make them.

**The answer comes from the program itself**, over HTTP, in a task of a group of its own. It does not use `net.serve`, because `net.stop` ends every server of a program: a look has to work above all while a program ends and something holds it up. At most eight ask at once.

## 4. Who may look

The names of paths are names of customers and numbers of orders. So the look is a file and not a port:

- a socket of the kind `AF_UNIX` with the mode 0600, set before it is listened on: at no time can another user connect;
- of a path, what comes before `?`; no header, no body, no value of a channel or a lock;
- a label is what a client sent. Control characters, the second row of them (U+0080 to U+009F), and what is not UTF-8 become `?`, so that no path can clear the terminal of who looks or write over it. It is cut at 127 bytes, never inside a character;
- the program cannot be changed through it. There is no way to stop a task, and none to set anything.

A proxy that puts it on the network takes all of that away.

## 5. What was checked and measured

`std/inspect_test.nx` has a task in every kind of wait but three (a name, a connection being made, the connections of a server) and asks what is seen: the task that holds a lock, the group that a task waits for and its tasks, the address, the time of a wait that looks many times; labels cleaned and cut; the oldest of 101 tasks; the numbers of the process; both answers over the socket; an inspector that ends while a client says nothing; and a request to a server that leads to the task it waits for. `std/net_test.nx` has the local sockets. Both pass with tasks that share threads and with a thread for each.

A program in which eight tasks start and end groups of ten without a pause while two others look, for four seconds, ran without a report under AddressSanitizer and ThreadSanitizer.

Cost, on Linux arm64 in Docker, an Apple M4 Max, four processors for the server, medians of four turns with the version before, thousands of requests a second:

| Asked | Before | Now | Now, with an inspector open |
|---|---:|---:|---:|
| HTTP/1.1, 256 connections | 444 | 440 | 438 |
| HTTP/1.1, 256 connections, 32 at once | 1335 | 1260 | 1262 |
| HTTP/2, 256 connections | 285 | 280 | 279 |
| HTTP/2, 256 connections, 32 at once | 1585 | 1565 | 1573 |

The differences are 0 to 2%, and one turn differs from the next by as much. With 32 requests at once over HTTP/1.1 it is 5 to 6%, in turns that differ by 10%: what of that is the look is not settled. Starting a task and waiting for it costs the same as before on Linux (1.05 microseconds from a task); on macOS 1.24 in place of 1.18 microseconds from a task and 6.8 in place of 6.0 from `main`.

A look, the best of five, in microseconds:

| Tasks | Counted only | The 1,000 oldest | All |
|---:|---:|---:|---:|
| 1,000 | 16 | 88 | 105 |
| 10,000 | 127 | 560 | 818 |
| 100,000 | 7,986 | 13,167 | 15,689 |

The lines of 1,000 tasks take 0.1 to 0.2 milliseconds more, their JSON 0.4 to 0.5.

## 6. Following one request

The look says what is slow now. What was slow an hour ago, and in which of five services, is what tracing is for. A request has a trace, with a number of 32 digits; each part of it is a span, with a name, a beginning, a length, values, and the span that it is a part of.

### What a program writes

```
let tracer = trace.open(otlp.sender("shop", &string_from("http://127.0.0.1:4318")))?
```

`std/README.md` has the chapter. `examples/service` opens a tracer if `TRACES` is set. The rest comes by itself: the server begins a span for each request, the clients and the statements begin theirs inside it, and tasks take over where they were started. A program adds its own with `let part = trace.begin("price")`, which ends with its owner.

The design had `trace.span("name", &state, work)`, with a function for the part. A value that ends with its owner says the same with less: the language ends it on every way out, `?` and a failure among them.

### How it works

**The task knows its span.** `NxFlow` in `runtime.c` has a stack of the spans that the task is in, and a task that is started begins with the one on top of the starter's stack. No function has a parameter more. A span is counted by those who are in it, so a task may outlive the span that it was started in, and what it begins then is still a part of it.

**Not kept is not free, and cheap.** Whether a trace is kept is decided where it begins, for all of it: `one_in` of the options, or the flag in the `traceparent` that came. One that is not kept has numbers all the same, because the log shows them and the next program is told them; its spans have no name and no values.

**Without a tracer** each place asks one number in memory whether one is open, and goes on.

**Spans that end wait in a list** with room for 10,000. A task of the tracer takes them once a second and gives them to a function of the program. If that function fails, it costs its batch. If the room is full, spans are lost and counted: a collector that does not answer must not make the service slow or its memory grow. When the tracer ends, the last batch is given on, and waited for.

**Others are read with care.** `traceparent` is taken only as the standard writes it, and `tracestate` member by member, 32 at most and 512 bytes. A header that is wrong begins a new trace. The numbers come from a fast generator that each thread begins with random bytes of the system, so that two traces with the same one are not to be expected. They are no secrets: whoever has seen one can work out the next, so a program must not use them as a key or a password.

**The numbers of what is asked outside.** A request that the program sends has `traceparent` with the number of its own span, so what the next service does hangs below it. A header that the program set itself stays as it is. The connection that a client of HTTP/2 keeps for all is in no trace.

### What goes out

A trace leaves the program, for a place that more people can read than its database. So:

| From | In the span | Not in it |
|---|---|---|
| a request that is answered | method, pattern of the route, path, status | what follows `?`, headers, bodies, the address of who asks |
| a request that is made | method, host, port, status | the path, which may carry a password or a token, and what follows it |
| a statement | its text as the program wrote it | its parameters; the message of a failure, which repeats values: kind and number stand for it |
| a command to Redis | its name | keys and values |

What a program puts into a span with `trace.text`, and what it writes into the text of a statement in place of a parameter, goes out.

A server that anyone can reach sets `follow` to false. Else whoever sends the header has every request kept, and may join traces that are not theirs.

### What was checked and measured

- `std/trace_test.nx`, 15 tests: spans in tasks, over a failure, over HTTP/1.1 and HTTP/2 from client to server; what is kept; what is lost; the tracer that ends; headers that are wrong. A test of `std/database/sql` has that no value of a statement is in its span.
- **The tests that the W3C keeps beside the standard** (`scripts/test-tracecontext.sh`): all 41 for level 2 of Trace Context, and 40 for level 1, where one is only for level 2; with tasks that share threads and with a thread for each.
- The traces of `examples/service` in Jaeger 1.76: names, statements below their request, and a trace that began in another program.
- A program in which eight tasks begin spans, fail in them, start tasks that outlive them, and hand on headers, while tracers open and end and two others look: no report under AddressSanitizer and ThreadSanitizer, and none from the tests of `std/trace`, HTTP, tasks, and the log, but for the race inside OpenSSL that `31-light-tasks.md` describes, which the version before has too.

Cost, measured as in section 5, with a handler that answers a short text and does nothing else. Medians of five turns, thousands of requests a second:

| Asked | Before | Now | A tracer that keeps none | One that keeps all |
|---|---:|---:|---:|---:|
| HTTP/1.1, 256 connections | 436 | 440 | 418 | 311 |
| HTTP/1.1, 256 connections, 32 at once | 1289 | 1338 | 1200 | 590 |
| HTTP/2, 256 connections | 278 | 278 | 267 | 225 |

So a program that opens no tracer pays nothing that can be seen, one that keeps none 4 to 7%, and a span that is kept takes 2 to 3.5 microseconds of a processor, the program's function that receives it not counted. For a request that asks a database that is little; for one that does nothing it is up to half, and `one_in` is there for it. Starting a task costs the same as before.

## 7. A new version without a dropped connection

The BEAM replaces code in the program that runs. NEXUS is compiled ahead of time: the new program is started, takes over the listener, and the old one finishes what it has begun.

### What a program writes

```
let running = service.open()?
let listener = service.listen(&running, &string_from("0.0.0.0"), 8080)?
service.ready(&running)
http.run(listener, handler, http.limits())
```

`std/README.md` has the chapter `std/service`. `examples/service` is written so. `SIGUSR2` starts the program that is now in the file of this one; `SIGTERM` ends the service.

### A stop that loses nothing

Before a server can be replaced it has to be able to end. `net.stop` closed every connection of HTTP/1.1 that waited to read, one with half a request among them, and a client that sent its next request at that moment got an error. Now:

| Connection | After `net.stop` |
|---|---|
| it had connected and was not accepted yet | it is served, unless another program has the same socket |
| HTTP/1.1, no request on it | `drain_time`, a second, for one more, whose answer says `Connection: close` |
| HTTP/1.1, requests are here | all are answered; the last says `Connection: close` |
| HTTP/1.1, half a request | `drain_time` for the rest of its head; a body has its usual time |
| HTTP/2 | two steps, below |
| `http.events` | ends with its last chunk, and the client asks again |
| another answer that is sent as it is posted | `write_time` to come to its end, then it is cut |
| WebSocket | closed with 1001, two seconds for the client to end its side |

**The last answer has to arrive.** To close a connection with bytes unread resets it, and the answer can be lost with it. So the server ends its own side, and reads and drops what comes until the client has closed, for a second at most.

**HTTP/2 in two steps**, as RFC 9113 (6.8) advises. A single `GOAWAY` with the last request loses what the client had sent before it read that. The first says 2^31-1, which is only "ask no more here", and behind it goes a `PING`. When its answer is here, the client has read both, and what it had sent before has come. After a tenth of a second more, because many clients answer a `PING` on one thread while another sends, or after `drain_time` if no answer comes, the second `GOAWAY` names the last request. nghttp2 sends a `PING` before all else, so it is given one only when the first `GOAWAY` has gone.

**`net.stop` is for all servers of the program.** The flag was cleared by the first server that returned, and another could miss it. The servers are counted now, and the last one clears it.

### How the place is given over

**Signals** are blocked in every thread before `main`, and one thread waits for them with `sigwait`. No call in another thread is broken off, and nothing runs inside a handler of a signal, where nearly nothing is allowed. Before `service.open` the two that end a program end it as ever.

**The new program** is started with `posix_spawn`: after `fork` in a program with threads only few calls are allowed. It gets the arguments, the environment, and the directory that the old one was started with, kept before `main`; a directory that was a link stays the link, so that `current -> releases/42` leads to the new release. The listeners have the numbers from 3, and behind them is a pipe. `NEXUS_SERVICE` says which listener was asked for with which host and port. All else is closed in the new program: every socket is made with `FD_CLOEXEC`, and Linux closes the rest at the start (macOS has a flag for it).

**Ready is one byte in that pipe.** The old program looks at it and stops. If the pipe ends without one, or `ready_time` is over, the new program is gone or is ended, and the old one goes on. It has not stopped to accept meanwhile, so nobody noticed.

**Both have the same socket**, not two on one port. So a client that has connected and waits belongs to whoever accepts next, and none is refused or reset, as happens with `SO_REUSEPORT` when one of two sockets is closed with clients in its queue.

**The file of the look** is taken over: a program that finds it in use looks which process listens there, and takes it away only from the one that it replaces.

### What was checked and measured

- **Replaced under load** (`scripts/test-replace.py`): 64 connections ask without a pause, half over HTTP/1.1 and half over HTTP/2 with Go's client, and the server is replaced 20 times, every 0.4 seconds; in the clear and over TLS, with tasks that share threads and with a thread for each. No request that was sent was lost: 3.0 million in the 80 replacements on macOS, 1.6 million on Linux arm64 in Docker with four processors for server and clients together. The slowest answer took 14 and 63 milliseconds. The last version, told to end when the clients had gone, ended in 0.01 to 0.07 seconds.
- **What the server cannot help with.** Go's client fails some requests by itself, 18 to 232 in each of these runs. It had chosen a connection of HTTP/2 just before that was told to end, and then neither sent the request nor used another connection, because the body cannot be read twice. The test looks whether a byte of the request was written, asks such a one again, and counts them. A request without a body, or with one that Go can read again, does not have this.
- The same load on a server of Go that hands its listener to another in the same process and calls `Shutdown`, 20 times, on macOS: 1,142 and 1,146 requests failed in two runs, those of the kind above not counted, 683 and 651 of them over HTTP/1.1. `Shutdown` closes a quiet connection of HTTP/1.1 at once, and over HTTP/2 sends one `GOAWAY` with the last request that it has seen. A client whose requests can be sent again does that without a word, so few programs in Go see this.
- A test of the suite replaces a server by one that ends before it is ready, by one that is never ready, and by two that are good; ends one with a request in it, with two signals, and by its time; and has a socket and the notices of systemd go from one to the next, against a stand-in.
- Tests of each module for the table above.
- Under AddressSanitizer and ThreadSanitizer: a server that is replaced 12 times under load, in both modes of tasks, and the tests of the modules. No report but the one of the race inside OpenSSL that `31-light-tasks.md` describes.

Cost, measured as in section 5 against the version before. Medians of five turns, thousands of requests a second:

| Asked | Before | Now |
|---|---:|---:|
| HTTP/1.1, 256 connections | 439 | 444 |
| HTTP/1.1, 256 connections, 32 at once | 1282 | 1261 |
| HTTP/2, 256 connections | 277 | 272 |
| HTTP/2, 256 connections, 32 at once | 1533 | 1607 |

The differences go both ways, and one turn differs from the next by as much.

## 8. Stage 4: several machines

Membership, messages between machines, and publish and subscribe across them. `08-distributed-systems.md` puts this after 1.0, and the plan does not move it. It is large, the other three do not need it, and most services that need it today have it from Redis, NATS, or their database: `std/database/redis` subscribes to messages, so a room of `std/net/pubsub` on several machines can be built on it by a program. Whether it is to be built now is the owner's decision.

## 9. The stages

| Stage | What | State |
|---:|---|---|
| 1 | A look into the running program | built |
| 2 | Tracing of one request through its tasks | built; section 6 |
| 3 | A new version of a server without a dropped connection | built; section 7 |
| 4 | Several machines | not started; after 1.0, as the owner decided on 2026-12-30 |

## 10. What the look does not do

- **It does not see a wait inside C, or for a file.** Such a task runs, for all that the runtime knows. How long it has run without a wait is shown, and is the hint.
- **It has no stack of calls.** Which line a task waits at is not shown. The reason and the label take its place.
- **It does not know the holder of a lock between threads**, with `NEXUS_TASKS=0`; nor of any lock whose holder was not among the tasks it named.
- **It says nothing of the past**: no counts of waits, no times by path. The access log has the time of each request, and tracing what it was spent on.
- **A task that was started and has not begun** is only counted, in the queues.
- **It is not there unless the program opened it.** A signal that opens one would be a way in that nobody asked for.
- **Nobody outside the project has reviewed it.**

## 11. What tracing does not do

- **The span of a server ends when its handler returns.** An answer that is sent piece by piece after that, or a connection that becomes a WebSocket, is not in it. A client of HTTP/2 that reads the body as it comes (`http2.answer`) has a span that ends with the header fields.
- **A batch that cannot be sent is lost**, with a line on standard error. It is not kept and not sent again. A collector beside the program is the usual answer.
- **`otlp.sender` speaks no TLS and sends no token.** `otlp.encode` and a function of the program do.
- **A statement does not name its kind of database**, and the calls inside a driver, such as a wait for a connection of its pool, are not shown apart.
- **The status of gRPC is not looked at**: a call that failed with a status in its trailers is shown as answered.
- **The choice is made at the beginning.** To keep only what was slow or failed, all has to go to a collector that chooses.
- **There are no metrics**, no events in a span, and no links between traces.
- **One tracer at a time** in a program.
- **Nobody outside the project has reviewed it.**

## 12. What a new version does not do

- **It cannot save a request that HTTP/1.1 loses by design.** A client that sends on a quiet connection at the moment when the server closes it, after `drain_time`, gets an error. Every server has this, also when its idle time is over; HTTP/2 does not. A longer `drain_time` makes it rarer.
- **What is in memory does not go along**: rooms, counts of a rate limit, sessions. A WebSocket and a stream of events end, and their clients connect again.
- **The two versions run beside each other for a time**, so they have to agree on the tables of the database and on what they write into it.
- **After `ready` there is no way back.** To go back is to replace the program again, with the old file.
- **It is not for a container**, whose first process is the program: there the platform starts the new version beside the old one, and `SIGTERM` is what it needs. An answer without an end holds a stop up for `write_time`, 30 seconds, and Kubernetes kills after 30 as well, so one of the two has to be changed there.
- **It was not tried with systemd itself**, only with what stands for it in the test: a socket passed on, and a reader of the notices.
- **One program**, not several workers on one port.
- **Nobody outside the project has reviewed it.**
