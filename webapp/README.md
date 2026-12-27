# The website, nexus-lang.co

A static site in English (`/`) and Thai (`/th/`), served by Cloudflare Workers as static files.

```sh
npm ci
cargo build --release --manifest-path ../Cargo.toml   # the pages are made with the compiler
npm run check                                         # build into dist/ and check it
npm run dev                                           # the same, then serve on http://localhost:8787
./deploy.sh                                           # build from origin/master, check, deploy
```

## What comes from where

| Pages | Source |
|---|---|
| Home, why, install, download, learn, how it works, commands, status | `src/pages/`, both languages side by side |
| The programs shown on them, and their output | `examples/`, run by `check.mjs` |
| Standard library | `../std/README.md`, and `nexus doc` of each file |
| Packages | `../packages/*/README.md`, and `nexus doc` |
| Design documents | `../docs/*.md`, in English, with a line in Thai each |
| Benchmarks | the tables of `../README.md` |
| Downloads | `FILES` and `RELEASE` in `src/pages/download.mjs`. `RELEASE` is `null` while nothing is released; set it at the first release |

A new document, a new module, or a new command of the compiler fails the build or the check until the site has a place for it. The text written in `src/pages/` is not checked against the code: read it again when the language changes.

## Secrets

`cloudflare-key.txt` holds the account and the API token. Git ignores it. Do not commit it.
