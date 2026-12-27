# mysql

MySQL as a driver of `std/database/sql`, written in NEXUS on `std/net` and `std/crypto`: TLS, a pool, and no `unsafe` in the package.

It is in this repository until it has one of its own. A package that uses it names it in `nexus.mod`:

    require github.com/prasansrisopa456/NEXUS_Project/packages/mysql ../../packages/mysql

TLS is that of `std/crypto/tls`, which needs OpenSSL 3.0 or later with its header and `pkg-config`: on Debian or Ubuntu the packages `libssl-dev` and `pkg-config`, on macOS `brew install openssl pkg-config`.

## Connecting

`mysql.config(host, user, password, database)` is for port 3306, with TLS, the certificate and the name of the server checked, and 30 seconds of waiting. The fields `port` and `wait` can be set. `mysql.trust(&mut config, &pem)` also takes a certificate that the system does not know. `mysql.use_tls(&mut config, settings)` takes settings of `std/crypto/tls` of your own, for a client certificate. `mysql.without_tls(&mut config)` sends everything in the clear, for a server on the same machine.

The examples name a server that does not exist, so they run anywhere and show what a program sees then.

```nexus
import "github.com/prasansrisopa456/NEXUS_Project/packages/mysql"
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

## A pool

A server makes one pool and takes a connection from it for each request. The connection goes back when its owner ends. At most as many are made as the pool was told; a request that finds them all in use waits for one, up to `wait`. A connection the server has closed, as when the database was restarted, is noticed when it is taken, and another is made. One left in a transaction, or broken, is closed and not handed out again.

```nexus
import "github.com/prasansrisopa456/NEXUS_Project/packages/mysql"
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

## Statements

The parameters of a statement are `?`, sent apart from the text with the binary protocol, never put into it. A connection keeps the last 32 statements prepared, and `mysql.kept(&db)` says how many it has. `BEGIN` and the others that MySQL does not prepare are sent as text, and take no parameters. `last_id` is the key that `AUTO_INCREMENT` gave.

| MySQL | Value |
|---|---|
| the whole numbers, `YEAR` | `Int`; a `BIGINT UNSIGNED` above what `i64` holds is `Text` |
| `FLOAT`, `DOUBLE` | `Real` |
| `BLOB`, `VARBINARY`, `BINARY`, `BIT`, `GEOMETRY` | `Blob` |
| `DECIMAL`, text, dates and times | `Text` |

`changed` counts the rows that are different after an `UPDATE`, not the rows that it found. A `CALL` that gives several results gives the first; the others are read and dropped. `LOAD DATA LOCAL` is not offered to the server, so a server cannot ask for a file of the client.

## Errors

A failure is a `sql.Error`. Its `code` is the number of MySQL, such as 1062, and `mysql.DRIVER` (-1) for a failure that the server did not report.

| `sql.Kind` | When |
|---|---|
| `Constraint` | 1062, 1048, 1364, 1451, 1452, 3819: a rule of a table refused the change |
| `Busy` | 1205, 1213, 3572: the statement lost to another; or every connection of the pool is in use |
| `Lost` | the connection failed, or 1053, 1077, 1079: the server is stopping |
| `Other` | a statement that is wrong, a password that is wrong, and the rest |

After a `Lost` it is not known whether the statement took effect. A program runs again only what is safe to run twice.

## Logging in

`caching_sha2_password`, the default of MySQL 8, and `mysql_native_password`. The first time the server sees a user it asks `caching_sha2_password` for the password itself, which is sent only over TLS.

Not here: authentication that asks for the public key of the server (`caching_sha2_password` without TLS), a client certificate from a file of `my.cnf`, `LOAD DATA LOCAL`, compression, and a connection over a Unix socket. A server older than MySQL 5.7 is refused, and one message is at most 256 MiB. A certificate that MySQL made for itself names no host and is not accepted, also with `trust`: give the server one with its name.

## Tests

`scripts/test-databases.sh`, from the root of the repository, starts MySQL in a container that takes only TLS, runs `lib_test.nx` against it, and restarts it under the load of `examples/service`. It needs Docker. Without a server, `nexus test lib_test.nx` runs the tests that need none; those that need one do nothing and are shown as `ok`.
