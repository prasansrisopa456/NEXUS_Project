// What `inspect.nx` needs: the look that the runtime takes at the tasks,
// and what the system says of the process.
#define _DEFAULT_SOURCE
#define _DARWIN_C_SOURCE
#include <dirent.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/resource.h>
#include <unistd.h>
#ifdef __APPLE__
#include <mach/mach.h>
#endif

void *nxrt_look(int64_t most, int32_t (*peer)(int32_t fd, char *into, int32_t room));
void nxrt_look_free(void *look);
int64_t nxrt_look_number(void *look, int32_t which);
int64_t nxrt_look_task(void *look, int32_t at, int32_t which);
const char *nxrt_look_text(void *look, int32_t at, int32_t which);
void nxrt_task_crew(int64_t *into);
void nxrt_watch(int32_t by);
int32_t nxnet_peer(int32_t fd, char *into, int32_t room);

void *nxinspect_look(int32_t most) { return nxrt_look(most < 0 ? 0 : most, nxnet_peer); }
void nxinspect_free(void *look) { nxrt_look_free(look); }
int64_t nxinspect_number(void *look, int32_t which) { return nxrt_look_number(look, which); }
int64_t nxinspect_task(void *look, int32_t at, int32_t which) { return nxrt_look_task(look, at, which); }
const char *nxinspect_text(void *look, int32_t at, int32_t which) { return nxrt_look_text(look, at, which); }
void nxinspect_watch(int32_t by) { nxrt_watch(by); }

int64_t nxinspect_crew(int32_t which) {
    int64_t crew[4];
    nxrt_task_crew(crew);
    return crew[which];
}

int64_t nxinspect_pid(void) { return getpid(); }

// The bytes of memory that the process has now, or -1.
int64_t nxinspect_memory(void) {
#ifdef __APPLE__
    struct mach_task_basic_info info;
    mach_msg_type_number_t count = MACH_TASK_BASIC_INFO_COUNT;
    if (task_info(mach_task_self(), MACH_TASK_BASIC_INFO, (task_info_t)&info, &count) != KERN_SUCCESS) return -1;
    return (int64_t)info.resident_size;
#else
    FILE *file = fopen("/proc/self/statm", "re");
    if (file == NULL) return -1;
    long long all, resident;
    int read = fscanf(file, "%lld %lld", &all, &resident);
    fclose(file);
    return read == 2 ? (int64_t)resident * sysconf(_SC_PAGESIZE) : -1;
#endif
}

// The most that it ever had.
int64_t nxinspect_memory_most(void) {
    struct rusage used;
    if (getrusage(RUSAGE_SELF, &used) < 0) return -1;
#ifdef __APPLE__
    return (int64_t)used.ru_maxrss;
#else
    return (int64_t)used.ru_maxrss * 1024;
#endif
}

// The time of processors that it has used, in nanoseconds.
int64_t nxinspect_processor(void) {
    struct rusage used;
    if (getrusage(RUSAGE_SELF, &used) < 0) return -1;
    return ((int64_t)used.ru_utime.tv_sec + used.ru_stime.tv_sec) * 1000000000 + ((int64_t)used.ru_utime.tv_usec + used.ru_stime.tv_usec) * 1000;
}

// How many files and sockets it has open, or -1.
int64_t nxinspect_descriptors(void) {
    DIR *all = opendir("/dev/fd");
    if (all == NULL) return -1;
    int64_t count = 0;
    for (struct dirent *one; (one = readdir(all)) != NULL;) count += one->d_name[0] != '.';
    closedir(all);
    // Without the one that this has opened.
    return count - 1;
}

// How many it may have, or -1 for no limit.
int64_t nxinspect_descriptors_most(void) {
    struct rlimit limit;
    if (getrlimit(RLIMIT_NOFILE, &limit) < 0 || limit.rlim_cur == RLIM_INFINITY || limit.rlim_cur > INT64_MAX) return -1;
    return (int64_t)limit.rlim_cur;
}
