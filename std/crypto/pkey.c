// What std/crypto/pkey.nx needs: the keys, signatures, and
// certificates of OpenSSL. A key is an `EVP_PKEY`, which several
// threads may sign and verify with at once.
//
// A function that writes bytes gets the room for them and returns how
// many it wrote, or -1 if it could not.
#include <stdbool.h>
#include <stdint.h>
#include <string.h>
#include <time.h>

#include <openssl/bn.h>
#include <openssl/core_names.h>
#include <openssl/ec.h>
#include <openssl/ecdsa.h>
#include <openssl/crypto.h>
#include <openssl/err.h>
#include <openssl/evp.h>
#include <openssl/param_build.h>
#include <openssl/pem.h>
#include <openssl/rsa.h>
#include <openssl/x509v3.h>

// The kinds of key, as `pkey.nx` numbers them.
enum { OTHER = 0, RSA_KEY = 1, P256_KEY = 2, ED25519_KEY = 3 };

// A failure can end the program while tasks are inside OpenSSL. What it
// holds for the whole program must then stay, or they would use it after
// it is gone; the system takes it back.
__attribute__((constructor)) static void keep_until_the_end(void) { OPENSSL_init_crypto(OPENSSL_INIT_NO_ATEXIT, NULL); }

int32_t nxpk_kind(void *key) {
    if (EVP_PKEY_is_a(key, "RSA")) return RSA_KEY;
    if (EVP_PKEY_is_a(key, "ED25519")) return ED25519_KEY;
    if (EVP_PKEY_is_a(key, "EC")) {
        char group[64];
        size_t length = 0;
        if (EVP_PKEY_get_utf8_string_param(key, OSSL_PKEY_PARAM_GROUP_NAME, group, sizeof group, &length) && strcmp(group, "prime256v1") == 0) return P256_KEY;
    }
    return OTHER;
}

int32_t nxpk_bits(void *key) { return EVP_PKEY_get_bits(key); }

void nxpk_free(void *key) { EVP_PKEY_free(key); }

static int no_password(char *into, int room, int writing, void *nothing) {
    (void)into, (void)room, (void)writing, (void)nothing;
    return 0;
}

// A public key from PEM: a `PUBLIC KEY`, or the key of a
// `CERTIFICATE`.
void *nxpk_public_from_pem(const char *pem, int32_t length) {
    ERR_clear_error();
    BIO *bio = BIO_new_mem_buf(pem, length);
    if (bio == NULL) return NULL;
    EVP_PKEY *key = PEM_read_bio_PUBKEY(bio, NULL, no_password, NULL);
    BIO_free(bio);
    if (key == NULL) {
        bio = BIO_new_mem_buf(pem, length);
        X509 *certificate = bio == NULL ? NULL : PEM_read_bio_X509(bio, NULL, no_password, NULL);
        BIO_free(bio);
        if (certificate != NULL) key = X509_get_pubkey(certificate);
        X509_free(certificate);
    }
    ERR_clear_error();
    return key;
}

void *nxpk_private_from_pem(const char *pem, int32_t length) {
    ERR_clear_error();
    BIO *bio = BIO_new_mem_buf(pem, length);
    if (bio == NULL) return NULL;
    EVP_PKEY *key = PEM_read_bio_PrivateKey(bio, NULL, no_password, NULL);
    BIO_free(bio);
    ERR_clear_error();
    return key;
}

static int32_t out_of(BIO *bio, char *into, int32_t room) {
    char *bytes = NULL;
    long length = BIO_get_mem_data(bio, &bytes);
    int32_t result = -1;
    if (length >= 0 && length <= room) {
        memcpy(into, bytes, (size_t)length);
        result = (int32_t)length;
    }
    BIO_free(bio);
    return result;
}

int32_t nxpk_public_pem(void *key, char *into, int32_t room) {
    BIO *bio = BIO_new(BIO_s_mem());
    if (bio == NULL || !PEM_write_bio_PUBKEY(bio, key)) {
        BIO_free(bio);
        return -1;
    }
    return out_of(bio, into, room);
}

// PKCS #8, without a password.
int32_t nxpk_private_pem(void *key, char *into, int32_t room) {
    BIO *bio = BIO_new(BIO_s_mem());
    if (bio == NULL || !PEM_write_bio_PKCS8PrivateKey(bio, key, NULL, NULL, 0, NULL, NULL)) {
        BIO_free(bio);
        return -1;
    }
    return out_of(bio, into, room);
}

void *nxpk_generate(int32_t kind, int32_t bits) {
    ERR_clear_error();
    if (kind == RSA_KEY) return EVP_PKEY_Q_keygen(NULL, NULL, "RSA", (size_t)bits);
    if (kind == P256_KEY) return EVP_PKEY_Q_keygen(NULL, NULL, "EC", "prime256v1");
    if (kind == ED25519_KEY) return EVP_PKEY_Q_keygen(NULL, NULL, "ED25519");
    return NULL;
}

