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

Five things hold for the library:

- **Bytes are a `String`.** A `String` holds any bytes, as a string does in Go; text is UTF-8 by convention. `string_byte` reads one byte and `string_push` adds one.
- **What can fail returns an `Option` or a `Result`**, and `?` passes the failure on. Nothing here stops the program for bad input from outside. A function stops the program only for a mistake of the caller, and its comment says so.
- **`unsafe` is only where a module meets C**: `fs`, `os`, `time`, `net`, `net/http2`, `compress/gzip`, `crypto/rand`, `crypto/tls`, `crypto/pkey`, `inspect`, `trace`, `service`, `task`, and `sync`. Two of these have more: `sync` is where a lock that is held is what makes a `&mut` borrow right, and `task` hands its work, and in `each` the elements of a list, to other threads by address. `database/sql`, `net/http` and its middleware, `net/websocket`, and `net/pubsub` use it only for calls of the task runtime: to report or pass on a failure, and to limit the time of a handler. Everything else is NEXUS that the compiler checks.
- **Only TLS, the public keys, gzip, and HTTP/2 need a library of the system.** The first two need OpenSSL 3.0 or later with its header and `pkg-config`: a program that imports neither `crypto/tls`, `crypto/pkey`, nor what is built on them (`net/https`, `net/https2`, `rsa`, `ecdsa`, `ed25519`, `x509`, `database/mysql`, `database/redis`, `aws`) is built without it. `compress/gzip` and `net/http/compress` need zlib and its header (`zlib1g-dev` on Debian), and `net/http2` and `net/https2` need nghttp2 with its header and `pkg-config` (`libnghttp2-dev`).
- **What holds something of the system gives it back by itself.** A file, a connection, and a listener are closed when their owner ends, on every way out of a function. This is the `Drop` trait of the language, which a program can use for its own types (see `docs/20-v0.1-scope.md`).

Every example on this page that has its output under it is run by the test suite. `nexus doc std/<file>.nx` prints every public name of a module with its comment.

