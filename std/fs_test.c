// For std/fs_test.nx only: lowers the number of files this process may
// have open, so that a file that is not closed shows after a few opens.
#include <stdint.h>
#include <sys/resource.h>

int32_t nxfs_test_limit(int32_t most) {
    struct rlimit limit;
    if (getrlimit(RLIMIT_NOFILE, &limit) != 0) {
        return -1;
    }
    limit.rlim_cur = (rlim_t)most;
    return setrlimit(RLIMIT_NOFILE, &limit) == 0 ? 0 : -1;
}