static void *from_parameters(const char *algorithm, OSSL_PARAM_BLD *builder) {
    OSSL_PARAM *parameters = builder == NULL ? NULL : OSSL_PARAM_BLD_to_param(builder);
    EVP_PKEY_CTX *context = EVP_PKEY_CTX_new_from_name(NULL, algorithm, NULL);
    EVP_PKEY *key = NULL;
    if (parameters != NULL && context != NULL && EVP_PKEY_fromdata_init(context) > 0) {
        EVP_PKEY_fromdata(context, &key, EVP_PKEY_PUBLIC_KEY, parameters);
    }
    EVP_PKEY_CTX_free(context);
    OSSL_PARAM_free(parameters);
    ERR_clear_error();
    return key;
}

// An RSA public key from its modulus and exponent, big end first.
void *nxpk_rsa_public(const unsigned char *modulus, int32_t modulus_length, const unsigned char *exponent, int32_t exponent_length) {
    BIGNUM *n = BN_bin2bn(modulus, modulus_length, NULL);
    BIGNUM *e = BN_bin2bn(exponent, exponent_length, NULL);
    void *key = NULL;
    // An exponent of 1 would make the signature of a message the
    // message itself; an even one is not one of RSA.
    if (n != NULL && e != NULL && BN_is_odd(e) && !BN_is_one(e)) {
        OSSL_PARAM_BLD *builder = OSSL_PARAM_BLD_new();
        if (builder != NULL && OSSL_PARAM_BLD_push_BN(builder, OSSL_PKEY_PARAM_RSA_N, n) && OSSL_PARAM_BLD_push_BN(builder, OSSL_PKEY_PARAM_RSA_E, e)) {
            key = from_parameters("RSA", builder);
        }
        OSSL_PARAM_BLD_free(builder);
    }
    BN_free(n);
    BN_free(e);
    return key;
}

// A P-256 public key from the two coordinates of its point, 32 bytes
// each. A point that is not on the curve is refused.
void *nxpk_p256_public(const unsigned char *x, const unsigned char *y) {
    unsigned char point[65] = {4};
    memcpy(point + 1, x, 32);
    memcpy(point + 33, y, 32);
    void *key = NULL;
    OSSL_PARAM_BLD *builder = OSSL_PARAM_BLD_new();
    if (builder != NULL && OSSL_PARAM_BLD_push_utf8_string(builder, OSSL_PKEY_PARAM_GROUP_NAME, "prime256v1", 0) && OSSL_PARAM_BLD_push_octet_string(builder, OSSL_PKEY_PARAM_PUB_KEY, point, sizeof point)) {
        key = from_parameters("EC", builder);
    }
    OSSL_PARAM_BLD_free(builder);
    return key;
}

void *nxpk_ed25519_public(const unsigned char *bytes) {
    EVP_PKEY *key = EVP_PKEY_new_raw_public_key(EVP_PKEY_ED25519, NULL, bytes, 32);
    ERR_clear_error();
    return key;
}

void *nxpk_ed25519_private(const unsigned char *seed) {
    EVP_PKEY *key = EVP_PKEY_new_raw_private_key(EVP_PKEY_ED25519, NULL, seed, 32);
    ERR_clear_error();
    return key;
}

// A part of a public key: 0 the modulus, 1 the exponent, 2 and 3 the
// coordinates of a point, 4 the bytes of an Ed25519 key.
int32_t nxpk_part(void *key, int32_t which, char *into, int32_t room) {
    if (which == 4) {
        size_t length = (size_t)room;
        return EVP_PKEY_get_raw_public_key(key, (unsigned char *)into, &length) == 1 ? (int32_t)length : -1;
    }
    const char *name = which == 0 ? OSSL_PKEY_PARAM_RSA_N : which == 1 ? OSSL_PKEY_PARAM_RSA_E : which == 2 ? OSSL_PKEY_PARAM_EC_PUB_X : OSSL_PKEY_PARAM_EC_PUB_Y;
    BIGNUM *number = NULL;
    int32_t result = -1;
    if (EVP_PKEY_get_bn_param(key, name, &number)) {
        // A coordinate has its 32 bytes, zeros in front among them.
        int length = which >= 2 ? 32 : BN_num_bytes(number);
        if (length <= room && BN_bn2binpad(number, (unsigned char *)into, length) == length) result = length;
    }
    BN_free(number);
    ERR_clear_error();
    return result;
}

// Ed25519 signs the message itself; the others sign its SHA-256.
static const EVP_MD *digest_of(void *key) { return EVP_PKEY_is_a(key, "ED25519") ? NULL : EVP_sha256(); }

int32_t nxpk_sign(void *key, const unsigned char *message, int32_t length, unsigned char *into, int32_t room) {
    ERR_clear_error();
    EVP_MD_CTX *context = EVP_MD_CTX_new();
    size_t size = (size_t)room;
    int32_t result = -1;
    if (context != NULL && EVP_DigestSignInit(context, NULL, digest_of(key), NULL, key) == 1 && EVP_DigestSign(context, into, &size, message, (size_t)length) == 1) {
        result = (int32_t)size;
    }
    EVP_MD_CTX_free(context);
    ERR_clear_error();
    return result;
}

