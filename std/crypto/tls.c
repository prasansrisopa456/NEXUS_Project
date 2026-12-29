// What std/crypto/tls.nx needs: OpenSSL, as a layer under a connection
// of `std/net` (`../net_layer.h`). The socket does not block, and every
// wait is the runtime's, so a wait here has an end and can be stopped
// as any other wait of a connection.
#define _DEFAULT_SOURCE
#define _DARWIN_C_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <poll.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>

#include <openssl/crypto.h>
#include <openssl/err.h>
#include <openssl/pem.h>
#include <openssl/ssl.h>
#include <openssl/x509v3.h>

#include "../net_layer.h"

int32_t nxrt_wait_fd(int32_t fd, int32_t events, int64_t wait);

// The name a certificate must be for; OpenSSL 4 has another word for it.
#if OPENSSL_VERSION_NUMBER >= 0x40000000L
#define set_expected_name SSL_set1_dnsname
#else
#define set_expected_name SSL_set1_host
#endif

// A failure can end the program while tasks are inside OpenSSL. What it
// holds for the whole program must then stay, or they would use it after
// it is gone; the system takes it back.
__attribute__((constructor)) static void keep_until_the_end(void) { OPENSSL_init_crypto(OPENSSL_INIT_NO_ATEXIT, NULL); }

// ---- errors ----

// What OpenSSL says went wrong, after `what`, as the reason of the
// error of this thread. The result is the code of that error.
static int32_t failed(const char *what) {
    unsigned long code = ERR_get_error();
    const char *why = code == 0 ? NULL : ERR_reason_error_string(code);
    char text[400];
    snprintf(text, sizeof text, "%s%s%s", what, why == NULL ? "" : ": ", why == NULL ? "" : why);
    nxnet_set_reason(text);
    ERR_clear_error();
    return -NX_LAYER_ERROR;
}

// ---- settings ----

// What a `Config` holds: the context of OpenSSL, which counts its
// users, and what its callbacks read, which goes when the context does.
struct extra {
    unsigned char *protocols;
    unsigned int length;
};

static int extra_index = -1;
static pthread_once_t extra_once = PTHREAD_ONCE_INIT;

static void extra_free(void *parent, void *given, CRYPTO_EX_DATA *data, int index, long argl, void *argp) {
    (void)parent, (void)data, (void)index, (void)argl, (void)argp;
    struct extra *extra = given;
    if (extra == NULL) return;
    free(extra->protocols);
    free(extra);
}

static void make_index(void) { extra_index = SSL_CTX_get_ex_new_index(0, NULL, NULL, NULL, extra_free); }

static SSL_CTX *context(const SSL_METHOD *method) {
    pthread_once(&extra_once, make_index);
    SSL_CTX *ctx = SSL_CTX_new(method);
    if (ctx == NULL) return NULL;
    struct extra *extra = calloc(1, sizeof *extra);
    if (extra == NULL || !SSL_CTX_set_ex_data(ctx, extra_index, extra)) {
        free(extra);
        SSL_CTX_free(ctx);
        return NULL;
    }
    SSL_CTX_set_min_proto_version(ctx, TLS1_2_VERSION);
    // No new handshake inside a connection of TLS 1.2.
    SSL_CTX_set_options(ctx, SSL_OP_NO_RENEGOTIATION | SSL_OP_NO_COMPRESSION);
    // A write may end after some records, and the rest is offered again
    // from wherever the bytes are by then.
    SSL_CTX_set_mode(ctx, SSL_MODE_ENABLE_PARTIAL_WRITE | SSL_MODE_ACCEPT_MOVING_WRITE_BUFFER);
    return ctx;
}

void *nxtls_client(void) {
    ERR_clear_error();
    SSL_CTX *ctx = context(TLS_client_method());
    if (ctx == NULL) return NULL;
    SSL_CTX_set_verify(ctx, SSL_VERIFY_PEER, NULL);
    // The roots the system trusts, where OpenSSL was told to find them.
    SSL_CTX_set_default_verify_paths(ctx);
    return ctx;
}

