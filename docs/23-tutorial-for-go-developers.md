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
