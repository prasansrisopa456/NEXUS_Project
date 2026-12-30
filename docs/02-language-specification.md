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
