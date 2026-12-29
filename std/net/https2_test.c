// A client of TLS for `https2_test.nx` that can offer what the client of
// `std/crypto/tls` does not let a program choose.

#include <arpa/inet.h>
#include <openssl/ssl.h>
#include <stdint.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <unistd.h>

// The protocol that the server on this machine settles on with a client of
// TLS 1.2 that has the one cipher `cipher` and offers `h2` and `http/1.1`.
// Returns its length, 0 for none, and -1 if there was no handshake.
int32_t nxh2s_with_cipher(int32_t port, const char *cipher, char *into, int32_t room) {
    int32_t length = -1;
    struct sockaddr_in to = {.sin_family = AF_INET, .sin_port = htons((uint16_t)port)};
    to.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    struct timeval most = {.tv_sec = 5};
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    SSL_CTX *ctx = SSL_CTX_new(TLS_client_method());
    SSL *ssl = ctx == NULL ? NULL : SSL_new(ctx);
    static const unsigned char offered[] = "\x02h2\x08http/1.1";
    if (fd >= 0 && ssl != NULL
        && setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &most, sizeof most) == 0
        && connect(fd, (struct sockaddr *)&to, sizeof to) == 0
        && SSL_set_max_proto_version(ssl, TLS1_2_VERSION) == 1
        && SSL_set_cipher_list(ssl, cipher) == 1
        && SSL_set_alpn_protos(ssl, offered, sizeof offered - 1) == 0
        && SSL_set_fd(ssl, fd) == 1
        && SSL_connect(ssl) == 1) {
        const unsigned char *name = NULL;
        unsigned int count = 0;
        SSL_get0_alpn_selected(ssl, &name, &count);
        if ((int32_t)count <= room) {
            if (count > 0) memcpy(into, name, count);
            length = (int32_t)count;
        }
        SSL_shutdown(ssl);
    }
    SSL_free(ssl);
    SSL_CTX_free(ctx);
    if (fd >= 0) close(fd);
    return length;
}
