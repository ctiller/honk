/* musl_glob: musl's fnmatch and glob, for ports/glob/fuzz_diff.honk and
   bench.honk. ports/oracles.py builds it statically against the pinned musl.

   It reads every request from stdin, then answers each in order on stdout.
   Integers are little-endian u32 (u64 where noted); a string is a u32
   length and its bytes, and C sees it up to its first NUL.

     'V'                          -> string HONK_MUSL_VERSION
     'F' flags pattern string     -> u8 0 match, 1 no match, 2 undefined
     'S' pattern u32 n, n strings -> per string, u32 match and u32
                                     undefined masks over flags 0..31
     'G' flags dir pattern        -> u32 status, u32 count, count strings
     'T' flags rounds u32 np, np patterns, u32 ns, ns strings
                                  -> u64 nanoseconds, u64 matches

   'F' runs fnmatch(pattern, string, flags). "Undefined" is musl reading
   past the pattern's NUL (the pattern ends at a guard page) or looping
   there (a watchdog notices): match_bracket rescans a bracket without
   bounds, trusting pat_next's scan of it. With one byte per character the
   two scans agree, so this is a safety net that has not fired.
   'G' chdirs to dir unless it is empty, then runs glob(pattern, flags,
   NULL, &g); paths come back sorted bytewise. 'T' times rounds passes of
   fnmatch over every pattern and string pair. */

#define _DEFAULT_SOURCE
#include <fnmatch.h>
#include <glob.h>
#include <setjmp.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

static unsigned char *in;
static size_t in_len, in_at;
static unsigned char *out;
static size_t out_len, out_cap;

static void fail(const char *why) {
    fprintf(stderr, "musl_glob: %s\n", why);
    exit(2);
}

static uint32_t get_u32(void) {
    if (in_len - in_at < 4) fail("truncated request");
    uint32_t v = (uint32_t)in[in_at] | (uint32_t)in[in_at + 1] << 8 |
                 (uint32_t)in[in_at + 2] << 16 | (uint32_t)in[in_at + 3] << 24;
    in_at += 4;
    return v;
}

/* A request string as a malloc'd C string. */
static char *get_str(void) {
    uint32_t n = get_u32();
    if (in_len - in_at < n) fail("truncated request");
    char *s = malloc((size_t)n + 1);
    if (!s) fail("out of memory");
    memcpy(s, in + in_at, n);
    s[n] = 0;
    in_at += n;
    return s;
}

static void put(const void *p, size_t n) {
    if (out_cap - out_len < n) {
        while (out_cap - out_len < n) out_cap = out_cap ? out_cap * 2 : 65536;
        out = realloc(out, out_cap);
        if (!out) fail("out of memory");
    }
    memcpy(out + out_len, p, n);
    out_len += n;
}

static void put_u32(uint32_t v) {
    unsigned char b[4] = { (unsigned char)v, (unsigned char)(v >> 8), (unsigned char)(v >> 16),
                           (unsigned char)(v >> 24) };
    put(b, 4);
}

static void put_u64(uint64_t v) {
    put_u32((uint32_t)v);
    put_u32((uint32_t)(v >> 32));
}

static void put_str(const char *s) {
    size_t n = strlen(s);
    put_u32((uint32_t)n);
    put(s, n);
}

/* The pattern is copied to end just before a PROT_NONE page. */
#define GUARDED (1 << 16)
static char *guard;
static long page;

static sigjmp_buf undefined;
static volatile sig_atomic_t armed;
static volatile unsigned long seq;

static void on_segv(int sig) {
    if (armed) siglongjmp(undefined, 1);
    signal(sig, SIG_DFL);
    raise(sig);
}

/* A case still running on two ticks in a row is looping. */
static void on_tick(int sig) {
    static unsigned long last;
    static int strikes;
    (void)sig;
    if (!armed || seq != last) {
        last = seq;
        strikes = 0;
    } else if (++strikes >= 2) {
        siglongjmp(undefined, 1);
    }
}

