# 12 — Toolchain and Ecosystem

**Status:** partly built. Sections 1 and 2 say what exists. Of section 3 there are only the documentation generator (`nexus doc`) and the test runner (`nexus test`); section 4 is not started; of section 5, a module that has not changed is not compiled again by `clang`, and there is no parallel compilation, cross-compilation, or build script. The as-built account of packages is `20-v0.1-scope.md`, "Packages".

## 1. CLI

What exists: `nexus build`, `run`, `test`, `check`, `emit-ir`, and `emit-llvm`, for one `.nx` file or for the package of the current directory, and `nexus new`, `get`, `list`, `doc`, and `serve` for packages (section 2). A build is optimized unless `--quick` is given to `build`, `run`, or `test`, so there is no `--release`; `--quick` builds in a fraction of the time, and the program it makes runs slower. The commands proposed at first, of which `fmt`, `lint`, `bench`, and `profile` do not exist and `package add` became `nexus get`:

```bash
nexus new app
nexus run
nexus build --release
nexus test
nexus fmt
nexus lint
nexus doc
nexus bench
nexus profile
nexus package add example/library
```

## 2. Package manager

What exists, as five steps (see `20-v0.1-scope.md`, "Packages"): a package is a directory with a file `nexus.mod`, which says the path of the package, its main file, and the packages it requires, each with a version or with the directory it is in. `import "path"` names a file of a package by the path of the package, as in Go. `nexus build`, `run`, `test`, and `check` without a file work on the package of the current directory, and `nexus new <name>` makes one. `nexus get <path>` fetches a package with `git` from the address that its path is, at a tag `v1.2.0`, into a cache on the machine, and `nexus.sum` keeps a SHA-256 of each version. `nexus get` and `nexus list` say which packages have `unsafe` blocks and C code. `nexus doc` writes what a package declares with `pub`, with its comments, as one page of Markdown. `nexus serve` is a site that shows that documentation for any package it is asked for, and a proxy that `nexus get` reads through `NEXUS_PROXY`; it keeps what it fetched.

One program has one version of a package: if two packages require different versions of a third, `nexus get` refuses and says which. What does not exist: a way to have both or to choose the higher one, sums checked at every build, signatures, an audit of dependencies, a public record of sums, and a `nexus serve` that anybody runs: the program is there, and no machine with a name has it.

The design is Go's and not a central registry: the path of a package is the address of its repository, a version is a tag of it, `nexus.mod` lists the versions, and `nexus.sum` keeps their sums. It needs no server; a proxy is something a team or the project may add.

Required properties:
- semantic versioning;
- lockfiles;
- checksums and package signatures;
- dependency audit;
- reproducible builds;
- offline cache;
- workspace/monorepo support;
- platform and feature selection;
- supply-chain provenance.

## 3. Developer tools

- Language Server Protocol implementation;
- formatter;
- linter and static analyzer;
- debugger integration;
- profiler and flamegraph export;
- documentation generator;
- test runner;
- benchmark harness;
- package registry;
- migration tool.

## 4. IDE support

Start with editor-neutral LSP and Debug Adapter Protocol support. Provide VS Code support first if resources are limited, but avoid hard-coding language semantics into one editor.

## 5. Build system

Support incremental builds, dependency graph caching, parallel compilation, cross-compilation, build scripts with sandboxing, and reproducible output.
