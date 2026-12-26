# jwt

JSON Web Tokens (RFC 7519) signed with HMAC (HS256, HS384, HS512) or with ML-DSA, the post-quantum signature (ML-DSA-44, ML-DSA-65, ML-DSA-87). Written in NEXUS on the standard library, with no `unsafe`.

The package is in this repository until it has one of its own. A program that uses it has this in its `nexus.mod`, with the directory where this one is:

```text
require github.com/prasansrisopa456/NEXUS_Project/packages/jwt ./packages/jwt
```

## Sign and verify

`sign(claims, key, algorithm)` makes a token from a JSON object. `verify(token, key, rules)` gives the claims back if the signature is that of the key and the token meets the rules, and otherwise the reason as a `jwt.Error`.

```nexus
import "github.com/prasansrisopa456/NEXUS_Project/packages/jwt"
import "std/encoding/json"

fn main() {
    // In a real program: `rand.bytes(32)`, kept where only the server reads it.
    let key = string_from("a key of the test, 32 bytes long")

    let mut claims = json.object()
    json.set(&mut claims, "sub", json.text("user-42"))
    json.set(&mut claims, "exp", json.Value.Number(2000000000.0))
    let token = jwt.sign(&claims, &key, jwt.Algorithm.HS256)
    print(&token)

    // In a real program the time is `time.unix()`.
    match jwt.verify(&token, &key, &jwt.rules(jwt.Algorithm.HS256, 1900000000)) {
        Result.Ok(claims) => match json.text_at(&claims, "sub") {
            Option.Some(subject) => print(&subject),
            Option.None => print("no subject"),
        },
        Result.Err(error) => print(jwt.describe(&error)),
    }

    // After `exp`, and with another key.
    match jwt.verify(&token, &key, &jwt.rules(jwt.Algorithm.HS256, 2000000000)) {
        Result.Ok(_) => print("taken"),
        Result.Err(error) => print(jwt.describe(&error)),
    }
    match jwt.verify(&token, &string_from("another key"), &jwt.rules(jwt.Algorithm.HS256, 1900000000)) {
        Result.Ok(_) => print("taken"),
        Result.Err(error) => print(jwt.describe(&error)),
    }
}
```

```text
eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJ1c2VyLTQyIiwiZXhwIjoyMDAwMDAwMDAwfQ.fO_fqyOHoUNct4NnXAX0kMjUakBfnkPcR4Ik3R8PBXo
user-42
the token has expired
the signature is wrong
```

## Rules

`rules(algorithm, now)` checks the signature, `exp`, and `nbf`. Three fields of the result can be set:

| Field | Meaning | At first |
|---|---|---|
| `issuer` | the `iss` the token must have | empty: any |
| `audience` | the `aud` the token must name, alone or in a list | empty: any |
| `leeway` | seconds the two clocks may differ | 0 |

```nexus
import "github.com/prasansrisopa456/NEXUS_Project/packages/jwt"
import "std/encoding/json"

fn main() {
    let key = string_from("a key of the test, 32 bytes long")
    let mut claims = json.object()
    json.set(&mut claims, "iss", json.text("login.example"))
    json.set(&mut claims, "aud", json.text("orders"))
    let token = jwt.sign(&claims, &key, jwt.Algorithm.HS512)

    let mut rules = jwt.rules(jwt.Algorithm.HS512, 1900000000)
    rules.issuer = string_from("login.example")
    rules.audience = string_from("billing")
    match jwt.verify(&token, &key, &rules) {
        Result.Ok(_) => print("taken"),
        Result.Err(error) => print(jwt.describe(&error)),
    }
    rules.audience = string_from("orders")
    match jwt.verify(&token, &key, &rules) {
        Result.Ok(_) => print("taken"),
        Result.Err(error) => print(jwt.describe(&error)),
    }
}
```

```text
the token is for another audience
taken
```

## A public key: ML-DSA

