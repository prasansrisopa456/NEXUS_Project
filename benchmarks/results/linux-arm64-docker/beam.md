```
date: 2026-12-27
system: Linux 7.0.14-linuxkit aarch64, in Docker
processors: 16, memory: 7,933 MB
Erlang/OTP 29 [erts-17.1.4] [source] [64-bit] [smp:16:16] [ds:16:16:10] [async-threads:1] [jit]
Elixir 1.20.5 (compiled with Erlang/OTP 29)
bandit: 1.16.0
go version go1.27.5 linux/arm64
```

| Server | Connections kept open (requests/s) | A new connection each (requests/s) | Memory after (MB) |
|---|---:|---:|---:|
| nexus | 158,179 (155,473 to 163,052) | 54,239 (53,265 to 54,869) | 2.0 |
| elixir | 130,838 (129,682 to 134,243) | 66,079 (64,393 to 66,609) | 177.9 |
| rust | 162,059 (160,653 to 164,639) | 31,327 (30,991 to 31,439) | 4.3 |
| go | 87,701 (87,254 to 88,340) | 58,445 (56,861 to 61,342) | 16.5 |

| Server | Memory with 10,000 idle connections (MB) | Threads | Requests/s beside them | Memory with none (MB) | Threads with none |
|---|---:|---:|---:|---:|---:|
| nexus | 49.1 | 1 | 158,333 (156,689 to 160,947) | 1.7 | 1 |
| elixir | 494.8 | 48 | 129,147 (124,038 to 129,303) | 196.3 | 48 |
| rust | 138.4 | 10,001 | 163,375 (162,190 to 163,520) | 1.8 | 1 |
| go | 209.0 | 19 | 100,481 (99,539 to 100,560) | 6.4 | 5 |
