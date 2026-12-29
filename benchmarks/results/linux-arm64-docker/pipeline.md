# Many requests on the way at once

Measured on 2026-12-29: `examples/http/server.nx` and `benchmarks/http/load/pipeline.c` in one container, Linux arm64 in Docker on an Apple M4 Max with 16 processors, which the two share. `GET /hello?name=NEXUS`, through the router. Millions of requests answered in a second, higher is better: the median of 5 rounds of a second, in turn, and the lowest and highest.

| Connections | Requests at once on each | Before (`e7dee96`) | Now, every answer sent at once (the default) | Now, `BATCH=65536` |
|---:|---:|---:|---:|---:|
| 64 | 128 | 4.89 (4.77 to 4.90) | 5.23 (4.93 to 5.33) | 23.55 (22.58 to 23.97) |
| 64 | 32 | 4.42 (4.25 to 4.83) | 5.07 (4.65 to 5.20) | 16.91 (16.55 to 18.01) |
| 16 | 32 | 2.63 (2.42 to 2.68) | 2.75 (2.73 to 2.83) | 8.80 (8.71 to 8.84) |
| 64 | 1 | 1.29 (1.27 to 1.37) | 1.35 (1.27 to 1.42) | 1.38 (1.30 to 1.43) |

What limits each:

- **One request at a time**: the system, which receives and sends once for each request. A program in C that looks at nothing and sends an answer made beforehand did 1.59 million in the same place (one run).
- **Many at once**: the work of the server. The same program in C did 130 million with 64 connections and 128 requests (3 runs).

Browsers do not pipeline. The large numbers are for a proxy or a program that does, over the loopback of one machine and not over a network.

What made the difference: answers that are sent together (`http.Limits.batch`); the rest of what was read is no longer copied for every request; less searching, copying, and allocating for each; and the compiler hands the length of a text in the program to the runtime in place of counting it. The last alone took the first row from 17 to 23 million. On one processor it gained 5% only; why it gains so much more on all of them was not found.

Of the six programs of `benchmarks/run.py`, `alloc` takes 0.86 times as long with the changed compiler; the others are within what one run differs from the next (macOS, medians of 15 runs).