bool nxpk_verify(void *key, const unsigned char *message, int32_t length, const unsigned char *signature, int32_t signature_length) {
    ERR_clear_error();
    EVP_MD_CTX *context = EVP_MD_CTX_new();
    bool good = context != NULL && EVP_DigestVerifyInit(context, NULL, digest_of(key), NULL, key) == 1 &&
                EVP_DigestVerify(context, signature, (size_t)signature_length, message, (size_t)length) == 1;
    EVP_MD_CTX_free(context);
    ERR_clear_error();
    return good;
}

// An ECDSA signature of P-256 as OpenSSL writes it (DER) to the two
// numbers of 32 bytes that tokens use.
int32_t nxpk_to_fixed(const unsigned char *der, int32_t length, unsigned char *into) {
    const unsigned char *at = der;
    ECDSA_SIG *signature = d2i_ECDSA_SIG(NULL, &at, length);
    int32_t result = -1;
    if (signature != NULL && BN_bn2binpad(ECDSA_SIG_get0_r(signature), into, 32) == 32 && BN_bn2binpad(ECDSA_SIG_get0_s(signature), into + 32, 32) == 32) result = 64;
    ECDSA_SIG_free(signature);
    ERR_clear_error();
    return result;
}

int32_t nxpk_from_fixed(const unsigned char *fixed, unsigned char *into, int32_t room) {
    ECDSA_SIG *signature = ECDSA_SIG_new();
    BIGNUM *r = BN_bin2bn(fixed, 32, NULL);
    BIGNUM *s = BN_bin2bn(fixed + 32, 32, NULL);
    int32_t result = -1;
    if (signature != NULL && r != NULL && s != NULL && ECDSA_SIG_set0(signature, r, s)) {
        r = s = NULL;
        unsigned char *bytes = NULL;
        int length = i2d_ECDSA_SIG(signature, &bytes);
        if (length > 0 && length <= room) {
            memcpy(into, bytes, (size_t)length);
            result = length;
        }
        OPENSSL_free(bytes);
    }
    BN_free(r);
    BN_free(s);
    ECDSA_SIG_free(signature);
    ERR_clear_error();
    return result;
}

// ---- certificates ----

void *nxpk_certificate(const char *pem, int32_t length) {
    ERR_clear_error();
    BIO *bio = BIO_new_mem_buf(pem, length);
    if (bio == NULL) return NULL;
    X509 *certificate = PEM_read_bio_X509(bio, NULL, no_password, NULL);
    BIO_free(bio);
    ERR_clear_error();
    return certificate;
}

void nxpk_certificate_free(void *certificate) { X509_free(certificate); }

void *nxpk_certificate_key(void *certificate) { return X509_get_pubkey(certificate); }

// The subject (`which` 0) or the issuer (1) as one line, such as
// `CN=localhost,O=Example` (RFC 2253).
int32_t nxpk_certificate_name(void *certificate, int32_t which, char *into, int32_t room) {
    BIO *bio = BIO_new(BIO_s_mem());
    if (bio == NULL) return -1;
    const X509_NAME *name = which == 0 ? X509_get_subject_name(certificate) : X509_get_issuer_name(certificate);
    if (X509_NAME_print_ex(bio, name, 0, XN_FLAG_RFC2253) < 0) {
        BIO_free(bio);
        return -1;
    }
    return out_of(bio, into, room);
}

// The start (`which` 0) or the end (1) of the time a certificate is
// for, in seconds since 1970.
int64_t nxpk_certificate_time(void *certificate, int32_t which) {
    const ASN1_TIME *when = which == 0 ? X509_get0_notBefore(certificate) : X509_get0_notAfter(certificate);
    struct tm broken;
    if (ASN1_TIME_to_tm(when, &broken) != 1) return 0;
    // Counted here, as `timegm` is not everywhere: the days since 1970
    // of a date of the Gregorian calendar.
    int64_t year = broken.tm_year + 1900, month = broken.tm_mon + 1;
    if (month <= 2) year -= 1;
    int64_t era = (year >= 0 ? year : year - 399) / 400;
    int64_t of_era = year - era * 400;
    int64_t of_year = (153 * (month > 2 ? month - 3 : month + 9) + 2) / 5 + broken.tm_mday - 1;
    int64_t days = era * 146097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719468;
    return days * 86400 + broken.tm_hour * 3600 + broken.tm_min * 60 + broken.tm_sec;
}

// Whether a certificate is for a name or an address. OpenSSL 4.1 calls
// these two old; what it puts in their place is not in OpenSSL 3.
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
bool nxpk_certificate_for(void *certificate, const char *host) {
    bool good = X509_check_ip_asc(certificate, host, 0) == 1 || X509_check_host(certificate, host, 0, X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS, NULL) == 1;
    ERR_clear_error();
    return good;
}
#pragma GCC diagnostic pop
