# The standard library

`std` comes with the compiler. A program imports a module by its path and needs no `require` and no `nexus.mod`:

```nexus
import "std/encoding/hex"
import "std/crypto/sha256"

fn main() {
    print(&hex.encode(&sha256.sum(&string_from("abc"))))
}
```

```text
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
```

The compiler looks for the library in the directory that `NEXUS_STD` names, else in `std` or `lib/nexus/std` beside itself or above. The last part of the path is the name the module has in the program: `hex.encode`, `sha256.sum`.

Three things hold for every module:

- **Bytes are a `String`.** A `String` holds any bytes, as a string does in Go; text is UTF-8 by convention. `string_byte` reads one byte and `string_push` adds one.
- **What can fail returns an `Option` or a `Result`**, and `?` passes the failure on. Nothing here stops the program for bad input from outside. A function stops the program only for a mistake of the caller, and its comment says so.
- **`unsafe` is only where a module meets C**: `fs`, `time`, and `crypto/rand`. Everything else is NEXUS that the compiler checks.

Every example on this page is run by the test suite, with the output shown under it. `nexus doc std/<file>.nx` prints every public name of a module with its comment.

| Module | For |
|---|---|
| [`std/encoding/hex`](#stdencodinghex) | bytes as base 16 |
| [`std/encoding/base64`](#stdencodingbase64) | bytes as base 64, standard and for URLs |
| [`std/encoding/json`](#stdencodingjson) | JSON text and values |
| [`std/collections/map`](#stdcollectionsmap) | a hash map |
| [`std/crypto/sha256`](#stdcryptosha256-sha512-sha1) | SHA-256 |
| [`std/crypto/sha512`](#stdcryptosha256-sha512-sha1) | SHA-512 and SHA-384 |
| [`std/crypto/sha1`](#stdcryptosha256-sha512-sha1) | SHA-1, for old protocols only |
| [`std/crypto/hmac`](#stdcryptohmac) | sums with a key, and comparing them |
| [`std/crypto/rand`](#stdcryptorand) | random bytes for keys |
| [`std/io`](#stdio) | `Reader` and `Writer` |
| [`std/fs`](#stdfs) | files |
| [`std/time`](#stdtime) | the clock |

## `std/encoding/hex`

`encode(bytes) -> String` writes two lower-case digits for every byte. `decode(text) -> Option<String>` takes digits in either case and gives nothing for an odd length or a character that is not a digit.

```nexus
import "std/encoding/hex"

fn main() {
    print(&hex.encode(&string_from("NEXUS")))
    match hex.decode(&string_from("4e45585553")) {
        Option.Some(bytes) => print(&bytes),
        Option.None => print("not base 16"),
    }
    match hex.decode(&string_from("4e4")) {
        Option.Some(bytes) => print(&bytes),
        Option.None => print("not base 16"),
    }
}
```

```text
4e45585553
NEXUS
not base 16
```

## `std/encoding/base64`

RFC 4648. `encode` and `decode` use the standard alphabet with `=` as fill. `encode_url` and `decode_url` use `-` and `_` and no fill, which is what tokens and URLs use. Decoding is strict: text with a space, a line end, missing fill, or bits left over is refused, so two different texts never decode to the same bytes.

```nexus
import "std/encoding/base64"

fn main() {
    let bytes = string_from("any bytes?")
    print(&base64.encode(&bytes))
    print(&base64.encode_url(&bytes))
    match base64.decode(&string_from("YW55IGJ5dGVzPw==")) {
        Option.Some(back) => print(&back),
        Option.None => print("not base 64"),
    }
    match base64.decode(&string_from("YW55IGJ5dGVzPw")) {
        Option.Some(back) => print(&back),
        Option.None => print("not base 64"),
    }
}
```

```text
YW55IGJ5dGVzPw==
YW55IGJ5dGVzPw
any bytes?
not base 64
```

## `std/encoding/json`

RFC 8259. `parse(text) -> Result<Value, Error>` reads one whole document; `write(value) -> String` writes it back without spaces. A `Value` is `Null`, `Bool`, `Number` (an `f64`), `Text`, `Array`, or `Object`, and a program takes one apart with `match`.

For objects there are shorter ways: `at(value, name)` gives a member where it is, `text_at`, `number_at`, and `int_at` give a copy of a member of that type, and `object()`, `set(value, name, member)`, and `text(str)` build one.

```nexus
import "std/encoding/json"

fn main() {
    let source = string_from("{\"name\": \"tea\", \"price\": 2.5, \"tags\": [\"hot\", \"green\"], \"stock\": 40}")
    match json.parse(&source) {
        Result.Err(error) => print(error.message),
        Result.Ok(value) => {
            match json.text_at(&value, "name") {
                Option.Some(name) => print(&name),
                Option.None => print("no name"),
            }
            match json.int_at(&value, "stock") {
                Option.Some(stock) => print(stock + 1),
                Option.None => print("no stock"),
            }
            match json.at(&value, "tags") {
                Option.Some(tags) => print(&json.write(tags)),
                Option.None => print("no tags"),
            }
        }
    }

    let mut order = json.object()
    json.set(&mut order, "item", json.text("tea"))
    json.set(&mut order, "count", json.Value.Number(3.0))
    json.set(&mut order, "paid", json.Value.Bool(false))
    print(&json.write(&order))

    match json.parse(&string_from("[1, 2,]")) {
        Result.Ok(_) => print("read"),
        Result.Err(error) => {
            print(error.message)
            print(error.position)
        }
    }
}
```

```text
tea
41
["hot","green"]
{"item":"tea","count":3,"paid":false}
expected a value
6
```

Limits: 200 levels of arrays and objects inside each other, and no limit on the length of the text, which a caller that reads from a network sets itself. A whole number is exact up to 2^53. Members keep the order they were read in, and a name that appears twice keeps its last value. There is no way yet to fill a struct from JSON by its field names.

## `std/collections/map`

A hash map from keys of any type to values of any type: `new`, `insert` (which gives back the value that was there), `get` and `get_mut` (a borrow of the value, which may be absent), `contains`, `remove`, `len`. The entries are in `entries`, in the order they were added.

```nexus
import "std/collections/map"

fn main() {
    let mut stock: Map<String, i32> = map.new()
    map.insert(&mut stock, string_from("tea"), 40)
    map.insert(&mut stock, string_from("rice"), 12)
    match map.get_mut(&mut stock, &string_from("tea")) {
        Option.Some(count) => count -= 1,
        Option.None => {},
    }
    match map.get(&stock, &string_from("tea")) {
        Option.Some(count) => print(count),
        Option.None => print("none"),
    }
    print(map.contains(&stock, &string_from("salt")))
    for entry in &stock.entries {
        print(&entry.key)
    }
    print(map.len(&stock))
}
```

```text
39
false
tea
rice
2
```

## `std/crypto/sha256`, `sha512`, `sha1`

The three have the same shape. `sum(bytes)` gives the sum of bytes that are all there. For bytes that come in parts, `new()` starts a sum, `write(hasher, bytes)` takes in a part, and `finish(hasher)` gives the sum. A sum is bytes: 32 for SHA-256, 64 for SHA-512, 48 for SHA-384 (`sha512.sum_384`, `sha512.new_384`), 20 for SHA-1.

```nexus
import "std/crypto/sha256"
import "std/crypto/sha512"
import "std/encoding/hex"

fn main() {
    let mut hasher = sha256.new()
    sha256.write(&mut hasher, &string_from("a"))
    sha256.write(&mut hasher, &string_from("bc"))
    print(&hex.encode(&sha256.finish(hasher)))
    print(string_len(&sha512.sum(&string_from("abc"))))
    print(string_len(&sha512.sum_384(&string_from("abc"))))
}
```

```text
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
64
48
```

SHA-1 is broken for telling two documents apart and is here for protocols that name it. None of the three is a way to store a password: that needs a slow function made for it (bcrypt, argon2), which is not here yet.

## `std/crypto/hmac`

`sum_sha256(key, message)`, `sum_sha384`, `sum_sha512`, and `sum_sha1` give a sum that only someone with the key can make. `equal(a, b)` compares two sums in a time that does not depend on where they differ: use it, not `string_eq`, when one of them came from a client.

```nexus
import "std/crypto/hmac"
import "std/encoding/hex"

fn main() {
    let key = string_from("Jefe")
    let message = string_from("what do ya want for nothing?")
    let sum = hmac.sum_sha256(&key, &message)
    print(&hex.encode(&sum))
    print(hmac.equal(&sum, &hmac.sum_sha256(&key, &message)))
    print(hmac.equal(&sum, &hmac.sum_sha256(&key, &string_from("another message"))))
}
```

```text
5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843
true
false
```

## `std/crypto/rand`

`bytes(count)` gives random bytes from the operating system, for keys, tokens, and salts. `below(n)` gives a whole number from 0 up to and not including `n`. There is no seed. If the system cannot give random bytes the program stops.

```nexus
import "std/crypto/rand"

fn main() {
    let key = rand.bytes(32)
    print(string_len(&key))
    let roll = rand.below(6)
    print(roll >= 0 && roll < 6)
}
```

```text
32
true
```

## `std/io`

Two traits, so that code which hashes, parses, or copies does not need to know where its bytes come from. A `Reader` has `read(into, most)`, which adds at most `most` bytes to `into` and returns how many, 0 at the end. A `Writer` has `write(bytes)`. Both return `Result<i32, io.Error>`, and an `Error` has the number of the system in `code` and the reason in `message`.

`read_all(reader)` reads to the end. `text(string)` makes a `String` a `Reader`, and a `String` is a `Writer`. A file is both.

```nexus
import "std/io"

// Works for a file, a `String`, and whatever else is a `Reader`.
fn count_lines<R: io.Reader>(from: &mut R) -> Result<i32, io.Error> {
    let bytes = io.read_all(from)?
    let mut lines = 0
    for i in 0..string_len(&bytes) {
        if string_byte(&bytes, i) == '\n' {
            lines += 1
        }
    }
    Result.Ok(lines)
}

fn main() {
    let mut source = io.text(string_from("one\ntwo\nthree\n"))
    match count_lines(&mut source) {
        Result.Ok(lines) => print(lines),
        Result.Err(error) => print(&error.message),
    }
    let mut out = string_new()
    match out.write(&string_from("written")) {
        Result.Ok(count) => print(count),
        Result.Err(error) => print(&error.message),
    }
    print(&out)
}
```

```text
3
7
written
```

## `std/fs`

`read_file(path)` and `write_file(path, bytes)` do the whole of a file. For a file in parts: `open(path)` to read, `create(path)` to write a new or emptied file, `append(path)` to add to the end; the `File` is a `Reader` and a `Writer`; `close(file)` ends it. `remove(path)` removes a file.

A file is not closed by itself: the language cannot yet run code when a value's owner ends. Call `close`, also on the way out of an error.

```nexus
import "std/fs"
import "std/io"

fn main() {
    let path = string_from("std_readme_example.txt")
    match fs.write_file(&path, &string_from("first line\n")) {
        Result.Ok(count) => print(count),
        Result.Err(error) => print(&error.message),
    }
    match fs.append(&path) {
        Result.Err(error) => print(&error.message),
        Result.Ok(file) => {
            let mut file = file
            match file.write(&string_from("second line\n")) {
                Result.Ok(_) => {},
                Result.Err(error) => print(&error.message),
            }
            match fs.close(file) {
                Result.Ok(_) => {},
                Result.Err(error) => print(&error.message),
            }
        }
    }
    match fs.read_file(&path) {
        Result.Ok(bytes) => print(string_len(&bytes)),
        Result.Err(error) => print(&error.message),
    }
    match fs.remove(&path) {
        Result.Ok(_) => {},
        Result.Err(error) => print(&error.message),
    }
    match fs.read_file(&path) {
        Result.Ok(bytes) => print(string_len(&bytes)),
        Result.Err(error) => print(&error.message),
    }
}
```

```text
11
23
No such file or directory
```

## `std/time`

`unix()` gives the time now in whole seconds since the start of 1970. That is all so far: durations, timers, and dates as text come with the network modules.

```nexus
import "std/time"

fn main() {
    // After the day this page was written.
    print(time.unix() > 1798000000)
}
```

```text
true
```

## What is not here

The plan in `docs/24-production-plan.md` has the order of what comes next: the network, HTTP as a module, a database interface, concurrency, TLS. Of what a reader may look for today: no formatted printing beyond `print` and the `string_push_...` functions, no dates, no directories, no environment or arguments, no sorting, and no password hashing.
