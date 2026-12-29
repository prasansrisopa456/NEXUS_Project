// A call of C that blocks its thread in a way that nobody is told of.
#include <stdint.h>
#include <unistd.h>

void block_for(int32_t milliseconds) { usleep((useconds_t)milliseconds * 1000); }
