# sqlite

SQLite as a driver of `std/database/sql`: a database in one file, or in memory, with no server to run. It calls the SQLite of the system through one C file, `sqlite.c`, and every `unsafe` block of the package is a call of that file.

It is in this repository until it has one of its own. A package that uses it names it in `nexus.mod`:

    require github.com/prasansrisopa456/NEXUS_Project/packages/sqlite ../../packages/sqlite

It needs SQLite 3.37 or later with its header: macOS has it, and on Debian or Ubuntu it is the package `libsqlite3-dev`.

## Statements and parameters

```nexus
import "github.com/prasansrisopa456/NEXUS_Project/packages/sqlite"
import "std/database/sql"

fn run() -> Result<i32, sql.Error> {
    let mut db = sqlite.memory()?
    db.execute("CREATE TABLE people (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, age INTEGER)", &sql.params())?

    // What a user sent goes in as a parameter, one for each `?`.
    let mut with = sql.params()
    sql.text(&mut with, &string_from("Ann'); DROP TABLE people; --"))
    sql.int(&mut with, 31)
    let done = db.execute("INSERT INTO people (name, age) VALUES (?, ?)", &with)?
    print(done.last_id)

    let mut bob = sql.params()
    sql.text(&mut bob, &string_from("Bob"))
    sql.null(&mut bob)
    db.execute("INSERT INTO people (name, age) VALUES (?, ?)", &bob)?

    let rows = db.query("SELECT name, age FROM people ORDER BY id", &sql.params())?
    for row in 0..sql.count(&rows) {
        match sql.text_at(&rows, row, 0) {
            Option.Some(name) => print(name),
            Option.None => print("no name"),
        }
        match sql.int_at(&rows, row, 1) {
            Option.Some(age) => print(age),
            Option.None => print("age not known"),
        }
    }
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
1
Ann'); DROP TABLE people; --
31
Bob
age not known
```

The text of a statement is a `str`, which is text written in the source. A `String`, text that the program built, is refused by the compiler:

    let statement = string_from("DELETE FROM people WHERE name = '")
    ...
    db.execute(statement, &sql.params())      // error: expected `str`, found `String`

So what a user sent can only go in as a parameter, where SQLite never reads it as SQL. Two more rules close what is left:

- the text must be exactly one statement. `"DELETE FROM a; DROP TABLE b"` runs neither, and fails with the code `sqlite.MISUSE`;
- the count of parameters must be the count of `?` marks. SQLite itself would put a null where one is missing.

The price is that a statement cannot be put together at run time, for a search with filters that a user chooses, say. Write one statement for each shape, or a statement whose parameters switch a filter off: `WHERE (? IS NULL OR age >= ?)`.

## Values

| In SQLite | `sql.Value` | Read with |
|---|---|---|
| `INTEGER` | `Int(i64)` | `sql.int_at`, `sql.real_at` |
| `REAL` | `Real(f64)` | `sql.real_at` |
| `TEXT` | `Text(String)` | `sql.text_at` |
| `BLOB` | `Blob(String)` | `sql.text_at` |
| `NULL` | `Null` | `sql.is_null`; the others give `Option.None` |

A null is not a zero and not an empty text: each `_at` function gives an `Option`, and the program says what a missing value means. `query` reads every row before it returns, so a statement that gives a million rows needs the memory for them; ask for a part with `LIMIT`.

## Transactions

