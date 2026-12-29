# 27 — A cognitive standard on NEXUS (NCI)

**Status:** a proposal, written 2026-12-27 at the request of the project owner. Nothing in it is built in this repository. The code blocks pass `nexus check`. The measurements come from small probe programs that are not kept in the repository. The starting point is the owner's specification "NEXUS Cognitive Intelligence, version 1.0", which is not in this repository either. `28-teacher-system.md` is the second half: what tunes a learner.

## 1. The question

Can the architecture of the specification become a standard that NEXUS programs use?

Yes, as a standard of **data shapes, traits, and tests**: what an observation is, what a world and a learner must offer, and what an implementation must pass. A program written against them can change its learner or its world without being rewritten.

A standard cannot promise the intelligence. The specification says itself that nothing shows that these parts together give general intelligence. What can be promised is that each part is measured against a simple alternative.

## 2. Where it lives

Proposed: a package `packages/nci` with its own version, not a part of `std`.

- `std` ships with the compiler and takes its version (`24-production-plan.md`, section 4).
- `11-standard-library.md` keeps fast-moving things in separate packages. These traits will change as the first experiments run.

Two general pieces that NCI needs do belong in `std`, because any program can use them:

| Module | Holds | Why it is needed |
|---|---|---|
| `std/math` | `sqrt`, `exp`, `log`, `pow`, `sin`, `cos` over the C library | there is no math module; each program declares `extern` and writes `unsafe` itself |
| `std/math/random` | a generator that gives the same numbers for the same seed | lessons and exams must repeat; `std/crypto/rand` cannot be seeded |

A trait of `nci` moves to `std` when two implementations that do not share code pass its tests, and it has not changed over two releases of the package.

## 3. From nine engines to a first version

The specification has nine engines and a directory for each. A directory with one implementation behind an interface nobody else uses is only a layer to read through. Proposed: three traits (`World`, `Learner`, `Teacher`), plain functions for the rest, and a new trait when a second implementation exists.

| Engine of the specification | First version | Built from | Left out |
|---|---|---|---|
| Perception | an observation is a list of numbers given by the world | — | images, sound, video, text |
| Knowledge | facts in an arena, linked by handles | arenas (`examples/graph.nx`) | a graph database |
| World model | `Learner.guess`: the next observation for an action | — | latent states |
| Reasoning | rules applied to the facts until nothing new follows | — | first-order logic, SAT and SMT, Bayesian inference |
| Memory | section 6 | `packages/sqlite` | a vector index |
| Planning | try actions on `guess`, keep the best sequence within a limit | — | MCTS, hierarchical plans |
| Learning | `Learner.learn`, and the teacher of document 28 | — | neural networks, meta-learning |
| Action | `World.step` | — | tools of the real system |
| Cognitive core | one loop in a function | — | a scheduler, a message bus |

## 4. The data shapes

Two shapes were considered.

| Shape | For | Against |
|---|---|---|
| Each engine is a trait, and they talk over a message bus | close to the drawing of the specification | every message is one enum that all engines must know; state is copied between them; traits have static dispatch only, so the bus cannot hold engines of unknown types |
| Data types, three traits, and plain functions that call them | each piece of state has one owner; the compiler checks who may change it | adding a part means changing a function |

Proposed: the second.

```nexus
pub struct Lesson { level: i32, seed: i64 }

pub struct Step { seen: List<f64>, action: i32, next: List<f64>, reward: f64, done: bool }

// What the teacher may change in the way a learner learns.
pub struct Knobs { rate: f64, explore: f64 }

// The result of one exam lesson.
pub struct Report { level: i32, error: f64, baseline: f64, reward: f64 }

pub trait World {
    fn reset(self: &mut Self, lesson: &Lesson)
    fn observe(self: &Self) -> List<f64>
    fn actions(self: &Self) -> i32
    fn step(self: &mut Self, action: i32) -> Step
}

pub trait Learner {
    fn guess(self: &Self, seen: &List<f64>, action: i32) -> List<f64>
    fn choose(self: &Self, seen: &List<f64>, actions: i32, draw: i64) -> i32
    fn learn(self: &mut Self, step: &Step)
    fn tune(self: &mut Self, knobs: &Knobs)
    fn save(self: &Self) -> String
    fn restore(self: &mut Self, saved: &String) -> bool
}
```

Three points of this shape are deliberate.

- `guess` and `choose` take `&Self`. An examiner that holds a `&` borrow of a learner cannot call `learn`: the compiler refuses it. This was tried. It does not stop a learner that changes itself through `unsafe`, a `Shared`, or a mutex.
- Chance is passed in (`draw`), so a run can be repeated.
- A learner saves and restores itself. `clone` is refused for a value that holds a struct with a `Drop`, which a learner with its weights in C memory would be.

