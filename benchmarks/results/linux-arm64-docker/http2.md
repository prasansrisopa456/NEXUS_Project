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
| 1 × 1 | nexus | 59,443 | 54,445 to 62,103 | 1.54x | 8.87 | 0.03 | 0.45 | 2.49 |
| 1 × 1 | nexus, tasks | 58,731 | 53,848 to 60,125 | 1.52x | 8.94 | 0.03 | 0.39 | 2.63 |
| 1 × 1 | go | 38,711 | 36,272 to 39,897 | 1.00x | 20.9 | 0.06 | 1.48 | 22.6 |
| 16 × 1 | nexus | 329,156 | 312,005 to 332,516 | 4.50x | 16.1 | 0.14 | 0.68 | 3.57 |
| 16 × 1 | nexus, tasks | 419,153 | 399,013 to 424,874 | 5.73x | 15.2 | 0.10 | 1.30 | 4.57 |
| 16 × 1 | go | 73,160 | 72,515 to 74,811 | 1.00x | 53.4 | 1.70 | 2.96 | 26.8 |
| 256 × 1 | nexus | 700,336 | 686,693 to 701,486 | 2.26x | 13.3 | 0.84 | 6.75 | 19.5 |
| 256 × 1 | nexus, tasks | 886,240 | 876,800 to 889,199 | 2.86x | 11.5 | 1.74 | 6.71 | 21.1 |
| 256 × 1 | go | 309,726 | 307,389 to 313,465 | 1.00x | 27.0 | 4.93 | 11.6 | 43.3 |
| 1,000 × 1 | nexus | 644,103 | 632,530 to 647,380 | 1.58x | 14.6 | 2.03 | 17.5 | 65.7 |
| 1,000 × 1 | nexus, tasks | 849,027 | 834,613 to 872,898 | 2.08x | 11.0 | 4.87 | 13.7 | 85.1 |
| 1,000 × 1 | go | 407,815 | 399,699 to 410,689 | 1.00x | 24.7 | 10.8 | 27.7 | 97.3 |
| 16 × 32 | nexus | 1,559,104 | 1,441,376 to 1,567,200 | 5.90x | 3.20 | 0.49 | 1.01 | 7.76 |
| 16 × 32 | nexus, tasks | 1,673,472 | 1,435,872 to 1,687,872 | 6.33x | 3.30 | 0.46 | 3.15 | 9.25 |
| 16 × 32 | go | 264,336 | 259,194 to 269,222 | 1.00x | 30.8 | 9.93 | 23.0 | 37.5 |
| 256 × 32 | nexus | 1,752,828 | 1,570,560 to 1,862,816 | 3.37x | 3.50 | 4.02 | 8.02 | 60.2 |
| 256 × 32 | nexus, tasks | 1,742,432 | 1,450,144 to 1,846,208 | 3.35x | 3.47 | 4.04 | 13.8 | 43.7 |
| 256 × 32 | go | 519,753 | 505,890 to 525,568 | 1.00x | 22.7 | 203 | 519 | 138 |
| 16 × 1, 100 kB there and back | nexus | 116,495 | 112,529 to 118,419 | 15.99x | 55.7 | 0.43 | 3.89 | 8.39 |
| 16 × 1, 100 kB there and back | nexus, tasks | 114,966 | 109,062 to 117,187 | 15.78x | 60.9 | 0.34 | 3.89 | 9.21 |
| 16 × 1, 100 kB there and back | go | 7,285 | 7,129 to 7,481 | 1.00x | 351 | 5.84 | 8.63 | 33.4 |

## The server, over TLS 1.3