```nexus
import "github.com/prasansrisopa456/NEXUS_Project/packages/sqlite"
import "std/database/sql"

struct Payment { from: i64, to: i64, amount: i64 }

// Both updates, or neither: the table refuses a balance below zero.
fn pay(payment: &Payment, db: &mut sqlite.Database) -> Result<i64, sql.Error> {
    let mut give = sql.params()
    sql.int(&mut give, payment.amount)
    sql.int(&mut give, payment.to)
    db.execute("UPDATE accounts SET balance = balance + ? WHERE id = ?", &give)?
    let mut take = sql.params()
    sql.int(&mut take, payment.amount)
    sql.int(&mut take, payment.from)
    db.execute("UPDATE accounts SET balance = balance - ? WHERE id = ?", &take)?
    Result.Ok(payment.amount)
}

fn show(db: &mut sqlite.Database) -> Result<i32, sql.Error> {
    let rows = db.query("SELECT balance FROM accounts ORDER BY id", &sql.params())?
    for row in 0..sql.count(&rows) {
        match sql.int_at(&rows, row, 0) {
            Option.Some(balance) => print(balance),
            Option.None => {},
        }
    }
    Result.Ok(0)
}

fn run() -> Result<i32, sql.Error> {
    let mut db = sqlite.memory()?
    db.execute("CREATE TABLE accounts (id INTEGER PRIMARY KEY, balance INTEGER NOT NULL CHECK (balance >= 0))", &sql.params())?
    db.execute("INSERT INTO accounts (balance) VALUES (100), (0)", &sql.params())?

    sql.transaction(&mut db, &bind(Payment { from: 1, to: 2, amount: 30 }, pay))?
    show(&mut db)?

    match sql.transaction(&mut db, &bind(Payment { from: 1, to: 2, amount: 500 }, pay)) {
        Result.Ok(_) => print("paid"),
        Result.Err(error) => match error.kind {
            sql.Kind.Constraint => print("refused, and nothing changed:"),
            _ => print(&error.message),
        },
    }
    show(&mut db)
}

fn main() {
    match run() {
        Result.Ok(_) => {},
        Result.Err(error) => print(&error.message),
    }
}
```

```text
70
30
refused, and nothing changed:
70
30
```

`sql.transaction` runs a function between `BEGIN` and `COMMIT`, and `ROLLBACK` if it returns an error. The function is made with `bind(state, function)`, so it carries what it needs. `sql.begin`, `sql.commit`, and `sql.rollback` are there for code that needs them apart.

## Errors

A failure is a `sql.Error`: `kind`, the `code` of SQLite (the extended one, so 2067 for a value that must be unique and is not), and `message`, the reason in SQLite's words.

| `sql.Kind` | When | What a server does |
|---|---|---|
| `Constraint` | a rule of the table refused the change: `UNIQUE`, `NOT NULL`, `CHECK`, a foreign key | answers 409 or 422 |
| `Busy` | another connection holds the database, and the wait ran out | answers 503, or tries again |
| `Other` | a statement that is wrong, a file that cannot be opened, a disk that is full | logs it, answers 500 |

## Opening

| Function | |
|---|---|
| `sqlite.open(&path)` | the file at `path`, made if it is not there |
| `sqlite.open_existing(&path)` | a file that must be there |
| `sqlite.open_to_read(&path)` | the same, and every write is refused |
| `sqlite.memory()` | a database in memory, gone when the connection ends |
| `sqlite.close(db)` | closes now and says whether it worked |
| `sqlite.wait(&mut db, time.SECOND)` | how long a statement waits for another connection; 5 seconds until this is called |

A `Database` is closed when its owner ends, on every path out of a function. It is one connection, for one thread.

## A pool, for a server

Opening a connection reads the schema of the database, which costs more than a small statement does. A server keeps connections open between requests:

    let pool = sqlite.pool(&path, 32)          // once, at the start
    ...
    let mut db = sqlite.take(&pool)?           // in a handler
    db.query("SELECT ...", &with)?
    // `db` goes back to the pool here

- `sqlite.pool(&path, most)` keeps at most `most` connections open while nobody uses them. As many as are asked for can be in use at once.
- `sqlite.same(&pool)` is the same pool for another owner: each handler of a server holds one.
- `sqlite.take(&pool)` gives a connection that waits, or opens one. The file must be there.
- When the connection's owner ends it goes back. A transaction that is still open is undone first, so a handler that returned early with `?` leaves nothing for the next request. A `PRAGMA` or a temporary table stays on the connection.
- `sqlite.drain(&pool)` closes the ones that wait.

In `examples/service`, 16 clients read a row 128,000 times a second through a pool. With a connection opened for every request it was 40,000.

## What it does not do

- Rows one at a time. `query` reads them all.
- Statements kept prepared between calls. Each call prepares its statement again.
- Names for parameters (`:name`), and functions or collations defined by the program.
- A copy of SQLite of its own. It uses the one of the system, whose version and options differ from one system to another.
- Other databases. `std/database/sql` is the interface they would share; PostgreSQL and MySQL need TLS and the network, which is M5 of `docs/24-production-plan.md`.

## Tests

`nexus test lib_test.nx` in this directory: values of every kind in and out, text that would change a statement if it were joined in, two statements in one text, the wrong count of parameters, each kind of failure by its documented code, transactions, files, two connections on one file, and the pool. The suite of the compiler runs them, and runs the examples above against the output shown.
