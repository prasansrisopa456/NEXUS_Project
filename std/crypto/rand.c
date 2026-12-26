// Random bytes from the operating system, for std/crypto/rand.nx.
#define _DEFAULT_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#if defined(__APPLE__)
#include <sys/random.h>
#endif

// Fills `count` bytes at `into`. `getentropy` gives at most 256 bytes
// in one call. A system that cannot give random bytes is one on which
// no key should be made, so the program stops.
void nxrand_fill(char *into, int32_t count) {
    int32_t done = 0;
    while (done < count) {
        int32_t part = count - done < 256 ? count - done : 256;
        if (getentropy(into + done, (size_t)part) != 0) {
            perror("nexus: the system gave no random bytes");
            abort();
        }
        done += part;
    }
}
