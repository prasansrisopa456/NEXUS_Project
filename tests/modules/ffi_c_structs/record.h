#include <stdbool.h>
#include <stdint.h>

// A struct with the fields that NEXUS has no type for.
struct record {
    char kind;
    short level;
    float ratio;
    unsigned char bytes[4];
    union {
        int32_t whole;
        float part;
    } value;
    unsigned int flag : 1;
    unsigned int count : 7;
};

struct vec2 {
    double x, y;
};

void record_init(struct record *record);
double vec2_dot(struct vec2 a, struct vec2 b);

// Calls `turn` with a struct by value and returns the struct it gives.
typedef struct vec2 (*turner)(struct vec2 from, double by);
struct vec2 vec2_apply(turner turn, double x, double y, double by);
// Calls `measure` with two structs.
typedef double (*measurer)(struct vec2 a, struct vec2 b);
double vec2_measure(measurer measure);
