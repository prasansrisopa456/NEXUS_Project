| Service | Connections kept open (requests/s) | Against Go | A new connection each (requests/s) | Against Go | Memory after (MB) | Executable (KB) |
|---|---:|---:|---:|---:|---:|---:|
| nexus | 131,994 | 1.49x | 30,250 | 0.99x | 7.7 | 339 |
| go | 88,795 | 1.00x | 30,606 | 1.00x | 28.7 | 13035 |

| Service | A row read (requests/s) | Against Go | A row added (requests/s) | Against Go |
|---|---:|---:|---:|---:|
| nexus | 126,736 | 1.98x | 26,195 | 1.05x |
| go | 64,153 | 1.00x | 24,937 | 1.00x |
