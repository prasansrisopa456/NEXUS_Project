# 12 — Toolchain and Ecosystem

## 1. CLI

Proposed commands (v0.1 provides `build`, `run`, `test`, `check`, `emit-ir`, and `emit-llvm`, each taking one `.nx` file):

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

What exists, as the first two of five steps (see `20-v0.1-scope.md`, "Packages"): a package is a directory with a file `nexus.mod`, which says the path of the package, its main file, and the packages it requires, each with the directory it is in. `import "path"` names a file of a package by the path of the package, as in Go. `nexus build`, `run`, `test`, and `check` without a file work on the package of the current directory, and `nexus new <name>` makes one.

What does not exist: versions, fetching a package from where it is published, a lock file with checksums, a cache, and a place that shows the documentation of packages. A required package is a directory on the same machine.

Where it is meant to go is Go's design and not a central registry: the path of a package is the address of its repository, a version is a tag of it, `nexus.mod` lists the versions, and a second file keeps their checksums. That needs no server to start with.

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
