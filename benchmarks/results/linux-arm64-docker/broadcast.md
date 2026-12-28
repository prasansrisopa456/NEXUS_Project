```
date: 2026-12-27
system: Linux 7.0.14-linuxkit aarch64, in Docker
processors: 16, memory: 7,933 MB
Erlang/OTP 29 [erts-17.1.4] [source] [64-bit] [smp:16:16] [ds:16:16:10] [async-threads:1] [jit]
Elixir 1.20.5 (compiled with Erlang/OTP 29)
bandit: 1.16.0
```

| Server | To the last of 10,000 (ms) | To the first (ms) | A bystander's answer (ms) | Slowest bystander (ms) | Processor time of the server, a message (ms) | Of the client (ms) |
|---|---:|---:|---:|---:|---:|---:|
| nexus | 16.4 (16.1 to 17.1) | 0.2 (0.2 to 0.2) | 7.2 (5.9 to 8.5) | 16.9 | 88.3 | 76.8 |
| elixir | 16.9 (16.1 to 17.0) | 1.2 (0.8 to 2.1) | 5.6 (4.8 to 6.6) | 25.1 | 172.6 | 61.3 |

| Server | Memory with none (MB) | With 10,000 streams (MB) | A stream (KB) | After the messages (MB) | Threads with none | With the streams | After the messages |
|---|---:|---:|---:|---:|---:|---:|---:|
| nexus | 1.8 | 50.9 | 5.0 | 82.2 | 1 | 3 | 37 |
| elixir | 180.6 | 355.7 | 17.9 | 664.4 | 48 | 48 | 48 |

To the last stream NEXUS takes 0.97 times the time of Elixir.
