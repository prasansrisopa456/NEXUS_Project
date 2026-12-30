| Service | Connections kept open (requests/s) | Against Go | A new connection each (requests/s) | Against Go | Memory after (MB) | Executable (KB) |
|---|---:|---:|---:|---:|---:|---:|
| nexus | 136,062 | 1.56x | 32,566 | 1.14x | 10.3 | 770 |
| go | 87,384 | 1.00x | 28,576 | 1.00x | 29.4 | 13035 |

| Service | A row read (requests/s) | Against Go | A row added (requests/s) | Against Go |
|---|---:|---:|---:|---:|
| nexus | 126,981 | 1.97x | 26,291 | 1.11x |
| go | 64,511 | 1.00x | 23,658 | 1.00x |
