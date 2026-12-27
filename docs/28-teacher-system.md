# 28 — A teacher that tunes a learner

**Status:** a proposal, written 2026-12-27 at the request of the project owner, who asked for a way to tune an AI "like a teacher". Nothing in it is built in this repository. The code passes `nexus check`, and a version of it with a small world and learner ran; section 6 says what happened. It builds on the types and traits of `27-cognitive-standard.md`.

## 1. What a teacher does here

A teacher chooses what is studied next and how fast the learner changes. It does not write into what the learner knows. An examiner, apart from the teacher, asks questions the learner never studied, and what was lost is taken back.

A **subject teacher** is one teacher for one subject: a world that gives its lessons, its own exam, and its own passing mark.

## 2. Who may do what

| Part | Does | May not |
|---|---|---|
| Learner | studies steps, guesses, chooses actions | see exam seeds during study |
| Teacher | picks the lesson and the `Knobs` (rate, exploration), moves the level up | change what the learner knows; write or read the exam |
| Examiner | runs the exam on a `&` borrow of the learner | teach |
| Gate | compares the exams before and after a lesson, restores the saved learner | be skipped by the teacher |
| Gradebook | keeps one record for each lesson: lesson, knobs, reports, kept or not | be rewritten |

The gate is a function and not part of the teacher. A teacher that is wrong, or that is itself learned, cannot then accept a loss.

Seeds below zero belong to the exams, and a lesson with one stops the program. A second set of exams that the gate never sees is kept for the final result: a gate that is asked hundreds of times lets the learner fit its questions.

## 3. One lesson

1. The teacher picks a lesson.
2. The learner is saved.
3. It takes the exam.
4. It studies the lesson.
5. It takes the same exam.
6. If something was lost, it is restored.
7. The teacher hears the result.

```nexus
pub trait Teacher {
    fn next_lesson(self: &mut Self) -> Lesson
    fn knobs(self: &Self) -> Knobs
    fn heard(self: &mut Self, lesson: &Lesson, kept: bool, after: &List<Report>)
}

// The actions of an exam come from the seed, so that two learners are
// asked the same questions.
fn draw(state: &mut i64) -> i64 {
    state = (state *% 6364136223846793005) +% 1442695040888963407
    (state >> 33) & 1073741823
}

// The learner is a `&` borrow here: an exam cannot teach it.
fn examine<W: World, L: Learner>(world: &mut W, learner: &L, exam: &List<Lesson>) -> List<Report> {
    let mut reports: List<Report> = list_new()
    for lesson in &exam {
        let mut error = 0.0
        let mut baseline = 0.0
        let mut dice = lesson.seed
        world.reset(&lesson)
        for t in 0..100 {
            let seen = world.observe()
            let action = (draw(&mut dice) % world.actions() as i64) as i32
            let guess = learner.guess(&seen, action)
            let step = world.step(action)
            for i in 0..list_len(&step.next) {
                error += (step.next[i] - guess[i]) * (step.next[i] - guess[i])
                baseline += (step.next[i] - seen[i]) * (step.next[i] - seen[i])
            }
            if step.done { break }
        }
        // A second run of the same lesson, where the learner chooses.
        let mut reward = 0.0
        world.reset(&lesson)
        for t in 0..100 {
            let seen = world.observe()
            let step = world.step(learner.choose(&seen, world.actions(), draw(&mut dice)))
            reward += step.reward
            if step.done { break }
        }
        reports.list_push(Report { level: lesson.level, error: error, baseline: baseline, reward: reward })
    }
    reports
}

// Whether something was lost. A level that was passed may get 5% worse.
// The level being taught may move, but not blow up. `!(a <= b)` also
// catches an error that is not a number.
fn worse(before: &List<Report>, after: &List<Report>, level: i32) -> bool {
    for i in 0..list_len(before) {
        let room = if before[i].level < level { 1.05 } else { 10.0 }
        if before[i].level <= level && !(after[i].error <= before[i].error * room + 0.000001) {
            return true
        }
    }
    false
}

// One round: keep, teach, examine, and go back if something was lost.
pub fn lesson_round<W: World, L: Learner, T: Teacher>(world: &mut W, learner: &mut L, teacher: &mut T, exam: &List<Lesson>) -> bool {
    let lesson = teacher.next_lesson()
    // Seeds below zero belong to the exams: no lesson may use one.
    assert(lesson.seed >= 0)
    let kept = learner.save()
    let before = examine(world, learner, exam)
    learner.tune(&teacher.knobs())
    let mut dice = lesson.seed
    world.reset(&lesson)
    for t in 0..1000 {
        let seen = world.observe()
        let step = world.step(learner.choose(&seen, world.actions(), draw(&mut dice)))
        learner.learn(&step)
        if step.done { break }
    }
    let after = examine(world, learner, exam)
    let lost = worse(&before, &after, lesson.level)
    if lost { assert(learner.restore(&kept)) }
    teacher.heard(&lesson, !lost, &after)
    !lost
}
```

