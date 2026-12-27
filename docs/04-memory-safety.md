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
