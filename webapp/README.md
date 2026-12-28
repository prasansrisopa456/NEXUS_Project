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
| Standard library | `../std/README.md`, and `nexus doc` of each file; Thai in `th/std/` and `th/api/std/` |
| Packages | `../packages/*/README.md`, and `nexus doc`; Thai in `th/packages/` and `th/api/packages/` |
| Design documents | `../docs/*.md`, and their Thai in `th/docs/` |
| Benchmarks | the tables of `../README.md` |
| Downloads | `FILES` and `RELEASE` in `src/pages/download.mjs`. `RELEASE` is `null` while nothing is released; set it at the first release |

A new document, a new module, or a new command of the compiler fails the build or the check until the site has a place for it. The text written in `src/pages/` is not checked against the code: read it again when the language changes.

## Thai

Every page has a Thai one. The Thai of a document, guide, or API is a file under `th/` with the path of its source, and `th/GLOSSARY.md` says how it is written. In it each block of code is a line `@@code@@`, which the build fills from the English. The check fails when a translation is missing, differs from its source in shape (headings, tables, links, numbers, names in code), or was made from an older text of the source:

```sh
node translate.mjs list                 # what is missing or changed
node translate.mjs skeleton <key>       # the English with the code taken out
node translate.mjs check <key>          # compare one translation
node translate.mjs stamp <key>          # after bringing it up to date
```

A change to `docs/`, `std/README.md`, a package's `README.md`, or a `///` comment therefore goes with a change to its Thai.

## Secrets

`cloudflare-key.txt` holds the account and the API token. Git ignores it. Do not commit it.