## 4. Choosing lessons

The first teacher is a ladder:

- levels from easy to hard;
- one lesson in five from an earlier level, so that it is not forgotten;
- the next level when the error of this one is under its passing mark, given as a share of the error of "nothing changes";
- after a refused lesson, a lower rate;
- after several refusals in a row, stop and report that the learner is stuck. Without this the rate falls towards nothing and the run looks busy while it learns nothing.

A second teacher to try, once the ladder works, picks the level where the error fell fastest lately. It is compared with the ladder on the number of lessons to the passing mark. Work to read before it is built: curriculum learning, prioritized level replay, and POET.

## 5. Subjects

| Subject | Lessons vary | The exam asks | Passes when it beats |
|---|---|---|---|
| Motion | speed, push, gravity | the next position and speed | "nothing changes" and the table |
| Collision | number, size, weight of objects | positions after a hit | the linear model |
| Cause and effect | which switch moves which door | the result of an action never tried in that place | a model that only counts what was seen together |
| Planning | where the goal is | the goal reached within a limit of steps | random actions |

Cause and effect needs the difference between watching and doing: the learner must choose the action itself in some lessons, or it can only learn what goes together.

## 6. What the probes showed

Both probes used one world, a block on a line that is pushed left, right, or not at all, with three levels of push strength, and a linear learner. They show that the parts fit in NEXUS and what a gate can do. They say nothing about harder worlds.

**First probe, an earlier shape of the interface, lessons with no end to the line.** The values grow and the learner's steps become too large for them (the cause is inferred).

| | Worst exam error after 30 rounds |
|---|---|
| No gate | 5.6 x 10^28 |
| Gate: refuse 5% worse on any level taught, halve the rate | 0.041 |

**Second probe, the interface above, lessons of 20 steps, 200 rounds.** Here study is stable. Error is given as a share of the error of "nothing changes"; smaller is better.

| Rule | Level 1 | Level 2 | Level 3 |
|---|---:|---:|---:|
| No gate, rate fixed | 0.13 | 0.19 | 0.22 |
| Passed levels held to 5%, the taught one to ten times (the code above); rate halved on refusal | 0.24 | 0.64 | 0.49 |
| Every taught level held to 5%; rate halved on refusal | 1.36 | 6.78 | 2.69 |

The gate is protection with a price. It saved the learner where study blew up. Where study was stable it did harm, mostly through the halved rate, and the strict form left the learner worse than guessing that nothing changes. No rule passed level 1 at a mark of 0.01. In this probe no level was ever passed, so the 5% rule for passed levels has not been exercised.

So the thresholds, and what the rate does after a refusal, are settings to measure for each subject, with "no gate" always run beside them.

## 7. If the learner is a language model

The roles stay: a teacher that picks the data, an exam the model never studied, a gate that compares and keeps the old version, a gradebook. The study step is different. It is fine-tuning by an outside tool or a provider, and `save` and `restore` mean choosing which version is in use. A language model can also be the teacher that writes lessons, as long as the exam is checked by code that it cannot change.

This is not part of the first version. The specification asks for intelligence that does not rest on a language model, and NEXUS has no way to train one.

## 8. What this does not solve

- The exam bounds everything. A skill it does not ask about can be lost without notice.
- The gate keeps what was learned. It does not make a learner able to learn more.
- Two exams a lesson cost more than the lesson in the probes. The exam after one lesson can serve as the exam before the next; the code above does not do that yet.
- The gradebook and the final exam set are described here and not written.