With HMAC the one who verifies holds the key that signs, and could sign too. With ML-DSA (FIPS 204) the signer keeps a seed of 32 bytes, and those who verify hold only its public key, which cannot sign. A quantum computer is not known to break it, as it would the older RS256 and ES256. The price is size: a token is about 3,300 letters with ML-DSA-44, 4,500 with ML-DSA-65, and 6,300 with ML-DSA-87, which is more than some servers take in one header.

| `jwt.Algorithm` | `alg` in the token | Public key from |
|---|---|---|
| `MLDSA44` | `ML-DSA-44` | `mldsa.public_key(mldsa.Level.L44, &seed)` |
| `MLDSA65` | `ML-DSA-65` | `mldsa.public_key(mldsa.Level.L65, &seed)` |
| `MLDSA87` | `ML-DSA-87` | `mldsa.public_key(mldsa.Level.L87, &seed)` |

```nexus
import "github.com/prasansrisopa456/NEXUS_Project/packages/jwt"
import "std/encoding/json"
import "std/crypto/mldsa"
import "std/crypto/rand"

fn main() {
    // The signer: the seed stays here, the public key is given away.
    let seed = rand.bytes(32)
    let public = mldsa.public_key(mldsa.Level.L65, &seed)

    let mut claims = json.object()
    json.set(&mut claims, "sub", json.text("user-42"))
    let token = jwt.sign(&claims, &seed, jwt.Algorithm.MLDSA65)

    // Anyone with the public key.
    match jwt.verify(&token, &public, &jwt.rules(jwt.Algorithm.MLDSA65, 1900000000)) {
        Result.Ok(claims) => match json.text_at(&claims, "sub") {
            Option.Some(subject) => print(&subject),
            Option.None => print("no subject"),
        },
        Result.Err(error) => print(jwt.describe(&error)),
    }

    // The public key of another signer.
    let other = mldsa.public_key(mldsa.Level.L65, &rand.bytes(32))
    match jwt.verify(&token, &other, &jwt.rules(jwt.Algorithm.MLDSA65, 1900000000)) {
        Result.Ok(_) => print("taken"),
        Result.Err(error) => print(jwt.describe(&error)),
    }
}
```

```text
user-42
the signature is wrong
```

Two tokens of the same claims differ, since each signature takes fresh random bytes. Tokens that OpenSSL 4.1 signs are taken, and it takes these. Signing has not been reviewed for what its timing tells about the seed (see `std/crypto/mldsa` in the guide of the standard library): sign on a machine where no one else measures time.

## What it refuses, and why

- **A token that names another algorithm than the rules**, `none` included. The one who verifies decides the algorithm; a token that could choose would choose the weakest.
- **A token whose signature is not that of the key.** The comparison takes the same time wherever the two differ. Nothing of the claims is read before it.
- **A token with a `crit` header**, which lists things the reader must understand. This code understands none.
- **Claims that are not a JSON object, and `exp` or `nbf` that are not numbers.**
- **An empty key, or for ML-DSA a key that is not the length of a public key**: `verify` gives `Error.Key`, and `sign` stops the program for an empty key or a seed that is not 32 bytes.

Tell a client only that its token was refused. `describe(error)` is for the log.

## What it does not do

- The older signatures with a public key (RS256, ES256, EdDSA) and key sets (JWKS). They wait for a TLS library in the standard library.
- Encrypted tokens (JWE).
- Taking a token back before it expires. A server that needs that keeps a list of the tokens it no longer takes, or signs tokens that live for minutes.
- Choosing the key by the `kid` header.

In a server, `bearer` of `std/net/http/middleware` takes the token from the `Authorization` header and gives it to a function of yours, which calls `verify`. `examples/service` is a whole service written that way.

## Tests

`nexus test lib_test.nx` in this directory. The tokens it verifies were made by other code: the example of RFC 7515, the token that jwt.io shows, tokens signed with Python's `hmac`, and tokens signed with ML-DSA by OpenSSL 4.1.