| Module | For |
|---|---|
| [`std/encoding/hex`](#stdencodinghex) | bytes as base 16 |
| [`std/encoding/base64`](#stdencodingbase64) | bytes as base 64, standard and for URLs |
| [`std/encoding/json`](#stdencodingjson) | JSON text and values |
| [`std/collections/map`](#stdcollectionsmap) | a hash map |
| [`std/compress/gzip`](#stdcompressgzip) | gzip, by the zlib of the system |
| [`std/crypto/sha256`](#stdcryptosha256-sha512-sha1) | SHA-256 |
| [`std/crypto/sha512`](#stdcryptosha256-sha512-sha1) | SHA-512 and SHA-384 |
| [`std/crypto/sha1`](#stdcryptosha256-sha512-sha1) | SHA-1, for old protocols only |
| [`std/crypto/sha3`](#stdcryptosha3) | SHA-3 and SHAKE |
| [`std/crypto/hmac`](#stdcryptohmac) | sums with a key, and comparing them |
| [`std/crypto/pbkdf2`](#stdcryptopbkdf2) | a key from a password, for storing passwords |
| [`std/crypto/mldsa`](#stdcryptomldsa) | ML-DSA, the post-quantum signature |
| [`std/crypto/rand`](#stdcryptorand) | random bytes for keys |
| [`std/crypto/tls`](#stdcryptotls) | TLS 1.2 and 1.3 on a connection, client and server |
| [`std/crypto/pkey`](#stdcryptopkey-rsa-ecdsa-ed25519-x509), `rsa`, `ecdsa`, `ed25519`, `x509` | keys, signatures, and certificates |
| [`std/io`](#stdio) | `Reader` and `Writer` |
| [`std/fs`](#stdfs) | files and directories |
| [`std/os`](#stdos) | arguments, the environment, `.env` files, exit |
| [`std/time`](#stdtime) | clocks, lengths of time, dates as text |
| [`std/log`](#stdlog) | log lines as text or JSON |
| [`std/sync`](#stdsync) | a mutex that owns what it guards, an atomic number, a channel |
| [`std/task`](#stdtask) | tasks that run beside each other, owned by a group that waits for them |
| [`std/inspect`](#stdinspect) | a look into the running program: its tasks, and what each waits for |
| [`std/trace`](#stdtrace) | follows one request through its tasks and on to other programs |
| [`std/trace/otlp`](#stdtraceotlp) | sends that to what collects traces: Jaeger, Tempo, OpenTelemetry |
| [`std/service`](#stdservice) | a program that ends when the system asks it to, and gives its place to a new version without a dropped request |
| [`std/database/sql`](#stddatabasesql) | statements, parameters, rows, and transactions, for any SQL database |
| [`std/database/mysql`](#stddatabasemysql) | MySQL: TLS, a pool, prepared statements |
| [`std/database/redis`](#stddatabaseredis) | Redis and Valkey: keys, hashes, lists, sets, messages, a pool |
| [`std/aws`](#stdaws), and `aws/s3`, `sqs`, `sns`, `ses`, `dynamodb`, `secretsmanager`, `ssm`, `lambda` | Amazon Web Services |
| [`std/net`](#stdnet) | TCP, UDP, and the addresses of a name |
| [`std/net/http`](#stdnethttp) | an HTTP/1.1 server, a router, and a client |
| [`std/net/https`](#stdnethttps) | that server and client over TLS |
| [`std/net/http2`](#stdnethttp2) | the same handlers over HTTP/2 and HTTP/1.1 on one port, and a client |
| [`std/net/https2`](#stdnethttps2) | that server and client over TLS, for browsers and the web |
| [`std/net/websocket`](#stdnetwebsocket-stdnetwss) | WebSocket on that server, and a client |
| [`std/net/wss`](#stdnetwebsocket-stdnetwss) | the client of WebSocket over TLS |
| [`std/net/pubsub`](#stdnetpubsub) | rooms by name, one message to many |
| [`std/net/http/middleware`](#stdnethttpmiddleware) | request id, access log, CORS, security headers, tokens, rate limit |
| [`std/net/http/compress`](#stdnethttpcompress) | answers sent with gzip |

## Errors of several kinds

Each module says what failed with a type of its own: `io.Error`, `json.Error`, `sql.Error`, and so on. A function that meets several of them returns an `enum` of its own, with one variant for each, and `?` wraps the error it passes on in the variant that holds that type. There is no one error type for all of them.

```nexus
import "std/io"
import "std/fs"
import "std/encoding/json"

enum LoadError {
    File(io.Error),
    Text(json.Error),
}

fn load(path: &String) -> Result<json.Value, LoadError> {
    let text = fs.read_file(path)?
    Result.Ok(json.parse(&text)?)
}

fn report(path: str) {
    match load(&string_from(path)) {
        Result.Ok(value) => print(&json.write(&value)),
        Result.Err(failure) => {
            match failure {
                LoadError.File(error) => print(&error.message),
                LoadError.Text(error) => print(error.message),
            }
        }
    }
}

fn main() {
    report("no-such-file.json")
    // Empty, so it is not JSON.
    report("/dev/null")
}
```

```text
No such file or directory
unexpected end of text
```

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

A hash map from keys of any type to values of any type: `new`, `insert` (which gives back the value that was there), `get` and `get_mut` (a borrow of the value, which may be absent), `contains`, `remove`, `len`. The entries are in `entries`, in the order they were added, until a `remove`, which puts the last entry in the place of the one it takes out.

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

## `std/compress/gzip`

gzip (RFC 1952) through the zlib of the system. `compress(bytes, level)` gives what `gunzip` reads; `level` goes from 1, the fastest, to 9, the shortest, and `gzip.LEVEL` is 6, as the `gzip` command has it. `decompress(bytes, most)` gives the bytes back, or a `Refusal`, which `reason` puts in words: `TooLong`, `Truncated`, `Corrupt`, or `Trailing`.

```nexus
import "std/compress/gzip"

fn show(bytes: &String, most: i32) {
    match gzip.decompress(bytes, most) {
        Result.Ok(text) => print(string_len(&text)),
        Result.Err(refusal) => print(gzip.reason(&refusal)),
    }
}

fn main() {
    let mut text = string_new()
    for _ in 0..1000 {
        string_push_str(&mut text, "NEXUS ")
    }
    let mut small = gzip.compress(&text, gzip.LEVEL)
    print(string_len(&small) < 100)
    show(&small, 6000)
    show(&small, 5999)
    show(&string_slice(&small, 0, 20), 6000)
    show(&text, 6000)
    string_append(&mut small, &string_from("and more"))
    show(&small, 6000)
}
```

```text
true
6000
the decompressed data is longer than the limit
the compressed data ends too early
the data is not gzip, or is damaged
something else follows the compressed data
```

The limit has no default, because a few bytes of gzip can stand for a thousand times as many: whoever takes them from outside says how many are too many, and at the limit it stops. Several compressed pieces one after the other, as `cat a.gz b.gz` makes them, are read as one, with one limit for all. Anything else after the end is refused, and nothing is given of data that is refused. The whole input and the whole result are in memory: there is no reading piece by piece.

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

SHA-1 is broken for telling two documents apart and is here for protocols that name it. None of the three is a way to store a password: that needs a slow function made for it, which is [`std/crypto/pbkdf2`](#stdcryptopbkdf2). bcrypt and argon2 are not here.

## `std/crypto/sha3`

SHA-3 of FIPS 202. `sum_256(bytes)`, `sum_384`, and `sum_512` give sums of 32, 48, and 64 bytes. SHAKE gives as many bytes as are asked for: `sum_shake128(bytes, count)` and `sum_shake256(bytes, count)`. For input or output in parts, `shake128()` or `shake256()` starts a sponge, `absorb(sponge, bytes)` takes in a part, and `squeeze(sponge, count)` gives the next bytes; after the first `squeeze` nothing more can be taken in, and the program stops if that is tried.

```nexus
import "std/crypto/sha3"
import "std/encoding/hex"

fn main() {
    print(&hex.encode(&sha3.sum_256(&string_from("abc"))))
    let mut sponge = sha3.shake256()
    sha3.absorb(&mut sponge, &string_from("a"))
    sha3.absorb(&mut sponge, &string_from("bc"))
    let first = sha3.squeeze(&mut sponge, 8)
    let next = sha3.squeeze(&mut sponge, 8)
    print(&hex.encode(&first))
    print(&hex.encode(&next))
    print(&hex.encode(&sha3.sum_shake256(&string_from("abc"), 16)))
}
```

```text
3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532
483366601360a877
1c6863080cc4114d
483366601360a8771c6863080cc4114d
```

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

## `std/crypto/pbkdf2`

`sha256(password, salt, rounds, length)` makes a key from a password with PBKDF2 and HMAC-SHA-256 (RFC 8018). It is slow on purpose: a server stores the salt, the count of rounds, and the key, never the password, and someone who reads the stored keys has to do the same work for every guess. 600,000 rounds, what OWASP names for this function, take about 0.2 seconds on an Apple M4 Max.

```nexus
import "std/crypto/pbkdf2"
import "std/crypto/hmac"
import "std/encoding/hex"

fn main() {
    // When the password is set: a salt from `rand.bytes(16)`, kept
    // beside the key. Fixed here so that the example prints the same.
    let salt = string_from("0123456789abcdef")
    let stored = pbkdf2.sha256(&string_from("correct horse"), &salt, 1000, 32)
    print(&hex.encode(&stored))

    // When someone logs in: the same again, and a comparison that
    // takes the same time for a right and a wrong key.
    let tried = pbkdf2.sha256(&string_from("correct horsf"), &salt, 1000, 32)
    print(hmac.equal(&stored, &tried))
}
```

```text
70183c0f60ee9e0441f64efab334e17f97a17f2073f7dd5acba3d3f12af09383
false
```

The salt is 16 random bytes or more, another for each password, so that two users with one password have different keys. `examples/service/store.nx` stores passwords this way.

## `std/crypto/mldsa`

ML-DSA of FIPS 204: a signature that a quantum computer is not known to break, in three sizes, `Level.L44`, `Level.L65`, and `Level.L87`. The private key is a seed of 32 bytes from `rand.bytes(32)`. `public_key(level, seed)` gives the key to give away, `sign(level, seed, message, context, random)` a signature, and `verify(level, public_key, message, context, signature)` whether it is one. `context` is empty unless a protocol says otherwise. `random` is 32 bytes from `rand.bytes`; 32 zero bytes give the one signature that a test can compare.

| | Public key | Signature |
|---|---|---|
| `Level.L44` | 1312 bytes | 2420 bytes |
| `Level.L65` | 1952 bytes | 3309 bytes |
| `Level.L87` | 2592 bytes | 4627 bytes |

```nexus
import "std/crypto/mldsa"
import "std/crypto/rand"

fn main() {
    let seed = rand.bytes(32)
    let key = mldsa.public_key(mldsa.Level.L65, &seed)
    let message = string_from("pay 100 to Ann")
    let signature = mldsa.sign(mldsa.Level.L65, &seed, &message, &string_new(), &rand.bytes(32))
    print(string_len(&key))
    print(string_len(&signature))
    print(mldsa.verify(mldsa.Level.L65, &key, &message, &string_new(), &signature))
    print(mldsa.verify(mldsa.Level.L65, &key, &string_from("pay 900 to Ann"), &string_new(), &signature))
}
```

```text
1952
3309
true
false
```

The keys and signatures are those OpenSSL makes from the same seed, byte for byte, and each verifies what the other signs. **Signing has not been reviewed for what its timing tells about the seed**: nothing in the language promises that the compiler keeps a comparison free of branches. `verify` works on public values only and has no such limit. Sign where the one who could measure the time is trusted.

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

## `std/crypto/tls`

TLS 1.2 and 1.3 for a connection of `std/net`, by OpenSSL. The `Conn` stays what it was: it is read and written as before, the bytes cross the network encrypted, and it closes when its owner ends.

A client checks the certificate of the server, and that it is for the name asked for. `client()` trusts the roots of the system; `add_root(&mut config, &pem)` also trusts those of a PEM text. `use_certificate(&mut config, &chain, &key)` shows one to a server that asks for it.

    let settings = tls.client()
    let mut conn = tls.dial(&string_from("example.com"), 443, &settings, 10 * time.SECOND)?
    print(&tls.version(&conn))

`connect(&mut conn, &name, &config, wait)` starts TLS on a connection that is open already, as a protocol does that asks for it in the clear first. A server makes its settings once with `server(&chain, &key)` and calls `accept(&mut conn, &config)` for each connection; the handshake is done by the reads and writes that follow. `protocols(&mut config, &names)` offers or chooses among protocols by ALPN, and `protocol(&conn)` says which was settled.

A connection that ends without the closing message of TLS is an error, not an end: what was read may be cut short. `accept_any_certificate` stops the checking, which leaves a connection that whoever stands between can read; it is for a test.

## `std/crypto/pkey`, `rsa`, `ecdsa`, `ed25519`, `x509`

Signatures with a public key, by OpenSSL: RSA (PKCS #1 1.5 with SHA-256), ECDSA on P-256 with SHA-256, and Ed25519. `pkey` has the keys: `private_key(&pem)` and `public_key(&pem)` read them, `private_pem` and `public_pem` write them, and `generate_rsa(bits)`, `generate_p256()`, and `generate_ed25519()` make them. `rsa`, `ecdsa`, and `ed25519` sign and verify with one kind each and refuse a key of another; `ecdsa.sign_fixed` and `verify_fixed` use the form of 64 bytes that tokens have; `rsa.sign` and `rsa.verify` also refuse a key below 2048 bits, which `pkey` itself does not. `x509` reads a certificate: whom it is of, who signed it, when it is valid, whether it is for a name, and its public key. It does not say whether to trust it, which `tls` does on a connection.

```nexus
import "std/crypto/pkey"
import "std/crypto/ed25519"

fn run() -> Result<i32, pkey.Error> {
    let private = ed25519.generate()?
    let public = pkey.public_of(&private)?
    let message = string_from("pay Ann 10")
    let signature = ed25519.sign(&private, &message)?
    print(string_len(&signature))
    print(ed25519.verify(&public, &message, &signature))
    print(ed25519.verify(&public, &string_from("pay Ann 1000"), &signature))

    // A public key is read from the text it is written as.
    let read = pkey.public_key(&pkey.public_pem(&public))?
    print(ed25519.verify(&read, &message, &signature))
    Result.Ok(0)
}

fn main() {
    match run() {
        Result.Ok(_) => {},
        Result.Err(error) => print(&error.message),
    }
}
```

```text
64
true
false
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

A file is closed when its owner ends, also on the way out of an error. `close(file)` closes it sooner and says whether that worked, which matters after writing: an error there can mean that what was written did not reach the disk.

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

### Directories

`make_dir(path)` and `remove_dir(path)` make and remove a directory, which must be empty to be removed. `read_dir(path)` gives the names in it, in no order to count on. `exists`, `is_file`, and `is_dir` ask what is at a path, `size(path)` gives the bytes of a file, and `rename(from, to)` gives a file another name, in place of what has that name.

```nexus
import "std/fs"

fn main() {
    let dir = string_from("std_readme_example.dir")
    let draft = string_from("std_readme_example.dir/draft")
    let report = string_from("std_readme_example.dir/report")
    match fs.make_dir(&dir) {
        Result.Ok(_) => print(fs.is_dir(&dir)),
        Result.Err(error) => print(&error.message),
    }
    // Written under another name and renamed: a reader sees the old
    // file or the new one, never a part.
    match fs.write_file(&draft, &string_from("the report")) {
        Result.Ok(_) => {},
        Result.Err(error) => print(&error.message),
    }
    match fs.rename(&draft, &report) {
        Result.Ok(_) => {},
        Result.Err(error) => print(&error.message),
    }
    match fs.read_dir(&dir) {
        Result.Ok(names) => {
            for name in &names {
                print(name)
            }
        }
        Result.Err(error) => print(&error.message),
    }
    match fs.size(&report) {
        Result.Ok(size) => print(size),
        Result.Err(error) => print(&error.message),
    }
    // A directory must be empty to be removed.
    match fs.remove_dir(&dir) {
        Result.Ok(_) => print("removed"),
        Result.Err(_) => print("not empty"),
    }
    match fs.remove(&report) {
        Result.Ok(_) => {},
        Result.Err(error) => print(&error.message),
    }
    match fs.remove_dir(&dir) {
        Result.Ok(_) => print(fs.exists(&dir)),
        Result.Err(error) => print(&error.message),
    }
}
```

```text
true
report
10
not empty
false
```

## `std/os`

`args()` gives the arguments of the program, its own name first. `env(name)` gives a variable of the environment if it is set (it and `set_env` can be called from any thread), and `env_or(name, otherwise)` its value or another when it is not set or empty. `exit(code)` ends the program. `write_out(bytes)` and `write_err(bytes)` write to the two outputs without the end of line that `print` adds.

Settings in a file: `load_env(path)` reads a `.env` file and sets its variables, except those that are set already, so what the one who starts the program sets wins over the file. `parse_env(text)` only reads the text. A line is `NAME=value`, with `export` before it or a `# comment` after it if wanted; a value in double quotes may have `\n` and may go over lines, and one in single quotes is taken as it is. Nothing is put in for `$NAME`. Load the file before the server starts its threads.

```nexus
import "std/os"

fn main() {
    print(&os.env_or("NEXUS_GUIDE_PORT", "8080"))
    let file = string_from("# settings\nNEXUS_GUIDE_PORT=9000\nexport NEXUS_GUIDE_NAME=\"two words\"  # a comment\n")
    match os.parse_env(&file) {
        Result.Err(line) => print(line),
        Result.Ok(variables) => {
            for variable in &variables {
                let mut line = string_clone(&variable.name)
                string_push_str(&mut line, " is ")
                string_append(&mut line, &variable.value)
                print(&line)
            }
        }
    }
    match os.parse_env(&string_from("A=1\nnot a setting\n")) {
        Result.Err(line) => print(line),
        Result.Ok(_) => print("read"),
    }
    print(list_len(&os.args()) >= 1)
}
```

```text
8080
NEXUS_GUIDE_PORT is 9000
NEXUS_GUIDE_NAME is two words
2
true
```

## `std/time`

A point in time is seconds since the start of 1970 as an `i64`, which `unix()` gives for now. A length of time is nanoseconds as an `i64`, written with `time.SECOND`, `MILLISECOND`, `MICROSECOND`, `MINUTE`, and `HOUR`. `steady()` reads a clock that only goes forward, for measuring; `sleep(length)` waits; in a task that was asked to stop (`task.stop`) it returns at once.

Dates are in UTC. `rfc3339(unix)` and `parse_rfc3339(text)` are the form JSON and logs use, and the text may carry an offset; `http_date(unix)` and `parse_http_date(text)` are the form of the `Date` and `Expires` headers. `date(unix)` gives the parts of a date, and `of_date(date)` the point in time, or nothing for a date the calendar does not have. There are no time zones by name.

```nexus
import "std/time"

fn main() {
    // 1798277400 seconds after the start of 1970.
    print(&time.rfc3339(1798277400))
    print(&time.http_date(1798277400))
    match time.parse_rfc3339(&string_from("2026-12-26T16:30:00+07:00")) {
        Option.Some(unix) => print(unix),
        Option.None => print("not a date"),
    }
    match time.parse_rfc3339(&string_from("2026-02-30T00:00:00Z")) {
        Option.Some(unix) => print(unix),
        Option.None => print("not a date"),
    }
    let date = time.date(1798277400)
    print(date.year)
    print(date.weekday)

    // How long something took.
    let before = time.steady()
    time.sleep(10 * time.MILLISECOND)
    print(time.steady() - before >= 10 * time.MILLISECOND)
    // After the day this page was written.
    print(time.unix() > 1798000000)
}
```

```text
2026-12-26T09:30:00Z
Sat, 26 Dec 2026 09:30:00 GMT
1798277400
not a date
2026
6
true
true
```

## `std/log`

`log.new()` gives a logger that writes lines a person reads, `log.json()` one that writes JSON lines for a program that collects them. `info(logger, message)` writes a line, and so do `debug`, `warn`, and `error`. For a line with fields, `fields()` starts a set, `text`, `int`, `number`, and `flag` add to it, and `info_with(logger, message, fields)` writes it. A logger writes the lines of its level `least` and above: `Info` at first.

A line that a task writes inside a trace (`std/trace`) ends with `trace_id` and `span_id`, so that the lines of one request can be found together.

Lines go to standard error, each in one write, so the lines of two threads do not mix. A value that holds a space, a quote, or an end of line is written in quotes with those escaped: what a client sends cannot start a line of its own.

```nexus
import "std/log"
import "std/os"

fn main() {
    let mut fields = log.fields()
    log.text(&mut fields, "path", &string_from("/users"))
    log.int(&mut fields, "status", 200)
    log.text(&mut fields, "agent", &string_from("curl 8.0"))
    // `format` gives the line that `info_with` would write to standard
    // error, for a time that is given: 1798277400.
    os.write_out(&log.format(&log.new(), 1798277400, log.Level.Info, "request", &fields))
    os.write_out(&log.format(&log.json(), 1798277400, log.Level.Warn, "request", &fields))

    let mut logger = log.new()
    logger.least = log.Level.Warn
    print(log.writes(&logger, log.Level.Info))
    // Not written: below the level of the logger.
    log.info(&logger, "listening")
}
```

```text
2026-12-26T09:30:00Z INFO request path=/users status=200 agent="curl 8.0"
{"time":"2026-12-26T09:30:00Z","level":"warn","msg":"request","path":"/users","status":200,"agent":"curl 8.0"}
false
```

## `std/sync`

Values that threads share and change. A NEXUS value has one owner and a `&` borrow only reads, so two threads cannot change a value together by accident: what they share, in a `Shared` or in the state of a function made with `bind`, they only read. To change something that is shared, put it in a `Mutex`.

| Function | What it does |
|---|---|
| `mutex(value)` | a `Mutex<T>` that owns `value` |
| `with(&mutex, argument, work)` | calls `work(&mut value, argument)` while no other thread is inside, and gives what it returns |
| `when(&mutex, ready, argument, work)` | the same, once `ready(&value)` is true; until then the thread waits. `Option.None`, with `work` not called, if the task was asked to stop first |
| `when_within(&mutex, ready, wait, argument, work)` | the same for at most `wait` nanoseconds; `Option.None` if the value was not ready by then |
| `into_value(mutex)` | the value, from a mutex that has no other owner |
| `repair(&mutex, argument, work)` | for a mutex that a failed call marked: calls `work` as `with` does and takes the mark away; `Option.None`, with `work` not called, if there is none |
| `atomic(number)`, `load`, `store`, `add`, `swap_if` | an `i64` that threads change without a lock |
| `channel(room)`, `send`, `receive`, `receive_within`, `close` | a queue between threads that holds at most `room` values |

In a task that was asked to stop (`task.stop`), `when`, `when_within`, `receive`, and `receive_within` give nothing instead of waiting longer, and `send` to a full channel gives false, within 20 milliseconds. A value that is ready is worked on all the same. What `when` and `when_within` give is an `Option`, so their `work` returns a value; one that has nothing to tell returns a number.

The value of a `Mutex` is a private field: no code outside `std/sync` can name it, so the only way to it is `with` and its kin, which hold the lock. `work` is a plain function and gets what it needs from outside as `argument`, moved in. It cannot hand out a borrow of the value, since a borrow cannot be stored or returned past the call.

A `work` that fails inside `task.attempt` may leave the value half changed. The mutex lets go of its lock and is marked: every later `with`, `when`, `when_within`, and `into_value`, and every thread that was waiting in `when`, fails too, and says why the first one failed. `repair` puts the value right and takes the mark away. A failure in `ready`, which only reads, marks nothing. The `Drop` of a value in a marked mutex still runs when the mutex ends, and sees the value as the failed call left it. `send` and `receive` of a channel lock a mutex in the same way.

```nexus
import "std/sync"
import "std/task"

// What the tasks share. Each task is an owner of the same two values.
struct Counting {
    visits: Shared<sync.Mutex<List<String>>>,
    total: Shared<sync.Atomic>,
    name: String,
}

fn add(names: &mut List<String>, name: String) -> i32 {
    list_push(names, name)
    list_len(names)
}

fn counting(state: &Counting) {
    for _ in 0..1000 {
        sync.add(&*state.total, 1)
    }
    sync.with(&*state.visits, string_clone(&state.name), add)
}

fn main() {
    let visits: Shared<sync.Mutex<List<String>>> = shared_new(sync.mutex(list_new()))
    let total = shared_new(sync.atomic(0))
    {
        let group = task.group()
        task.start(&group, bind(Counting { visits: clone(&visits), total: clone(&total), name: string_from("Ann") }, counting))
        task.start(&group, bind(Counting { visits: clone(&visits), total: clone(&total), name: string_from("Bob") }, counting))
        task.start(&group, bind(Counting { visits: clone(&visits), total: clone(&total), name: string_from("Cat") }, counting))
        // The end of the group waits for the three.
    }
    print(sync.load(&*total))
    print(sync.with(&*visits, string_from("main"), add))
}
```

```text
3000
4
```

Three rules that the compiler does not check. A `work` that uses the same mutex again fails with a message, since it would wait for itself. Two threads that take two mutexes in different orders can wait for each other for ever, so take one at a time, or always in one order. And a `Mutex` cannot be cloned or written over inside a `Shared`; make it once and share it.

A channel is how one thread hands values to another. `send` waits while the channel is full, which keeps a fast sender from filling the memory; `receive` waits for a value and gives `Option.None` when the channel is closed and empty.

```nexus
import "std/sync"
import "std/task"

struct Squares {
    numbers: Shared<sync.Channel<i64>>,
    answers: Shared<sync.Channel<i64>>,
}

// A worker: takes numbers until the channel is closed and empty.
fn squares(state: &Squares) {
    loop {
        match sync.receive(&*state.numbers) {
            Option.Some(number) => sync.send(&*state.answers, number * number),
            Option.None => return,
        }
    }
}

fn main() {
    let numbers: Shared<sync.Channel<i64>> = shared_new(sync.channel(4))
    let answers: Shared<sync.Channel<i64>> = shared_new(sync.channel(100))
    let group = task.group()
    for _ in 0..3 {
        task.start(&group, bind(Squares { numbers: clone(&numbers), answers: clone(&answers) }, squares))
    }
    let mut number: i64 = 1
    while number <= 100 {
        sync.send(&*numbers, number)
        number += 1
    }
    sync.close(&*numbers)
    task.wait(&group)
    sync.close(&*answers)

    let mut sum: i64 = 0
    loop {
        match sync.receive(&*answers) {
            Option.Some(square) => sum += square,
            Option.None => break,
        }
    }
    print(sum)
}
```

```text
338350
```

## `std/task`

Work beside other work. A task is a function with state, made with `bind`, that runs beside the one that started it. Every task belongs to a `Group`, and the group waits for its tasks when it ends, at the end of the block that holds it. So no task outlives the function that started it, and what a task owned has been released when the group has waited.

| Function | What it does |
|---|---|
| `group()` | a `Group` with no tasks |
| `start(&group, work)` | runs `work`, a `Bound<fn()>`, as a task; false if the system gave no room for one |
| `start_with(&group, value, work)` | runs `work(value)` as a task; the task owns `value` and can change and end it |
| `spawn(&group, value, work)` | the same for a `work` that returns a result (one that returns nothing goes to `start_with`); a `Task<R>`, or nothing if the system gave no room for a task |
| `join(task)` | waits for the task and gives its result; if the task failed, fails with the same reason |
| `join_or_stopped(task)` | the same, but `Option.None` if the caller was asked to stop before the task was done; the task goes on |
| `map(items, tasks, state, work)` | calls `work(&state, item)` for each item of a list in up to `tasks` tasks, the caller counted as one, and gives the results in the order of the items |
| `each(&mut items, tasks, state, work)` | the same for a list that is borrowed and not moved: calls `work(&state, &mut item)` for each element, which it can change where it is |
| `wait(&group)` | waits until every task of the group is done |
| `running(&group)` | how many tasks of the group are running now |
| `failed(&group)` | why the first task of the group that failed did, or nothing; it does not wait |
| `supervise(&group, work, most, within)` | `start`, for work that is run again when it fails, at most `most` times within `within` nanoseconds |
| `stop(&group)` | asks the tasks of the group, and the tasks they started, to stop |
| `stop_after(&group, wait)` | the same, `wait` nanoseconds from now |
| `stop_asked(&group)`, `stopped()` | whether the group, or the task that calls, was asked to stop |
| `label(&text)` | says what the task that calls it does from here on, for who looks at the running program (`std/inspect`) |

```nexus
import "std/task"
import "std/time"

// What every call reads. Each value of the list is moved into one call.
struct Scale {
    by: i64,
}

fn scaled(scale: &Scale, value: i64) -> i64 {
    value * scale.by
}

fn raise(scale: &Scale, price: &mut i64) {
    price *= scale.by
}

// Waits an hour, unless the task is asked to stop.
fn patient(unused: i32) -> bool {
    time.sleep(time.HOUR)
    task.stopped()
}

fn main() {
    let mut numbers: List<i64> = list_new()
    for number in 1..6 {
        list_push(&mut numbers, number as i64)
    }
    let results = task.map(numbers, 4, Scale { by: 10 }, scaled)
    for result in &results {
        print(result)
    }

    // The list stays the caller's, with its elements changed.
    let mut prices: List<i64> = list_new()
    list_push(&mut prices, 3)
    list_push(&mut prices, 4)
    task.each(&mut prices, 2, Scale { by: 100 }, raise)
    print(prices[0] + prices[1])

    let group = task.group()
    match task.spawn(&group, 0, patient) {
        Option.Some(waiting) => {
            task.stop_after(&group, 10 * time.MILLISECOND)
            print(task.join(waiting))
        },
        Option.None => print("no task"),
    }
}
```

```text
10
20
30
40
50
700
true
```

A task is asked to stop, never made to. `stop` sets a flag that every wait which can answer "nothing" observes: a read or a write of `std/net` fails with an error for which `net.stopped` is true, `accept` gives an error, `sync.receive` gives nothing, `time.sleep` returns at once. The task then leaves by its ordinary ways out, so its files and connections are closed as always. A task that works long without waiting asks `task.stopped()` now and then. The flag cannot be cleared: a task started in the group after `stop` is asked from its start.

What a task can reach is what was moved into its state, and that state is only read. A borrow cannot be put into the state of a bound function, so a task never holds a borrow of a value that belongs to another task. What tasks change together goes through `std/sync`, as in the two examples above.

### A failure that does not end the program

`task.attempt(&state, work)` calls `work(&state)` and returns `Result.Ok` with what it returned, or `Result.Err` with why it failed. A failed `assert`, an index or a handle that names nothing, and arithmetic that overflows are failures. Everything held between the failure and `attempt` is released on the way, as a `return` releases it.

```nexus
import "std/task"

fn price_of(wanted: &i32) -> i32 {
    let mut prices: List<i32> = list_new()
    list_push(&mut prices, 120)
    let price = prices[wanted]
    price
}

fn say(wanted: i32) {
    match task.attempt(&wanted, price_of) {
        Result.Ok(price) => print(price),
        Result.Err(failure) => print(&failure.message),
    }
}

fn main() {
    say(0)
    say(3)
    say(0)
}
```

```text
120
list index out of range (line 6)
120
```

Every task has the same boundary around it. A task that fails ends alone: what it held is released, a line `task failed: ...` with the reason is written to stderr, and its group keeps the first such failure, which `task.failed(&group)` gives as an `Option` of a `Failure`, the same as `attempt` gives. After `task.wait` it speaks for every task started before.

`task.supervise` starts a task that is run again when it fails, in the same task and from its beginning, until a run returns. Once it has failed more than `most` times within `within` nanoseconds (at 0 or less, more than `most` times at all), or when the group was asked to stop, it is not run again: the task has failed, and `failed` gives the last reason. A failure that is followed by another run writes `supervised task failed: ...` to stderr and is not kept by the group. Every run reads the same state, and what the runs share is as the failed one left it: a mutex that it held is marked, so work that locks one begins with `sync.repair`. A program that is to stop the other tasks when one is given up asks `failed` while they run, and calls `stop`.

Who needs the result of a task fails with it: `join` of a failed task, and `map` and `each` with a failed call, fail in the caller, with the same reason, after every call that was started has ended. No further value is taken from the list once a call has failed, so `map` never gives a shorter list. Nothing else fails: a receiver of a channel, or a `when`, that counts on a task that failed waits until the channel is closed or it is asked to stop.

A group that ends because the call that owns it failed asks its tasks to stop before it waits for them: what the call still had to do for them, such as to close a channel that they read, will not be done. Its tasks hear this in `sync.when` as in the other waits. The end of a group, `wait`, and `join` are the waits that go on when their own task is asked to stop, since what they wait for has to happen.

What still ends the program: out of memory, a string or a list that would be longer than 2147483647, a stack that overflows, a failure inside a `Drop`, a failure in a function that C called, and a failure in `main` outside every `attempt`. `work` is given its state to read only, so what it changes and leaves behind is behind a `sync.Mutex`, an `Atomic`, or a `Channel`. A mutex whose `work` failed is marked, so that the next to lock it is told (`std/sync`, `repair`). A handle of C that is held as a bare `Ptr`, with no struct with a `Drop` around it, is not released. A handler of `std/net/http` that fails is answered with 500, and its connection goes on. A route of the router that fails is answered inside the middleware around the router, so its 500 is logged and has their headers. A value behind a `Shared` is ended only after the `Drop` of the value that holds it has returned, so a `Drop` that waits, as that of a group does, cannot count on one inside the same `Shared` to run first.

**What runs a task.** A task has a stack of its own, and all tasks share a few threads of the system, about one for each processor. A task that waits, for a socket, a time, a lock, a channel, or another task, is put down, and its thread goes on with another one. So 100,000 tasks can wait at once (on Linux before 6.13 about 30,000), and one that waits holds about 9 KB on Linux and 16 KB on macOS, where a thread holds 29 to 40 KB on Linux. After a wait a task may go on on another thread. A task that computes for long, or that waits inside C or for a file, keeps its thread; after 10 to 15 milliseconds another thread takes over the tasks that wait behind it, up to 256 threads. So an `extern` C library that keeps something for each thread must not be left in the middle by a wait, or is used from `main`, which always runs on the first thread. Where this guide says of a server that a connection has, or holds, a thread, it is a task that it has.

Two variables of the environment change this when a program starts. `NEXUS_TASKS=0` gives each task a thread for itself, as it was until 2026-12-30; that is worth a try for a program that uses such a C library, or for a server of HTTP/2 on few processors with few connections, which answers up to 40% more small requests that way. `NEXUS_TASK_WORKERS=<n>` sets how many threads share the tasks. The design and all measurements are in `docs/31-light-tasks.md`.

Starting a task and waiting for it takes about 1.2 microseconds from another task and 6 from `main`, on an Apple M4 Max, against 8 nanoseconds for a `with` on a mutex that nobody else wants and 1 for `add` on an atomic. A server on `net.serve_turns`, as that of `std/net/http` is, holds a task for a connection only while there is work for it; `net.serve` holds one for as long as the connection is open. A task ends when its function returns or fails (above); nothing else ends it, and `stop` is what tells it to return.

## `std/inspect`

A look into the running program: which tasks there are, what each waits for and since when, how long the queues are, memory, and connections. A program that opens a file for it can be asked at any time, without a stop and without a new start:

```
let inspector = inspect.open(&string_from("/run/app/look"))?
```

```sh
curl --unix-socket /run/app/look http://app/
curl --unix-socket /run/app/look http://app/json
```

This is a server while it answers `GET /slow/7`, whose handler started five tasks and waits for them:

```text
process      70780, up 1.51 s, 1.00 s of processors
memory       2.37 MB, at most 2.37 MB
descriptors  15 of 1048576
tasks        9: 2 run, 7 wait, 0 wait for a thread; in the queues 0
threads      5 for 16 processors, 2 run a task
connections  1 open, 1 with a task, 0 requests in a queue
pool out     3

TASK    FROM    AGE         DOES                           STATE
0               1.51 s      main                           waits 40.8 ms for its connections
1025    0       1.51 s      answers looks                  waits 46.0 us to read
1027    0       1.00 s      GET /slow/7                    waits 1.00 s for its tasks: 2049, 1029, 3073, 2050, 4097
2049    1027    1.00 s                                     waits 1.00 s for a time
1029    1027    1.00 s      counts                         runs for 1.00 s
3073    1027    1.00 s                                     waits 1.00 s for a value from a channel
2050    1027    1.00 s                                     waits 951 ms for a lock that task 2049 had
4097    1027    1.00 s                                     waits 1.00 s to read from 127.0.0.1 64654
5121    1025    24.0 us     GET /                          runs for 27.0 us
```

`FROM` is the task that made the group of a task, and so started it. The numbers never come twice, and one that is higher is not always younger. A server of `std/net/http`, and so of `http2`, `https`, and `https2`, says of each request what it is, its method and its path without what follows a `?`. Any other task says it with `task.label`. While a tracer of `std/trace` is open, a line ends with the number of the trace that the task is in.

| Function | What it does |
|---|---|
| `open(&path)` | answers looks on the file at `path`, in a task of its own, until the `Inspector` that it returns ends; an error if the file cannot be made |
| `open_with(&path, options)` | the same with `Options`: `tasks`, how many tasks an answer names at most (1,000, the oldest), and `numbers`, a `Bound<fn() -> List<Number>>` with numbers of the program's own, asked for at each look |
| `look(most)` | the look itself, a `Look` with at most `most` tasks, for a program that wants to judge it |
| `text(&look)`, `to_json(&look)` | a look as the lines above, and as JSON with times in thousandths of a second |

```nexus
import "std/inspect"
import "std/sync"
import "std/task"
import "std/time"

fn cook(orders: Shared<sync.Channel<i32>>) {
    task.label(&string_from("cook"))
    sync.receive(&*orders)
}

// What the tasks that have a label do.
fn tell() {
    let look = inspect.look(100)
    for one in &look.tasks {
        if string_len(&one.label) > 0 {
            print(&one.label)
            let state = &one.state
            match state {
                inspect.State.Waits(wait) => match wait {
                    inspect.Wait.Receive => print("waits for a value from a channel"),
                    _ => print("waits for something else"),
                },
                _ => print("does not wait"),
            }
        }
    }
}

fn main() {
    let orders: Shared<sync.Channel<i32>> = shared_new(sync.channel(1))
    let group = task.group()
    task.start_with(&group, clone(&orders), cook)
    time.sleep(200 * time.MILLISECOND)
    tell()
    sync.send(&*orders, 1)
}
```

```text
cook
waits for a value from a channel
```

**Who may look.** The file is a socket that only the user of the program, and the administrator, can connect to (mode 0600). It is not on the network and is not to be put there by a proxy: a look names paths, and paths have names and numbers of people in them. It names no header, no body, and nothing after the `?` of a path. What a client can write into its path cannot steer a terminal: control characters, and bytes that are not UTF-8, are shown as `?`. A file that a program left when it was killed is replaced by the next; one on which a program still listens is an error, and so is any other file at that path.

**What it does not see.** A task that waits inside C, or for a file, is shown as one that runs; so is a thread that waits for the disk. A task that has not begun is only in the number of the queues. `that task 2049 had` is who had the lock when the wait began; with `NEXUS_TASKS=0` it is not known. The tasks are seen one after the other, so two lines may be from moments apart. An `Inspector` says nothing of the past: for what one request did, there are `std/trace` and the log.

**What it costs.** Every wait notes why and since when, whether anybody looks or not. Beside the version before it, a server on Linux answered up to 2% fewer requests, about as much as two runs of the same program differ, and 5% fewer over HTTP/1.1 with 32 requests at once, where runs differ by 10%. A look at 1,000 tasks takes about 0.1 milliseconds and one at 100,000 about 13, during which no task of the same group can begin or end. How it is made is in `docs/34-running-it.md`.

## `std/trace`

Follows one request through the program and on to the next one: which parts it had, how long each took, and what went wrong in which. A part is a *span*, and the spans of one request are a *trace*. A program opens a tracer and says where the spans go, here to a collector such as Jaeger:

```
let tracer = trace.open(otlp.sender("shop", &string_from("http://127.0.0.1:4318")))?
```

From then on, until `tracer` ends, this happens without another line:

- a server of `std/net/http`, and so of `https`, `http2`, and `https2`, begins a span for each request, `GET /order/:id`, with the status;
- what the handler asks others is a span inside it: a request of the clients of these modules, a statement of `std/database/sql`, a command of `std/database/redis`;
- a task that is started is in the span in which it was started, through any number of tasks;
- a request to another program carries the header `traceparent` (W3C Trace Context), and one that comes with it goes on with that trace;
- a line of `std/log` ends with `trace_id` and `span_id`, and `std/inspect` shows the trace of each task.

A program adds spans of its own with `begin`. A span ends where its owner ends, on every way out of the function.

```nexus
import "std/task"
import "std/trace"

fn price(lines: i64) -> i64 {
    let part = trace.begin("price")
    trace.int("lines", lines)
    lines * 250
}

fn stock(item: String) {
    let part = trace.begin("stock")
    trace.text("item", &item)
    trace.fail(&string_from("sold out"))
}

fn show(unused: &i32, batch: &trace.Batch) {
    for span in &batch.spans {
        print(&span.name)
        for pair in &span.values {
            let value = &pair.value
            match value {
                trace.Value.Text(text) => print(text),
                trace.Value.Int(number) => print(number),
                trace.Value.Flag(is) => print(is),
            }
        }
        let failed = &span.failed
        match failed {
            Option.Some(reason) => print(reason),
            Option.None => {},
        }
    }
}

fn main() {
    let tracer = trace.open(bind(0, show))
    let order = trace.begin("order")
    print(price(3))
    {
        let group = task.group()
        task.start_with(&group, string_from("tea"), stock)
    }
}
```

```text
750
price
3
stock
tea
sold out
order
```

A span comes before the one that it is a part of, since it ends first.

| Function | What it does |
|---|---|
| `open(sink)`, `open_with(sink, options)` | traces until the `Tracer` that it returns ends, which gives on what is left; an error if one is open already |
| `begin(name)` | a `Span` inside the one the task is in, or one that begins a trace |
| `text(name, &value)`, `int`, `flag` | a value of the span the task is in; 64 at most, and 2,048 bytes of a text |
| `fail(&reason)` | marks that span as failed; a failure that ends the span does it by itself |
| `id()`, `span_id()` | the numbers of the trace and the span, for an answer that a user can report |
| `parent()`, `follow(name, &parent)` | for a way that no module here knows, such as a message in a queue: the text to send with it, and a span on the other side that goes on with it |
| `outside()` | puts the task outside every trace while its owner holds what it returns, for work that outlives the request which starts it |

`Options` has `one_in`, of how many traces that begin here one is kept (1 keeps all, 0 none); `follow`, whether a request that brings a trace goes on with it; `room`, how many spans wait at most (10,000; what is more is counted and lost); and `wait`, how long before a batch is given on (a second). The spans of a trace are kept all or not at all, and a `traceparent` says to the next program which it is.

**What goes out.** A span has the pattern of a route and the path of a request without what follows its `?`; of a statement its text and not its parameters, and of its failure only the kind and the number; of a command to Redis its name; of a request to another program its method, host, and port. Text that a program writes into a statement in place of a parameter does go out. No header and no body does. What `text` puts there goes to whoever reads the traces.

**A server that anyone can reach** sets `follow` to false. Whoever sends a `traceparent` otherwise chooses the number of the trace and has every request kept, whatever `one_in` says.

**What it does not do.** The span of a server ends when the handler returns: an answer that is sent piece by piece after that is not in it. A span has no events and no links to other traces, and there are no metrics. The span of a statement does not say which kind of database it went to.

**What it costs.** Without a tracer a request costs what it did. How much one costs, and how it is made, is in `docs/34-running-it.md`.

## `std/trace/otlp`

Sends spans as OTLP, the protocol of OpenTelemetry, in JSON over HTTP. Jaeger, Tempo, the collector of OpenTelemetry, and most services that show traces take it. To try it:

```sh
docker run --rm -p 16686:16686 -p 4318:4318 jaegertracing/jaeger:latest
```

`sender(service, &url)` is what `trace.open` takes: it sends each batch to `/v1/traces` at `url`, and waits 5 seconds at most. A batch that cannot be sent is lost, and a line on standard error says so. It speaks no TLS and sends no token, which a collector beside the program needs neither of. For another, `encode(service, &batch)` gives the JSON, and a function of the program sends it with `std/net/https`.

## `std/service`

A program that runs for long is ended and replaced from outside. With this module it finishes what it has begun when it is asked to end, and a new version takes its place while clients go on asking:

```
let running = service.open()?
let listener = service.listen(&running, &string_from("0.0.0.0"), 8080)?
// ... what the program needs before it can answer ...
service.ready(&running)
http.run(listener, handler, http.limits())
```

| Signal | What happens |
|---|---|
| `SIGTERM`, `SIGINT` (Ctrl-C) | `net.stop`: every server of the program answers what it was asked and returns, and `service.wait` does. A second one ends the program at once |
| `SIGUSR2` | the program that is now where this one was started from is started, with the listeners of this one. When it says `ready`, this one stops as above, and who connects is the new one's |

So to put a new version into place, build it beside the old file, move it there, and send the signal. `mv` puts a new file under the old name; the file of a program that runs must not be written into.

```sh
nexus build -o app.new && mv app.new app && kill -USR2 <process>
```

**If the new version is no good, the old one goes on.** One that ends before `ready`, or is not ready in `ready_time` (a minute), costs a line in the log and nothing else. So call `ready` when all that can fail has been done: the settings read, the database there. What does fail after it is not taken back.

**The new program** has the arguments, the environment, and the directory that the old one was started with; what the old one read from an `.env` file is not in it, so the new one reads the file as it is now. `service.listen` gives it the listener that the old one had for the same host and port, 16 at most, and makes a new one for any other. It has another process number: `replaces()` says whether there was a program before, and the log has both numbers. No other file or connection of the old program is open in the new one. Until the old one has ended, both run: they may both write to the database, so a change of its tables has to be one that the old version can live with, and what one of them holds in memory, such as rooms or a rate limit, the other does not have.

**How long the old one takes** is up to its clients and its handlers: a connection with no request on it gets `drain_time` of the limits of its server (a second) for one more request, a request that has begun has its usual times, and a WebSocket is closed with 1001, for its client to connect again. After `end_time` (five minutes) what is still not done is cut. `open_with(options)` sets the two times.

**With `std/inspect`**, open the look after `ready`: the old program gives its file up to the new one, and not before it is ready.

**With systemd**, `service.listen` takes the socket of a socket unit if there is one for the port, and tells systemd when the program is ready and which process is the service. This has been tested against a stand-in for systemd, not against systemd:

```ini
[Service]
Type=notify
NotifyAccess=all
ExecStart=/opt/app/app
ExecReload=kill -USR2 $MAINPID
```

**In a container** the first process is the container: when it ends, all ends, so `SIGUSR2` is of no use there, and the platform starts the new version in a container beside the old one. What helps there is `SIGTERM`. The program listens no more from that moment, so what sends it requests has to know before: in Kubernetes a `preStop` that sleeps for some seconds gives it that time. Kubernetes kills what has not ended 30 seconds after it began to stop it, the `preStop` included, and an answer that is still being sent can hold the end up for `write_time`, which is 30 seconds too. A server with long downloads needs a larger `terminationGracePeriodSeconds`, or a smaller `write_time`.

A program that runs no server waits with `service.wait(&running)`, ends its tasks, and returns from `main`. While `running` lives, the three signals are blocked in every thread of the program; a process that C code in it starts inherits that, unless it is told otherwise.

## `std/database/sql`

What a program needs from a SQL database, whichever one it is. A driver gives a type with the trait `Connection`; [`std/database/mysql`](#stddatabasemysql), `packages/sqlite`, and `packages/postgres` are the ones there are.

    let mut with = sql.params()
    sql.text(&mut with, &name)
    sql.int(&mut with, 18)
    let rows = db.query("SELECT id, name FROM people WHERE name = ? AND age >= ?", &with)?
    for row in 0..sql.count(&rows) {
        match sql.int_at(&rows, row, 0) { ... }
    }

| | |
|---|---|
| `params()`, then `int`, `real`, `text`, `blob`, `null` | the parameters of a statement, in the order of its `?` marks |
| `db.execute(statement, &with)` | runs a statement that gives no rows; `Done` has `changed` and `last_id` |
| `db.query(statement, &with)` | runs a statement and reads all its rows into a `Rows` |
| `count(&rows)`, `column(&rows, "name")` | how many rows, and the position of a column by its name, or -1 |
| `int_at`, `real_at`, `text_at`, `is_null`, `value` | the value at a row and a column; the first three give `Option.None` for a null or a value of another kind (`real_at` also takes a whole number, `text_at` bytes) |
| `statement(first)`, `add(&mut statement, part)` | a statement put together at run time, from pieces of source text only |
| `each(&mut db, &statement, &with, &mut state, row)` | the rows one at a time, to a function that returns false to stop |
| `run`, `rows` | `execute` and `query` for a `Statement` |
| `begin`, `commit`, `rollback` | a transaction by hand |
| `transaction(&mut db, &work)` | runs `work`, a `Bound<fn(&mut C) -> Result<i64, sql.Error>>`, in a transaction, undone if it returns an error or fails |
| `Error { kind, code, message }` | `kind` is `Constraint`, `Busy`, `Lost` (the connection to a server failed, or it is stopping or not ready), or `Other`; `code` is the driver's |

**The text of a statement is a `str`**, text written in the source. The compiler refuses a `String`, so a statement cannot be built from what a user sent; that goes in a parameter. A `Statement` holds a list of `str`, so one that is put together at run time keeps the same promise. This is the rule the plan asked for, and the type system keeps it without a check at run time.

A driver makes a `Cursor` with `sql.cursor(address)` and reads the address back with `sql.handle_of(&cursor)`. A cursor cannot be cloned, since `end` takes it; any address can be given to `sql.cursor`, so a driver checks that a cursor it is handed is one its connection started, as `packages/sqlite` does.

There is no driver chosen at run time: traits have static dispatch, so a function that works on any database is generic, `fn save<C: sql.Connection>(db: &mut C, ...)`, and the program names its driver where it opens the connection.

## `std/database/mysql`

MySQL 8 as a driver of `std/database/sql`, its protocol written in NEXUS: TLS, a pool, and no `unsafe` in the module.

### Connecting

`mysql.from_env()` takes the settings from the environment, which `os.load_env` can fill from a `.env` file: `DB_HOST` (`127.0.0.1` if not set), `DB_PORT` (3306), `DB_USER`, `DB_PASSWORD`, `DB_NAME`, `DB_CA` (a PEM file of a root to trust), and `DB_TLS`, where `off` turns TLS off.

    os.load_env(&string_from(".env"))
    let pool = mysql.pool(mysql.from_env()?, 20)

`mysql.config(host, user, password, database)` is for port 3306, with TLS, the certificate and the name of the server checked, and 30 seconds of waiting. The fields `port` and `wait` can be set. `mysql.trust(&mut config, &pem)` also takes a certificate that the system does not know. `mysql.use_tls(&mut config, settings)` takes settings of `std/crypto/tls` of your own, for a client certificate. `mysql.without_tls(&mut config)` sends everything in the clear, for a server on the same machine.

The examples name a server that does not exist, so they run anywhere and show what a program sees then.

```nexus
import "std/database/mysql"
import "std/database/sql"

fn run() -> Result<i32, sql.Error> {
    let config = mysql.config("db.invalid", "app", "a password", "shop")
    let mut db = mysql.connect(&config)?
    db.execute("CREATE TABLE IF NOT EXISTS people (id bigint AUTO_INCREMENT PRIMARY KEY, name text NOT NULL)", &sql.params())?

    let mut with = sql.params()
    sql.text(&mut with, &string_from("Ann"))
    let done = db.execute("INSERT INTO people (name) VALUES (?)", &with)?
    print(done.last_id)

    let all = db.query("SELECT id, name FROM people ORDER BY id", &sql.params())?
    for row in 0..sql.count(&all) {
        match sql.text_at(&all, row, 1) {
            Option.Some(name) => print(name),
            Option.None => print("no name"),
        }
    }
    Result.Ok(0)
}

fn main() {
    match run() {
        Result.Ok(_) => {},
        Result.Err(error) => match error.kind {
            sql.Kind.Lost => print("the database cannot be reached"),
            _ => print(&error.message),
        },
    }
}
```

```text
the database cannot be reached
```

### A pool

A server makes one pool and takes a connection from it for each request. The connection goes back when its owner ends. At most as many are made as the pool was told; a request that finds them all in use waits for one, up to `wait`. A connection the server has closed, as when the database was restarted, is noticed when it is taken, and another is made. One left in a transaction, or broken, is closed and not handed out again. What else was set on a connection, such as a variable of the session or a temporary table, stays for whoever takes it next.

```nexus
import "std/database/mysql"
import "std/database/sql"
import "std/time"

fn count_people(pool: &mysql.Pool) -> Result<i64, sql.Error> {
    let mut db = mysql.take(pool)?
    let rows = db.query("SELECT count(*) FROM people", &sql.params())?
    match sql.int_at(&rows, 0, 0) {
        Option.Some(count) => Result.Ok(count),
        Option.None => Result.Ok(0),
    }
}

fn main() {
    let mut config = mysql.config("db.invalid", "app", "a password", "shop")
    config.wait = 2 * time.SECOND
    let pool = mysql.pool(config, 20)
    match count_people(&pool) {
        Result.Ok(count) => print(count),
        Result.Err(error) => match error.kind {
            sql.Kind.Busy => print("try again"),
            sql.Kind.Lost => print("try again later"),
            _ => print(&error.message),
        },
    }
}
```

```text
try again later
```

`mysql.same(&pool)` is the pool for another thread, `mysql.drain_pool(&pool)` closes the connections nobody uses, and `mysql.usable(&db)` says whether a connection can still be used.

### Statements

The parameters of a statement are `?`, sent apart from the text with the binary protocol, never put into it. A connection keeps the last 32 statements prepared, and `mysql.kept(&db)` says how many it has. `BEGIN` and the others that MySQL does not prepare are sent as text, and take no parameters. `last_id` is the key that `AUTO_INCREMENT` gave.

| MySQL | Value |
|---|---|
| the whole numbers, `YEAR` | `Int`; a `BIGINT UNSIGNED` above what `i64` holds is `Text` |
| `FLOAT`, `DOUBLE` | `Real` |
| `BLOB`, `VARBINARY`, `BINARY`, `BIT`, `GEOMETRY` | `Blob` |
| `DECIMAL`, text, dates and times | `Text` |

`changed` counts the rows that are different after an `UPDATE`, not the rows that it found. A `CALL` that gives several results gives the first; the others are read and dropped. `LOAD DATA LOCAL` is not offered to the server, so a server cannot ask for a file of the client.

### Errors

A failure is a `sql.Error`. Its `code` is the number of MySQL, such as 1062, and `mysql.DRIVER` (-1) for a failure that the server did not report.

| `sql.Kind` | When |
|---|---|
| `Constraint` | 1062, 1048, 1364, 1451, 1452, 3819: a rule of a table refused the change |
| `Busy` | 1205, 1213, 3572: the statement lost to another; or every connection of the pool is in use |
| `Lost` | the connection failed, or 1053, 1077, 1079: the server is stopping |
| `Other` | a statement that is wrong, a password that is wrong, and the rest |

After a `Lost` it is not known whether the statement took effect. A program runs again only what is safe to run twice.

### Logging in

`caching_sha2_password`, the default of MySQL 8, and `mysql_native_password`. The first time the server sees a user it asks `caching_sha2_password` for the password itself, which is sent only over TLS.

Not here: authentication that asks for the public key of the server (`caching_sha2_password` without TLS), a client certificate from a file of `my.cnf`, `LOAD DATA LOCAL`, compression, and a connection over a Unix socket. A server older than MySQL 5.7 is refused, and one message is at most 256 MiB. A certificate that MySQL made for itself names no host and is not accepted, also with `trust`: give the server one with its name.

## `std/database/redis`

Redis, and what speaks its protocol (Valkey, ElastiCache), written in NEXUS with no `unsafe`: TLS, a password or a user of the access lists, and a pool.

`redis.from_env()` takes `REDIS_HOST` (`127.0.0.1` if not set), `REDIS_PORT` (6379), `REDIS_USERNAME`, `REDIS_PASSWORD`, `REDIS_DB` (0), `REDIS_CA`, and `REDIS_TLS`. **TLS is on unless it is turned off**, with `REDIS_TLS=off` or `redis.without_tls(&mut config)`: a Redis on the same machine usually has none. `redis.config(host, port)` makes the settings in the source.

The examples name a server that does not exist, so they run anywhere and show what a program sees then.

```nexus
import "std/database/redis"

fn remember() -> Result<i64, redis.Error> {
    let mut config = redis.config("cache.invalid", 6379)
    redis.without_tls(&mut config)
    let mut db = redis.connect(&config)?

    let key = string_from("session:ann")
    redis.set_for(&mut db, &key, &string_from("logged in"), 3600)?
    match redis.get(&mut db, &key)? {
        Option.Some(value) => print(&value),
        Option.None => print("not there"),
    }
    redis.increment(&mut db, &string_from("visits"), 1)
}

fn main() {
    match remember() {
        Result.Ok(visits) => print(visits),
        Result.Err(error) => match error.kind {
            redis.Kind.Lost => print("the server cannot be reached"),
            _ => print(&error.message),
        },
    }
}
```

```text
the server cannot be reached
```

A server makes one pool and takes a connection from it for each request, as with MySQL. A connection in a transaction, subscribed to a channel, or with another database chosen is closed when its owner ends and not handed to the next.

```nexus
import "std/database/redis"
import "std/time"

fn next_job(pool: &redis.Pool) -> Result<Option<String>, redis.Error> {
    let mut db = redis.take(pool)?
    // Waits up to 5 seconds for a job to come.
    redis.pop_front_wait(&mut db, &string_from("jobs"), 5)
}

fn main() {
    let mut config = redis.config("cache.invalid", 6379)
    config.wait = 2 * time.SECOND
    redis.without_tls(&mut config)
    let pool = redis.pool(config, 20)
    match next_job(&pool) {
        Result.Ok(_) => print("a job, or none yet"),
        Result.Err(_) => print("try again later"),
    }
}
```

```text
try again later
```

| For | Functions |
|---|---|
| keys and strings | `get`, `set`, `set_for`, `set_if_absent` (a lock between programs), `delete`, `exists`, `expire`, `time_to_live`, `increment` |
| hashes | `hash_set`, `hash_get`, `hash_all`, `hash_delete` |
| lists and queues | `push_front`, `push_back`, `pop_front`, `pop_back`, `pop_front_wait`, `range` |
| sets | `set_add`, `set_remove`, `set_has`, `set_members` |
| messages | `publish`, `subscribe`, `receive` |
| the rest | `ping`, and `command` with `args`, `arg`, `arg_int`, which gives a `Reply` |

An `Error` has a `kind`: `Lost` (the connection failed; it is not known whether the command took effect), `Busy` (every connection of the pool is in use), `Server` (the server refused, as `WRONGTYPE`), or `Other`. A reply is at most 64 MiB. Not here: RESP3, pipelines, the cluster protocol, and Sentinel.

## `std/aws`

The services of AWS that programs use most, written in NEXUS on `std/net/https`: every request is signed (Signature Version 4) and no SDK is needed.

| Module | Functions |
|---|---|
| `std/aws/s3` | `put`, `get`, `size`, `delete`, `list`, `presign_get`, `presign_put` |
| `std/aws/sqs` | `queue_url`, `send`, `send_fifo`, `receive`, `delete` |
| `std/aws/sns` | `publish` (to a topic), `send_sms` |
| `std/aws/ses` | `email`, `to`, `cc`, `bcc`, `reply_to`, `body_text`, `body_html`, `send` |
| `std/aws/dynamodb` | `item`, `text`, `number`, `flag`, `bytes`, `put`, `put_new`, `get`, `delete`, `query`, and `call` for any operation |
| `std/aws/secretsmanager` | `get` |
| `std/aws/ssm` | `get_parameter` |
| `std/aws/lambda` | `invoke`, `invoke_later` |

`aws.from_env()` takes the names that the tools of AWS use: `AWS_REGION` or `AWS_DEFAULT_REGION`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`, and `AWS_ENDPOINT_URL` for a stand-in such as moto. Without keys there, the credentials are those of the ECS task, the EKS pod identity, or the role of the EC2 instance, fetched when first needed and again before they run out. `~/.aws/credentials` and the web identity of EKS (IRSA) are not read.

    os.load_env(&string_from(".env"))
    let config = aws.from_env()?
    s3.put(&config, &bucket, &key, &bytes, "image/png")?
    let link = s3.presign_get(&config, &bucket, &key, 900)?

    let queue = sqs.queue_url(&config, &string_from("jobs"))?
    sqs.send(&config, &queue, &body)?

    let password = secretsmanager.get(&config, &string_from("prod/db"))?

A failure is an `aws.Error` with the `status`, the `code` of AWS (such as `NoSuchKey`), and the message. `aws.retryable(&error)` says whether the same request may work later. Nothing is sent again by itself, since a message can have been sent although no answer came.

```nexus
import "std/aws"
import "std/aws/s3"

fn main() {
    let mut config = aws.config(&string_from("ap-southeast-1"), &string_from("AKIDEXAMPLE"), &string_from("a-secret"))
    // Where nothing answers.
    config.endpoint = string_from("http://aws.invalid")
    match s3.get(&config, &string_from("shop"), &string_from("menu.pdf")) {
        Result.Ok(bytes) => print(string_len(&bytes)),
        Result.Err(error) => {
            print(&error.code)
            print(aws.retryable(&error))
        },
    }
}
```

```text
Network
true
```

An item of DynamoDB is a `json.Value` in the form that DynamoDB has:

```nexus
import "std/aws/dynamodb"
import "std/encoding/json"

fn main() {
    let mut item = dynamodb.item()
    dynamodb.text(&mut item, "id", &string_from("user-1"))
    dynamodb.number(&mut item, "age", 30)
    print(&json.write(&item))
    match dynamodb.number_at(&item, "age") {
        Option.Some(age) => print(age),
        Option.None => print("no age"),
    }
}
```

```text
{"id":{"S":"user-1"},"age":{"N":"30"}}
30
```

A service that has no module is asked with `aws.send` or `aws.json_call`.

**Limits.** A request is sent over a connection of its own, so each pays for a TLS handshake. An object of S3 is put and got whole, held in memory, at most 64 MiB on the way in unless `most` of the settings is raised; there is no upload in parts and no streaming. An endpoint of its own is used for every service. The signing has been compared with the published examples of AWS and with `botocore`, and the services with moto; **nothing has been run against AWS itself**.

## `std/net`

`listen(host, port)` gives a `Listener` and `accept(listener, wait)` its next connection; `connect(host, port, wait)` gives a connection to a name or an address. A `Conn` is a `Reader` and a `Writer`. Waits are in nanoseconds, and below zero means without end. For `connect` the wait is for each address of the name, below zero leaves it to the system, and finding the addresses is not counted. Each is closed when its owner ends.

Reading and writing wait without end unless a time is set: `read_within(conn, length)` gives all reads from now on that long together, after which a read fails with an error for which `timed_out(error)` is true; `write_within(conn, length)` is the same for writes. Less than a microsecond is no time: `read_within(conn, 1)` makes a read take what is there and not wait. A server sets these, or a client that says nothing holds a thread for ever.

`inherited_listener()` is a `Listener` on a socket that the parent program opened and passed on, as systemd does for a socket unit: one for each call, in the order that `LISTEN_FDS` counts them, if `LISTEN_PID` names this process; a descriptor that is not a TCP socket that listens is passed over, and at most 16 are looked at. It is `Option.None` if there is none, and once each has been given. The parent holds the sockets while the program is restarted, so who connects meanwhile waits and is not refused; `serve_turns` and `net/http` on it take no new connection once `stop` was called, and leave it to the next program. `inherited_on(port)` gives the next one on that port. A program that is to be replaced without such a parent uses [`std/service`](#stdservice).

```ini
# app.socket
[Socket]
ListenStream=8080

# app.service
[Service]
ExecStart=/usr/local/bin/app
```

`listen_local(path)` listens on a file of this machine and not on the network (a socket of the kind `AF_UNIX`), and `connect_local(path)` connects to one. Only the user of the program and the administrator can connect. The file is taken away when the listener ends; one that a killed program left is replaced; a path has at most 103 bytes.

`lookup(name)` gives the addresses of a name. `udp(host, port)`, `send_to`, and `receive` are for packets. `serve(listener, handler, most)` is what a server is built on: a thread for every connection, with a limit on how many are open. A connection counts until it is closed; while `most` calls of the handler run although fewer are open, the next connection waits for one to end. `handler` is a `Bound<fn(Conn)>`, and every thread is an owner of it: its state is only read, and what the connections change together is a `sync.Mutex` or a `sync.Atomic` in that state. The loop that accepts and the threads are NEXUS on `std/task`; `stop()` makes `serve` return once the open connections have ended. The flag it sets is one for the whole program and is cleared when a server returns, so a program that runs more than one server ends them with `task.stop` on the group of their tasks instead.

`quiet(conn)` says whether a connection that was kept for later can still be used: it is open and nothing has come that was not read. For a module that puts a layer on a connection, as `std/crypto/tls` does, there are `number`, `settling`, and `error_of`; `encrypted(conn)` says whether there is such a layer.

`write_part(conn, bytes, from, wait)` writes what the connection takes of `bytes` from `from` on, after waiting at most `wait` nanoseconds for it to take any, and says how many that was. With a `wait` of 0 it never waits.

`serve_turns(listener, turn, fresh, most, idle)` is the same as `serve` for connections that are often quiet or slow: a connection holds a thread only while there is work for it. `turn` is a `Bound<fn(&mut Conn, &mut S, On) -> Turn>`, called with what the server keeps for the connection, an `S` that the function `fresh` made when the connection came, and with where the turn runs:

- `On.Loop`: on the thread that watches all the sockets (for mail that many connections have at once, on one of a few threads beside it), when bytes have come, there is room to write, a time of the connection has come, or a message was posted to it. It must not wait and must not run anything that could, because other connections wait for it meanwhile. It reads what is there or writes what fits.
- `On.Thread`: on a thread of its own, which a new connection gets at once and another gets when a turn on the loop returns `Turn.Thread`.

What the turn returns says what becomes of the connection: `Turn.Wait` lets it wait without a thread until it has something to read, for at most `idle` nanoseconds (0 or less: without end); `Turn.WaitUntil(time)` for something that must come by a time of `time.steady`, at which it gets a turn even if nothing came; `Turn.WaitOrStop(time)` is `WaitUntil` for a connection that has something to finish when the server stops; `Turn.WaitToWrite(time)` until it takes more bytes, or until that time; `Turn.Thread`, from the loop, gives it a thread; `Turn.Beside(work)`, from a thread, does `work`, a `Bound<fn()>`, on that thread while the connection is free, and then gives it the next turn there, or if the work takes longer than a millisecond or two lets the loop give it its turns meanwhile; `Turn.Close` closes it. A turn that fails, or a `fresh`, closes its connection, with a line `turn failed: ...` on stderr, and the server goes on. `open_connections()` counts the connections that are open and `busy_connections()` those that have a thread now; `queued_requests()` counts the requests that wait for a handler in the queue of `net/http2`. `stop()` is for every server of the program, and the next one after they have all returned runs again. When `serve_turns` is stopped, who has connected already gets a turn, and who comes later is refused; the connections that wait to read are closed; the turns that run finish, and those that wait to write are served until their time. One of `Turn.WaitOrStop` is not closed: it gets turns, in which `stopping()` is true, until one of them returns `Turn.Close`, and the server returns only then.

```nexus
import "std/net"
import "std/io"
import "std/time"

// One side of a connection sends, the other reads.
fn talk(listener: &net.Listener) -> Result<String, io.Error> {
    let local = string_from("127.0.0.1")
    let mut client = net.connect(&local, net.port(listener), 5 * time.SECOND)?
    client.write(&string_from("ping"))?
    let mut server = net.accept(listener, 5 * time.SECOND)?
    let mut bytes = string_new()
    server.read(&mut bytes, 100)?

    // Nothing more comes: with a time set, the read gives up.
    net.read_within(&mut server, 50 * time.MILLISECOND)
    match server.read(&mut bytes, 100) {
        Result.Ok(_) => print("read"),
        Result.Err(error) => print(net.timed_out(&error)),
    }
    print(&net.peer(&server).host)
    // Both connections are closed here, where their owners end.
    Result.Ok(bytes)
}

fn main() {
    // Port 0: the system picks one that is free.
    match net.listen(&string_from("127.0.0.1"), 0) {
        Result.Err(error) => print(&error.message),
        Result.Ok(listener) => match talk(&listener) {
            Result.Ok(bytes) => print(&bytes),
            Result.Err(error) => print(&error.message),
        },
    }
    match net.lookup(&string_from("192.0.2.7")) {
        Result.Ok(found) => print(&found[0]),
        Result.Err(error) => print(&error.message),
    }
    match net.connect(&string_from("no-such-host.invalid"), 80, time.SECOND) {
        Result.Ok(_) => print("connected"),
        Result.Err(_) => print("no such host"),
    }
}
```

```text
true
127.0.0.1
ping
192.0.2.7
no such host
```

**Sending to a connection that waits.** A connection of `serve_turns` can be given a mailbox, to which any task posts; the post wakes the connection for a turn, on the loop, and no thread waits for it meanwhile. When 256 connections or more have mail at once, their turns are shared by up to 8 threads, and the loop goes back to its sockets. `mailbox(most)` makes one in which at most `most` bytes may wait, `sender(&box)` gives the end that tasks post to, `same(&sender)` one more of it, and `attach(conn, box)`, in a turn, gives the mailbox to the connection. In its turns the connection takes what was posted with `take_mail(conn)`, a `List<Shared<String>>` in the order of the posts, and writes it as its protocol wants; the server does not write it for it.

`post(&sender, message)` never waits; `post_within(&sender, message, time)` waits for room for at most that long, or without a limit for 0, for a task that makes messages faster than its client reads them. It is false if the message was not queued: the mailbox would hold more than it may, or it is closed. `post_shared` gives one copy of a message to many mailboxes. `finish(&sender)` says that no more will come, after which `mail_ended(conn)` is true once all has been taken. A mailbox is closed with its connection, however that ends, and one that no connection took is closed where its owner ends; `attach` is false, and the mailbox closed, for a connection that no loop of `serve_turns` serves.

A protocol that sends the messages of several mailboxes on one connection, as HTTP/2 does, keeps the others itself: `also_wake(conn, &box)` lets a post to `box` wake the connection too, `take_from(&box)` takes what was posted to it, and `box_ended(&box)` is `mail_ended` for it. `also_wake` is false if the connection has no mailbox by `attach`.

**A connection that the program opened** can have turns too: `drive(conn, kept, turn)` runs them on the task that calls it, until one says `Turn.Close` or the task is asked to stop. `turn` gets the connection and `kept`, and says what comes next as a turn of `serve_turns` does. With a mailbox other tasks can wake it, so this is for the client of a protocol that carries the requests of many tasks on one connection.

Two rules for a turn of a connection with a mailbox. A turn on the loop for a message has nothing to read, so it reads within a time (`read_within`). And it takes its mail before it returns `Turn.Wait`; while it has something of its own still to write it may leave the mail for later.

```nexus
import "std/net"
import "std/io"
import "std/sync"
import "std/task"
import "std/time"

// What the turns share: where the sender of a new connection goes.
struct Hall {
    senders: Shared<sync.Channel<net.Sender>>,
}

struct Guest {
    joined: bool,
}

fn guest() -> Guest {
    Guest { joined: false }
}

fn turn(hall: &Hall, conn: &mut net.Conn, guest: &mut Guest, on: net.On) -> net.Turn {
    // Writing may wait, so it is done on a thread.
    match on {
        net.On.Loop => return net.Turn.Thread,
        net.On.Thread => {},
    }
    if !guest.joined {
        guest.joined = true
        let box = net.mailbox(4096)
        sync.send(&*hall.senders, net.sender(&box))
        net.attach(conn, box)
    }
    // The client says nothing here. A turn for a message finds nothing
    // to read, and one for a client that has gone finds the end.
    let mut said = string_new()
    net.read_within(conn, 1)
    match conn.read(&mut said, 100) {
        Result.Ok(count) => if count == 0 {
            return net.Turn.Close
        },
        Result.Err(error) => if !net.timed_out(&error) {
            return net.Turn.Close
        },
    }
    net.write_within(conn, time.SECOND)
    for message in &net.take_mail(conn) {
        match conn.write(&*message) {
            Result.Ok(_) => {},
            Result.Err(_) => return net.Turn.Close,
        }
    }
    net.Turn.Wait
}

struct Serving {
    listener: Shared<sync.Channel<net.Listener>>,
    senders: Shared<sync.Channel<net.Sender>>,
}

fn serving(state: &Serving) {
    match sync.receive(&*state.listener) {
        Option.Some(listener) => net.serve_turns(listener, bind(Hall { senders: clone(&state.senders) }, turn), guest, 100, 0),
        Option.None => {},
    }
}

fn main() {
    let local = string_from("127.0.0.1")
    let listener = match net.listen(&local, 0) {
        Result.Ok(listener) => listener,
        Result.Err(_) => return,
    }
    let port = net.port(&listener)
    let hand: Shared<sync.Channel<net.Listener>> = shared_new(sync.channel(1))
    sync.send(&*hand, listener)
    let senders: Shared<sync.Channel<net.Sender>> = shared_new(sync.channel(1))
    let group = task.group()
    task.start(&group, bind(Serving { listener: hand, senders: clone(&senders) }, serving))

    let mut client = match net.connect(&local, port, 5 * time.SECOND) {
        Result.Ok(client) => client,
        Result.Err(_) => return,
    }
    // Any task that has the sender can post. The connection waits with
    // no thread until one does.
    match sync.receive(&*senders) {
        Option.Some(sender) => print(net.post(&sender, string_from("hello"))),
        Option.None => {},
    }
    let mut got = string_new()
    net.read_within(&mut client, 5 * time.SECOND)
    match client.read(&mut got, 100) {
        Result.Ok(_) => print(&got),
        Result.Err(error) => print(&error.message),
    }
    net.stop()
}
```

```text
true
hello
```

## `std/net/http`

A handler is a function from a request to a response, `fn(&mut http.Request) -> http.Response`, given to the server as `bound(function)`, or as `bind(state, function)` when it has state of its own, which every thread reads and none can change. `text`, `respond`, `json_response`, and `status_only` make responses; `header`, `query_value`, and `param` read a request.

A router holds handlers by method and path. In a pattern, `:name` takes one part of the path and a last `*name` takes all that is left; the first route that fits is taken; a path that fits no route gets 404, and one that fits only with another method gets 405.

```nexus
import "std/net/http"
import "std/encoding/json"

// A handler takes a request and gives the answer.
fn user(request: &mut http.Request) -> http.Response {
    let mut body = json.object()
    match http.param(request, "id") {
        Option.Some(id) => json.set(&mut body, "id", json.Value.Text(string_clone(id))),
        Option.None => {},
    }
    match http.query_value(request, "fields") {
        Option.Some(fields) => json.set(&mut body, "fields", json.Value.Text(fields)),
        Option.None => {},
    }
    http.json_response(200, &body)
}

fn create(request: &mut http.Request) -> http.Response {
    match json.parse(&request.body) {
        Result.Ok(_) => http.respond(201, "application/json", string_clone(&request.body)),
        Result.Err(_) => http.text(400, "the body is not JSON"),
    }
}

fn main() {
    let mut router = http.router()
    http.route(&mut router, "GET", "/users/:id", bound(user))
    http.route(&mut router, "POST", "/users", bound(create))
    let handler = http.handler(router)

    // A handler can be asked without a connection, which is how its
    // tests are written.
    let mut request = http.request("GET", "/users/42?fields=name", string_new())
    let response = handler(&mut request)
    print(response.status)
    print(&response.body)

    let mut wrong = http.request("POST", "/users", string_from("not json"))
    print(handler(&mut wrong).status)
    let mut nowhere = http.request("GET", "/orders", string_new())
    print(handler(&mut nowhere).status)
    let mut other = http.request("DELETE", "/users/42", string_new())
    let refused = handler(&mut other)
    print(refused.status)
    match http.response_header(&refused, "Allow") {
        Option.Some(allowed) => print(allowed),
        Option.None => {},
    }
}
```

```text
200
{"id":"42","fields":"name"}
400
404
405
GET, HEAD
```

To serve, give the handler to `run` with a listener and the limits of the server:

    match net.listen(&string_from("127.0.0.1"), 8080) {
        Result.Ok(listener) => http.run(listener, handler, http.limits()),
        Result.Err(error) => print(&error.message),
    }

`run` returns when `net.stop()` was called, by a handler or by `std/service`, and the open connections have ended. What was asked before that is answered. A connection with no request on it is kept for `drain_time` of the limits, a second, since a client may send its next request at that very moment; the answer to the last request says `Connection: close`, and a client that hears it asks on another connection. A client that sends just when that time is over loses its request, as with any server of HTTP/1.1 that closes a quiet connection. A `drain_time` of 0 closes such connections at once. A connection that sends nothing for 5 milliseconds after an answer is set aside without a thread until it sends again (`park_after`), so many quiet connections cost memory and no threads. A request that has come in part waits the same way, and so does an answer that the client does not take at once, so a client that sends or reads slowly holds no thread either. The thread that watches the sockets reads such requests and writes such answers itself, and a thread is taken only when a request is whole, for its handler. The time for the headers and for the body of a request, and for the writing of an answer, is counted from their start, and 0 or less is no limit. A body in chunks may have 8 KiB of lines after its last chunk, and framing of 16 KiB and 8 bytes for each byte of the body. `limits()` gives 8 KiB for the headers of a request, 1 MiB for its body, 10 seconds for the headers to come, 30 for the body, 60 for a connection with no request on it, 30 to write an answer, and 1024 connections at once; each is a field that can be set. `batch`, 0 unless it is set, is for clients that send their next requests before they have the answers to the last: up to that many bytes of answers are kept and sent together while the next request is already here whole, which takes many times less of the system. An answer then waits for the handlers of the requests behind it, for a millisecond and the handler that runs then, so leave it at 0 where a client pipelines a quick request in front of a slow one and needs the first answer early. A request that breaks one of the limits gets 431, 413, or 408, and the connection is closed; a connection over the count of connections is closed without an answer. A target of more than 4096 bytes gets 414, whatever the limits. `examples/http/server.nx` is a whole server, and `examples/service` one with tokens.

The server reads bodies with a length or in chunks, answers `Expect: 100-continue`, keeps connections open, and takes requests that were sent before the answer to the one before. A request with both a length and chunks, with two lengths that differ, or with a line end that is not `\r\n` is refused: these are how one reader is made to see another request than the next. What a handler puts into a header cannot start a second header.

The client: `get(client, url)`, `post_json(client, url, value)`, and `fetch(client, method, url, headers, body)` send one request over a connection of its own and give the response, whatever its status from 200 on. A redirect is not followed. An answer with a status below 100 is not HTTP and is an error. `client()` waits 30 seconds for each step and takes answers of up to 16 MiB. This client takes only `http://`; that of `std/net/https` takes both.

**What it does not do.** TLS is in `std/net/https`, and HTTP/2 in `std/net/http2` and, over TLS, `std/net/https2`, all below. `deploy/Caddyfile` shows a proxy in front, which can also get and renew the certificates.

**A handler that fails** (a failed `assert`, an index out of range, and the rest of `task.attempt`) is answered with 500, and the reason is written to stderr as `handler failed: ...`, not to the client. What the handler held is released, and the connection and the server go on. A mutex that it held is marked, as in `std/sync`.

**An answer that is sent as it is made.** `http.streamed(status, content_type, box)` answers with a head at once and a body that comes later: what tasks post to a sender of `box`, a mailbox of `std/net`, goes to the client in the order of the posts, each message as a chunk, until `net.finish`, after which the connection goes on to its next request. `http.events(box)` is the same for server-sent events, as `EventSource` of a browser reads them, and `http.event(name, data)` is the text of one of them. No thread waits for a stream while nothing is posted to it, so ten thousand clients that listen cost sockets and memory. `net.post` is false once the client has gone, or when the mailbox would hold more than it may, and the program then decides what to do with that client. `http.trailers(&mut response)` gives a place for header fields that go after the body, which `http.add_trailer(&trailers, name, &value)` fills at any time before `net.finish`. Over HTTP/1.1 many clients drop them.

```nexus
import "std/net"
import "std/net/http"
import "std/sync"
import "std/task"
import "std/time"

// The handler hands the sender of each stream to whoever has the news.
fn prices(watchers: &Shared<sync.Channel<net.Sender>>, request: &mut http.Request) -> http.Response {
    let box = net.mailbox(4096)
    sync.send(&*watchers, net.sender(&box))
    http.events(box)
}

// Another task: two prices for the first client, and no more.
fn ticker(watchers: &Shared<sync.Channel<net.Sender>>) {
    match sync.receive(&*watchers) {
        Option.Some(to) => {
            net.post(&to, http.event("price", &string_from("101.5")))
            time.sleep(50 * time.MILLISECOND)
            net.post(&to, http.event("price", &string_from("102")))
            net.finish(&to)
        },
        Option.None => {},
    }
}

struct Serving {
    listener: Shared<sync.Channel<net.Listener>>,
    watchers: Shared<sync.Channel<net.Sender>>,
}

fn serving(state: &Serving) {
    let mut router = http.router()
    http.route(&mut router, "GET", "/prices", bind(clone(&state.watchers), prices))
    match sync.receive(&*state.listener) {
        Option.Some(listener) => http.run(listener, http.handler(router), http.limits()),
        Option.None => {},
    }
}

fn main() {
    let listener = match net.listen(&string_from("127.0.0.1"), 0) {
        Result.Ok(listener) => listener,
        Result.Err(_) => return,
    }
    let mut url = string_from("http://127.0.0.1:")
    string_push_int(&mut url, net.port(&listener) as i64)
    string_push_str(&mut url, "/prices")
    let hand: Shared<sync.Channel<net.Listener>> = shared_new(sync.channel(1))
    sync.send(&*hand, listener)
    let watchers: Shared<sync.Channel<net.Sender>> = shared_new(sync.channel(16))
    let group = task.group()
    task.start(&group, bind(Serving { listener: hand, watchers: clone(&watchers) }, serving))
    task.start(&group, bind(clone(&watchers), ticker))

    // The client of this module reads the stream to its end.
    match http.get(&http.client(), &url) {
        Result.Ok(response) => print(&response.body),
        Result.Err(error) => print(&error.message),
    }
    net.stop()
}
```

```text
event: price
data: 101.5

event: price
data: 102


```

A client that does not read is held to `write_time`, as for any answer. A quiet stream is not closed for being idle; one of `events` gets a comment line after `beat_time` of silence (30 seconds), so that a client that has gone is found and a proxy keeps the connection. `net.stop` ends a stream of `events` with its last chunk, and an `EventSource` connects again by itself; another answer that is sent as it is posted has `write_time` to come to its end, and is then cut off without its last chunk, so the client sees that it did not end. A client of HTTP/1.0 gets the body without chunks, ended by the end of the connection, and `HEAD` gets the head alone. A time limit of the middleware covers the handler, not the stream, and the access log has its line when the handler returns. Only `run` and `run_over` can send such an answer; `serve`, which has no loop, answers 500. A stream is a connection like any other for `connections` of the limits, which is 1024.

A protocol other than HTTP takes a connection over with `switch_protocols(response, turn)`: the server sends the head of `response` with status 101, and from then on every turn of the connection is a call of `turn`, a `Bound<fn(&mut net.Conn, &mut String, net.On) -> net.Turn>`, with the bytes that have come and are not used, which `turn` takes out as it uses them, and with where it runs, as in `net.serve_turns`. The first call is on a thread. `std/net/websocket` is built on it. `secure(request)` says whether a request came over TLS.

## `std/net/https`

The same server and client over TLS. It is a module of its own so that a program without it needs no OpenSSL. The server takes the listener, the handler, and the limits of `http.run`, and the settings that `tls.server` made:

    let config = tls.server(&chain, &key)?
    https.run(listener, http.handler(router), http.limits(), config)

A connection waits without a thread as under `http.run`, and its handshake must be done within `head_time`. The client is `get(client, url)` and `fetch(client, method, url, headers, body)`, for a URL of `https://` or of `http://`; `fetch_with(&config, ...)` takes settings of its own, for a root that the system does not know.

    let answer = https.get(&http.client(), &string_from("https://example.com/"))?
    print(answer.status)

## `std/net/http2`

The server of `std/net/http` for clients that speak HTTP/2, and on the same port for those that speak HTTP/1.1: the same handlers, router, and middleware, given to another `run`. The protocol is the work of the C library nghttp2, so a program that imports this module needs it, with its header and `pkg-config` (`libnghttp2-dev` on Debian); no other program does.

    let mut router = http.router()
    http.route(&mut router, "GET", "/hello", bound(hello))
    http2.run(listener, http.handler(router), http2.limits())

This is without TLS, where no browser speaks HTTP/2. It is for clients that know that the server does and are in a network that is trusted, or on the same machine: a proxy, another service, `curl --http2-prior-knowledge`. The first bytes of a connection tell which version it speaks; one of HTTP/1.1 is answered as `http.run` answers it, WebSocket among it. `examples/http2/server.nx` is a whole server.

The requests of one connection are answered beside one another, and an answer goes out when it is ready, whatever came first. The thread that has read them calls their handlers; if one takes longer than a millisecond or two, the connection goes on without that thread and the requests behind it get a task each. A handler that fails is answered with 500, and the other requests of the connection go on. A connection that is quiet for `park_after` holds no thread. `http.streamed` and `http.events` work, several on one connection too. `http.switch_protocols`, and so WebSocket, is answered with 500: HTTP/2 has no such thing. What a client sent as `:authority` is the header `host`.

`limits()` gives the limits of `http.limits()` for each request, in the field `each`, and those that only HTTP/2 needs. A server changes the fields it wants to:

| Field | Default | What it limits |
|---|---:|---|
| `each` | `http.limits()` | the header fields, the body, the waits, and the connections, as over HTTP/1.1 |
| `streams` | 100 | requests of one connection at once; handlers that still run for a request that its client gave up count too |
| `handlers` | 1024 | handlers that run at once, for all connections; the next request waits |
| `bodies` | 8 MiB | bodies of one connection that are in the server at once; a request beyond it is refused, and the client may send it again |
| `resets`, `resets_second` | 1000, 33 | requests of a connection that may be reset before it is ended, and how many more in each second |
| `early` | none | which requests go to their handler before their body is here, which `http.body` then reads (below) |
| `overhead` | 1 MiB | bytes that ask for nothing, such as `PING`: the connection is ended when a client has sent more than 8 times as many bytes as this and the header fields and bodies are together |

An answer is kept until its client has taken it, for `write_time` at most, or longer while the connection takes at least 1 MiB in each `write_time`. So one client that asks for much and reads little can hold `streams` answers in memory. A server with large answers sends them with `http.streamed`, or lowers `streams`.

`net.stop` tells every client to ask no more on its connection, and answers what still comes until the client has shown that it knows, or for `each.drain_time` (a second). Then it tells the client which request was the last, lets the handlers that run finish, and sends their answers; a request that has begun to come may come to its end. Streams of `events` end. What goes on without an end of its own, other answers sent as they are posted and bodies that a handler reads as they come, is cut after `each.write_time`.

**A body that is read as it comes.** `early` is a function that is asked when the header fields of a request are here and its body is not. For those it says yes to, the handler is called at once, in a task of its own, and reads the body with `http.body(request)`, an `io.Reader`, while the client sends it, which may send only as fast as it is read:

    fn is_upload(request: &http.Request) -> bool {
        string_eq(&request.path, &string_from("/upload"))
    }

    let mut limits = http2.limits()
    limits.early = Option.Some(bound(is_upload))

    // in the handler
    let mut body = http.body(request)
    let mut piece = string_new()
    while body.read(&mut piece, 65536)? > 0 {
        // use the piece
        piece = string_new()
    }

A read waits for `each.body_time` at most, or as `http.body_within(&mut body, time)` says, 0 for no limit. An error is a wait that was too long (`net.timed_out`), or a rest that will not come. `each.body` does not limit such a body, so the handler counts for itself and stops when it has had enough. `http.body` works for a request that came whole too, and over HTTP/1.1, where every one does.

**gRPC** needs this and `http.trailers`, for the status of a call goes after its answer. `examples/http2/grpc.nx` answers the four kinds of calls by hand. There is no protobuf here.

**The client** keeps one connection to each server, and the requests of all tasks go beside one another on it. Put it into a `Shared` to give it to several:

    let client = http2.client(http2.client_options())
    let answer = http2.get(&client, &string_from("http://10.0.0.7:8080/hello"))?

`get(client, url)` and `fetch(client, method, url, headers, body)` give the whole answer, as those of `std/net/http` do. This client is for servers without TLS that are known to speak HTTP/2; for `https://` there is `https2.client` below. A server says itself how many requests it takes at once, and the next ones wait for their turn. When the client ends, its connections are closed, and what still waits gets an error.

An error for which `untouched(&error)` is true says that the server has done nothing with the request, so that it may be sent again whatever it asks for. `fetch` has done that already, up to nine times over one to three seconds; any other request is sent once.

`client_options()` gives:

| Field | Value | What it is |
|---|---|---|
| `wait` | 30 s | for connecting, and again for a request with its answer; 0 is no limit |
| `most` | 16 MiB | the body of an answer that `get` and `fetch` give |
| `head` | 64 KiB | the header fields of an answer, 32 bytes more for each |
| `idle_time` | 45 s | how long a connection with no request on it is kept |
| `ping_after` | 0, none | after so long without a word from a server that has requests to answer, it is asked for a sign of life, and after as long again the connection is given up |

**A body that is sent as it is made, and an answer that is read as it comes**: `open` starts such a call, and both sides may go on at once.

    let box = net.mailbox(65536)
    let to = net.sender(&box)
    let call = http2.open(&client, "POST", &url, &headers, box)?
    net.post_within(&to, message, 10 * time.SECOND)
    net.finish(&to)
    let mut response = http2.answer(call)?
    let after = http.trailers(&mut response)
    let mut body = http.answer_body(&mut response)
    // read `body` to its end, and then
    let fields = http.trailer_fields(&after)

The request ends with `net.finish`, also one without a body. The server sends only as fast as the body is read, but for 4 MiB. Whoever lets go of the call, the answer, or the body before its end ends the call, and the server is told. This is what a call of gRPC needs; `tests/grpc/client.nx` makes the four kinds by hand.

**What it does not do.** Priorities and push; the client follows no redirect and opens one connection to a server. `docs/33-http2.md` has where each limit comes from, what was checked, and the measurement beside Go.

## `std/net/https2`

The same server over TLS, which is how browsers speak HTTP/2. It takes the settings that `tls.server` made, as `https.run` does, and is a module of its own so that only a program that uses both needs OpenSSL and nghttp2:

    let config = tls.server(&chain, &key)?
    https2.run(listener, http.handler(router), http2.limits(), config)

The handshake settles the version (ALPN): a client that offers `h2` is answered in HTTP/2, and one that offers HTTP/1.1 or nothing in HTTP/1.1, on the same port. With a cipher of TLS 1.2 that RFC 9113 rules out for HTTP/2 the client gets HTTP/1.1. A handshake must be done within `each.head_time`. A WebSocket works, since a browser opens a connection of HTTP/1.1 for it. `examples/http2/tls.nx` is a whole server, with the command that makes a certificate for this machine.

The client is that of `std/net/http2` for URLs of `https://`, and its functions are called with it. It offers both versions in the handshake. A server that has only HTTP/1.1 is asked in that by `get` and `fetch`, with a connection for each request:

    let client = https2.client(http2.client_options())
    let answer = http2.get(&client, &string_from("https://example.com/"))?

`client()` trusts the roots of the system; `client_with(options, config)` takes settings that `tls.client` made, with a root of one's own or a certificate to show. `examples/http2/client.nx` asks for several pages at once.

## `std/net/websocket`, `std/net/wss`

WebSocket (RFC 6455) on the server of `std/net/http`. A handler answers a request with a socket, and from then on the program's function is given each message of the client. What the program keeps for a socket is a value of its own type, which that function may change; it needs no lock, since the events of one socket come one at a time, on a thread.

```nexus
import "std/net/http"
import "std/net/websocket"

// Who sent this request, by what the program checks: here a token in a
// header, in a real program its session cookie.
fn signed_in(request: &http.Request) -> Option<String> {
    match http.header(request, "X-Token") {
        Option.Some(token) => if string_eq(token, &string_from("secret")) {
            Option.Some(string_from("ann"))
        } else {
            Option.None
        },
        Option.None => Option.None,
    }
}

// What the program keeps for one socket.
struct Seat {
    said: i32,
}

fn hear(seat: &mut Seat, socket: &mut websocket.Socket, event: websocket.Event) {
    match event {
        websocket.Event.Open => {},
        websocket.Event.Text(line) => {
            seat.said += 1
            websocket.send(socket, websocket.text(&line))
        },
        websocket.Event.Binary(_) => websocket.close(socket, 1003, "text only"),
    }
}

struct App {
    sockets: Shared<websocket.Sockets>,
}

fn chat(app: &App, request: &mut http.Request) -> http.Response {
    websocket.accept(&app.sockets, request, Seat { said: 0 }, hear)
}

// The handshake of a browser at `origin`.
fn handshake(origin: str, token: str) -> http.Request {
    let mut request = http.request("GET", "/chat", string_new())
    http.set_request_header(&mut request, "Upgrade", &string_from("websocket"))
    http.set_request_header(&mut request, "Connection", &string_from("Upgrade"))
    http.set_request_header(&mut request, "Sec-WebSocket-Version", &string_from("13"))
    http.set_request_header(&mut request, "Sec-WebSocket-Key", &string_from("dGhlIHNhbXBsZSBub25jZQ=="))
    http.set_request_header(&mut request, "Origin", &string_from(origin))
    http.set_request_header(&mut request, "X-Token", &string_from(token))
    request
}

fn main() {
    // The pages that may connect. With none in the list, no page may.
    let mut origins: List<String> = list_new()
    list_push(&mut origins, string_from("https://chat.example.com"))
    let sockets = websocket.sockets(websocket.options(origins), bound(signed_in))
    let mut router = http.router()
    http.route(&mut router, "GET", "/chat", bind(App { sockets: sockets }, chat))
    let handler = http.handler(router)

    let mut right = handshake("https://chat.example.com", "secret")
    print(handler(&mut right).status)
    let mut other_page = handshake("https://evil.example.com", "secret")
    print(handler(&mut other_page).status)
    let mut nobody = handshake("https://chat.example.com", "guess")
    print(handler(&mut nobody).status)
}
```

```text
101
403
401
websocket: refused 403 127.0.0.1: a page that may not connect
websocket: refused 401 127.0.0.1: nobody signed in
```

The last two lines go to stderr, one for each handshake refused for who asks.

It is served with `http.run`, or with `https.run` for `wss://`. `examples/chat` is a whole chat server with rooms.

**What a program does.** `sockets(options, authenticate)` is made once. `accept(sockets, request, state, on)` answers one request. `on` is called with `Event.Open`, then with each `Event.Text` (which is UTF-8) and `Event.Binary`. In it, `send` queues a message for this client, `close(socket, code, reason)` ends the socket, `user` says who it is, and `sender` gives a value by which any task sends to it (`post`, `shut`). When the server stops, each client is told so with the close code 1001 and has two seconds to end its side; it may connect again, to another server or to the next version of this one. There is no event for the end: a connection can end without a turn. What runs however it ends is the `Drop` of `state`.

`text` and `binary` make a `Message`, and a socket takes nothing else, so no string of a user reaches another client as bytes of the protocol by a mistake. One message serves any number of sockets. The text of `text` must be UTF-8.

**What is safe unless the program says otherwise.** Each line is a field of `Options`.

| Matter | Default |
|---|---|
| Which pages (`Origin`) | only those in the list given to `options`, compared whole; `null` never. A client that is not a browser sends none, and is let in only with `without_origin` |
| Who | `authenticate` is called at the handshake; nothing means 401. It is called again every 30 minutes (`recheck`) with the same request, whose body is not kept, and a socket whose user it no longer names is closed with 1008. An empty name is a socket with no user |
| A logout | the program ends the session, then calls `shut_user`: every socket of the user is closed with 1008, a handshake of theirs that is under way is refused, and what their client had sent and the program had not been told of is not told |
| TLS | a connection from another machine must have it (403), unless `without_tls`. Behind a proxy, name its address in `proxies`, also for a proxy on the same machine: it is then believed when it says `X-Forwarded-Proto: https`, and a request passed on by one that is not named is refused |
| Sockets | 10 of one user (`per_user`) and 100 of one address (`per_address`), then 429. The address of a client behind a named proxy is read from `X-Forwarded-For` |
| Size of a message | 64 KiB (`message`), seen from the head of a frame before its bytes are kept (1009) |
| Rate | 100 messages at once and 100 more each minute (`rate`, `burst`; a `rate` of 0 is no limit), then 1008. It is of the user, on all their sockets and after connecting again. A message counts as one more for every 4 KiB after the first; pings count, the close does not |
| A silent client | a ping after 30 seconds (`ping`), and closed if 30 more bring nothing |
| A slow one | a message that has begun comes whole within 30 seconds (`message_time`); what is being sent is taken within 30 (`write_time`); 1 MiB may wait (`waiting`), and nothing is read meanwhile |
| Pieces | a message comes in 128 pieces at most, and one more for every 16 bytes of it, then 1008 |

The times of a client do not run while the program's function runs for it. A frame that breaks the protocol closes the socket with 1002, text that is not UTF-8 with 1007 as soon as the wrong byte comes, and a function that fails with 1011 and a line on stderr. Each handshake that is refused for who asks (401, 403, 429) and each socket closed for what its client did gets one line on stderr with the code, the address, and the user, and never the content of a message.

**What stays with the program**: whether a password, cookie, or token is right; what a user may do with each message; the shape of what it parses; keeping tokens out of the query, which ends up in logs.

**What the server does not do.** No compression, and no other extension. No WebSocket over HTTP/2.

`tests/autobahn/run.sh` runs the Autobahn test suite against a server of this module, and `tests/autobahn/run-client.sh` against its client.

### A client

`connect(url, options)` opens a socket to a server, on a connection of its own, for the task that calls it. The calls wait, as those of `std/net` do.

```nexus
import "std/net/http"
import "std/net/websocket"
import "std/net"
import "std/io"
import "std/task"
import "std/time"

// A server to talk to, which sends back what it is sent.
fn anyone(request: &http.Request) -> Option<String> {
    Option.Some(string_new())
}

fn hear(seat: &mut i32, socket: &mut websocket.Socket, event: websocket.Event) {
    match event {
        websocket.Event.Text(line) => websocket.send(socket, websocket.text(&line)),
        _ => {},
    }
}

struct App {
    sockets: Shared<websocket.Sockets>,
}

fn echo(app: &App, request: &mut http.Request) -> http.Response {
    websocket.accept(&app.sockets, request, 0, hear)
}

fn serve(listener: net.Listener) {
    let none: List<String> = list_new()
    let mut options = websocket.options(none)
    options.without_origin = true
    let mut router = http.router()
    http.route(&mut router, "GET", "/echo", bind(App { sockets: websocket.sockets(options, bound(anyone)) }, echo))
    http.run(listener, http.handler(router), http.limits())
}

fn talk(url: &String) -> Result<i32, io.Error> {
    let mut client = websocket.connect(url, &websocket.client_options())?
    websocket.client_send(&mut client, &websocket.text(&string_from("hello")))?
    loop {
        match websocket.receive(&mut client, 5 * time.SECOND)? {
            websocket.Received.Text(line) => {
                print(&line)
                websocket.client_close(&mut client, 1000, "done")?
            },
            websocket.Received.Binary(_) => {},
            websocket.Received.Closed(code, reason) => return Result.Ok(code),
            websocket.Received.Nothing => print("nothing for 5 seconds"),
        }
    }
}

fn main() {
    match net.listen(&string_from("127.0.0.1"), 0) {
        Result.Ok(listener) => {
            let mut url = string_from("ws://127.0.0.1:")
            string_push_int(&mut url, net.port(&listener) as i64)
            string_push_str(&mut url, "/echo")
            let group = task.group()
            task.start_with(&group, listener, serve)
            match talk(&url) {
                Result.Ok(code) => print(code),
                Result.Err(error) => print(&error.message),
            }
            net.stop()
            task.wait(&group)
        },
        Result.Err(error) => print(&error.message),
    }
}
```

```text
hello
1000
```

`receive(client, wait)` gives the next thing: `Text` (which is UTF-8), `Binary`, `Closed` with the code and the reason of the server (1005 if it gave no code), or `Nothing` when the wait is over; what has come of a message is kept for the next call. Below zero it waits without end, and with 0 it takes what is there. A program that has something of its own to say meanwhile gives it a short wait. It is also what answers the pings of the server, so a program that only sends calls it now and then.

`client_send` waits until the connection has taken the message, and `client_close(client, code, reason)` says that the client ends the socket. Neither waits for an answer: `receive` until `Closed` gives what the server still had to say. A `Client` that is dropped closes its connection, without a frame of close.

**`wss://`** is opened by `std/net/wss`, a module of its own so that a program without it needs no OpenSSL: `wss.connect(url, options)`, and `wss.connect_with(&config, url, options)` for a root that the system does not know. The certificate of the server and its name are checked. `websocket.connect` refuses such a URL, and `open_over(conn, url, options)`, which does the handshake on a connection that is there already, refuses it on one without TLS.

| Field of `ClientOptions` | What `client_options` gives |
|---|---|
| `headers`: sent with the handshake, such as `Authorization` or `Origin`. One of the handshake itself, or one with a control byte in it, is an error | none |
| `message`: the largest message of the server, seen from the head of a frame before its bytes are kept (1009) | 1 MiB |
| `wait`: for connecting, and again for the handshake | 30 seconds |
| `write_time`: how long the server may take to accept what is written | 30 seconds |

The server is not trusted. An answer that is not 101, is not to this handshake (`Sec-WebSocket-Accept`), or agrees to an extension or a protocol that nobody asked for is an error of `connect`. A frame with a mask, a reserved bit, an opcode that means nothing, a control frame that is split or too long, parts of a message out of order, and a bad close end the socket with 1002, and text that is not UTF-8 with 1007: `receive` gives an error that says which. An error too is a connection that ended without a close. A task that was asked to stop gets the error for which `net.stopped` is true.

**What the client does not do.** It does not connect again by itself, follow a redirect, or offer a subprotocol or compression.

## `std/net/pubsub`

Rooms by name, to send one message to many. A room knows no protocol: a member is a name and the function that gets a message to it. `websocket.delivery(socket)` is that function for a socket; a program writes its own for server-sent events or for a task.

The rooms are made with a function that says who may do what, and there are no rooms without one. It is asked at every join and every publish.

```nexus
import "std/net/pubsub"
import "std/sync"

// Everyone joins the lobby; only `ann` speaks there.
fn may(unused: &i32, name: &String, topic: &String, act: pubsub.Act) -> bool {
    match act {
        pubsub.Act.Join => string_eq(topic, &string_from("lobby")),
        pubsub.Act.Publish => string_eq(name, &string_from("ann")),
    }
}

struct Box {
    letters: Shared<sync.Channel<String>>,
}

// Queues and returns. `false` takes the member out of the room.
fn drop_in(to: &Box, message: &String) -> bool {
    sync.send(&*to.letters, clone(message))
    true
}

fn main() {
    let rooms: Shared<pubsub.Topics<String>> = pubsub.topics(bind(0, may))
    let letters: Shared<sync.Channel<String>> = shared_new(sync.channel(8))
    let lobby = string_from("lobby")
    let ann = string_from("ann")
    let bob = string_from("bob")

    let place = pubsub.join(&rooms, &lobby, &bob, bind(Box { letters: clone(&letters) }, drop_in))
    match pubsub.publish(&*rooms, &lobby, &ann, string_from("hello")) {
        Option.Some(count) => print(count),
        Option.None => print("refused"),
    }
    match pubsub.publish(&*rooms, &lobby, &bob, string_from("me too")) {
        Option.Some(count) => print(count),
        Option.None => print("refused"),
    }
    match sync.receive(&*letters) {
        Option.Some(line) => print(&line),
        Option.None => {},
    }
}
```

```text
1
refused
hello
```

`join(rooms, topic, name, deliver)` gives a `Subscription`, or nothing if the program refuses. The place is left when the `Subscription` is dropped, so it is kept for as long as the member is to stay: in the state of its socket. Writing over it (`seat.room = Option.None`) leaves at once; a `Subscription` that a call returns and nothing keeps is dropped only at the end of the block. A room without members is gone.

`publish(rooms, topic, name, message)` asks, then gives the message to every member, and says how many took it. `announce` is the server itself, and asks nobody. Every member gets the messages of a room in one order. `members` says who is there, and `expel(rooms, topic, name)` takes a user out who may not be there any more.

`deliver` is called while the room is held, which is what keeps the order: it queues and returns, and calls nothing of this module. A member whose function says `false` is taken out; for a socket, which cannot take more than `waiting` bytes, `delivery` then lets it have what waits and closes it with 1008, so that its client connects again rather than go on with a hole. A function that fails is taken out too, with a line on stderr, and the room goes on: the others get the message, and who published it does not fail. All this is on one machine.

## `std/net/http/middleware`

A middleware takes a handler and gives a handler that does something before or after it, so they nest: the first one named is the first to see a request and the last to see its answer.

| Middleware | What it does |
|---|---|
| `request_id(next)` | gives the request an id, its own `X-Request-Id` if that is plain, and puts it on the answer |
| `access_log(next, logger)` | a log line for every request: method, path, status, bytes, time taken, client, id |
| `secure_headers(next)` | headers that tell a browser not to guess types, frame the page, or cache the answer |
| `cors(next, rules)` | tells browsers which pages of other sites may read the answers; `cors_for(origin)` makes rules for one site |
| `body_limit(next, most)` | 413 for a body longer than a route takes |
| `time_limit(next, most)` | the waits of the handlers after it give up `most` nanoseconds after the call began |
| `bearer(next, check)` | 401 unless `Authorization: Bearer <token>` has a token that `check` takes |
| `rate_limit(next, most, window)` | 429 for a client address that asks more than `most` times in `window` |

```nexus
import "std/net/http"
import "std/net/http/middleware"

fn secret(request: &mut http.Request) -> http.Response {
    let mut body = string_from("hello, ")
    match http.value(request, "subject") {
        Option.Some(subject) => string_append(&mut body, subject),
        Option.None => {},
    }
    http.respond(200, "text/plain", body)
}

// Who a token stands for. A real one verifies a JWT: see
// `examples/service`.
fn check(known: &String, token: &String) -> Option<String> {
    if string_eq(known, token) {
        return Option.Some(string_from("ann"))
    }
    Option.None
}

fn main() {
    let guarded = middleware.bearer(bound(secret), bind(string_from("token-of-ann"), check))
    let handler = middleware.request_id(middleware.secure_headers(guarded))

    let mut request = http.request("GET", "/secret", string_new())
    let refused = handler(&mut request)
    print(refused.status)

    let mut with_token = http.request("GET", "/secret", string_new())
    http.set_request_header(&mut with_token, "Authorization", &string_from("Bearer token-of-ann"))
    http.set_request_header(&mut with_token, "X-Request-Id", &string_from("req-7"))
    let response = handler(&mut with_token)
    print(response.status)
    print(&response.body)
    for header in &response.headers {
        let mut line = string_clone(&header.name)
        string_push_str(&mut line, ": ")
        string_append(&mut line, &header.value)
        print(&line)
    }
}
```

```text
401
200
hello, ann
Content-Type: text/plain
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
Referrer-Policy: no-referrer
Content-Security-Policy: default-src 'none'; frame-ancestors 'none'
Cache-Control: no-store
X-Request-Id: req-7
```

`bearer` knows nothing of how a token is made: `check` is a function from the token to who it stands for. For a JWT it calls `jwt.verify` (see `packages/jwt` and `examples/service`).

Nothing stops a handler from outside, so `time_limit` limits what it waits for. At the limit `task.stopped()` is true, a read or a write of a connection fails with an error for which `net.stopped` is true, `time.sleep` returns, `sync.receive`, `sync.when`, and `task.join_or_stopped` give nothing, and the tasks that the handler started see the same. The handler then answers what it answers, 503 or what it has; its answer is not replaced, since it may have changed something that the client is told of. A handler that only computes goes on until it asks `task.stopped()`, and `task.join`, `task.wait`, and a wait inside C (SQLite waiting for a lock) do not look. Of two limits the one that ends first holds.

Each `rate_limit` has a table of 8192 addresses of its own, in a `sync.Mutex` that the threads of the server share; with more addresses than that at a time, some share a count, which can refuse a client early and never lets one through. The address is that of the connection: behind a proxy it is the proxy's for every client, and the limit belongs in the proxy.

## `std/net/http/compress`

`compress.gzip(next, compress.rules())` is a middleware that compresses answers for the clients whose `Accept-Encoding` takes gzip. It is apart from `std/net/http/middleware` so that a program without it needs no zlib. `rules()` is level 6 for bodies from 1024 bytes on.

```nexus
import "std/net/http"
import "std/net/http/compress"

fn list(request: &mut http.Request) -> http.Response {
    let mut body = string_new()
    for _ in 0..1000 {
        string_push_str(&mut body, "one more line\n")
    }
    let mut response = http.respond(200, "text/plain", body)
    http.add_header(&mut response, "ETag", "\"v1\"")
    response
}

// The answer has a secret beside something that the client sent.
fn form(request: &mut http.Request) -> http.Response {
    compress.leave(request)
    list(request)
}

fn show(handler: Bound<fn(&mut http.Request) -> http.Response>) {
    let around = compress.gzip(handler, compress.rules())
    let mut request = http.request("GET", "/", string_new())
    http.set_request_header(&mut request, "Accept-Encoding", &string_from("gzip, br"))
    let response = around(&mut request)
    print(string_len(&response.body) < 14000)
    for header in &response.headers {
        let mut line = string_clone(&header.name)
        string_push_str(&mut line, ": ")
        string_append(&mut line, &header.value)
        print(&line)
    }
}

fn main() {
    show(bound(list))
    show(bound(form))
}
```

```text
true
Content-Type: text/plain
ETag: W/"v1"
Vary: Accept-Encoding
Content-Encoding: gzip
false
Content-Type: text/plain
ETag: "v1"
```

Text, JSON, XML, JavaScript, YAML, and WebAssembly are compressed. An answer is left as it is if it is streamed (`streamed`, `events`), switches the protocol, has status 204, 206, or 304, has a `Content-Encoding`, a `Content-Range`, or a checksum of its bytes, or would not get shorter. A strong `ETag` becomes a weak one when the body is compressed, so a handler that compares `If-None-Match` must pass over `W/`. `HEAD` has the headers of `GET`, with the compressed length.

**Do not compress an answer that has a secret and repeats something from the request.** A guess that is like the secret makes such an answer shorter, and the length can be seen from outside, over TLS too (the attack is called BREACH). Call `compress.leave(request)` in the handler, or put the middleware around the other routes only.

## What is not here

The plan in `docs/24-production-plan.md` has what comes next: HTTP/3 (M7) and several machines (M12), both when somebody needs them. Of what a reader may look for today: no formatted printing beyond `print` and the `string_push_...` functions, no time zones by name, no sorting, no way to end a task that does not look whether it was asked to stop, no way to start another program than the next version of this one, no gzip piece by piece, and no zstd or brotli.
