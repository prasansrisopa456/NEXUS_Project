# service

A small REST service on the standard library: JSON in and out, tokens signed as JWT, users and their notes in SQLite, PostgreSQL, or MySQL, settings from the environment or a `.env` file, and a log line for every request. It is the service that `docs/24-production-plan.md` aims at: it speaks HTTP/1.1 to a proxy that speaks TLS in front of it, and TLS to its database.

`main.nx` is the routes; `store.nx` is everything that touches the database. It has the three drivers in it, whichever it uses, so building it needs the SQLite of the system with its header and OpenSSL 3.0 or later with its header and `pkg-config` (`libsqlite3-dev`, `libssl-dev`, and `pkg-config` on Debian or Ubuntu).

## Run it

```sh
cd examples/service
JWT_KEY=$(openssl rand -base64 32) SERVICE_USER=ann SERVICE_PASSWORD=pw nexus run
```

On a server of a database, with the certificate of its root if the system does not know it:

```sh
DATABASE_KIND=postgres DB_HOST=db.example.com DB_USER=app DB_PASSWORD=... DB_NAME=app DB_CA=root.pem \
    JWT_KEY=... SERVICE_USER=ann SERVICE_PASSWORD=pw nexus run
```

The tables are made if they are not there, so the user of the database needs the right to make them the first time.

Or copy `env.example` to `.env` and fill it in. A name set in the environment wins over the file. Without `JWT_KEY` or `JWT_SEED`, or without `SERVICE_USER` and `SERVICE_PASSWORD`, the service says what is missing and exits with 2. It listens on `127.0.0.1` only, and takes a request body of at most 64 KiB.

## Ask it

```sh
curl -s localhost:8080/health
curl -s localhost:8080/login -d '{"user":"ann","password":"pw"}'
curl -s localhost:8080/me  -H "Authorization: Bearer <token>"
curl -s localhost:8080/sum -H "Authorization: Bearer <token>" -d '{"a":40,"b":2}'
curl -s localhost:8080/notes -H "Authorization: Bearer <token>" -d '{"text":"milk"}'
curl -s localhost:8080/notes -H "Authorization: Bearer <token>"
curl -s localhost:8080/notes/1 -H "Authorization: Bearer <token>"
curl -s -X DELETE localhost:8080/notes/1 -H "Authorization: Bearer <token>"
```

| Route | Needs a token | What it does |
|---|---|---|
| `GET /health` | no | says the service is up |
| `POST /login` | no | checks the user and the password against the database, gives a token for one hour. At most 10 tries a minute for each address of a connection |
| `GET /me` | yes | the subject of the token |
| `POST /sum` | yes | adds `a` and `b` of the JSON body; 400 for a body that is not JSON, 422 for one without the two numbers |
| `POST /notes` | yes | stores `text` of the JSON body, 1 to 4000 bytes, as a note of the user; 201 with the note and its `Location` |
| `GET /notes` | yes | the notes of the user, the newest first, at most 100; `?before=<number>` gives the page after one that ended at that number |
| `GET /notes/:id` | yes | one note; 404 if the user has none with that number, whoever else may |
| `DELETE /notes/:id` | yes | removes it; 204, or 404 |

## End it and replace it

`SIGTERM` or Ctrl-C ends the service when it has answered what it was asked. `SIGUSR2` puts the program that is now in its file into its place, while clients go on asking (`std/service`):

```sh
nexus build -o service.new && mv service.new service && kill -USR2 <process>
```

The new one reads `.env` again. If it does not get as far as to listen, because a setting is missing or the database is not there, the old one goes on, and the log says so.

## Settings

| Name | Meaning |
|---|---|
| `PORT` | the port, 8080 if not set |
| `DATABASE_KIND` | `sqlite` (if not set), `postgres`, or `mysql` |
| `DATABASE` | for SQLite, the file of the database, `service.db` if not set; made if it is not there |
| `DB_HOST`, `DB_PORT` | for a server, where it is: `127.0.0.1` and the usual port of its kind if not set |
| `DB_USER`, `DB_PASSWORD`, `DB_NAME` | who asks the server, and for which database |
| `DB_CA` | a PEM file with the certificate of a root to trust besides those of the system |
| `DB_TLS` | `off` sends everything to the database in the clear, for one on the same machine |
| `SERVICE_USER`, `SERVICE_PASSWORD` | the one user who can log in. The database keeps a salt and a key made from the password with PBKDF2, not the password; it is stored again when the password here changes |
| `PASSWORD_ROUNDS` | rounds of PBKDF2 for that key, 600,000 if not set: about 0.2 seconds a login; below 1000 the service exits with 2 |
| `JWT_KEY` | the key for HS256, at least 32 bytes |
| `JWT_SEED` | in place of `JWT_KEY`: 64 digits of base 16, and tokens are signed with ML-DSA-65 |
| `CORS_ORIGIN` | a site whose pages may call the service from a browser |
| `LOOK` | a file on which the running service tells what its tasks do and wait for (`std/inspect`): `curl --unix-socket <file> http://service/`. Not made if not set. A file that cannot be made costs a line in the log and not the service |
| `TRACES` | a collector of traces that takes OTLP over HTTP, such as `http://127.0.0.1:4318` for Jaeger: each request goes there with its statements (`std/trace`). Nothing is traced if not set |
| `LOG` | `text` for lines a person reads; anything else gives JSON lines |

## How it is put together

`main.nx` makes a router, wraps the routes that need a token in `middleware.bearer`, and wraps the whole in the request id, the access log, the security headers, and CORS. Each of those is in `std/net/http/middleware`; the guide is `std/README.md`.

## What it is not

- It keeps nothing in memory between requests but the counts of the rate limit and the connections of the pool, each in a `sync.Mutex`. The pool of a server of a database has at most 20 connections; a request that finds them all in use waits for one, and gets 503 after 5 seconds. While the database is away, as when it is restarted, the answer is 503, and the service goes on by itself when it is back. There is no session and no cache; what lasts is in the database. There is one user, from the settings, and no route to add another.
- Every statement is text written in `store.nx`. The compiler refuses a statement that the program built, so nothing a client sends can become SQL; `packages/sqlite/README.md` says what that costs.
- It speaks HTTP without TLS to its clients. Put it behind a reverse proxy, or serve it with `std/net/https`. Behind a proxy every client has the address of the proxy, so the ten tries are for all of them together; put the limit in the proxy.
- A handler that fails answers 500 to its request, and the service goes on (`docs/26-failure-isolation.md`).
- The ML-DSA signature is written in this project and has not been reviewed for timing. Read `packages/jwt/README.md` before a key that matters is used with it.
