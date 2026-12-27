// The engine of `scripts/fuzz.sh`. A target asks it for one input after
// another. Those that reach code no input reached before are kept and
// changed further, and the one that stops the program is written down.
//
// What is reached is counted by `clang` (`-fsanitize-coverage=
// trace-pc-guard`), and `AddressSanitizer` says when memory is misused,
// so the target and this file are built with both.

#include <dirent.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

// The functions that count coverage must not be counted themselves.
#define UNCOUNTED __attribute__((no_sanitize("coverage")))

#define MAP (1 << 17)
#define MOST_KEPT 20000
#define MOST_TOKENS 256
// The longest one input may take, in seconds.
#define HANG 10

void __sanitizer_set_death_callback(void (*callback)(void));

static uint8_t counters[MAP];
// For each place in the code, which of eight ranges of counts it has had.
static uint8_t seen[MAP];
static uint32_t places;

UNCOUNTED void __sanitizer_cov_trace_pc_guard_init(uint32_t *start, uint32_t *stop) {
    for (uint32_t *guard = start; guard < stop; guard++) {
        if (*guard == 0) {
            *guard = 1 + places++ % (MAP - 1);
        }
    }
}

UNCOUNTED void __sanitizer_cov_trace_pc_guard(uint32_t *guard) {
    uint8_t *counter = &counters[*guard];
    if (*counter != 255) {
        ++*counter;
    }
}

struct input {
    uint8_t *bytes;
    int length;
};

static struct input kept[MOST_KEPT];
static int kept_count;
static struct input tokens[MOST_TOKENS];
static int token_count;

static const char *target;
static uint8_t *current;
static int current_length;
static int room_of_target;
// A target holds an input, so that its end is a failure.
static volatile sig_atomic_t running;
static int replaying;
static int first_round;
static int mutated;
static long tried;
static long added;
static double started;
static double seconds = 60;
static uint64_t state;

static double now(void) {
    struct timespec time;
    clock_gettime(CLOCK_MONOTONIC, &time);
    return time.tv_sec + time.tv_nsec / 1e9;
}

static uint32_t below(uint32_t limit) {
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    return limit ? (uint32_t)((state >> 16) % limit) : 0;
}

static uint64_t hash(const uint8_t *bytes, int length) {
    uint64_t sum = 1469598103934665603ULL;
    for (int i = 0; i < length; i++) {
        sum = (sum ^ bytes[i]) * 1099511628211ULL;
    }
    return sum;
}

static void write_file(const char *path, const uint8_t *bytes, int length) {
    int file = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0644);
    if (file < 0) {
        return;
    }
    if (write(file, bytes, (size_t)length) != length) {
        perror(path);
    }
    close(file);
}

// The input that the target held when the program ended.
static void save_failure(void) {
    if (!running || replaying) {
        return;
    }
    running = 0;
    char path[512];
    snprintf(path, sizeof path, "target/fuzz/%s/failure-%016llx", target, (unsigned long long)hash(current, current_length));
    write_file(path, current, current_length);
    fprintf(stderr, "\n%s: FAILED after %ld inputs. The input is in %s\n", target, tried, path);
}

static void hung(int number) {
    (void)number;
    static const char message[] = "\nan input took too long\n";
    if (write(2, message, sizeof message - 1) < 0) {
        _exit(70);
    }
    save_failure();
    _exit(70);
}

static int read_input(const char *path, struct input *into, int most) {
    FILE *file = fopen(path, "rb");
    if (file == NULL) {
        return 0;
    }
    into->bytes = malloc((size_t)most);
    into->length = (int)fread(into->bytes, 1, (size_t)most, file);
    fclose(file);
    return 1;
}

static void load(const char *directory) {
    DIR *listing = opendir(directory);
    if (listing == NULL) {
        return;
    }
    struct dirent *entry;
    while ((entry = readdir(listing)) != NULL && kept_count < MOST_KEPT) {
        if (entry->d_name[0] == '.') {
            continue;
        }
        char path[1024];
        snprintf(path, sizeof path, "%s/%s", directory, entry->d_name);
        if (read_input(path, &kept[kept_count], room_of_target)) {
            kept_count++;
        }
    }
    closedir(listing);
}

static int digit(char c) {
    return c <= '9' ? c - '0' : (c | 32) - 'a' + 10;
}

