// The C side of `ffi.nx`.

#include <stdint.h>

struct summary {
    double least, most, mean;
};

// The least, the most and the mean of `count` numbers; `count` is not 0.
struct summary summarize(const double *values, int32_t count) {
    struct summary result = {values[0], values[0], 0};
    for (int32_t i = 0; i < count; i++) {
        if (values[i] < result.least) result.least = values[i];
        if (values[i] > result.most) result.most = values[i];
        result.mean += values[i] / count;
    }
    return result;
}

// Changes the ASCII letters of the `len` bytes at `text` to capitals.
void upper_case(char *text, int32_t len) {
    for (int32_t i = 0; i < len; i++) {
        if (text[i] >= 'a' && text[i] <= 'z') text[i] -= 'a' - 'A';
    }
}