// The certificates of `pem`, one after the other: the first is returned
// through `first`, and each later one is given to `rest`.
static int32_t certificates(const char *pem, int32_t length, X509 **first, int (*rest)(void *, X509 *), void *into) {
    BIO *bio = BIO_new_mem_buf(pem, length);
    if (bio == NULL) return 0;
    int32_t count = 0;
    for (;;) {
        X509 *certificate = PEM_read_bio_X509(bio, NULL, NULL, "");
        if (certificate == NULL) break;
        if (count == 0 && first != NULL) {
            *first = certificate;
        } else if (!rest(into, certificate)) {
            X509_free(certificate);
            break;
        }
        count++;
    }
    BIO_free(bio);
    // The end of the text is an error to the reader, not to us.
    ERR_clear_error();
    return count;
}

static int add_root(void *ctx, X509 *certificate) {
    X509_STORE *store = SSL_CTX_get_cert_store(ctx);
    // The store has a share of its own; one that it refused is freed by
    // the caller.
    if (!X509_STORE_add_cert(store, certificate)) return 0;
    X509_free(certificate);
    return 1;
}

int32_t nxtls_add_root(void *ctx, const char *pem, int32_t length) {
    ERR_clear_error();
    return certificates(pem, length, NULL, add_root, ctx);
}

void nxtls_accept_any(void *ctx) { SSL_CTX_set_verify(ctx, SSL_VERIFY_NONE, NULL); }

static int add_chain(void *ctx, X509 *certificate) { return (int)SSL_CTX_add_extra_chain_cert(ctx, certificate); }

static int no_password(char *into, int room, int writing, void *nothing) {
    (void)into, (void)room, (void)writing, (void)nothing;
    return 0;
}

// The certificate this side shows, with the chain to its root, and the
// key of the certificate.
int32_t nxtls_certificate(void *ctx, const char *chain, int32_t chain_length, const char *key, int32_t key_length) {
    ERR_clear_error();
    X509 *first = NULL;
    certificates(chain, chain_length, &first, add_chain, ctx);
    if (first == NULL) return failed("the text holds no certificate");
    int used = SSL_CTX_use_certificate(ctx, first);
    X509_free(first);
    if (used != 1) return failed("the certificate cannot be used");
    BIO *bio = BIO_new_mem_buf(key, key_length);
    EVP_PKEY *private_key = bio == NULL ? NULL : PEM_read_bio_PrivateKey(bio, NULL, no_password, NULL);
    BIO_free(bio);
    if (private_key == NULL) return failed("the text holds no private key that can be read without a password");
    used = SSL_CTX_use_PrivateKey(ctx, private_key);
    EVP_PKEY_free(private_key);
    if (used != 1 || SSL_CTX_check_private_key(ctx) != 1) return failed("the key is not the key of the certificate");
    return 0;
}

// Whether HTTP/2 may be spoken with the cipher that the handshake has
// settled on. RFC 9113 (9.2.2 and appendix A) rules out, for TLS 1.2, those
// without a key made for the connection or without AEAD, and a client may
// end a connection that uses one. TLS 1.3 has no others.
static bool fit_for_h2(SSL *ssl) {
    const SSL_CIPHER *cipher = SSL_get_pending_cipher(ssl);
    if (SSL_version(ssl) != TLS1_2_VERSION || cipher == NULL) return true;
    int exchange = SSL_CIPHER_get_kx_nid(cipher);
    return SSL_CIPHER_is_aead(cipher) && (exchange == NID_kx_ecdhe || exchange == NID_kx_dhe);
}

// The first protocol of a server's list that the client offers too. `h2`
// is passed over with a cipher that it may not have: the client gets
// HTTP/1.1, if both have it. OpenSSL asks after it has settled the cipher.
static int choose(SSL *ssl, const unsigned char **out, unsigned char *out_length, const unsigned char *offered, unsigned int offered_length, void *given) {
    struct extra *extra = given;
    for (unsigned int i = 0; i < extra->length; i += extra->protocols[i] + 1u) {
        const unsigned char *ours = extra->protocols + i;
        if (ours[0] == 2 && memcmp(ours + 1, "h2", 2) == 0 && !fit_for_h2(ssl)) continue;
        for (unsigned int j = 0; j < offered_length; j += offered[j] + 1u) {
            // OpenSSL has checked that the names of the client fill its list.
            if (offered[j] != ours[0] || memcmp(offered + j + 1, ours + 1, ours[0]) != 0) continue;
            *out = offered + j + 1;
            *out_length = ours[0];
            return SSL_TLSEXT_ERR_OK;
        }
    }
    return SSL_TLSEXT_ERR_ALERT_FATAL;
}