| Connections × at once on each | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) | Most memory (MB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 × 1 | nexus | 46,824 | 46,368 to 48,314 | 1.48x | 11.7 | 0.03 | 0.21 | 9.18 |
| 1 × 1 | nexus, tasks | 46,699 | 45,937 to 47,204 | 1.47x | 11.7 | 0.03 | 0.43 | 9.24 |
| 1 × 1 | go | 31,736 | 29,686 to 32,099 | 1.00x | 25.0 | 0.07 | 1.54 | 21.3 |
| 16 × 1 | nexus | 267,539 | 249,366 to 287,443 | 3.85x | 19.8 | 0.17 | 0.94 | 11.0 |
| 16 × 1 | nexus, tasks | 323,922 | 291,628 to 344,642 | 4.66x | 19.1 | 0.14 | 0.88 | 11.7 |
| 16 × 1 | go | 69,574 | 66,908 to 73,144 | 1.00x | 57.3 | 1.70 | 3.39 | 27.2 |
| 256 × 1 | nexus | 550,027 | 531,574 to 570,026 | 2.16x | 16.7 | 1.09 | 5.79 | 40.2 |
| 256 × 1 | nexus, tasks | 711,283 | 685,982 to 714,771 | 2.79x | 14.1 | 2.00 | 7.38 | 37.6 |
| 256 × 1 | go | 254,754 | 249,814 to 270,574 | 1.00x | 30.7 | 4.87 | 10.8 | 45.5 |
| 1,000 × 1 | nexus | 463,512 | 444,800 to 474,787 | 1.37x | 19.5 | 2.96 | 28.1 | 128 |
| 1,000 × 1 | nexus, tasks | 626,065 | 598,535 to 646,093 | 1.84x | 14.8 | 5.75 | 16.2 | 131 |
| 1,000 × 1 | go | 339,427 | 328,093 to 347,852 | 1.00x | 26.9 | 12.4 | 33.3 | 95.3 |
| 16 × 32 | nexus | 1,441,888 | 1,391,168 to 1,537,088 | 5.74x | 3.44 | 0.57 | 3.13 | 15.2 |
| 16 × 32 | nexus, tasks | 1,575,168 | 1,436,288 to 1,675,616 | 6.27x | 3.47 | 0.51 | 3.31 | 16.2 |
| 16 × 32 | go | 251,361 | 241,843 to 254,993 | 1.00x | 30.5 | 10.2 | 23.1 | 35.9 |
| 256 × 32 | nexus | 1,793,504 | 1,577,856 to 1,876,416 | 3.60x | 3.71 | 4.37 | 10.2 | 76.9 |
| 256 × 32 | nexus, tasks | 1,772,608 | 1,495,712 to 1,830,848 | 3.55x | 3.67 | 4.50 | 15.7 | 56.1 |
| 256 × 32 | go | 498,641 | 482,913 to 507,651 | 1.00x | 21.3 | 215 | 613 | 146 |
| 16 × 1, 100 kB there and back | nexus | 58,824 | 57,908 to 60,114 | 7.13x | 117 | 0.73 | 4.10 | 15.2 |
| 16 × 1, 100 kB there and back | nexus, tasks | 58,800 | 56,293 to 58,998 | 7.12x | 130 | 0.61 | 4.08 | 17.0 |
| 16 × 1, 100 kB there and back | go | 8,253 | 8,104 to 8,428 | 1.00x | 362 | 4.85 | 7.76 | 39.5 |

## The server on 4 processors, h2load on the other 12

| Connections × at once on each | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) | Most memory (MB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 × 1 | nexus | 56,034 | 54,345 to 59,466 | 1.50x | 9.37 | 0.03 | 0.75 | 2.50 |
| 1 × 1 | nexus, tasks | 54,536 | 53,999 to 59,178 | 1.46x | 9.62 | 0.04 | 0.36 | 2.63 |
| 1 × 1 | go | 37,335 | 34,019 to 38,478 | 1.00x | 21.9 | 0.05 | 2.07 | 21.3 |
| 16 × 1 | nexus | 343,917 | 332,155 to 346,591 | 2.49x | 11.7 | 0.12 | 2.63 | 3.57 |
| 16 × 1 | nexus, tasks | 345,623 | 334,713 to 357,547 | 2.50x | 11.5 | 0.09 | 3.77 | 3.57 |
| 16 × 1 | go | 138,177 | 137,963 to 141,175 | 1.00x | 26.5 | 0.52 | 4.11 | 21.4 |
| 256 × 1 | nexus | 319,111 | 314,675 to 328,956 | 2.08x | 12.6 | 2.18 | 19.4 | 20.1 |
| 256 × 1 | nexus, tasks | 384,381 | 380,663 to 389,288 | 2.51x | 10.4 | 0.96 | 4.53 | 16.2 |
| 256 × 1 | go | 153,324 | 150,532 to 154,824 | 1.00x | 25.6 | 4.43 | 8.85 | 39.6 |
| 1,000 × 1 | nexus | 315,501 | 299,262 to 321,361 | 2.04x | 12.7 | 5.15 | 1,359 | 45.1 |
| 1,000 × 1 | nexus, tasks | 366,863 | 354,076 to 377,780 | 2.37x | 10.9 | 3.60 | 7.28 | 58.0 |
| 1,000 × 1 | go | 155,022 | 152,011 to 156,539 | 1.00x | 25.1 | 11.5 | 21.5 | 79.6 |
| 16 × 32 | nexus | 1,565,600 | 1,507,936 to 1,601,502 | 8.27x | 2.53 | 0.58 | 4.06 | 7.64 |
| 16 × 32 | nexus, tasks | 1,569,568 | 1,517,504 to 1,595,520 | 8.29x | 2.54 | 0.44 | 3.35 | 5.51 |
| 16 × 32 | go | 189,320 | 182,680 to 199,722 | 1.00x | 20.4 | 7.12 | 15.1 | 31.5 |
| 256 × 32 | nexus | 1,445,088 | 1,435,226 to 1,464,345 | 6.15x | 2.77 | 12.1 | 587 | 53.9 |
| 256 × 32 | nexus, tasks | 1,576,960 | 1,536,384 to 1,627,104 | 6.71x | 2.48 | 7.27 | 12.4 | 30.2 |
| 256 × 32 | go | 235,029 | 233,638 to 237,313 | 1.00x | 16.7 | 102 | 172 | 103 |
| 16 × 1, 100 kB there and back | nexus | 95,881 | 95,191 to 96,825 | 8.59x | 41.6 | 0.33 | 3.06 | 8.39 |
| 16 × 1, 100 kB there and back | nexus, tasks | 88,155 | 86,921 to 94,744 | 7.90x | 45.4 | 0.25 | 3.09 | 5.82 |
| 16 × 1, 100 kB there and back | go | 11,161 | 10,876 to 11,536 | 1.00x | 201 | 5.26 | 9.16 | 27.4 |

## A gRPC server, asked by the gRPC library of Go

| What | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) | Most memory (MB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| a call, 1 at once on 1 | nexus | 24,427 | 22,559 to 26,057 | 0.88x | 33.1 | 0.12 | 1.48 | 2.89 |
| a call, 1 at once on 1 | nexus, tasks | 25,316 | 25,079 to 26,578 | 0.91x | 35.3 | 0.08 | 1.24 | 2.86 |
| a call, 1 at once on 1 | go | 27,897 | 25,906 to 28,926 | 1.00x | 21.5 | 0.09 | 1.75 | 22.4 |
| a call, 64 at once on 1 | nexus | 72,017 | 68,933 to 72,518 | 0.57x | 31.4 | 1.45 | 2.86 | 7.56 |
| a call, 64 at once on 1 | nexus, tasks | 129,788 | 126,302 to 133,338 | 1.02x | 13.1 | 0.81 | 2.59 | 5.47 |
| a call, 64 at once on 1 | go | 126,699 | 119,137 to 129,843 | 1.00x | 12.3 | 1.49 | 3.07 | 24.2 |
| a call, 512 at once on 8 | nexus | 80,505 | 76,304 to 81,358 | 0.27x | 54.4 | 12.6 | 19.0 | 25.5 |
| a call, 512 at once on 8 | nexus, tasks | 421,565 | 416,700 to 427,668 | 1.40x | 18.1 | 2.57 | 12.2 | 12.5 |
| a call, 512 at once on 8 | go | 300,445 | 282,210 to 312,295 | 1.00x | 18.0 | 6.24 | 15.7 | 34.0 |
| a message in an open call, 1 at once on 1 | nexus | 39,284 | 35,482 to 39,832 | 1.03x | 21.6 | 0.08 | 1.23 | 2.59 |
| a message in an open call, 1 at once on 1 | nexus, tasks | 37,749 | 36,248 to 40,006 | 0.99x | 21.7 | 0.08 | 1.06 | 2.72 |
| a message in an open call, 1 at once on 1 | go | 38,073 | 36,969 to 40,498 | 1.00x | 15.8 | 0.06 | 0.99 | 21.0 |
| a message in an open call, 64 at once on 1 | nexus | 158,715 | 153,002 to 163,283 | 0.27x | 13.1 | 0.66 | 5.35 | 4.62 |
| a message in an open call, 64 at once on 1 | nexus, tasks | 526,361 | 513,235 to 550,722 | 0.91x | 1.46 | 0.25 | 4.44 | 4.01 |
| a message in an open call, 64 at once on 1 | go | 577,585 | 568,528 to 594,959 | 1.00x | 2.09 | 0.39 | 4.32 | 24.6 |
| a message in an open call, 512 at once on 8 | nexus | 212,758 | 193,952 to 221,045 | 0.16x | 15.5 | 19.7 | 63.8 | 16.5 |
| a message in an open call, 512 at once on 8 | nexus, tasks | 1,399,514 | 1,381,091 to 1,446,493 | 1.03x | 3.86 | 0.84 | 15.7 | 10.9 |
| a message in an open call, 512 at once on 8 | go | 1,359,544 | 1,347,075 to 1,390,737 | 1.00x | 4.27 | 2.42 | 16.1 | 32.0 |

## The client, asking the servers of Go

| What | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) |
|---|---|---:|---:|---:|---:|---:|---:|
| GET, 1 at once on 1 | nexus | 21,818 | 20,952 to 21,972 | 0.85x | 26.3 | 0.12 | 1.63 |
| GET, 1 at once on 1 | nexus, tasks | 32,156 | 31,295 to 33,214 | 1.25x | 15.5 | 0.07 | 1.53 |
| GET, 1 at once on 1 | go | 25,744 | 24,829 to 26,066 | 1.00x | 21.4 | 0.12 | 1.46 |
| GET, 64 at once on 1 | nexus | 53,786 | 53,048 to 54,066 | 0.82x | 32.2 | 2.89 | 3.61 |
| GET, 64 at once on 1 | nexus, tasks | 64,131 | 63,344 to 66,102 | 0.97x | 6.36 | 3.08 | 5.03 |
| GET, 64 at once on 1 | go | 65,784 | 65,277 to 66,545 | 1.00x | 13.8 | 3.19 | 4.88 |
| GET, 512 at once on 8 | nexus | 160,399 | 158,186 to 162,343 | 0.81x | 35.5 | 7.78 | 18.8 |
| GET, 512 at once on 8 | nexus, tasks | 200,701 | 198,878 to 201,934 | 1.02x | 15.7 | 6.53 | 38.6 |
| GET, 512 at once on 8 | go | 197,056 | 193,434 to 199,693 | 1.00x | 19.7 | 7.04 | 44.6 |
| a gRPC call, 1 at once on 1 | nexus | 23,250 | 22,522 to 24,121 | 0.82x | 28.5 | 0.10 | 1.09 |
| a gRPC call, 1 at once on 1 | nexus, tasks | 26,721 | 25,586 to 27,436 | 0.94x | 19.8 | 0.07 | 1.15 |
| a gRPC call, 1 at once on 1 | go | 28,459 | 26,632 to 28,631 | 1.00x | 22.3 | 0.09 | 1.49 |
| a gRPC call, 64 at once on 1 | nexus | 55,817 | 54,844 to 56,355 | 0.46x | 36.9 | 2.10 | 3.52 |
| a gRPC call, 64 at once on 1 | nexus, tasks | 99,638 | 96,085 to 101,361 | 0.82x | 6.52 | 2.19 | 4.45 |
| a gRPC call, 64 at once on 1 | go | 120,920 | 118,714 to 122,269 | 1.00x | 7.48 | 1.56 | 4.07 |
| a gRPC call, 512 at once on 8 | nexus | 177,027 | 170,909 to 178,364 | 0.61x | 40.1 | 6.47 | 11.8 |
| a gRPC call, 512 at once on 8 | nexus, tasks | 201,481 | 200,940 to 203,218 | 0.70x | 20.1 | 6.80 | 28.3 |
| a gRPC call, 512 at once on 8 | go | 288,174 | 284,142 to 291,719 | 1.00x | 13.1 | 6.60 | 31.3 |
| a message in an open call, 1 at once on 1 | nexus | 43,672 | 40,626 to 43,967 | 1.09x | 16.3 | 0.04 | 0.72 |
| a message in an open call, 1 at once on 1 | nexus, tasks | 43,809 | 42,505 to 44,322 | 1.10x | 14.1 | 0.04 | 0.78 |
| a message in an open call, 1 at once on 1 | go | 39,960 | 38,825 to 40,872 | 1.00x | 15.1 | 0.05 | 0.92 |
| a message in an open call, 64 at once on 1 | nexus | 168,004 | 167,797 to 170,269 | 0.29x | 12.6 | 0.60 | 3.28 |
| a message in an open call, 64 at once on 1 | nexus, tasks | 488,301 | 488,043 to 518,285 | 0.83x | 1.63 | 0.34 | 2.03 |
| a message in an open call, 64 at once on 1 | go | 588,572 | 580,142 to 593,868 | 1.00x | 2.22 | 0.41 | 6.13 |
| a message in an open call, 512 at once on 8 | nexus | 783,670 | 764,783 to 790,975 | 0.60x | 11.2 | 2.86 | 7.21 |
| a message in an open call, 512 at once on 8 | nexus, tasks | 1,194,569 | 1,131,776 to 1,225,447 | 0.92x | 4.18 | 2.44 | 19.5 |
| a message in an open call, 512 at once on 8 | go | 1,300,910 | 1,282,753 to 1,315,268 | 1.00x | 4.31 | 2.48 | 37.8 |