## 5. What the language limits today

| Limit | What follows | Way through |
|---|---|---|
| The number types are `i32`, `i64`, `f64` | no `f32` tensors in NEXUS values | keep them in C memory, read with `ptr_read_f32` |
| Traits have static dispatch, no types of their own, no type parameters | the learner is chosen when the program is compiled; an observation is always `List<f64>` and an action an `i32` | an `enum` of learners; continuous actions wait |
| No closures, no loading of code | a lesson cannot carry a function | `bind`, or a number that the world reads |
| No struct filled from JSON by field names | `save` and `restore` are written by hand | write them per learner |
| No GPU (`09-gpu-and-simd.md`) | no training of large networks | call a library, or train outside and bring the weights |

On numbers, measured on an Apple M4 Max with Apple clang 21, five runs of each, multiplying two 1024 by 1024 matrices of `f64`:

| Program | Work in one run | Time of one run |
|---|---|---|
| A triple loop in NEXUS | one product | 0.13 to 0.14 s |
| The same loop in C, `clang -O2` | one product | 0.12 to 0.13 s |
| `cblas_dgemm` of Apple Accelerate, from C, about three cores | 200 products | 0.51 to 0.52 s, about 2.6 ms each |

NEXUS and C show no measurable difference: the ranges meet, both binaries use vector instructions on two numbers at once, and one core limits them. Accelerate is more than ten times faster per product. A NEXUS program calls it with `extern "framework:Accelerate"`, which was tried. So: write the logic in NEXUS, and give matrix work to a BLAS library. On Linux that would be OpenBLAS or another; it was not tried.

## 6. Memory

| Kind | Holds | Stored as |
|---|---|---|
| Working | the lesson or task at hand | ordinary values, gone at its end |
| Episodic | each `Step` that happened, in order | a table in SQLite, appended to |
| Semantic | facts and rules found, each with where it came from, when, and how sure | an arena while running, SQLite between runs |
| Procedural | sequences of actions that reached a goal | SQLite |

Two facts that disagree are both kept, each with its source. A rule is that sure as its share of right guesses on steps it has not been made from. Old episodes are removed by age, but not those kept for review by the teacher. These are choices to test, not findings.

## 7. Safety

In the first version a learner gets numbers and gives back an action number. Only the world acts, and the first worlds are simulations in the same process.

This is a property of the design and not a sandbox. NEXUS code can declare any C function and call it in `unsafe`. A learner from someone else is run in a process of its own with the limits of the operating system, which is not designed here. An action on a real system needs a list of what is allowed and a person's approval for what cannot be undone. The learner has no operation that changes its goal or its source.

## 8. Evaluation

Every claim is compared with these on the same exam lessons:

1. "nothing changes": the next observation is the last one;
2. a table of the steps already seen;
3. a linear model.

An implementation passes a world when it beats all three on seeds it never learned from, and on a level it was never taught. A language model as an agent can be added as a fourth comparison later.

## 9. Stages

Each ends with something that runs, and each is removed by deleting what it added.

| Stage | Builds | Passes when |
|---|---|---|
| N0 | `std/math`, `std/math/random` | values match the C library; one seed gives one sequence on macOS and Linux |
| N1 | `packages/nci`: the types and traits; a 2D world with motion, collision, gravity; the three comparisons | the same program and seed give the same reports twice |
| N2 | the teacher of document 28 | a learner that is made to blow up is returned to its last good state |
| N3 | memory in SQLite, facts and rules | a rule found in one run is used in the next |
| N4 | planning on `guess` | goals reached more often than by random actions, on unseen seeds |
| N5 | unseen worlds (the alpha test of the specification: three kinds of object in a place not seen) | the comparisons of section 8 are beaten without learning the exam by heart |

## 10. Order against the plan, and open questions

This work is not in `24-production-plan.md`. When this was written, M8 was part built. Today M8 to M10 are built, M11 has its first item and three of the four stages of its second, M6 its first three stages of five, and M7 and M12 are not started. Proposed: N0 to N2 next, which are small beside M11 and give the language a user that does numeric work.

1. Is the order above accepted, or does NCI come before or after the whole plan?
2. Is the first learner to stay small and written in NEXUS (proposed), or is a neural network trained outside needed from the start?
3. Is `packages/nci` here, or a repository of its own? Proposed: here until N2 passes.
4. The website publishes every document in `docs/`, this one included, at its next deploy. Is that wanted?
