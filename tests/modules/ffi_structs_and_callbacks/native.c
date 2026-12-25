#include "native.h"

#include <math.h>

struct vec3 {
    double x, y, z;
};

struct tagged {
    int64_t first;
    bool flag;
    struct vec3 at;
};

struct vec3 vec_add(struct vec3 a, struct vec3 b) {
    return (struct vec3){a.x + b.x, a.y + b.y, a.z + b.z};
}

double vec_len(struct vec3 a) { return sqrt(a.x * a.x + a.y * a.y + a.z * a.z); }

struct tagged tagged_make(int64_t first, bool flag) {
    return (struct tagged){first, flag, {1, 2, 3}};
}

void tagged_fill(struct tagged *out) { *out = (struct tagged){-5, true, {9, 8, 7}}; }

int each(int count, visitor visit, void *state) {
    int kept = 0;
    for (int i = 0; i < count; i++) {
        kept += visit(i, i % 2 == 0, state);
    }
    return kept;
}

unsigned char low_byte(short value) { return (unsigned char)value; }