// A token of the format on each line, with `\xNN` for a byte.
static void load_tokens(const char *path) {
    FILE *file = fopen(path, "r");
    if (file == NULL) {
        return;
    }
    char line[256];
    while (token_count < MOST_TOKENS && fgets(line, sizeof line, file) != NULL) {
        int length = 0;
        uint8_t *bytes = malloc(sizeof line);
        for (char *at = line; *at != 0 && *at != '\n'; at++) {
            if (at[0] == '\\' && at[1] == 'x' && at[2] != 0 && at[3] != 0) {
                bytes[length++] = (uint8_t)(digit(at[2]) * 16 + digit(at[3]));
                at += 3;
            } else {
                bytes[length++] = (uint8_t)*at;
            }
        }
        if (length > 0) {
            tokens[token_count].bytes = bytes;
            tokens[token_count].length = length;
            token_count++;
        } else {
            free(bytes);
        }
    }
    fclose(file);
}

static void start(int room) {
    target = getenv("NXFUZZ_TARGET");
    if (target == NULL) {
        fprintf(stderr, "NXFUZZ_TARGET is not set; run this with scripts/fuzz.sh\n");
        exit(2);
    }
    room_of_target = room;
    current = malloc((size_t)room);
    started = now();
    const char *text = getenv("NXFUZZ_SECONDS");
    if (text != NULL) {
        seconds = atof(text);
    }
    text = getenv("NXFUZZ_SEED");
    state = text != NULL ? strtoull(text, NULL, 10) : (uint64_t)time(NULL) * 2654435761u + (uint64_t)getpid();
    state |= 1;
    atexit(save_failure);
    __sanitizer_set_death_callback(save_failure);
    signal(SIGALRM, hung);

    const char *replay = getenv("NXFUZZ_REPLAY");
    if (replay != NULL) {
        replaying = 1;
        if (!read_input(replay, &kept[0], room)) {
            perror(replay);
            exit(2);
        }
        kept_count = 1;
        return;
    }
    char path[512];
    snprintf(path, sizeof path, "target/fuzz/%s/tokens", target);
    load_tokens(path);
    snprintf(path, sizeof path, "target/fuzz/%s/seeds", target);
    load(path);
    // Inputs that failed once, which every run begins with.
    snprintf(path, sizeof path, "fuzz/found/%s", target);
    load(path);
    snprintf(path, sizeof path, "target/fuzz/%s/kept", target);
    load(path);
    if (kept_count == 0) {
        kept[0].bytes = calloc(1, 1);
        kept[0].length = 0;
        kept_count = 1;
    }
}

// Whether the input that was run last reached something new.
static int reached_more(void) {
    int more = 0;
    for (uint32_t i = 1; i < MAP; i++) {
        uint8_t count = counters[i];
        if (count == 0) {
            continue;
        }
        uint8_t range = count < 4 ? (uint8_t)(1 << (count - 1)) : count < 8 ? 8 : count < 16 ? 16 : count < 32 ? 32 : count < 128 ? 64 : 128;
        if (!(seen[i] & range)) {
            seen[i] |= range;
            more = 1;
        }
    }
    return more;
}

static void keep(void) {
    if (kept_count >= MOST_KEPT) {
        return;
    }
    kept[kept_count].bytes = malloc((size_t)current_length + 1);
    memcpy(kept[kept_count].bytes, current, (size_t)current_length);
    kept[kept_count].length = current_length;
    kept_count++;
    added++;
    char path[512];
    snprintf(path, sizeof path, "target/fuzz/%s/kept/%016llx", target, (unsigned long long)hash(current, current_length));
    write_file(path, current, current_length);
}

// Puts `count` bytes at `at`, as many as there is room for.
static void insert(int at, const uint8_t *bytes, int count) {
    if (count > room_of_target - current_length) {
        count = room_of_target - current_length;
    }
    if (count <= 0) {
        return;
    }
    memmove(current + at + count, current + at, (size_t)(current_length - at));
    memcpy(current + at, bytes, (size_t)count);
    current_length += count;
}

