| Service | Connections kept open (requests/s) | Against Go | A new connection each (requests/s) | Against Go | Memory after (MB) | Executable (KB) |
|---|---:|---:|---:|---:|---:|---:|
| nexus | 134,050 | 1.51x | 30,100 | 0.97x | 8.3 | 364 |
| go | 88,691 | 1.00x | 30,883 | 1.00x | 28.7 | 13035 |

| Service | A row read (requests/s) | Against Go | A row added (requests/s) | Against Go |
|---|---:|---:|---:|---:|
| nexus | 127,831 | 1.96x | 27,831 | 1.09x |
| go | 65,281 | 1.00x | 25,584 | 1.00x |