// The names of the protocols of ALPN, separated by commas.
int32_t nxtls_protocols(void *ctx, const char *names, int32_t length) {
    struct extra *extra = SSL_CTX_get_ex_data(ctx, extra_index);
    unsigned char *wire = malloc((size_t)length + 1);
    if (wire == NULL) return -ENOMEM;
    unsigned int used = 0;
    int32_t start = 0;
    for (int32_t i = 0; i <= length; i++) {
        if (i < length && names[i] != ',') continue;
        int32_t size = i - start;
        if (size > 0 && size <= 255) {
            wire[used++] = (unsigned char)size;
            memcpy(wire + used, names + start, (size_t)size);
            used += (unsigned int)size;
        }
        start = i + 1;
    }
    free(extra->protocols);
    extra->protocols = wire;
    extra->length = used;
    // A client offers the list, and a server picks from it.
    SSL_CTX_set_alpn_protos(ctx, wire, used);
    SSL_CTX_set_alpn_select_cb(ctx, choose, extra);
    return 0;
}

void *nxtls_server(void) {
    ERR_clear_error();
    return context(TLS_server_method());
}

void nxtls_free(void *ctx) { SSL_CTX_free(ctx); }

// ---- a connection ----

struct tls {
    struct nx_layer layer;
    SSL *ssl;
    int32_t fd;
    // What the last step waited for.
    int32_t wants_write;
    // Set after an error that ends the connection for TLS: nothing more
    // may be sent then, not even the goodbye.
    bool broken;
};

