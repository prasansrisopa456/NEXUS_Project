#include "record.h"

void record_init(struct record *record) {
    *record = (struct record){.kind = 'k', .level = -300, .ratio = 0.25f, .bytes = {1, 2, 3, 250}, .value = {.whole = 77}, .flag = 1, .count = 100};
}

double vec2_dot(struct vec2 a, struct vec2 b) { return a.x * b.x + a.y * b.y; }

struct vec2 vec2_apply(turner turn, double x, double y, double by) { return turn((struct vec2){x, y}, by); }

double vec2_measure(measurer measure) { return measure((struct vec2){1, 2}, (struct vec2){3, 4}); }