static void change(void) {
    static const uint8_t bytes[] = {0, 1, 0x7f, 0x80, 0xfe, 0xff, ' ', '"', '\\', '{', '}', '[', ']', '.', ':', ';', ',', '=', '?', '%', '/', '\r', '\n', '0', '9', '-', 'e'};
    static const uint32_t numbers[] = {0, 1, 4, 5, 0x7f, 0x80, 0xff, 0x100, 0x7fff, 0x8000, 0xffff, 0x10000, 0xffffff, 0x7ffffff0, 0x7fffffff, 0x80000000, 0xfffffffb, 0xffffffff};
    uint8_t piece[64];
    int at = (int)below((uint32_t)current_length + 1);
    int some = 1 + (int)below(16);
    switch (below(10)) {
    case 0:
        if (current_length > 0) {
            current[below((uint32_t)current_length)] ^= (uint8_t)(1 << below(8));
        }
        break;
    case 1:
        if (current_length > 0) {
            current[below((uint32_t)current_length)] = (uint8_t)below(256);
        }
        break;
    case 2:
        if (current_length > 0) {
            current[below((uint32_t)current_length)] = bytes[below(sizeof bytes)];
        }
        break;
    case 3:
        for (int i = 0; i < some; i++) {
            piece[i] = below(2) ? (uint8_t)below(256) : bytes[below(sizeof bytes)];
        }
        insert(at, piece, some);
        break;
    case 4:
        if (some > current_length - at) {
            some = current_length - at;
        }
        memmove(current + at, current + at + some, (size_t)(current_length - at - some));
        current_length -= some;
        break;
    case 5: {
        // A part of the input again, at times many times over, which
        // finds a limit of depth or of count.
        int from = (int)below((uint32_t)current_length + 1);
        if (some > current_length - from) {
            some = current_length - from;
        }
        memcpy(piece, current + from, (size_t)some);
        int times = below(16) == 0 ? 64 + (int)below(2000) : 1;
        for (int i = 0; i < times; i++) {
            insert(at, piece, some);
        }
        break;
    }
    case 6: {
        // The end of another input in place of the end of this one.
        struct input *other = &kept[below((uint32_t)kept_count)];
        int from = (int)below((uint32_t)other->length + 1);
        current_length = at;
        insert(at, other->bytes + from, other->length - from);
        break;
    }
    case 7: {
        // A number where a length may be.
        uint32_t number = below(4) == 0 ? (uint32_t)(current_length - at) + below(5) - 2 : numbers[below(sizeof numbers / sizeof *numbers)];
        int width = 1 << below(3);
        int big = (int)below(2);
        if (width > current_length - at) {
            break;
        }
        for (int i = 0; i < width; i++) {
            current[at + i] = (uint8_t)(number >> (8 * (big ? width - 1 - i : i)));
        }
        break;
    }
    default:
        if (token_count > 0) {
            struct input *token = &tokens[below((uint32_t)token_count)];
            if (below(2) && token->length <= current_length - at) {
                memcpy(current + at, token->bytes, (size_t)token->length);
            } else {
                insert(at, token->bytes, token->length);
            }
        }
        break;
    }
}

// Writes the next input into `into`, of `room` bytes, and gives its
// length, or -1 when there is none.
int32_t nxfuzz_next(char *into, int32_t room) {
    int held = running;
    running = 0;
    alarm(0);
    if (target == NULL) {
        start(room);
    }
    if (held && !replaying) {
        if (reached_more() && mutated) {
            keep();
        }
    }
    if (first_round < kept_count && !mutated) {
        current_length = kept[first_round].length;
        memcpy(current, kept[first_round].bytes, (size_t)current_length);
        first_round++;
    } else if (!replaying && now() - started < seconds) {
        mutated = 1;
        // Of two chosen, the later: what was found last is tried more.
        uint32_t one = below((uint32_t)kept_count);
        uint32_t two = below((uint32_t)kept_count);
        struct input *from = &kept[one > two ? one : two];
        current_length = from->length;
        memcpy(current, from->bytes, (size_t)current_length);
        for (int i = 1 << below(4); i > 0; i--) {
            change();
        }
    } else {
        if (!replaying) {
            int reached = 0;
            for (uint32_t i = 1; i < MAP; i++) {
                reached += seen[i] != 0;
            }
            printf("%s: %ld inputs in %.0f s, %d places of %u reached, %ld inputs kept, no failure\n", target, tried, now() - started, reached, places, added);
            fflush(stdout);
        }
        return -1;
    }
    tried++;
    memcpy(into, current, (size_t)current_length);
    memset(counters, 0, sizeof counters);
    running = 1;
    alarm(HANG);
    return current_length;
}

int32_t nxfuzz_replaying(void) {
    return replaying;
}
