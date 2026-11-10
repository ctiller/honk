pub const RUNTIME_COVERAGE: &str = r#####"
/* Experimental HNKCOV1 profiles. The immutable inventory accompanies counters
   shared across fork and threads. Each execution starts a new profile; mapped
   counters survive abnormal termination without an exit-time flush. */
#ifndef _WIN32
#include <sys/mman.h>
#include <unistd.h>
#include <fcntl.h>
typedef struct {
    unsigned char *mapped;
    uint64_t *counts;
    size_t bytes;
} gs_coverage;

static void gs_cov_put64(unsigned char *p, uint64_t n) {
    unsigned i;
    for (i = 0; i < 8; ++i) { p[i] = (unsigned char)n; n >>= 8; }
}

GS_API void *gs_coverage_open(const unsigned char *manifest, size_t len, size_t count) {
    const char *dir = getenv("HONK_COVERAGE_DIR");
    char *path;
    size_t offset;
    int fd;
    const uint64_t endian = 1;
    gs_coverage *state;
    if (!dir) { fputs("coverage: HONK_COVERAGE_DIR is required\n", stderr); exit(74); }
    if (len > SIZE_MAX - 31 || count > (SIZE_MAX - ((24 + len + 7) & ~(size_t)7)) / 8) {
        fputs("coverage: profile too large\n", stderr); exit(74);
    }
    offset = (24 + len + 7) & ~(size_t)7;
    state = (gs_coverage *)malloc(sizeof(*state));
    path = (char *)malloc(strlen(dir) + 32);
    if (!state || !path) { fputs("coverage: cannot allocate profile\n", stderr); exit(74); }
    state->bytes = offset + count * 8;
    snprintf(path, strlen(dir) + 32, "%s/honkcov-XXXXXX", dir);
    fd = mkstemp(path);
    free(path);
    if (fd < 0 || ftruncate(fd, (off_t)state->bytes)) {
        fputs("coverage: cannot create profile\n", stderr); exit(74);
    }
    state->mapped = (unsigned char *)mmap(NULL, state->bytes, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    close(fd);
    if (state->mapped == MAP_FAILED) { fputs("coverage: cannot map profile\n", stderr); exit(74); }
    memcpy(state->mapped, "HNKCOV1", 7);
    state->mapped[7] = *(const unsigned char *)&endian ? 1 : 2;
    gs_cov_put64(state->mapped + 8, count);
    gs_cov_put64(state->mapped + 16, len);
    memcpy(state->mapped + 24, manifest, len);
    state->counts = (uint64_t *)(state->mapped + offset);
    return state;
}

GS_API void gs_coverage_hit(void *state, size_t id) {
    __atomic_fetch_add(&((gs_coverage *)state)->counts[id], UINT64_C(1), 0);
}

GS_API void gs_coverage_close(void *opaque) {
    gs_coverage *state = (gs_coverage *)opaque;
    if (!state) return;
    munmap(state->mapped, state->bytes);
    free(state);
}
#else
GS_API void *gs_coverage_open(const unsigned char *manifest, size_t len, size_t count) {
    (void)manifest; (void)len; (void)count;
    fputs("coverage: experimental profiles require POSIX\n", stderr); exit(74);
    return NULL;
}
GS_API void gs_coverage_hit(void *state, size_t id) { (void)state; (void)id; }
GS_API void gs_coverage_close(void *state) { (void)state; }
#endif
"#####;
