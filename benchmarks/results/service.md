| Service | Connections kept open (requests/s) | Against Go | A new connection each (requests/s) | Against Go | Memory after (MB) | Executable (KB) |
|---|---:|---:|---:|---:|---:|---:|
| nexus | 131,822 | 1.50x | 31,691 | 1.09x | 8.8 | 572 |
| go | 87,618 | 1.00x | 29,174 | 1.00x | 29.2 | 13035 |

| Service | A row read (requests/s) | Against Go | A row added (requests/s) | Against Go |
|---|---:|---:|---:|---:|
| nexus | 128,094 | 1.97x | 27,858 | 1.08x |
| go | 64,864 | 1.00x | 25,801 | 1.00x |
