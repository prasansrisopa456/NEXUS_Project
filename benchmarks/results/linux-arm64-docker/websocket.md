```
date: 2026-12-28
system: Linux 7.0.14-linuxkit aarch64, in Docker
processors: 16, memory: 7,933 MB
Erlang/OTP 29 [erts-17.1.4] [source] [64-bit] [smp:16:16] [ds:16:16:10] [async-threads:1] [jit]
Elixir 1.20.5 (compiled with Erlang/OTP 29)
bandit: 1.16.0
```

## One room of 10,000

| Server | To the last of 10,000 (ms) | To the first (ms) | A bystander's answer (ms) | Slowest bystander (ms) | Processor time of the server, a message (ms) | Of the client (ms) |
|---|---:|---:|---:|---:|---:|---:|
| nexus | 14.6 (13.9 to 15.8) | 0.2 (0.2 to 0.2) | 6.3 (5.2 to 7.0) | 22.1 | 86.5 | 69.5 |
| elixir | 14.4 (13.9 to 14.8) | 0.7 (0.7 to 0.7) | 6.0 (5.0 to 7.1) | 14.9 | 168.3 | 55.8 |

| Server | Memory with none (MB) | With 10,000 streams (MB) | A stream (KB) | After the messages (MB) | Threads with none | With the streams | After the messages |
|---|---:|---:|---:|---:|---:|---:|---:|
| nexus | 1.9 | 98.1 | 9.8 | 129.1 | 1 | 1 | 24 |
| elixir | 189.3 | 431.1 | 24.8 | 686.2 | 48 | 48 | 48 |

To the last of the 10,000 NEXUS takes 1.02 times the time of Elixir.

## 100 rooms of 100, a message to one room

| Server | To the last of 100 (ms) | To the first (ms) | A bystander's answer (ms) | Slowest bystander (ms) | Processor time of the server, a message (ms) | Of the client (ms) |
|---|---:|---:|---:|---:|---:|---:|
| nexus | 4.0 (3.5 to 4.5) | 0.7 (0.6 to 0.8) | 1.8 (1.1 to 2.3) | 5.0 | 3.9 | 3.4 |
| elixir | 4.7 (3.5 to 6.1) | 3.5 (2.8 to 4.7) | 0.9 (0.7 to 1.1) | 7.4 | 26.5 | 2.7 |

| Server | Memory with none (MB) | With 10,000 streams (MB) | A stream (KB) | After the messages (MB) | Threads with none | With the streams | After the messages |
|---|---:|---:|---:|---:|---:|---:|---:|
| nexus | 1.9 | 69.2 | 6.9 | 69.2 | 1 | 2 | 3 |
| elixir | 181.2 | 285.7 | 10.3 | 284.7 | 48 | 48 | 48 |

To the last of the 100 NEXUS takes 0.85 times the time of Elixir.
