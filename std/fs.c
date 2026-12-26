// What std/fs.nx needs from the system. A result below zero is the
// error number of the system, negated.
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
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

int32_t nxfs_make_dir(const char *path) {
    return mkdir(path, 0755) < 0 ? -errno : 0;
}

int32_t nxfs_remove_dir(const char *path) {
    return rmdir(path) < 0 ? -errno : 0;
}

int32_t nxfs_rename(const char *from, const char *to) {
    return rename(from, to) < 0 ? -errno : 0;
}

// 0 if nothing is at `path`, 1 for a file, 2 for a directory, 3 for
// anything else. A link is followed.
int32_t nxfs_kind(const char *path) {
    struct stat found;
    if (stat(path, &found) < 0) return 0;
    return S_ISREG(found.st_mode) ? 1 : S_ISDIR(found.st_mode) ? 2 : 3;
}

// The size of the file at `path` in bytes, or the error number negated.
int64_t nxfs_size(const char *path) {
    struct stat found;
    if (stat(path, &found) < 0) return -errno;
    return (int64_t)found.st_size;
}

// The names in a directory, without `.` and `..`, each followed by a
// zero byte, written to `into` as far as `room` goes. Returns the
// number of bytes all the names need, so a caller that gave less room
// asks again with more; or the error number negated.
int32_t nxfs_names(const char *path, char *into, int32_t room) {
    DIR *dir = opendir(path);
    if (dir == NULL) return -errno;
    int64_t need = 0;
    struct dirent *entry;
    while ((entry = readdir(dir)) != NULL) {
        const char *name = entry->d_name;
        if (strcmp(name, ".") == 0 || strcmp(name, "..") == 0) continue;
        int64_t size = (int64_t)strlen(name) + 1;
        if (need + size <= room) memcpy(into + need, name, (size_t)size);
        need += size;
        if (need > INT32_MAX) {
            closedir(dir);
            return -ENAMETOOLONG;
        }
    }
    closedir(dir);
    return (int32_t)need;
}
