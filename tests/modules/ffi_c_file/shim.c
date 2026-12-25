#include "shim.h"

#include <stdio.h>
#include <string.h>

int32_t shim_fill(char *out, int32_t room) {
    return (int32_t)snprintf(out, (size_t)room, "%s %d", "from C", SHIM_NUMBER);
}

bool shim_even(int64_t value) { return value % 2 == 0; }

bool shim_not(bool value) { return !value; }

double shim_half(double value) { return value / 2; }

int32_t shim_count(const char *text) { return (int32_t)strlen(text); }

void shim_hello(void) { puts("hello from C"); }
