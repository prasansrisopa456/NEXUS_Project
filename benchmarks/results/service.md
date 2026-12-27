| Service | Connections kept open (requests/s) | Against Go | A new connection each (requests/s) | Against Go | Memory after (MB) | Executable (KB) |
|---|---:|---:|---:|---:|---:|---:|
| nexus | 133,305 | 1.50x | 32,006 | 1.08x | 8.1 | 390 |
| go | 88,955 | 1.00x | 29,750 | 1.00x | 29.2 | 13035 |

| Service | A row read (requests/s) | Against Go | A row added (requests/s) | Against Go |
|---|---:|---:|---:|---:|
| nexus | 126,673 | 1.98x | 28,344 | 1.09x |
| go | 63,914 | 1.00x | 25,895 | 1.00x |