static void setup(void) {
    page = sysconf(_SC_PAGESIZE);
    char *m = mmap(NULL, GUARDED + page, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (m == MAP_FAILED || mprotect(m + GUARDED, page, PROT_NONE)) fail("no guard page");
    guard = m + GUARDED;
    /* SA_NODEFER: a handler left by siglongjmp must not leave its signal
       blocked, and sigsetjmp(.., 0) saves no mask. */
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sigemptyset(&sa.sa_mask);
    sa.sa_flags = SA_NODEFER;
    sa.sa_handler = on_segv;
    sigaction(SIGSEGV, &sa, NULL);
    sigaction(SIGBUS, &sa, NULL);
    sa.sa_flags = SA_NODEFER | SA_RESTART;
    sa.sa_handler = on_tick;
    sigaction(SIGALRM, &sa, NULL);
    struct itimerval it = { { 0, 100000 }, { 0, 100000 } };
    setitimer(ITIMER_REAL, &it, NULL);
}

/* The pattern, at the guard page. */
static char *guarded(const char *pat) {
    size_t n = strlen(pat);
    if (n + 1 > GUARDED) fail("pattern too long");
    return memcpy(guard - (n + 1), pat, n + 1);
}

/* fnmatch: 0 match, 1 no match, 2 undefined. */
static unsigned char run(const char *gp, const char *str, int flags) {
    unsigned char r;
    seq++;
    if (sigsetjmp(undefined, 0)) {
        r = 2;
    } else {
        armed = 1;
        r = fnmatch(gp, str, flags) == 0 ? 0 : 1;
    }
    armed = 0;
    return r;
}

static void do_fnmatch(void) {
    int flags = (int)get_u32();
    char *pat = get_str();
    char *str = get_str();
    unsigned char r = run(guarded(pat), str, flags);
    put(&r, 1);
    free(pat);
    free(str);
}

static void do_sweep(void) {
    char *pat = get_str();
    char *gp = guarded(pat);
    uint32_t n = get_u32();
    for (uint32_t i = 0; i < n; i++) {
        char *str = get_str();
        uint32_t match = 0, undef = 0;
        for (int flags = 0; flags < 32; flags++) {
            unsigned char r = run(gp, str, flags);
            if (r == 0) match |= 1u << flags;
            if (r == 2) undef |= 1u << flags;
        }
        put_u32(match);
        put_u32(undef);
        free(str);
    }
    free(pat);
}

static int by_bytes(const void *a, const void *b) {
    return strcmp(*(char *const *)a, *(char *const *)b);
}

static void do_glob(void) {
    int flags = (int)get_u32();
    char *dir = get_str();
    char *pat = get_str();
    if (*dir && chdir(dir)) fail("chdir failed");
    glob_t g;
    memset(&g, 0, sizeof g);
    int r = glob(pat, flags, NULL, &g);
    qsort(g.gl_pathv, g.gl_pathc, sizeof *g.gl_pathv, by_bytes);
    put_u32((uint32_t)r);
    put_u32((uint32_t)g.gl_pathc);
    for (size_t i = 0; i < g.gl_pathc; i++) put_str(g.gl_pathv[i]);
    if (g.gl_pathv) globfree(&g);
    free(dir);
    free(pat);
}

static void do_time(void) {
    int flags = (int)get_u32();
    uint32_t rounds = get_u32();
    uint32_t np = get_u32();
    char **pats = malloc(((size_t)np + 1) * sizeof *pats);
    for (uint32_t i = 0; i < np; i++) pats[i] = get_str();
    uint32_t ns = get_u32();
    char **strs = malloc(((size_t)ns + 1) * sizeof *strs);
    for (uint32_t i = 0; i < ns; i++) strs[i] = get_str();
    uint64_t hits = 0;
    struct timespec t0, t1;
    clock_gettime(CLOCK_MONOTONIC, &t0);
    for (uint32_t r = 0; r < rounds; r++)
        for (uint32_t i = 0; i < np; i++)
            for (uint32_t j = 0; j < ns; j++) hits += fnmatch(pats[i], strs[j], flags) == 0;
    clock_gettime(CLOCK_MONOTONIC, &t1);
    put_u64((uint64_t)(t1.tv_sec - t0.tv_sec) * 1000000000u + (uint64_t)t1.tv_nsec - (uint64_t)t0.tv_nsec);
    put_u64(hits);
    for (uint32_t i = 0; i < np; i++) free(pats[i]);
    for (uint32_t i = 0; i < ns; i++) free(strs[i]);
    free(pats);
    free(strs);
}

int main(void) {
    size_t cap = 1 << 20;
    in = malloc(cap);
    for (;;) {
        if (!in) fail("out of memory");
        size_t n = fread(in + in_len, 1, cap - in_len, stdin);
        in_len += n;
        if (n == 0) break;
        if (in_len == cap) in = realloc(in, cap *= 2);
    }
    setup();
    while (in_at < in_len) {
        unsigned char op = in[in_at++];
        if (op == 'V') put_str(HONK_MUSL_VERSION);
        else if (op == 'F') do_fnmatch();
        else if (op == 'S') do_sweep();
        else if (op == 'G') do_glob();
        else if (op == 'T') do_time();
        else fail("unknown request");
    }
    if (fwrite(out, 1, out_len, stdout) != out_len || fflush(stdout)) fail("write failed");
    return 0;
}
