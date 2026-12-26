// What std/fs.nx needs from the system. A result below zero is the
// error number of the system, negated.
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <unistd.h>

// `how`: 0 to read, 1 to write a new or emptied file, 2 to add to the
// end of a file.
int32_t nxfs_open(const char *path, int32_t how) {
    int flags = how == 0 ? O_RDONLY : how == 1 ? O_WRONLY | O_CREAT | O_TRUNC : O_WRONLY | O_CREAT | O_APPEND;
    int fd;
    do {
        fd = open(path, flags | O_CLOEXEC, 0644);
    } while (fd < 0 && errno == EINTR);
    return fd < 0 ? -errno : fd;
}

int32_t nxfs_read(int32_t fd, char *into, int32_t room) {
    ssize_t count;
    do {
        count = read(fd, into, (size_t)room);
    } while (count < 0 && errno == EINTR);
    return count < 0 ? -errno : (int32_t)count;
}

// Writes all `count` bytes, or fails.
int32_t nxfs_write(int32_t fd, const char *from, int32_t count) {
    int32_t done = 0;
    while (done < count) {
        ssize_t wrote = write(fd, from + done, (size_t)(count - done));
        if (wrote < 0) {
            if (errno == EINTR) {
                continue;
            }
            return -errno;
        }
        done += (int32_t)wrote;
    }
    return done;
}

int32_t nxfs_close(int32_t fd) {
    return close(fd) < 0 ? -errno : 0;
}

int32_t nxfs_remove(const char *path) {
    return unlink(path) < 0 ? -errno : 0;
}
