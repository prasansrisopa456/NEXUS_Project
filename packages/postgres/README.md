# postgres

PostgreSQL as a driver of `std/database/sql`, written in NEXUS on `std/net` and `std/crypto`: TLS, a pool, and no `unsafe` in the package.

It is in this repository until it has one of its own. A program fetches it with:

    nexus get github.com/prasansrisopa456/NEXUS_Project/packages/postgres

That takes the latest tag of the repository and writes it to `nexus.mod` and `nexus.sum`. A program beside a copy of the repository can name the directory in `nexus.mod` instead:

    require github.com/prasansrisopa456/NEXUS_Project/packages/postgres ../../packages/postgres

TLS is that of `std/crypto/tls`, which needs OpenSSL 3.0 or later with its header and `pkg-config`: on Debian or Ubuntu the packages `libssl-dev` and `pkg-config`, on macOS `brew install openssl pkg-config`.

## Connecting

`postgres.config(host, user, password, database)` is for port 5432, with TLS, the certificate and the name of the server checked, and 30 seconds of waiting. The fields `port` and `wait` can be set. `postgres.trust(&mut config, &pem)` also takes a certificate that the system does not know. `postgres.use_tls(&mut config, settings)` takes settings of `std/crypto/tls` of your own, for a client certificate. `postgres.without_tls(&mut config)` sends everything in the clear, for a server on the same machine.

The examples name a server that does not exist, so they run anywhere and show what a program sees then.

```nexus
import "github.com/prasansrisopa456/NEXUS_Project/packages/postgres"
import "std/database/sql"

fn run() -> Result<i32, sql.Error> {
    let config = postgres.config("db.invalid", "app", "a password", "shop")
    let mut db = postgres.connect(&config)?
    db.execute("CREATE TABLE IF NOT EXISTS people (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, name text NOT NULL)", &sql.params())?

    let mut with = sql.params()
    sql.text(&mut with, &string_from("Ann"))
    let rows = db.query("INSERT INTO people (name) VALUES (?) RETURNING id", &with)?
    print(sql.count(&rows))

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

## A pool

A server makes one pool and takes a connection from it for each request. The connection goes back when its owner ends. At most as many are made as the pool was told; a request that finds them all in use waits for one, up to `wait`. A connection the server has closed, as when the database was restarted, is noticed when it is taken, and another is made. One left in a transaction, or broken, is closed and not handed out again. What else was set on a connection, such as a variable of the session or a temporary table, stays for whoever takes it next.

```nexus
import "github.com/prasansrisopa456/NEXUS_Project/packages/postgres"
import "std/database/sql"
import "std/time"

fn count_people(pool: &postgres.Pool) -> Result<i64, sql.Error> {
    let mut db = postgres.take(pool)?
    let rows = db.query("SELECT count(*) FROM people", &sql.params())?
    match sql.int_at(&rows, 0, 0) {
        Option.Some(count) => Result.Ok(count),
        Option.None => Result.Ok(0),
    }
}

fn main() {
    let mut config = postgres.config("db.invalid", "app", "a password", "shop")
    config.wait = 2 * time.SECOND
    let pool = postgres.pool(config, 20)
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

`postgres.same(&pool)` is the pool for another thread, `postgres.drain_pool(&pool)` closes the connections nobody uses, and `postgres.usable(&db)` says whether a connection can still be used.

## Statements

The parameters of a statement are `?`, as with every driver of `std/database/sql`, and are sent apart from the text, never put into it. A `?` that is meant for PostgreSQL, such as the operator of `jsonb`, is written `??`. PostgreSQL has no key of the last row added (`last_id` is 0): a statement that needs it ends with `RETURNING id` and is run with `query`.

| PostgreSQL | Value |
|---|---|
| `int2`, `int4`, `int8`, `oid` | `Int` |
| `float4`, `float8` | `Real` |
| `bool` | `Int`, 1 or 0 |
| `bytea` | `Blob` |
| every other type, `numeric` and dates among them | `Text`, as PostgreSQL writes it |

`COPY ... FROM STDIN` is refused. One message from the server is at most 256 MiB.

## Errors

A failure is a `sql.Error`. Its `code` is the SQLSTATE, such as 23505, when it is digits only, and 0 when it has a letter; the message ends with the SQLSTATE. For a failure that the server did not report, `code` is `postgres.DRIVER` (-1).

| `sql.Kind` | When |
|---|---|
| `Constraint` | class 23: a rule of a table refused the change |
| `Busy` | 40001, 40P01, 55P03: the statement lost to another; or every connection of the pool is in use |
| `Lost` | the connection failed, class 08, or 57P: the server is stopping or starting |
| `Other` | a statement that is wrong, a password that is wrong, and the rest |

After a `Lost` it is not known whether the statement took effect. A program runs again only what is safe to run twice.

## Logging in

SCRAM-SHA-256, and the server has to prove that it knows the password too. A server that asks for the password itself is answered only over TLS. A server that is set to trust the user asks for nothing, and then it proves nothing either. MD5 is not spoken: a user whose password is stored that way sets it again after `password_encryption = scram-sha-256`.

Not here: MD5 and GSS authentication, a client certificate from a file of `libpq`, `LISTEN` and `NOTIFY`, `COPY`, a connection over a Unix socket, and a statement kept prepared between two uses (each is sent with its parameters in one round trip).

## Tests

`scripts/test-databases.sh`, from the root of the repository, starts PostgreSQL in a container that takes only TLS, runs `lib_test.nx` against it, and restarts it under the load of `examples/service`. It needs Docker. Without a server, `nexus test lib_test.nx` runs the tests that need none; those that need one do nothing and are shown as `ok`.
