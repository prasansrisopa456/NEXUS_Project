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
