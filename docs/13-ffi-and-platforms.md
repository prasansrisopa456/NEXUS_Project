# 13 — FFI and Platform Abstraction

## 1. Why FFI matters

A new language cannot recreate every operating-system API, GPU driver, codec, database client, and game middleware. Interoperability is essential for adoption.

## 2. Initial FFI

Prioritize C ABI:
- calling conventions;
- struct layout;
- alignment and padding;
- ownership transfer;
- callbacks;
- error mapping;
- opaque handles;
- thread-safety contracts.

C++ interoperability can be layered through generated bindings or C-compatible wrappers. Do not promise unrestricted C++ ABI compatibility in the first release.

## 3. Safety boundary

Foreign pointers and callbacks are unsafe unless wrapped by a verified safe interface. Document lifetime, aliasing, thread affinity, and error behavior.

## 4. Platform layer

Abstract clocks, threads, files, sockets, memory mapping, dynamic libraries, signals, and GPU surface creation. Keep platform-specific behavior visible where it affects correctness or performance.

## 5. ABI policy

Do not freeze a public stable ABI prematurely. Initially use static linking or versioned runtime interfaces. Define ABI stability only after object layout, generics, exceptions/unwinding, and async task representation are mature.
