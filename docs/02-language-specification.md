# 02 — Language Specification (Initial Proposal)

## 1. Status

This is a provisional specification outline. The grammar, evaluation order, integer overflow behavior, module rules, and ABI must be formally specified before 0.1 is declared stable. Proposed defaults for the first milestones are recorded in `19-open-questions.md` and `20-v0.1-scope.md`.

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

Rules fixed by the v0.1 implementation:
- source files use the `.nx` extension;
- a statement ends at the end of its line, and `;` may separate statements on one line;
- the last expression of a block, written without `;`, is the value of the block;
- enum variants are written with their enum name, as in `Shape.Circle(2.0)`, both when constructing and in `match` patterns;
- in the head of `if`, `while`, and `match`, a struct literal must be wrapped in parentheses.

Rules fixed by the v0.2 implementation so far:
- `String` is an owned heap string; a literal has type `str` and becomes a `String` through `string_from("...")`;
- a value that owns heap memory is moved, not copied, and cannot be used after the move;
- a parameter type may be written `&T` or `&mut T`; the caller must write `&x` or `&mut x` for it, and `&mut` requires a `let mut` variable or a `&mut` parameter;
- `&` and `&mut` are allowed only directly as a call argument;
- inside a function, a borrowed parameter is used like a plain value, and assigning to a `&mut` parameter writes to the caller's value;
- a function, struct, or enum declares type parameters after its name, as in `fn id<T>(x: T) -> T`, and a type names its arguments, as in `Option<i32>`;
- type arguments of a call, struct literal, or variant are inferred and are not written; a variant without values, such as `Option.None`, takes them from the expected type;
- a type parameter has no operations of its own: a value of type `T` can be moved, passed on, stored, and returned;
- the target of `as` is a plain type name, so `a as i32 < b` is a comparison;
- `List<T>` is the built-in growable list, and `xs[i]` names its element at index `i`, an `i32` counted from zero;
- `Option<T>` and `Result<T, E>` are built-in enums, and `value?` unwraps a `Some` or an `Ok` and otherwise returns the `None` or the `Err` from the function;
- in a `match` on an enum that is borrowed or is an element of a list, a name bound to a payload that owns memory is a borrow of that payload, and the enum cannot be changed or moved until the arm ends; in a `match` on an enum the function owns, the payload is moved out;
- `import a.b` at the top level of a file makes the `pub` functions, structs, and enums of the file `a/b.nx` usable by their names; the path is relative to the directory of the main file;
- a declaration without `pub` is private to its file; cyclic imports are allowed, because a module has no code that runs when it is loaded.

## 4. Mutability

Prefer immutable bindings by default:

```nexus
let title = "World"
let mut score: i32 = 0
score += 1
```

Mutation should be visible in source. The compiler must define whether interior mutability exists and which synchronization primitive protects it.

## 5. Functions and modules

Functions are first-class values. Modules define visibility and dependency boundaries. Imports should be explicit and deterministic. Cyclic module dependencies should either be prohibited or given precise initialization semantics.

## 6. Control flow

Required constructs:
- `if` / `else`;
- `loop`, `while`, `for`;
- `break` / `continue`;
- `match` with exhaustive pattern checking;
- `return`;
- `defer` or an equivalent deterministic cleanup construct, subject to semantic review.

## 7. Error handling

Use typed results rather than unchecked exceptions as the default:

```nexus
fn read_config(path: Path) -> Result<Config, IoError> {
    let bytes = fs.read(path)?
    parse_config(bytes)
}
```

The `?` operator is illustrative. The specification must define error conversion, cleanup, cancellation, and panic behavior.

## 8. Unsafe code

Unsafe operations must be lexically visible and isolated:

```nexus
unsafe {
    // Explicit low-level operation.
}
```

Safe code must not be able to trigger undefined behavior through operations that the language claims to validate. FFI and raw-pointer operations require explicit contracts.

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

The `&` notation is illustrative. The rules are defined in `04-memory-safety.md`, and no lifetime annotations appear in source code.
