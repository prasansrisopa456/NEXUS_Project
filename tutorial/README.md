# The tutorial experiment

This directory holds the task of `docs/23-tutorial-for-go-developers.md` and what is needed to run it with a person. It tests the third kill criterion of `docs/00-positioning.md`: the rules cannot be explained to a Go developer in a short tutorial.

- `inventory.nx` — the task: six functions to fill in, four tests.
- `inventory_solution.nx` — one solution. Not for the participant before they have tried.

## Who

Two or three people who write Go at work and have not written Rust beyond a first look. Someone who knows Rust well already knows ownership, and their session says little. Nobody who has worked on this compiler.

## How

1. Give the participant the repository and `docs/23-tutorial-for-go-developers.md`, nothing else. Do not explain the language yourself: the question is whether the document does.
2. They read it. Note the time.
3. They do the task in `inventory.nx`, alone, with the tutorial open. Offer 60 minutes and let them stop earlier or go on if they want.
4. Do not help when they are stuck, unless the cause is the tool and not the language (the build fails, the editor has no highlighting). If you do answer a question about the language, write down the question: it is a gap in the tutorial.
5. Afterwards ask the questions below.

## What to write down for each participant

| | |
|---|---|
| Years of Go; other languages; any Rust | |
| Minutes to read the tutorial | |
| Step 1 passed after (minutes) | |
| Step 2 passed after | |
| Step 3 passed after | |
| Step 4 passed after | |
| Steps not finished in the time | |

For every stop of more than a minute:

| Step | What they tried to write | What the compiler said | Did the tutorial have the answer? Where? | How they got past it |
|---|---|---|---|---|
| | | | | |

Questions afterwards:

1. Which rule was hardest to keep in mind? Which message was hardest to act on?
2. Was there a moment when the compiler refused something you are sure was safe? What was it?
3. What did you want to write that the language does not have?
4. Would you write a small service this way? What would stop you?

## What the result means

The criterion is triggered if the participants cannot finish steps 1 to 3 with the tutorial alone, or if they finish only by trying things until the compiler accepts them without being able to say why. It is not triggered by being slow the first time, or by missing features (`..=`, a loop over a string): write those down separately.

Two or three people are not a study. The result is a list of the places where a Go developer stops, which is what the rules, the messages, and the tutorial need next. Put the notes in `docs/22-v0.3-evaluation.md`, section 5, in place of "There is no evidence", and change "Not tested" in the table at its start.
