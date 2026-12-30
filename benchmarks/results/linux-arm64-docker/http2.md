```
date: 2026-12-30
system: Linux 7.0.14-linuxkit aarch64, in Docker
processors: 16, memory: 7,933 MB
go version go1.27.5 linux/arm64
h2load nghttp2/1.64.0
OpenSSL 3.5.10 1 Dec 2026 (Library: OpenSSL 3.5.10 1 Dec 2026)
each number: the median of 5 runs of about 1 second
```

## The server, without TLS

| Connections × at once on each | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) | Most memory (MB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 × 1 | nexus | 57,428 | 53,856 to 59,843 | 1.58x | 9.14 | 0.03 | 0.21 | 2.42 |
| 1 × 1 | nexus, tasks | 58,197 | 55,164 to 59,642 | 1.60x | 9.07 | 0.02 | 0.55 | 2.54 |
| 1 × 1 | go | 36,328 | 34,803 to 37,845 | 1.00x | 22.4 | 0.07 | 1.77 | 22.5 |
| 16 × 1 | nexus | 292,442 | 281,660 to 303,765 | 3.97x | 17.3 | 0.17 | 0.75 | 3.47 |
| 16 × 1 | nexus, tasks | 327,272 | 290,896 to 363,562 | 4.44x | 18.2 | 0.15 | 0.96 | 4.29 |
| 16 × 1 | go | 73,718 | 69,796 to 74,046 | 1.00x | 53.4 | 1.73 | 3.22 | 25.9 |
| 256 × 1 | nexus | 704,076 | 684,943 to 716,582 | 2.26x | 13.1 | 0.86 | 4.96 | 19.5 |
| 256 × 1 | nexus, tasks | 633,379 | 550,394 to 641,986 | 2.03x | 15.3 | 1.23 | 4.38 | 25.0 |
| 256 × 1 | go | 311,859 | 308,110 to 317,261 | 1.00x | 26.7 | 4.83 | 11.3 | 47.9 |
| 1,000 × 1 | nexus | 653,325 | 650,116 to 661,398 | 1.62x | 14.1 | 2.06 | 18.9 | 65.5 |
| 1,000 × 1 | nexus, tasks | 656,233 | 631,105 to 691,125 | 1.62x | 14.2 | 4.50 | 8.79 | 103 |
| 1,000 × 1 | go | 403,998 | 400,048 to 406,768 | 1.00x | 24.7 | 11.3 | 32.6 | 96.7 |
| 16 × 32 | nexus | 1,538,624 | 1,449,568 to 1,602,432 | 5.89x | 3.30 | 0.52 | 0.97 | 7.59 |
| 16 × 32 | nexus, tasks | 1,669,120 | 1,436,096 to 1,677,600 | 6.39x | 3.23 | 0.46 | 1.62 | 9.65 |
| 16 × 32 | go | 261,032 | 247,618 to 267,814 | 1.00x | 30.3 | 9.97 | 21.4 | 36.9 |
| 256 × 32 | nexus | 1,718,368 | 1,521,440 to 1,764,224 | 3.34x | 3.46 | 4.22 | 7.66 | 60.1 |
| 256 × 32 | nexus, tasks | 1,820,864 | 1,573,696 to 1,843,104 | 3.54x | 3.57 | 4.06 | 11.0 | 45.3 |
| 256 × 32 | go | 515,053 | 500,487 to 519,345 | 1.00x | 22.5 | 209 | 603 | 139 |
| 16 × 1, 100 kB there and back | nexus | 112,800 | 105,982 to 116,124 | 15.30x | 56.4 | 0.44 | 3.23 | 8.32 |
| 16 × 1, 100 kB there and back | nexus, tasks | 111,198 | 107,565 to 116,392 | 15.08x | 62.9 | 0.38 | 2.86 | 9.23 |
| 16 × 1, 100 kB there and back | go | 7,372 | 7,215 to 7,433 | 1.00x | 347 | 5.95 | 10.1 | 37.0 |

## The server, over TLS 1.3

| Connections × at once on each | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) | Most memory (MB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 × 1 | nexus | 47,213 | 42,624 to 49,370 | 1.56x | 11.3 | 0.04 | 0.58 | 9.11 |
| 1 × 1 | nexus, tasks | 49,077 | 44,553 to 50,250 | 1.62x | 11.1 | 0.03 | 0.66 | 9.16 |
| 1 × 1 | go | 30,274 | 28,895 to 32,785 | 1.00x | 26.8 | 0.08 | 1.68 | 23.1 |
| 16 × 1 | nexus | 290,037 | 278,926 to 294,245 | 4.10x | 18.3 | 0.16 | 0.86 | 10.9 |
| 16 × 1 | nexus, tasks | 317,257 | 308,725 to 324,034 | 4.49x | 19.6 | 0.14 | 1.22 | 11.6 |
| 16 × 1 | go | 70,664 | 70,349 to 71,964 | 1.00x | 55.8 | 1.68 | 3.40 | 27.0 |
| 256 × 1 | nexus | 559,278 | 549,320 to 576,842 | 2.09x | 16.3 | 0.95 | 5.97 | 39.3 |
| 256 × 1 | nexus, tasks | 543,956 | 536,448 to 548,890 | 2.03x | 16.6 | 1.44 | 5.38 | 40.9 |
| 256 × 1 | go | 268,172 | 267,669 to 274,471 | 1.00x | 29.4 | 4.84 | 12.5 | 49.3 |
| 1,000 × 1 | nexus | 497,282 | 492,388 to 507,416 | 1.40x | 18.3 | 2.41 | 20.6 | 124 |
| 1,000 × 1 | nexus, tasks | 553,209 | 535,001 to 565,025 | 1.56x | 15.4 | 5.00 | 8.62 | 154 |
| 1,000 × 1 | go | 355,259 | 353,151 to 359,814 | 1.00x | 26.3 | 11.0 | 29.5 | 99.8 |
| 16 × 32 | nexus | 1,463,776 | 1,376,768 to 1,599,264 | 5.78x | 3.33 | 0.53 | 1.10 | 14.9 |
| 16 × 32 | nexus, tasks | 1,643,712 | 1,486,016 to 1,666,784 | 6.50x | 3.37 | 0.48 | 2.48 | 16.9 |
| 16 × 32 | go | 253,059 | 248,516 to 254,781 | 1.00x | 30.4 | 10.2 | 23.7 | 37.6 |
| 256 × 32 | nexus | 1,788,384 | 1,606,880 to 1,852,608 | 3.54x | 3.61 | 4.16 | 10.1 | 76.5 |
| 256 × 32 | nexus, tasks | 1,648,480 | 1,497,737 to 1,766,464 | 3.26x | 3.91 | 4.93 | 12.2 | 59.5 |
| 256 × 32 | go | 505,595 | 488,604 to 511,584 | 1.00x | 21.2 | 215 | 587 | 142 |
| 16 × 1, 100 kB there and back | nexus | 59,143 | 55,343 to 62,356 | 7.20x | 117 | 0.71 | 3.15 | 15.0 |
| 16 × 1, 100 kB there and back | nexus, tasks | 57,187 | 53,677 to 57,913 | 6.96x | 132 | 0.67 | 2.32 | 17.0 |
| 16 × 1, 100 kB there and back | go | 8,217 | 8,086 to 8,363 | 1.00x | 359 | 4.95 | 7.98 | 41.2 |

## The server on 4 processors, h2load on the other 12

| Connections × at once on each | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) | Most memory (MB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 × 1 | nexus | 55,417 | 53,338 to 58,357 | 1.49x | 9.19 | 0.04 | 0.63 | 2.43 |
| 1 × 1 | nexus, tasks | 57,044 | 54,211 to 58,837 | 1.53x | 9.47 | 0.03 | 0.61 | 2.54 |
| 1 × 1 | go | 37,195 | 36,155 to 38,275 | 1.00x | 22.1 | 0.05 | 1.51 | 21.1 |
| 16 × 1 | nexus | 347,707 | 340,257 to 350,078 | 2.53x | 11.5 | 0.12 | 0.55 | 3.48 |
| 16 × 1 | nexus, tasks | 254,560 | 241,582 to 256,127 | 1.85x | 15.1 | 0.16 | 0.73 | 3.75 |
| 16 × 1 | go | 137,303 | 136,055 to 138,893 | 1.00x | 26.9 | 0.51 | 3.66 | 21.4 |
| 256 × 1 | nexus | 325,783 | 321,208 to 330,024 | 2.11x | 12.3 | 2.15 | 9.79 | 20.2 |
| 256 × 1 | nexus, tasks | 283,576 | 273,249 to 292,981 | 1.84x | 13.6 | 2.16 | 3.12 | 25.5 |
| 256 × 1 | go | 154,246 | 151,906 to 154,875 | 1.00x | 25.6 | 4.26 | 8.02 | 37.8 |
| 1,000 × 1 | nexus | 323,886 | 317,385 to 326,316 | 2.09x | 12.4 | 5.10 | 1,460 | 46.2 |
| 1,000 × 1 | nexus, tasks | 273,873 | 271,046 to 280,652 | 1.77x | 14.0 | 5.55 | 6.78 | 74.2 |
| 1,000 × 1 | go | 154,860 | 153,899 to 157,104 | 1.00x | 25.1 | 11.3 | 21.3 | 81.3 |
| 16 × 32 | nexus | 1,608,224 | 1,598,112 to 1,627,872 | 8.25x | 2.46 | 0.56 | 1.20 | 7.53 |
| 16 × 32 | nexus, tasks | 1,388,032 | 1,359,488 to 1,393,952 | 7.12x | 2.77 | 0.77 | 1.12 | 6.48 |
| 16 × 32 | go | 194,997 | 193,877 to 200,549 | 1.00x | 19.9 | 6.99 | 14.3 | 31.5 |
| 256 × 32 | nexus | 1,497,056 | 1,491,357 to 1,517,216 | 6.21x | 2.67 | 11.4 | 508 | 53.3 |
| 256 × 32 | nexus, tasks | 1,579,840 | 1,540,096 to 1,595,360 | 6.55x | 2.47 | 5.88 | 8.71 | 29.6 |
| 256 × 32 | go | 241,040 | 240,185 to 246,610 | 1.00x | 16.4 | 102 | 186 | 101 |
| 16 × 1, 100 kB there and back | nexus | 96,348 | 96,061 to 96,724 | 8.72x | 41.4 | 0.33 | 0.80 | 8.32 |
| 16 × 1, 100 kB there and back | nexus, tasks | 77,856 | 77,218 to 79,580 | 7.05x | 50.7 | 0.47 | 0.92 | 6.43 |
| 16 × 1, 100 kB there and back | go | 11,051 | 10,990 to 11,348 | 1.00x | 199 | 5.24 | 9.33 | 27.3 |

## A gRPC server, asked by the gRPC library of Go

| What | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) | Most memory (MB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| a call, 1 at once on 1 | nexus | 26,363 | 18,901 to 26,932 | 0.92x | 31.1 | 0.11 | 1.29 | 2.82 |
| a call, 1 at once on 1 | nexus, tasks | 25,781 | 23,717 to 26,184 | 0.90x | 32.8 | 0.11 | 1.09 | 2.86 |
| a call, 1 at once on 1 | go | 28,543 | 28,215 to 29,652 | 1.00x | 21.2 | 0.08 | 1.57 | 20.8 |
| a call, 64 at once on 1 | nexus | 71,982 | 68,629 to 72,376 | 0.59x | 31.2 | 1.41 | 3.12 | 8.02 |
| a call, 64 at once on 1 | nexus, tasks | 134,687 | 127,236 to 137,471 | 1.11x | 12.5 | 0.83 | 2.85 | 6.38 |
| a call, 64 at once on 1 | go | 121,788 | 119,522 to 128,821 | 1.00x | 12.9 | 1.61 | 2.92 | 24.4 |
| a call, 512 at once on 8 | nexus | 80,964 | 79,886 to 82,648 | 0.27x | 54.5 | 12.4 | 17.8 | 24.9 |
| a call, 512 at once on 8 | nexus, tasks | 419,955 | 402,894 to 423,717 | 1.41x | 18.5 | 2.83 | 11.6 | 13.0 |
| a call, 512 at once on 8 | go | 298,649 | 293,742 to 313,846 | 1.00x | 19.3 | 6.33 | 14.4 | 34.1 |
| a message in an open call, 1 at once on 1 | nexus | 41,456 | 37,918 to 42,498 | 1.00x | 20.5 | 0.06 | 0.88 | 2.52 |
| a message in an open call, 1 at once on 1 | nexus, tasks | 40,691 | 40,324 to 41,823 | 0.98x | 20.6 | 0.06 | 0.71 | 2.61 |
| a message in an open call, 1 at once on 1 | go | 41,519 | 39,994 to 41,953 | 1.00x | 14.4 | 0.05 | 0.78 | 22.4 |
| a message in an open call, 64 at once on 1 | nexus | 162,377 | 161,917 to 163,560 | 0.27x | 12.6 | 0.64 | 7.09 | 4.53 |
| a message in an open call, 64 at once on 1 | nexus, tasks | 507,641 | 505,283 to 509,797 | 0.85x | 3.67 | 0.24 | 4.97 | 4.11 |
| a message in an open call, 64 at once on 1 | go | 593,746 | 578,823 to 598,033 | 1.00x | 2.08 | 0.34 | 4.66 | 24.8 |
| a message in an open call, 512 at once on 8 | nexus | 223,338 | 188,247 to 277,160 | 0.16x | 15.9 | 17.6 | 63.0 | 16.2 |
| a message in an open call, 512 at once on 8 | nexus, tasks | 644,674 | 631,711 to 651,290 | 0.46x | 3.65 | 4.15 | 15.2 | 9.38 |
| a message in an open call, 512 at once on 8 | go | 1,395,389 | 1,381,988 to 1,425,648 | 1.00x | 4.41 | 2.42 | 16.8 | 33.2 |

## The client, asking the servers of Go

| What | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) |
|---|---|---:|---:|---:|---:|---:|---:|
| GET, 1 at once on 1 | nexus | 22,369 | 22,089 to 22,743 | 0.86x | 25.7 | 0.12 | 1.38 |
| GET, 1 at once on 1 | nexus, tasks | 27,594 | 26,215 to 28,022 | 1.06x | 22.6 | 0.09 | 1.64 |
| GET, 1 at once on 1 | go | 26,150 | 25,529 to 26,819 | 1.00x | 20.9 | 0.12 | 2.21 |
| GET, 64 at once on 1 | nexus | 53,272 | 52,930 to 54,601 | 0.81x | 31.7 | 2.95 | 4.13 |
| GET, 64 at once on 1 | nexus, tasks | 64,090 | 64,004 to 64,898 | 0.97x | 14.3 | 3.08 | 4.87 |
| GET, 64 at once on 1 | go | 65,964 | 65,122 to 66,616 | 1.00x | 13.3 | 3.27 | 6.57 |
| GET, 512 at once on 8 | nexus | 165,284 | 163,658 to 169,321 | 0.80x | 34.6 | 7.58 | 19.6 |
| GET, 512 at once on 8 | nexus, tasks | 205,127 | 201,756 to 211,330 | 0.99x | 18.9 | 6.19 | 29.6 |
| GET, 512 at once on 8 | go | 207,279 | 204,552 to 211,151 | 1.00x | 17.5 | 6.47 | 22.6 |
| a gRPC call, 1 at once on 1 | nexus | 24,731 | 23,944 to 25,038 | 0.87x | 27.0 | 0.08 | 0.95 |
| a gRPC call, 1 at once on 1 | nexus, tasks | 22,090 | 21,648 to 23,096 | 0.77x | 32.6 | 0.08 | 1.33 |
| a gRPC call, 1 at once on 1 | go | 28,566 | 27,847 to 28,959 | 1.00x | 22.0 | 0.09 | 1.66 |
| a gRPC call, 64 at once on 1 | nexus | 57,030 | 55,622 to 57,363 | 0.48x | 36.0 | 2.10 | 3.24 |
| a gRPC call, 64 at once on 1 | nexus, tasks | 81,033 | 77,579 to 82,948 | 0.68x | 22.8 | 2.24 | 4.04 |
| a gRPC call, 64 at once on 1 | go | 119,066 | 117,949 to 121,120 | 1.00x | 7.61 | 1.58 | 4.19 |
| a gRPC call, 512 at once on 8 | nexus | 178,193 | 175,896 to 182,162 | 0.59x | 38.8 | 6.37 | 11.9 |
| a gRPC call, 512 at once on 8 | nexus, tasks | 205,051 | 204,090 to 207,859 | 0.68x | 25.2 | 6.58 | 18.8 |
| a gRPC call, 512 at once on 8 | go | 299,603 | 295,262 to 303,814 | 1.00x | 11.4 | 6.46 | 15.4 |
| a message in an open call, 1 at once on 1 | nexus | 44,733 | 43,605 to 45,369 | 1.09x | 16.0 | 0.04 | 0.39 |
| a message in an open call, 1 at once on 1 | nexus, tasks | 43,265 | 42,377 to 45,068 | 1.06x | 17.2 | 0.04 | 0.24 |
| a message in an open call, 1 at once on 1 | go | 40,965 | 38,472 to 41,851 | 1.00x | 14.7 | 0.05 | 0.89 |
| a message in an open call, 64 at once on 1 | nexus | 167,672 | 160,900 to 169,353 | 0.29x | 12.4 | 0.61 | 1.69 |
| a message in an open call, 64 at once on 1 | nexus, tasks | 544,760 | 523,390 to 564,033 | 0.95x | 3.35 | 0.39 | 2.23 |
| a message in an open call, 64 at once on 1 | go | 572,575 | 569,572 to 582,586 | 1.00x | 2.27 | 0.39 | 6.78 |
| a message in an open call, 512 at once on 8 | nexus | 794,696 | 757,310 to 809,060 | 0.58x | 11.0 | 2.76 | 7.78 |
| a message in an open call, 512 at once on 8 | nexus, tasks | 1,272,224 | 1,182,025 to 1,287,758 | 0.93x | 4.43 | 2.49 | 14.9 |
| a message in an open call, 512 at once on 8 | go | 1,369,372 | 1,332,217 to 1,374,290 | 1.00x | 4.03 | 2.47 | 17.1 |
