# service

A small REST service on the standard library: JSON in and out, tokens signed as JWT, users and their notes in a SQLite file, settings from the environment or a `.env` file, and a log line for every request. It is the service that `docs/24-production-plan.md` aims at, as far as the third milestone: it speaks HTTP/1.1 without TLS.

`main.nx` is the routes; `store.nx` is everything that touches the database. It needs the SQLite of the system with its header (`libsqlite3-dev` on Debian or Ubuntu).

## Run it

```sh
cd examples/service
JWT_KEY=$(openssl rand -base64 32) SERVICE_USER=ann SERVICE_PASSWORD=pw nexus run
```

Or copy `env.example` to `.env` and fill it in. A name set in the environment wins over the file. Without `JWT_KEY` or `JWT_SEED` the service says what is missing and exits with 2.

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
| `POST /login` | no | checks the user and the password against the database, gives a token for one hour. At most 10 tries a minute for each address |
| `GET /me` | yes | the subject of the token |
| `POST /sum` | yes | adds `a` and `b` of the JSON body; 422 for a body that is not that |
| `POST /notes` | yes | stores `text` of the JSON body, 1 to 4000 bytes, as a note of the user; 201 with the note and its `Location` |
| `GET /notes` | yes | the notes of the user, the newest first, at most 100; `?before=<number>` gives the page after one that ended at that number |
| `GET /notes/:id` | yes | one note; 404 if the user has none with that number, whoever else may |
| `DELETE /notes/:id` | yes | removes it; 204, or 404 |

## Settings

| Name | Meaning |
|---|---|
| `PORT` | the port, 8080 if not set |
| `DATABASE` | the file of the database, `service.db` if not set; made if it is not there |
| `SERVICE_USER`, `SERVICE_PASSWORD` | the one user who can log in. The database keeps a salt and a key made from the password with PBKDF2, not the password; it is stored again when the password here changes |
| `PASSWORD_ROUNDS` | rounds of PBKDF2 for that key, 600,000 if not set: about 0.2 seconds a login |
| `JWT_KEY` | the key for HS256, at least 32 bytes |
| `JWT_SEED` | in place of `JWT_KEY`: 64 digits of base 16, and tokens are signed with ML-DSA-65 |
| `CORS_ORIGIN` | a site whose pages may call the service from a browser |
| `LOG` | `text` for lines a person reads; anything else gives JSON lines |

## How it is put together

`main.nx` makes a router, wraps the routes that need a token in `middleware.bearer`, and wraps the whole in the request id, the access log, the security headers, and CORS. Each of those is in `std/net/http/middleware`; the guide is `std/README.md`.

## What it is not

- It keeps nothing in memory between requests but the counts of the rate limit and the connections of the pool, each in a `sync.Mutex`. There is no session and no cache; what lasts is in the database. There is one user, from the settings, and no route to add another.
- Every statement is text written in `store.nx`. The compiler refuses a statement that the program built, so nothing a client sends can become SQL; `packages/sqlite/README.md` says what that costs.
- It speaks HTTP without TLS. Put it behind a reverse proxy.
- A handler that panics ends the service.
- The ML-DSA signature is written in this project and has not been reviewed for timing. Read `packages/jwt/README.md` before a key that matters is used with it.
