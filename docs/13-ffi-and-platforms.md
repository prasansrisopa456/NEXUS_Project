# 13 — FFI and Platform Abstraction

**Status:** section 2.1 says what of the FFI is built (the full account is `20-v0.1-scope.md`, section 10, stage 4); the rest is the proposal. Of section 4, `std` has clocks, threads, files, and sockets, and no memory mapping, dynamic libraries, signal handling, or GPU surfaces. The platforms are macOS Apple Silicon and Linux x86-64; Windows is not supported.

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

## 2.1 What the bootstrap compiler has (v0.3)

A first part of this is implemented; `docs/20-v0.1-scope.md` section 10, stage 4, has the details and the limits.

```nexus
extern "stdlib.h" fn getenv(name: str) -> Ptr                        // the C library, checked against its header
extern "z" "zlib.h" fn crc32(crc: i64, data: Ptr, len: i32) -> i64   // a library, linked with -lz
extern fn snprintf(out: Ptr, room: i64, format: str, ...) -> i32     // any number of further arguments
extern fn qsort(base: Ptr, count: i64, size: i64, order: Ptr)        // calls a function back

struct Summary { least: f64, most: f64, mean: f64 }
extern "ffi.c" fn summarize(values: Ptr, count: i32) -> Summary      // a C file; a struct by value

extern "limits.h" fn int_max() -> i32 = "INT_MAX"                    // a C expression, here a constant
extern "time.h" fn year(of: Ptr) -> i32 = "((struct tm *)of)->tm_year + 1900"  // a field of a C struct

fn checksum(text: &String) -> i64 {
    unsafe { crc32(0, string_ptr(text), string_len(text)) }
}

fn by_size(a: Ptr, b: Ptr) -> i32 {
    let x: f64 = unsafe { ptr_get(a) }
    let y: f64 = unsafe { ptr_get(b) }
    if x < y { 0 - 1 } else if x > y { 1 } else { 0 }
}

fn sort(values: &mut List<f64>) {
    unsafe { qsort(list_ptr(values), list_len(values) as i64, 8, fn_ptr(by_size)) }
}
```

From the list above: calling conventions and struct layout are left to the C compiler, which compiles a small function for each call that needs it, and the optimizer then puts that function inline; callbacks are functions of plain values, named with `fn_ptr`; an opaque handle is a `Ptr`, which NEXUS code can hold and compare, and read only in `unsafe`. Ownership transfer, error mapping, and thread-safety contracts are not expressed: the safe function that wraps a call is where they are kept by hand.

A function of the program that C code only carries, and does not call, goes through as an address: `fn_to_ptr(handler)` gives a `Ptr`, and `unsafe { ptr_to_fn(address) }` takes the function back where its type is written. A function with state goes the same way with `bound_into_ptr` and, in `unsafe`, `ptr_into_bound`; `std/task` hands a task to its thread like this. The HTTP server did so with its handler before it was built on `std/task`. A borrowed part of a string, `&text[a..b]`, has an address and a length for C code, from `string_ptr` and `string_len`, but no 0 byte after it, so `string_cstr` refuses it.

A string given to C with `string_ptr` or `string_cstr` is only read: the 0 byte after its text is kept there by whatever changes the string, so threads that share a borrow of one string can each give it to C.

One limit found by the standard library: a struct with a `Drop` cannot cross to C by value. A second one is gone: a C file that modules in two directories name (`"h.c"` and `"../h.c"`) is compiled once.

## 3. Safety boundary

Foreign pointers and callbacks are unsafe unless wrapped by a verified safe interface. Document lifetime, aliasing, thread affinity, and error behavior.

## 4. Platform layer

Abstract clocks, threads, files, sockets, memory mapping, dynamic libraries, signals, and GPU surface creation. Keep platform-specific behavior visible where it affects correctness or performance.

## 5. ABI policy

Do not freeze a public stable ABI prematurely. Initially use static linking or versioned runtime interfaces. Define ABI stability only after object layout, generics, exceptions/unwinding, and async task representation are mature.
