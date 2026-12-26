# service

A small REST service on the standard library: JSON in and out, tokens signed as JWT, settings from the environment or a `.env` file, and a log line for every request. It is the service that `docs/24-production-plan.md` aims at, without its database.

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
```

| Route | Needs a token | What it does |
|---|---|---|
| `GET /health` | no | says the service is up |
| `POST /login` | no | checks the user and the password, gives a token for one hour. At most 10 tries a minute for each address |
| `GET /me` | yes | the subject of the token |
| `POST /sum` | yes | adds `a` and `b` of the JSON body; 422 for a body that is not that |

## Settings

| Name | Meaning |
|---|---|
| `PORT` | the port, 8080 if not set |
| `SERVICE_USER`, `SERVICE_PASSWORD` | the one user who can log in |
| `JWT_KEY` | the key for HS256, at least 32 bytes |
| `JWT_SEED` | in place of `JWT_KEY`: 64 digits of base 16, and tokens are signed with ML-DSA-65 |
| `CORS_ORIGIN` | a site whose pages may call the service from a browser |
| `LOG` | `text` for lines a person reads; anything else gives JSON lines |

## How it is put together

`main.nx` makes a router, wraps the routes that need a token in `middleware.bearer`, and wraps the whole in the request id, the access log, the security headers, and CORS. Each of those is in `std/net/http/middleware`; the guide is `std/README.md`.

## What it is not

- It keeps nothing between requests. A NEXUS program has no value yet that its threads can change together, so there is no session, no cache, and one user from the environment.
- It speaks HTTP without TLS. Put it behind a reverse proxy.
- A handler that panics ends the service.
- The ML-DSA signature is written in this project and has not been reviewed for timing. Read `packages/jwt/README.md` before a key that matters is used with it.
