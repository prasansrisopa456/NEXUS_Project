#include <stdbool.h>
#include <stdint.h>

typedef bool (*visitor)(int32_t index, bool even, void *state);

int each(int count, visitor visit, void *state);
unsigned char low_byte(short value);
