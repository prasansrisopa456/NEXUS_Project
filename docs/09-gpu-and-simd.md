# 09 — GPU and SIMD Architecture

> **Status: post-1.0 direction.** This document records intent so the core design does not block it. No work on it starts before the v0.3 exit criteria in `20-v0.1-scope.md` are met. Nothing in it is built: there is no GPU support and there are no vector types; a program can call a C library for such work with `extern` (`27-cognitive-standard.md`, section 5).

## 1. Goals

Support high-throughput numeric and parallel workloads without making GPU-specific complexity part of the basic language syntax.

## 2. CPU SIMD

Provide portable vector types and operations with:
- target-feature detection;
- scalar fallback;
- alignment rules;
- safe load/store APIs;
- explicit unsafe intrinsics where needed;
- reproducible floating-point mode options.

## 3. GPU model

Separate host code from device kernels. GPU buffers, textures, command queues, and synchronization fences have resource lifetimes distinct from ordinary CPU objects.

Illustrative API:

```nexus
let device = gpu.default_device()?
let input = device.buffer(data)?
let output = device.buffer::<f32>(count)?

device.dispatch(kernel, groups: [128, 1, 1], bindings: {
    input: input,
    output: output,
})?
```

This is a conceptual API, not final syntax.

## 4. Backend strategy

Use a portable abstraction for common operations, with vendor/native backends where necessary. Evaluate Vulkan compute, Metal, Direct3D 12, and WebGPU according to target needs. CUDA-specific integration may be offered as an optional ecosystem package; do not make the language core NVIDIA-only.

## 5. Shader and kernel toolchain

Define:
- kernel language subset;
- host/device type compatibility;
- memory address spaces;
- workgroup and synchronization rules;
- shader compilation and caching;
- reflection and binding layouts;
- debug and profiling support.

## 6. AI integration

Tensor operations, inference runtimes, and model formats should initially be libraries and bindings. Native tensor compiler optimizations can be a later project after the GPU and SIMD abstractions are stable.
