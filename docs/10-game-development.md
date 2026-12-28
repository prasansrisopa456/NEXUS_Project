# 10 — Game Development Architecture

> **Status: post-1.0 direction.** This document records intent so the core design does not block it. No work on it starts before the v0.3 exit criteria in `20-v0.1-scope.md` are met. Nothing in it is built: `std` has no `game` module and no graphics, audio, or input. The code in section 4 does not compile today, since NEXUS has no closures.

## 1. Can NEXUS make games?

Yes, if the language and ecosystem deliberately support game workloads. The language itself does not automatically provide a game engine. NEXUS needs a game runtime, graphics abstraction, asset pipeline, editor tooling, and platform integrations.

## 2. Target progression

1. 2D games and tools;
2. 3D rendering and simulation;
3. multiplayer client/server games;
4. full engine and editor ecosystem.

Do not make a complete AAA engine a prerequisite for NEXUS 1.0.

## 3. Game runtime modules

- `game.core`: application lifecycle;
- `game.loop`: fixed and variable timestep;
- `game.ecs`: entities, components, systems;
- `game.scene`: scene/world management;
- `game.render`: render graph and render passes;
- `game.gpu`: GPU resources and command submission;
- `game.shader`: shader build pipeline;
- `game.physics`: collision and simulation;
- `game.audio`: spatial audio and mixing;
- `game.input`: keyboard, pointer, touch, controller;
- `game.animation`: skeletal and state-machine animation;
- `game.asset`: import, cache, streaming, hot reload;
- `game.ui`: immediate/retained UI facilities;
- `game.network`: replication and transport;
- `game.debug`: frame capture and profiling.

## 4. Game loop

Use a fixed timestep for deterministic simulation where needed and a variable/render timestep for presentation. Rendering should interpolate between simulation states when appropriate.

```nexus
import game

fn main() -> Result<(), game.Error> {
    let app = game.App.new("Sample", game.Settings {
        window: [1600, 900],
        target_fps: 60,
    })?

    app.run(
        fixed_update: |world, step| world.simulate(step),
        render: |world, renderer, alpha| renderer.draw(world, alpha),
    )
}
```

This is an illustrative library API. The game runtime is a set of modules and adds no syntax to the language.

## 5. ECS design

ECS should be data-oriented and support cache-friendly storage, archetype or sparse-set strategies, system scheduling, and explicit access declarations.

Systems should declare read/write access to component types. The scheduler can parallelize systems only when dependencies prove accesses do not conflict.

## 6. Rendering

Provide a graphics abstraction over Vulkan, Direct3D 12, Metal, and possibly WebGPU. The abstraction must not erase important platform capabilities. Support:
- render graph;
- command buffers;
- resource barriers;
- shader compilation;
- materials and pipelines;
- texture and mesh streaming;
- GPU profiling;
- device-loss handling.

## 7. Physics and audio

Physics and audio can begin as integrations with mature libraries behind stable NEXUS APIs. Reimplementing these engines is not necessary for the first game prototype. Define deterministic simulation requirements and platform-specific audio behavior.

## 8. Multiplayer

Support client prediction, server authority, interpolation, state replication, lag compensation hooks, and versioned network messages. Do not promise cheat prevention from the language alone.

## 9. Editor and hot reload

A serious game workflow needs:
- scene hierarchy and inspector;
- asset browser/importer;
- material and animation tools;
- play-in-editor;
- hot reload for code and assets where safe;
- frame debugger and profiler;
- build/export pipeline.

Hot reload must define which changes can be applied safely. Structural type changes may require restarting a world or process.

## 10. Recommended first game milestone

Build a small 2D sample with input, sprites, audio, collision, asset loading, and packaging. Then build a 3D sample with camera, meshes, materials, lighting, and GPU profiling. Only after those should a full editor be scoped.
