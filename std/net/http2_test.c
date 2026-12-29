// For std/net/http2_test.nx only: reads the header fields of an answer,
// and ends a test that hangs.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#ifdef __APPLE__
#include <malloc/malloc.h>
#else
#include <malloc.h>
#endif
#include <pthread.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>

#include <nghttp2/nghttp2.h>

void *nxh2t_inflater(void) {
    nghttp2_hd_inflater *inflater = NULL;
    return nghttp2_hd_inflate_new(&inflater) == 0 ? inflater : NULL;
}

void nxh2t_free(void *inflater) { nghttp2_hd_inflate_del(inflater); }

// Writes `name: value` and an end of line for each field of a whole
// header block. The length, or -1 if it is not one.
int32_t nxh2t_inflate(void *inflater, const uint8_t *from, int32_t count, char *into, int32_t room) {
    int32_t length = 0;
    for (;;) {
        nghttp2_nv field;
        int flags = 0;
        ssize_t took = nghttp2_hd_inflate_hd2(inflater, &field, &flags, from, (size_t)count, 1);
        if (took < 0) return -1;
        from += took;
        count -= (int32_t)took;
        if (flags & NGHTTP2_HD_INFLATE_EMIT) {
            if (length + (int32_t)(field.namelen + field.valuelen) + 3 > room) return -1;
            memcpy(into + length, field.name, field.namelen);
            length += (int32_t)field.namelen;
            into[length++] = ':';
            into[length++] = ' ';
            memcpy(into + length, field.value, field.valuelen);
            length += (int32_t)field.valuelen;
            into[length++] = '\n';
        }
        if (flags & NGHTTP2_HD_INFLATE_FINAL) {
            nghttp2_hd_inflate_end_headers(inflater);
            return length;
        }
        if (took == 0 && (flags & NGHTTP2_HD_INFLATE_EMIT) == 0) return -1;
    }
}

// The system ends the program after this many seconds; 0 takes it back.
void nxh2t_end_after(int32_t seconds) { alarm((unsigned)seconds); }

// ---- memory, and threads that are not to be had ----

#if defined(__has_feature)
#if __has_feature(address_sanitizer) || __has_feature(thread_sanitizer)
#define SANITIZED
#endif
#endif

// The bytes that the program holds now.
#ifdef SANITIZED
size_t __sanitizer_get_current_allocated_bytes(void);
int64_t nxh2t_held(void) { return (int64_t)__sanitizer_get_current_allocated_bytes(); }
#elif defined(__APPLE__)
int64_t nxh2t_held(void) {
    malloc_statistics_t all;
    malloc_zone_statistics(NULL, &all);
    return (int64_t)all.size_in_use;
}
#else
// Of the large pieces, which the system gives one by one: those of the
// arenas of other threads are not counted.
__attribute__((constructor)) static void large_apart(void) { mallopt(M_MMAP_THRESHOLD, 128 * 1024); }
int64_t nxh2t_held(void) { return (int64_t)mallinfo2().hblkhd; }
#endif

#ifdef SANITIZED
// They have a `pthread_create` of their own.
void nxh2t_fail_starts(int32_t fail) { (void)fail; }
#else
static atomic_bool failing;

// While it is on, the system has no thread for anyone.
void nxh2t_fail_starts(int32_t fail) { atomic_store(&failing, fail); }

// In place of that of the system, for this program.
int pthread_create(pthread_t *thread, const pthread_attr_t *how, void *(*run)(void *), void *with) {
    static int (*real)(pthread_t *, const pthread_attr_t *, void *(*)(void *), void *);
    if (real == NULL) *(void **)&real = dlsym(RTLD_NEXT, "pthread_create");
    return atomic_load(&failing) ? EAGAIN : real(thread, how, run, with);
}
#endif