static int64_t now_nanos(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

// The end of a wait of `wait` nanoseconds from now; -1 for no end.
static int64_t end_of(int64_t wait) {
    if (wait < 0) return -1;
    int64_t now = now_nanos();
    return wait > INT64_MAX - now ? INT64_MAX : now + wait;
}

// Waits for the socket as the last step of OpenSSL asked. Returns 0, or
// the error of the wait.
static int32_t wait_as_asked(struct tls *tls, int asked, int64_t end) {
    tls->wants_write = asked == SSL_ERROR_WANT_WRITE;
    int64_t left = -1;
    if (end >= 0) {
        left = end - now_nanos();
        if (left < 0) left = 0;
    }
    int32_t ready = nxrt_wait_fd(tls->fd, tls->wants_write ? POLLOUT : POLLIN, left);
    if (ready == 1) return -ETIMEDOUT;
    if (ready == 2) return -ECANCELED;
    if (ready < 0) return ready;
    // A wait of no time that finds the socket ready, again and again,
    // still has an end.
    if (end >= 0 && left == 0 && now_nanos() > end + 1000000) return -ETIMEDOUT;
    return 0;
}

// The error of a step that did not ask to wait.
static int32_t broke(struct tls *tls, int reason, const char *what) {
    int system = errno;
    tls->broken = true;
    if (reason == SSL_ERROR_SYSCALL && ERR_peek_error() == 0) {
        if (system != 0) return -system;
        nxnet_set_reason("the connection ended without the goodbye of TLS");
        return -NX_LAYER_ERROR;
    }
    long check = SSL_get_verify_result(tls->ssl);
    if (check != X509_V_OK && !SSL_is_server(tls->ssl) && SSL_get_verify_mode(tls->ssl) != SSL_VERIFY_NONE) {
        char text[300];
        snprintf(text, sizeof text, "the certificate of the server is not accepted: %s", X509_verify_cert_error_string(check));
        nxnet_set_reason(text);
        ERR_clear_error();
        return -NX_LAYER_ERROR;
    }
    return failed(what);
}

static int32_t tls_read(struct nx_layer *layer, char *into, int32_t room, int64_t wait) {
    struct tls *tls = (struct tls *)layer;
    int64_t end = end_of(wait);
    for (;;) {
        ERR_clear_error();
        nxrt_errno_set(0);
        int count = SSL_read(tls->ssl, into, room);
        if (count > 0) {
            tls->wants_write = 0;
            return count;
        }
        int reason = SSL_get_error(tls->ssl, count);
        if (reason == SSL_ERROR_ZERO_RETURN) return 0;
        if (reason != SSL_ERROR_WANT_READ && reason != SSL_ERROR_WANT_WRITE) return broke(tls, reason, "reading failed");
        int32_t waited = wait_as_asked(tls, reason, end);
        if (waited < 0) return waited;
    }
}

static int32_t tls_write(struct nx_layer *layer, const char *from, int32_t count, int64_t wait) {
    struct tls *tls = (struct tls *)layer;
    int64_t end = end_of(wait);
    int32_t done = 0;
    while (done < count) {
        ERR_clear_error();
        nxrt_errno_set(0);
        int wrote = SSL_write(tls->ssl, from + done, count - done);
        if (wrote > 0) {
            done += wrote;
            continue;
        }
        int reason = SSL_get_error(tls->ssl, wrote);
        if (reason != SSL_ERROR_WANT_READ && reason != SSL_ERROR_WANT_WRITE) return broke(tls, reason, "writing failed");
        int32_t waited = wait_as_asked(tls, reason, end);
        if (waited < 0) return waited;
    }
    tls->wants_write = 0;
    return done;
}

static int32_t tls_write_some(struct nx_layer *layer, const char *from, int32_t count, int64_t wait) {
    struct tls *tls = (struct tls *)layer;
    int64_t end = end_of(wait < 0 ? 0 : wait);
    if (count == 0) return 0;
    for (;;) {
        ERR_clear_error();
        nxrt_errno_set(0);
        int wrote = SSL_write(tls->ssl, from, count);
        if (wrote > 0) {
            tls->wants_write = 0;
            return wrote;
        }
        int reason = SSL_get_error(tls->ssl, wrote);
        if (reason != SSL_ERROR_WANT_READ && reason != SSL_ERROR_WANT_WRITE) return broke(tls, reason, "writing failed");
        if (wait <= 0 || now_nanos() >= end) {
            tls->wants_write = reason == SSL_ERROR_WANT_WRITE;
            return 0;
        }
        int32_t waited = wait_as_asked(tls, reason, end);
        if (waited == -ETIMEDOUT) return 0;
        if (waited < 0) return waited;
    }
}

static void tls_end_writing(struct nx_layer *layer) {
    struct tls *tls = (struct tls *)layer;
    ERR_clear_error();
    if (!tls->broken && SSL_is_init_finished(tls->ssl) && !(SSL_get_shutdown(tls->ssl) & SSL_SENT_SHUTDOWN)) {
        SSL_shutdown(tls->ssl);
    }
    ERR_clear_error();
}

static int32_t tls_pending(struct nx_layer *layer) { return SSL_pending(((struct tls *)layer)->ssl); }

static int32_t tls_settling(struct nx_layer *layer) { return !SSL_is_init_finished(((struct tls *)layer)->ssl); }

static int32_t tls_wants_write(struct nx_layer *layer) { return ((struct tls *)layer)->wants_write; }

static void tls_close(struct nx_layer *layer) {
    struct tls *tls = (struct tls *)layer;
    // The goodbye, if the socket takes it now.
    tls_end_writing(layer);
    SSL_free(tls->ssl);
    free(tls);
}

static const struct nx_layer_ops tls_ops = {tls_read, tls_write, tls_write_some, tls_end_writing, tls_pending, tls_settling, tls_wants_write, tls_close};

static int32_t layer_on(void *ctx, int32_t fd, struct tls **made) {
    ERR_clear_error();
    if (nxnet_layer(fd) != NULL) return -EISCONN;
    struct tls *tls = calloc(1, sizeof *tls);
    if (tls == NULL) return -ENOMEM;
    tls->layer.ops = &tls_ops;
    tls->fd = fd;
    tls->ssl = SSL_new(ctx);
    if (tls->ssl == NULL || SSL_set_fd(tls->ssl, fd) != 1) {
        SSL_free(tls->ssl);
        free(tls);
        return failed("TLS could not be started");
    }
    *made = tls;
    return 0;
}

// The server side of TLS on a connection. The handshake is done by the
// first reads and writes, so that a client that is slow about it is
// waited for as a client that is slow about its request.
int32_t nxtls_accept(void *ctx, int32_t fd) {
    struct tls *tls = NULL;
    int32_t code = layer_on(ctx, fd, &tls);
    if (code < 0) return code;
    SSL_set_accept_state(tls->ssl);
    code = nxnet_set_layer(fd, &tls->layer);
    if (code < 0) tls_close(&tls->layer);
    return code;
}

// The client side, with its handshake: the certificate must be one for
// `name`, a name or an address. The connection has no layer if this
// fails.
int32_t nxtls_connect(void *ctx, int32_t fd, const char *name, int64_t wait) {
    struct tls *tls = NULL;
    int32_t code = layer_on(ctx, fd, &tls);
    if (code < 0) return code;
    SSL_set_connect_state(tls->ssl);
    unsigned char address[16];
    bool numbers = inet_pton(AF_INET, name, address) == 1 || inet_pton(AF_INET6, name, address) == 1;
    bool named = name[0] != 0;
    if (named && numbers) {
        named = X509_VERIFY_PARAM_set1_ip_asc(SSL_get0_param(tls->ssl), name) == 1;
    } else if (named) {
        // The name the server is asked for, and the one its certificate
        // must be for.
        SSL_set_hostflags(tls->ssl, X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS);
        named = SSL_set_tlsext_host_name(tls->ssl, name) == 1 && set_expected_name(tls->ssl, name) == 1;
    }
    // Without a name there is nothing to hold the certificate against,
    // which is only right if none is checked.
    if (!named && SSL_get_verify_mode(tls->ssl) != SSL_VERIFY_NONE) {
        tls->broken = true;
        tls_close(&tls->layer);
        nxnet_set_reason("there is no name to check the certificate of the server against");
        return -NX_LAYER_ERROR;
    }
    int64_t end = end_of(wait);
    for (;;) {
        ERR_clear_error();
        nxrt_errno_set(0);
        int done = SSL_do_handshake(tls->ssl);
        if (done == 1) break;
        int reason = SSL_get_error(tls->ssl, done);
        if (reason == SSL_ERROR_WANT_READ || reason == SSL_ERROR_WANT_WRITE) {
            code = wait_as_asked(tls, reason, end);
        } else {
            code = broke(tls, reason, "the handshake failed");
        }
        if (code < 0) {
            tls->broken = true;
            tls_close(&tls->layer);
            return code;
        }
    }
    tls->wants_write = 0;
    code = nxnet_set_layer(fd, &tls->layer);
    if (code < 0) tls_close(&tls->layer);
    return code;
}

// The layer of a socket, if it is one of TLS.
static struct tls *tls_of(int32_t fd) {
    struct nx_layer *layer = nxnet_layer(fd);
    return layer != NULL && layer->ops == &tls_ops ? (struct tls *)layer : NULL;
}

static int32_t copied(const char *text, int32_t length, char *into, int32_t room) {
    if (length > room) length = room;
    if (length > 0) memcpy(into, text, (size_t)length);
    return length;
}

// The version of TLS of a connection, such as `TLSv1.3`, or nothing
// before the handshake is done.
int32_t nxtls_version(int32_t fd, char *into, int32_t room) {
    struct tls *tls = tls_of(fd);
    if (tls == NULL || !SSL_is_init_finished(tls->ssl)) return 0;
    const char *text = SSL_get_version(tls->ssl);
    return copied(text, (int32_t)strlen(text), into, room);
}

// The protocol that ALPN settled, or nothing.
int32_t nxtls_protocol(int32_t fd, char *into, int32_t room) {
    struct tls *tls = tls_of(fd);
    if (tls == NULL) return 0;
    const unsigned char *name = NULL;
    unsigned int length = 0;
    SSL_get0_alpn_selected(tls->ssl, &name, &length);
    return copied((const char *)name, (int32_t)length, into, room);
}
