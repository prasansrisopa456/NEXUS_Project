# Running pkg.nexus-lang.dev

The project has two names. `nexus-lang.dev` is the site of the language, which is static pages. `pkg.nexus-lang.dev` is `nexus serve`: the documentation of packages, and the proxy that `nexus get` reads through `NEXUS_PROXY`. This directory is what the second needs. Nothing here has been run on a machine with that name yet.

Every `.dev` name is reached by HTTPS only; browsers refuse plain HTTP for it. `nexus serve` has no TLS, so it listens on the machine itself and Caddy stands in front of it.

## Once

1. Register `nexus-lang.dev`, and point an `A` (and `AAAA`) record for `pkg.nexus-lang.dev` at a Linux machine. Open ports 80 and 443.
2. On the machine: install `git` and Caddy; build the compiler with `cargo build --release`, there or on a machine like it (this needs Rust and a C linker), and copy `target/release/nexus` to `/usr/local/bin/nexus`.
3. `sudo useradd --system --home /var/lib/nexus-pkg --shell /usr/sbin/nologin nexus-pkg`
4. Copy `nexus-pkg.service` to `/etc/systemd/system/`, then `sudo systemctl enable --now nexus-pkg`.
5. Copy `Caddyfile` to `/etc/caddy/Caddyfile`, then `sudo systemctl reload caddy`. Caddy gets the certificate by itself.
6. Open `https://pkg.nexus-lang.dev/`, and from another machine: `NEXUS_PROXY=https://pkg.nexus-lang.dev nexus get <a package>`.

## What it keeps and what it refuses

- The cache is `/var/lib/nexus-pkg/pkg`. It only grows: a version that was fetched is kept, so that it is still there after its repository is gone. Watch the disk; nothing removes old versions.
- It fetches from `github.com`, `gitlab.com`, `codeberg.org`, and `bitbucket.org` (`--hosts`).
- A version of more than 20 MB or 2000 files is refused and not kept (`--max-mb`, `--max-files`). The limit is tested after the fetch, so the machine still downloads it, and again each time it is asked for; `NEXUS_GIT_SECONDS` stops each run of `git` that takes longer, and at most 9 parts of a path are tried as a repository.
- At most 30 fetches in a minute, and 6 for one client (`--fetches`, `--fetches-each`). A version in the cache is not a fetch; asking the repository which versions there are is one, at most once a minute for a package, so a new package asked for without a version counts as two. With `--behind-proxy` the client is the address that Caddy saw, the last one in the last `X-Forwarded-For`. The header is believed only from this machine (`127.0.0.1` or `::1`): a proxy on another host or in another container is counted as one client. An IPv6 client is counted by its /64.
- At most 64 requests at one time. A client has 10 seconds to send the head of its request and 120 seconds to take the answer.

## What is not there

- No record of sums that a client could compare its first fetch with. The first `nexus get` of a version trusts this server or the repository.
- No backup of the cache, no log of who asked for what, and no way to take a version down.
- The compiler does not use this server unless `NEXUS_PROXY` says so. Making it the default is a change to `fetch.rs`, to be made after the name is registered and the server has run for a while: a default that points at a name nobody owns hands every user to whoever registers it.

## nexus-lang.dev

The main site is not written yet. As static pages it can be served by GitHub Pages from this repository, with the name set in the repository's Pages settings.
