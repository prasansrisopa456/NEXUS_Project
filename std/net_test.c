// What the tests of local sockets ask the system.
#include <stdint.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <unistd.h>

// Who may use the file at a path, as `chmod` has it, or -1.
int32_t nxnet_test_mode(const char *path) {
    struct stat there;
    return lstat(path, &there) == 0 ? (int32_t)(there.st_mode & 07777) : -1;
}

// Leaves a socket at a path that nobody listens on, as a program that was
// killed does.
int32_t nxnet_test_leave(const char *path) {
    struct sockaddr_un address = {.sun_family = AF_UNIX};
    if (strlen(path) >= sizeof address.sun_path) return -1;
    strcpy(address.sun_path, path);
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0) return -1;
    int32_t made = bind(fd, (struct sockaddr *)&address, sizeof address) == 0 && listen(fd, 1) == 0 ? 0 : -1;
    close(fd);
    return made;
}
