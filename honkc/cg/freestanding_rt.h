/* `honkc build --freestanding`'s runtime (docs/findings/freestanding-mode.md), after runtime.h
   in the program's own C unit: what runtime.h declares, for a program
   that is its machine's operating system, on one x86-64 processor in
   ring 0. Everything comes from one pool in the unit's own storage:
   the heap grows up from its start, data stack regions come down from
   its end. A data stack is a region of GS_STACK_RESERVE bytes, committed
   whole; growth past its end fails Check::capacity (language §9.3), so
   no guard gap is needed. A failure no handler takes is kept in
   gs_fs_failure for a debugger, and the processor stops. There is no
   Os, Thread, floating point or worker; a program that reaches them does
   not link. */

#ifndef GS_FS_POOL
#define GS_FS_POOL (64ull << 20)
#endif
/* The native stack the host gives honk_init and each export it calls,
   below the call; and a trap entry's, below the trampoline's call. */
#ifndef GS_FS_HOST_STACK
#define GS_FS_HOST_STACK (64u << 10)
#endif
/* (A trap's, as an export's: each frame's bound counts 4 KiB beyond its
   locals, which a smaller stack would spend on a call or two.) */
#ifndef GS_FS_TRAP_STACK
#define GS_FS_TRAP_STACK (64u << 10)
#endif
/* Room below a native stack's limit for the frame that checks it. */
#define GS_FS_SLOP (8u << 10)
#define GS_FS_SLOT(T) ((int64_t)((sizeof(T) + 15) & ~(size_t)15)) /* a local's room: gcc -O0 may pad it to 8 or align it to 16 */
/* the bytes past a data stack's end, inside its region, that a write at
   the top may reach before the bump after it is checked */
#ifndef GS_FS_DS_SLACK
#define GS_FS_DS_SLACK (64u << 10)
#endif
_Static_assert(GS_STACK_RESERVE > 2 * GS_FS_DS_SLACK, "GS_STACK_RESERVE leaves no room past GS_FS_DS_SLACK");
/* need() leaves a constant write of at most 4 KiB to the next check
   (cg_stacks.honk's small_const): the slack must hold it. */
_Static_assert(GS_FS_DS_SLACK >= 4096 + 64, "GS_FS_DS_SLACK cannot hold a 4 KiB write before its check");

#define GS_SP() ((uintptr_t)__builtin_frame_address(0))

/* ---- the C library the runtime and the generated code call ---- */
__attribute__((weak)) void *memcpy(void *d, const void *s, size_t n) {
    void *r = d;
    __asm__ volatile("rep movsb" : "+D"(d), "+S"(s), "+c"(n) : : "memory");
    return r;
}
__attribute__((weak)) void *memmove(void *d, const void *s, size_t n) {
    if ((uintptr_t)d - (uintptr_t)s >= n) return memcpy(d, s, n);
    void *r = d;
    uint8_t *de = (uint8_t *)d + n - 1;
    const uint8_t *se = (const uint8_t *)s + n - 1;
    __asm__ volatile("std; rep movsb; cld" : "+D"(de), "+S"(se), "+c"(n) : : "memory");
    return r;
}
__attribute__((weak)) void *memset(void *d, int c, size_t n) {
    void *r = d;
    __asm__ volatile("rep stosb" : "+D"(d), "+c"(n) : "a"(c) : "memory");
    return r;
}
__attribute__((weak)) int memcmp(const void *x, const void *y, size_t n) {
    const volatile uint8_t *a = x, *b = y;
    for (size_t i = 0; i < n; i++)
        if (a[i] != b[i]) return a[i] < b[i] ? -1 : 1;
    return 0;
}
static void *memchr(const void *s, int c, size_t n) {
    const volatile uint8_t *p = s;
    for (size_t i = 0; i < n; i++)
        if (p[i] == (uint8_t)c) return (void *)(uintptr_t)(p + i);
    return NULL;
}
static size_t strlen(const char *s) {
    const volatile char *p = s;
    size_t n = 0;
    while (p[n]) n++;
    return n;
}

/* ---- the pool ---- */
static uint8_t gs_fs_pool[GS_FS_POOL] __attribute__((aligned(4096)));
static size_t gs_fs_lo, gs_fs_hi = GS_FS_POOL;

/* The heap: blocks of a power of two bytes, a 16-byte header (the free
   list's link, then the size class) before what malloc returns. */
typedef struct gs_fs_blk {
    struct gs_fs_blk *next;
    size_t cls;
} gs_fs_blk;
static gs_fs_blk *gs_fs_free[48];

static void *malloc(size_t n) {
    size_t cls = 5;
    while (cls < 48 && ((size_t)1 << cls) - sizeof(gs_fs_blk) < n) cls++;
    if (cls >= 48) return NULL;
    gs_fs_blk *b = gs_fs_free[cls];
    size_t big = cls + 1;
    while (!b && big < 48 && !gs_fs_free[big]) big++;
    if (b) {
        gs_fs_free[cls] = b->next;
    } else if (big < 48) {
        /* No block of this class free: split the smallest larger free
           one, its upper halves going to the classes between. A large
           block freed (a native stack's) so serves small ones again. */
        b = gs_fs_free[big];
        gs_fs_free[big] = b->next;
        while (big > cls) {
            big--;
            gs_fs_blk *h = (gs_fs_blk *)(void *)((uint8_t *)b + ((size_t)1 << big));
            h->cls = big;
            h->next = gs_fs_free[big];
            gs_fs_free[big] = h;
        }
    } else {
        size_t sz = (size_t)1 << cls;
        if (gs_fs_hi - gs_fs_lo < sz) return NULL;
        b = (gs_fs_blk *)(void *)(gs_fs_pool + gs_fs_lo);
        gs_fs_lo += sz;
    }
    b->cls = cls;
    return b + 1;
}
static void free(void *p) {
    if (!p) return;
    gs_fs_blk *b = (gs_fs_blk *)p - 1;
    b->next = gs_fs_free[b->cls];
    gs_fs_free[b->cls] = b;
}
static void *calloc(size_t n, size_t m) {
    if (m && n > (size_t)-1 / m) return NULL;
    void *p = malloc(n * m);
    if (p) memset(p, 0, n * m);
    return p;
}
static void *realloc(void *p, size_t n) {
    if (!p) return malloc(n);
    size_t have = ((size_t)1 << ((gs_fs_blk *)p - 1)->cls) - sizeof(gs_fs_blk);
    if (n <= have) return p;
    void *q = malloc(n);
    if (q) {
        memcpy(q, p, have);
        free(p);
    }
    return q;
}

/* ---- failures (§9.3, effects §3.3) ---- */
static const char *gs_errmsgs[] = {
/* @@ERRMSGS@@ */
};
_Static_assert(sizeof gs_errmsgs / sizeof gs_errmsgs[0] == GS_E_MOVEFROM + 1,
               "every runtime error has its message");

static GS_TLS int gs_fail_kind;
static GS_TLS int64_t gs_fail_args[3];
#define GS_FAIL_KIND(k, a, b, c) \
    (gs_fail_kind = (k), gs_fail_args[0] = (a), gs_fail_args[1] = (b), gs_fail_args[2] = (c))
static void gs_catch_throw(const void *msg, int64_t len);

/* The last failure no handler took, with its location, for a debugger. */
char gs_fs_failure[256];

static GS_NORETURN void gs_fs_halt(void) {
    for (;;) __asm__ volatile("cli; hlt");
}

/* Appends s (n bytes, or up to its NUL when n < 0) to the text at *p
   before end. */
static char *gs_fs_put(char *p, char *end, const char *s, int64_t n) {
    for (int64_t i = 0; (n < 0 ? s[i] != 0 : i < n) && p < end; i++) *p++ = s[i];
    return p;
}
static char *gs_fs_udec(char *p, char *end, uint64_t v) {
    char b[24];
    int i = 0;
    do b[i++] = (char)('0' + v % 10); while ((v /= 10) != 0);
    while (i && p < end) *p++ = b[--i];
    return p;
}
static char *gs_fs_dec(char *p, char *end, int64_t v) {
    if (v < 0 && p < end) *p++ = '-';
    return gs_fs_udec(p, end, v < 0 ? (uint64_t)0 - (uint64_t)v : (uint64_t)v);
}

/* Interpolation's integers, bools and nested byte arrays (language §3.7),
   as the hosted runtime spells them; floats have no text here. */
GS_API int64_t gs_fmt_u64(uint8_t *dst, uint64_t v) {
    return (int64_t)(gs_fs_udec((char *)dst, (char *)dst + 24, v) - (char *)dst);
}
GS_API int64_t gs_fmt_i64(uint8_t *dst, int64_t v) {
    return (int64_t)(gs_fs_dec((char *)dst, (char *)dst + 24, v) - (char *)dst);
}
GS_API int64_t gs_fmt_bool(uint8_t *dst, int64_t v) {
    memcpy(dst, v ? "true" : "false", v ? 4 : 5);
    return v ? 4 : 5;
}
GS_API int64_t gs_fmt_quoted(uint8_t *dst, const uint8_t *s, int64_t n) {
    static const char hex[] = "0123456789abcdef";
    uint8_t *d = dst;
    *d++ = '"';
    for (int64_t i = 0; i < n; i++) {
        uint8_t c = s[i];
        const char *e = c == '"' ? "\\\"" : c == '\\' ? "\\\\" : c == '\n' ? "\\n"
                      : c == '\r' ? "\\r" : c == '\t' ? "\\t" : NULL;
        if (e) {
            *d++ = (uint8_t)e[0];
            *d++ = (uint8_t)e[1];
        } else if (c < 0x20 || c > 0x7e) {
            *d++ = '\\';
            *d++ = 'x';
            *d++ = (uint8_t)hex[c >> 4];
            *d++ = (uint8_t)hex[c & 15];
        } else {
            *d++ = c;
        }
    }
    *d++ = '"';
    return (int64_t)(d - dst);
}

static GS_NORETURN void gs_fs_stop(const void *msg, int64_t len, const char *file, int line) {
    char *p = gs_fs_failure, *end = gs_fs_failure + sizeof gs_fs_failure - 1;
    p = gs_fs_put(p, end, (const char *)msg, len);
    if (file) {
        p = gs_fs_put(p, end, " (", -1);
        p = gs_fs_put(p, end, file, -1);
        p = gs_fs_put(p, end, ":", -1);
        p = gs_fs_dec(p, end, line);
        p = gs_fs_put(p, end, ")", -1);
    }
    *p = 0;
    gs_fs_halt();
}

/* The end of a failed check or abort(msg): the nearest frame that takes
   it (gs_catch_throw), else the processor stops. */
static GS_UNUSED GS_NORETURN void gs_fail(const void *msg, int64_t len, const char *file, int line) {
    gs_catch_throw(msg, len);
    gs_fs_stop(msg, len, file, line);
}

GS_API GS_NORETURN void gs_panic(const char *msg) {
    gs_fs_stop(msg, (int64_t)strlen(msg), NULL, 0);
}
GS_API GS_NORETURN void gs_abort(int err, const char *file, int line) {
    if (err == GS_E_CAPACITY) GS_FAIL_KIND(3, 0, 0, 0);
    else if (err == GS_E_SLICE || err == GS_E_RESIZEDOWN || err == GS_E_RESIZENEG ||
             err == GS_E_POP || err == GS_E_POPN || err == GS_E_MOVEFROM)
        GS_FAIL_KIND(2, 0, 0, 0);
    else if (err == GS_E_RELOFF || err == GS_E_RELNULL) GS_FAIL_KIND(6, 0, 0, 0);
    else if (err == GS_E_ASSERT) GS_FAIL_KIND(8, 0, 0, 0);
    gs_fail(gs_errmsgs[err], (int64_t)strlen(gs_errmsgs[err]), file, line);
}
GS_API GS_NORETURN void gs_checkfail(int k, int64_t a, int64_t b, int64_t c, int err,
                                     const char *file, int line) {
    GS_FAIL_KIND(k, a, b, c);
    gs_fail(gs_errmsgs[err], (int64_t)strlen(gs_errmsgs[err]), file, line);
}
GS_API GS_NORETURN void gs_checkfail_msg(int k, int64_t a, int64_t b, int64_t c,
                                         const uint8_t *msg, int64_t len, const char *file,
                                         int line) {
    GS_FAIL_KIND(k, a, b, c);
    gs_fail(msg, len, file, line);
}
GS_API GS_NORETURN void gs_contract_fail(const uint8_t *msg, int64_t len, const char *file, int line) {
    GS_FAIL_KIND(8, 0, 0, 0);
    gs_fail(msg, len, file, line);
}
GS_API GS_NORETURN void gs_abort_msg(const uint8_t *msg, int64_t len, const char *file, int line) {
    gs_fail(msg, len, file, line);
}
GS_API GS_NORETURN void gs_exit(int64_t code) {
    char b[48], *p = gs_fs_put(b, b + sizeof b, "exit ", -1);
    p = gs_fs_dec(p, b + sizeof b, code);
    gs_fs_stop(b, p - b, NULL, 0);
}
GS_API GS_NORETURN void gs_idxfail(int64_t i, int64_t n, const char *file, int line) {
    char b[96], *e = b + sizeof b, *p = gs_fs_put(b, e, "index ", -1);
    GS_FAIL_KIND(1, i, n, 0);
    p = gs_fs_dec(p, e, i);
    p = gs_fs_put(p, e, " out of bounds (length ", -1);
    p = gs_fs_dec(p, e, n);
    p = gs_fs_put(p, e, ")", -1);
    gs_fail(b, p - b, file, line);
}
GS_API GS_NORETURN void gs_divfail(const char *file, int line) {
    GS_FAIL_KIND(5, 0, 0, 0);
    gs_fail("division by zero", 16, file, line);
}
GS_API GS_NORETURN void gs_divovf(const char *file, int line) {
    GS_FAIL_KIND(4, 0, 0, 0);
    gs_fail("integer overflow in division", 28, file, line);
}
GS_API GS_NORETURN void gs_ovf(int64_t a, const char *op, int64_t b, const char *type,
                               const char *file, int line) {
    char t[160], *e = t + sizeof t, *p = gs_fs_put(t, e, "integer overflow: ", -1);
    GS_FAIL_KIND(4, 0, 0, 0);
    p = gs_fs_dec(p, e, a);
    p = gs_fs_put(p, e, " ", -1);
    p = gs_fs_put(p, e, op, -1);
    p = gs_fs_put(p, e, " ", -1);
    p = gs_fs_dec(p, e, b);
    p = gs_fs_put(p, e, " at ", -1);
    p = gs_fs_put(p, e, type, -1);
    gs_fail(t, p - t, file, line);
}
GS_API GS_NORETURN void gs_ovf_neg(int64_t a, const char *type, const char *file, int line) {
    char t[128], *e = t + sizeof t, *p = gs_fs_put(t, e, "integer overflow: -(", -1);
    GS_FAIL_KIND(4, 0, 0, 0);
    p = gs_fs_dec(p, e, a);
    p = gs_fs_put(p, e, ") at ", -1);
    p = gs_fs_put(p, e, type, -1);
    gs_fail(t, p - t, file, line);
}
static GS_NORETURN void gs_fs_asfail(const char *why, char *num, char *ne, const char *type,
                                     const char *file, int line) {
    char t[160], *e = t + sizeof t, *p = gs_fs_put(t, e, "as conversion ", -1);
    p = gs_fs_put(p, e, why, -1);
    p = gs_fs_put(p, e, ": ", -1);
    p = gs_fs_put(p, e, num, ne - num);
    p = gs_fs_put(p, e, " as ", -1);
    p = gs_fs_put(p, e, type, -1);
    gs_fail(t, p - t, file, line);
}
GS_API GS_NORETURN void gs_asfail_i(const char *why, int64_t v, const char *type,
                                    const char *file, int line) {
    char num[24];
    GS_FAIL_KIND(6, v, 0, 0);
    gs_fs_asfail(why, num, gs_fs_dec(num, num + sizeof num, v), type, file, line);
}
GS_API GS_NORETURN void gs_asfail_u(const char *why, uint64_t v, const char *type,
                                    const char *file, int line) {
    char num[24];
    GS_FAIL_KIND(6, (int64_t)v, 0, 0);
    gs_fs_asfail(why, num, gs_fs_udec(num, num + sizeof num, v), type, file, line);
}
/* A data stack's growth past its region: Check::capacity, whose operands
   are the bytes it needed and the bytes the region had left. */
GS_API GS_NORETURN void gs_fs_capfail(int64_t need, int64_t have, const char *file, int line) {
    GS_FAIL_KIND(3, need, have, 0);
    gs_fail("data stack exhausted", 20, file, line);
}
/* Data stack growth (Check::capacity, as `capacity(need, have)`): a bump
   past the region's end fails after the fact, which is safe because a
   region's last GS_FS_DS_SLACK bytes lie beyond its end, and the generated
   code checks first any write at the top that may not fit in them
   (GS_FS_NEED, with the bytes it will write). */
/* After a rise of n bytes (at most a prefix's few) through the writable
   top t: past the end, the top comes back down before the failure, so a
   handler that catches it leaves the top within the region. */
#define GS_FS_GREW(s, t, n)                                                     \
    do {                                                                        \
        if (__builtin_expect((uintptr_t)(t) > (uintptr_t)(s)->end, 0)) {        \
            int64_t gs_fs_n_ = (int64_t)(n);                                    \
            (t) -= gs_fs_n_;                                                    \
            gs_fs_capfail(gs_fs_n_, (int64_t)((s)->end - (t)), NULL, 0);        \
        }                                                                       \
    } while (0)
#define GS_FS_NEED(s, t, n)                                                     \
    do {                                                                        \
        if (__builtin_expect((int64_t)(n) > (int64_t)((s)->end - (t)), 0))      \
            gs_fs_capfail((int64_t)(n), (int64_t)((s)->end - (t)), NULL, 0);    \
    } while (0)
/* GS_FS_NEED for count elements of esz bytes, with no product that can
   overflow. */
#define GS_FS_NEED_N(s, t, count, esz)                                          \
    do {                                                                        \
        int64_t gs_fs_c_ = (int64_t)(count);                                    \
        int64_t gs_fs_h_ = (int64_t)((s)->end - (t));                           \
        if (__builtin_expect(gs_fs_c_ > 0 && (gs_fs_h_ < 0 ||                   \
                (uint64_t)gs_fs_c_ > (uint64_t)gs_fs_h_ / (uint64_t)(esz)), 0)) \
            gs_fs_capfail(gs_fs_c_ > INT64_MAX / (esz) ? INT64_MAX : gs_fs_c_ * (esz), \
                          gs_fs_h_, NULL, 0);                                   \
    } while (0)
GS_API GS_NORETURN void gs_stack_overflow(const void *at) {
    (void)at;
    GS_FAIL_KIND(3, 0, 0, 0);
    gs_fail("data stack exhausted", 20, NULL, 0);
}

/* ---- native stacks (Check::stack) ---- */
static uintptr_t gs_stack_limit;
static GS_UNUSED uintptr_t gs_main_stack_limit;
#define GS_SET_STACK_LIMIT(v) (gs_stack_limit = gs_main_stack_limit = (v))

GS_API GS_NORETURN void gs_stack_check_fail(void) {
    GS_FAIL_KIND(7, 0, 0, 0);
    gs_fail("native call stack overflow", 26, NULL, 0);
}
GS_API void gs_stack_check(void) {
    if (GS_SP() < gs_stack_limit) gs_stack_check_fail();
}
/* gs_fs_call_check: room for a call of at most n bytes (honkc's bound) its caller's
   bound leaves out (into a recursive cycle, an entry's, program main's or a budget
   program's body, a formatting function's own, or outside any function). The caller's
   frame lies within the limit: a failure writes nothing past it. */
#define GS_FS_NO_ROOM(sp, n) ((sp) < gs_stack_limit || (sp) - gs_stack_limit < (uintptr_t)(n))
#define gs_fs_call_check(n)                                                        \
    do {                                                                           \
        uintptr_t gs_fs_sp_;                                                       \
        __asm__ volatile("mov %%rsp, %0" : "=r"(gs_fs_sp_));                       \
        if (GS_FS_NO_ROOM(gs_fs_sp_, n)) gs_stack_check_fail();                    \
    } while (0)
/* The first statement of a function in a recursive cycle (and of a nested
   export), once its frame is allocated (the probe's address needs it): the
   stack pointer is compared with the limit in one asm block that writes
   nothing, and below it the failure runs on the emergency stack
   (gs_fs_emerg_fail). The prologue may already have written in the frame
   (gcc's stack-clash probes, spilled parameters): the caller's
   gs_fs_call_check is what keeps a frame above the limit; this is the
   backstop for a call it did not see, through a function value. */
#ifndef GS_FS_EMERG_STACK
#define GS_FS_EMERG_STACK (64u << 10)
#endif
static uint8_t gs_fs_emerg[GS_FS_EMERG_STACK] __attribute__((aligned(16)));
static uint8_t gs_fs_last[4096] __attribute__((aligned(16)));
static uint8_t *gs_fs_fail_top = gs_fs_emerg + sizeof gs_fs_emerg;
static GS_NORETURN void gs_fs_emerg_fail(void);
static void (*gs_fs_emerg_fn)(void) = gs_fs_emerg_fail;
#ifdef _WIN32
#define GS_FS_SHADOW "  sub $32, %%rsp\n"
#else
#define GS_FS_SHADOW ""
#endif
#define gs_stack_check_frame()                                                     \
    do {                                                                           \
        volatile char gs_fs_probe_;                                                \
        __asm__ volatile("  cmp %0, %%rsp\n  jae 1f\n  mov %1, %%rsp\n" GS_FS_SHADOW \
                         "  call *%2\n1:\n"                                         \
                         :                                                         \
                         : "m"(gs_stack_limit), "m"(gs_fs_fail_top), "m"(gs_fs_emerg_fn), \
                           "r"(&gs_fs_probe_)                                      \
                         : "memory", "cc");                                        \
    } while (0)

/* The native stacks gs_on_stack entered and has not left, innermost
   first: each one's memory, and the limits outside and inside it; and,
   with no memory, each defer an unwind runs (catch.rs's gs_run_defers). */
typedef struct gs_onst {
    struct gs_onst *prev;
    uint8_t *base; /* (NULL: a static stack, or a defer's limit) */
    uintptr_t outer, inner;
    int emerg; /* 1: the emergency stack; 2: the unwind stack */
} gs_onst;
static int gs_fs_unw_busy;
static gs_onst *gs_onst_head;
/* The limit of the entry (honk_init, an export or a trap) running now. */
static uintptr_t gs_fs_entry_limit;

/* A catch region's jump to a frame entered when `to` was the innermost
   stack: the stacks it leaves are given back. */
static GS_NORETURN void gs_onst_longjmp(gs_onst *to, jmp_buf *jb) {
    while (gs_onst_head && gs_onst_head != to) {
        if (gs_onst_head->emerg == 1) gs_fs_fail_top = gs_fs_emerg + sizeof gs_fs_emerg;
        if (gs_onst_head->emerg == 2) gs_fs_unw_busy = 0;
        free(gs_onst_head->base);
        gs_onst_head = gs_onst_head->prev;
    }
    GS_SET_STACK_LIMIT(to ? to->inner : gs_fs_entry_limit);
    gs_fs_longjmp(*jb, 1);
}

/* A frame check's failure, on the emergency stack: entered like
   gs_on_stack's (a gs_onst with no memory of its own), so the handler runs
   above its limit and the unwind leaves it. A second one before that,
   on the last stack, stops the processor. */
static GS_NORETURN void gs_fs_emerg_fail(void) {
    if (gs_fs_fail_top != gs_fs_emerg + sizeof gs_fs_emerg)
        gs_panic("native call stack overflow while one was being handled");
    gs_fs_fail_top = gs_fs_last + sizeof gs_fs_last;
    gs_onst s;
    s.prev = gs_onst_head;
    s.base = NULL;
    s.outer = gs_stack_limit;
    s.inner = (uintptr_t)gs_fs_emerg + GS_FS_SLOP;
    s.emerg = 1;
    gs_onst_head = &s;
    GS_SET_STACK_LIMIT(s.inner);
    gs_stack_check_fail();
}

/* A catch region's handler or a defer, which gs_catch_throw runs where
   the failure was, maybe with only GS_FS_SLOP left (after Check::stack):
   honkc's thunk calls its body through this with the body's bound
   (gs_fsd). Without room here the body runs on the unwind stack, entered
   as gs_on_stack's; without room there, or with it in use by code a
   trap stopped (the trap is on another stack), it fails Check::stack. */
#ifndef GS_FS_UNWIND_STACK
#define GS_FS_UNWIND_STACK (64u << 10)
#endif
static uint8_t gs_fs_unw[GS_FS_UNWIND_STACK] __attribute__((aligned(16)));
void gs_fs_call_on(void *top, void (*f)(void *), void *arg);
static GS_UNUSED void gs_fs_thunk_call(void (*body)(void *), void *env, int64_t bound) {
    uintptr_t sp = GS_SP();
    if (!GS_FS_NO_ROOM(sp, bound)) {
        body(env);
        return;
    }
    if (gs_fs_unw_busy || (uintptr_t)bound + GS_FS_SLOP > sizeof gs_fs_unw) gs_stack_check_fail();
    gs_onst s;
    s.prev = gs_onst_head;
    s.base = NULL;
    s.outer = gs_stack_limit;
    s.inner = (uintptr_t)gs_fs_unw + GS_FS_SLOP;
    s.emerg = 2;
    gs_onst_head = &s;
    GS_SET_STACK_LIMIT(s.inner);
    gs_fs_unw_busy = 1;
    gs_fs_call_on(gs_fs_unw + sizeof gs_fs_unw, body, env);
    gs_fs_unw_busy = 0;
    gs_onst_head = s.prev;
    GS_SET_STACK_LIMIT(s.outer);
}

/* setjmp and longjmp for the catch frames: every register a call
   preserves (with RDI and RSI under the Microsoft convention), RSP after
   the return and the return address, in jmp_buf's ten words. Vector
   registers are not saved: freestanding code is built without them. */
#ifdef _WIN32
__asm__(".text\n.globl gs_fs_setjmp\ngs_fs_setjmp:\n"
        "  mov %rbx, 0(%rcx)\n  mov %rbp, 8(%rcx)\n  mov %r12, 16(%rcx)\n  mov %r13, 24(%rcx)\n"
        "  mov %r14, 32(%rcx)\n  mov %r15, 40(%rcx)\n  mov %rdi, 64(%rcx)\n  mov %rsi, 72(%rcx)\n"
        "  lea 8(%rsp), %rdx\n  mov %rdx, 48(%rcx)\n  mov (%rsp), %rdx\n  mov %rdx, 56(%rcx)\n"
        "  xor %eax, %eax\n  ret\n"
        ".globl gs_fs_longjmp\ngs_fs_longjmp:\n"
        "  mov %edx, %eax\n  test %eax, %eax\n  jnz 1f\n  inc %eax\n1:\n"
        "  mov 0(%rcx), %rbx\n  mov 8(%rcx), %rbp\n  mov 16(%rcx), %r12\n  mov 24(%rcx), %r13\n"
        "  mov 32(%rcx), %r14\n  mov 40(%rcx), %r15\n  mov 64(%rcx), %rdi\n  mov 72(%rcx), %rsi\n"
        "  mov 48(%rcx), %rsp\n  jmp *56(%rcx)\n");
#else
__asm__(".text\n.globl gs_fs_setjmp\ngs_fs_setjmp:\n"
        "  mov %rbx, 0(%rdi)\n  mov %rbp, 8(%rdi)\n  mov %r12, 16(%rdi)\n  mov %r13, 24(%rdi)\n"
        "  mov %r14, 32(%rdi)\n  mov %r15, 40(%rdi)\n"
        "  lea 8(%rsp), %rdx\n  mov %rdx, 48(%rdi)\n  mov (%rsp), %rdx\n  mov %rdx, 56(%rdi)\n"
        "  xor %eax, %eax\n  ret\n"
        ".globl gs_fs_longjmp\ngs_fs_longjmp:\n"
        "  mov %esi, %eax\n  test %eax, %eax\n  jnz 1f\n  inc %eax\n1:\n"
        "  mov 0(%rdi), %rbx\n  mov 8(%rdi), %rbp\n  mov 16(%rdi), %r12\n  mov 24(%rdi), %r13\n"
        "  mov 32(%rdi), %r14\n  mov 40(%rdi), %r15\n"
        "  mov 48(%rdi), %rsp\n  jmp *56(%rdi)\n");
#endif

/* Calls f(arg) with the stack pointer at top (16-byte aligned). */
void gs_fs_call_on(void *top, void (*f)(void *), void *arg);
#ifdef _WIN32
__asm__(".text\n.globl gs_fs_call_on\ngs_fs_call_on:\n"
        "  push %rbp\n  mov %rsp, %rbp\n  mov %rcx, %rsp\n  sub $32, %rsp\n"
        "  mov %r8, %rcx\n  call *%rdx\n  mov %rbp, %rsp\n  pop %rbp\n  ret\n");
#else
__asm__(".text\n.globl gs_fs_call_on\ngs_fs_call_on:\n"
        "  push %rbp\n  mov %rsp, %rbp\n  mov %rdi, %rsp\n"
        "  mov %rdx, %rdi\n  call *%rsi\n  mov %rbp, %rsp\n  pop %rbp\n  ret\n");
#endif

/* gs_fs_on_stack: f(arg) on a native stack of `need` bytes from the pool;
   0, f not called, where the pool has no room for it (malloc's classes are
   powers of two, so a stack takes up to twice itself). gs_on_stack: the
   same, where no room is a native stack's exhaustion. */
static int gs_fs_on_stack(size_t need, void (*f)(void *), void *arg) {
    size_t total = (need + GS_FS_SLOP + 15) & ~(size_t)15;
    uint8_t *base = need > GS_FS_POOL ? NULL : (uint8_t *)malloc(total);
    if (!base) return 0;
    gs_onst s = {gs_onst_head, base, gs_stack_limit, (uintptr_t)base + GS_FS_SLOP, 0};
    gs_onst_head = &s;
    GS_SET_STACK_LIMIT(s.inner);
    gs_fs_call_on(base + total, f, arg);
    gs_onst_head = s.prev;
    GS_SET_STACK_LIMIT(s.outer);
    free(base);
    return 1;
}
GS_API void gs_on_stack(int64_t budget, void (*f)(void *), void *arg) {
    if (!gs_fs_on_stack(budget > 0 ? (size_t)budget : 0, f, arg)) gs_stack_check_fail();
}

/* A native stack limit n bytes below sp, but never below the limit in
   force when the entry is nested on the same stack (`lim`, below sp): an
   entry the host makes while Honk code is stopped part-way shares that
   code's stack. (A nested export below `lim` has already failed; a trap
   there is on a stack of its own, as an interrupt stack may be.) */
static GS_UNUSED uintptr_t gs_fs_limit_below(uintptr_t sp, uintptr_t n, uintptr_t lim) {
    uintptr_t l = sp > n ? sp - n + GS_FS_SLOP : GS_FS_SLOP;
    return lim < sp && lim > l ? lim : l;
}

/* The tops of both blocks of data stacks, which an entry puts back as it
   returns: nothing it pushed outlives its return to foreign code, which
   also gives back what a failure its handlers caught left pushed. */
static gs_stack *gs_fs_trap_stks;
static int64_t gs_fs_trap_nstks;
/* Entries nest and return in reverse order, so their saved tops form a
   stack of their own. */
#ifndef GS_FS_SAVED_TOPS
#define GS_FS_SAVED_TOPS 4096
#endif
static uint8_t *gs_fs_saved[GS_FS_SAVED_TOPS];
static int64_t gs_fs_nsaved;
static GS_UNUSED int64_t gs_fs_save_tops(void) {
    int64_t at = gs_fs_nsaved;
    gs_stack *main = gs_stks == gs_fs_trap_stks ? NULL : gs_stks;
    int64_t n = (main ? gs_nstks : 0) + gs_fs_trap_nstks;
    if (n > GS_FS_SAVED_TOPS - at) gs_panic("entries nest deeper than GS_FS_SAVED_TOPS allows");
    for (int64_t k = 0; main && k < gs_nstks; k++) gs_fs_saved[gs_fs_nsaved++] = main[k].top;
    for (int64_t k = 0; k < gs_fs_trap_nstks; k++) gs_fs_saved[gs_fs_nsaved++] = gs_fs_trap_stks[k].top;
    return at;
}
static GS_UNUSED void gs_fs_restore_tops(int64_t at) {
    gs_stack *main = gs_stks == gs_fs_trap_stks ? NULL : gs_stks;
    int64_t i = at;
    for (int64_t k = 0; main && k < gs_nstks; k++) main[k].top = gs_fs_saved[i++];
    for (int64_t k = 0; k < gs_fs_trap_nstks; k++) gs_fs_trap_stks[k].top = gs_fs_saved[i++];
    gs_fs_nsaved = at;
}

/* What an entry saves of the Honk code it may stop part-way, and puts
   back as it returns. Its catch frames go above that code's, none of
   which it may take, so a failure never unwinds through the foreign
   frames that called it: one it does not handle stops the processor. */
/* Set while generated code is in a call to foreign code (an extern the
   runtime does not define), where it keeps no stack top in a local and the
   runtime is between operations, and while an entry saves or puts back
   what it stops (docs/findings/trap-fn.md); clear while its Honk code
   runs. With gs_fs_depth (the entries running), a trap entry reads it
   asynchronously: both are volatile, and fences keep the stores around
   them in order. */
static volatile int gs_fs_in_extern;
static volatile int64_t gs_fs_depth;
#define GS_FS_FENCE() __atomic_signal_fence(__ATOMIC_SEQ_CST)
#define GS_FS_EXTERN_IN() (GS_FS_FENCE(), gs_fs_in_extern = 1, GS_FS_FENCE())
#define GS_FS_EXTERN_OUT() (GS_FS_FENCE(), gs_fs_in_extern = 0, GS_FS_FENCE())
#define GS_FS_ENTRY_SAVE()                                                         \
    int gs_fs_inx_ = gs_fs_in_extern;                                              \
    GS_FS_EXTERN_IN();                                                             \
    int64_t gs_fs_tops_ = gs_fs_save_tops();                                       \
    uintptr_t gs_fs_lim_ = gs_stack_limit, gs_fs_elim_ = gs_fs_entry_limit;        \
    gs_onst *gs_fs_on_ = gs_onst_head;                                             \
    int64_t gs_fs_floor_ = gs_catch_floor, gs_fs_ncatch_ = gs_ncatch;              \
    int64_t gs_fs_ctop_ = gs_check_top, gs_fs_ndefer_ = gs_ndefer;                 \
    int64_t gs_fs_ufloor_ = gs_unwind_floor, gs_fs_depth_ = gs_fs_depth;           \
    int gs_fs_unw_ = gs_unwinding;                                                 \
    gs_onst_head = NULL;                                                           \
    gs_catch_floor = gs_ncatch;                                                    \
    gs_check_top = -1;                                                             \
    gs_unwinding = 0;
#define GS_FS_ENTRY_RESTORE()                                                      \
    (GS_FS_EXTERN_IN(), gs_fs_restore_tops(gs_fs_tops_), gs_fs_entry_limit = gs_fs_elim_, GS_SET_STACK_LIMIT(gs_fs_lim_),              \
     gs_onst_head = gs_fs_on_, gs_catch_floor = gs_fs_floor_, gs_ncatch = gs_fs_ncatch_, \
     gs_check_top = gs_fs_ctop_, gs_ndefer = gs_fs_ndefer_, gs_unwind_floor = gs_fs_ufloor_, \
     gs_unwinding = gs_fs_unw_, gs_fs_depth = gs_fs_depth_, GS_FS_FENCE(), gs_fs_in_extern = gs_fs_inx_, \
     GS_FS_FENCE())

/* An export's call from the host (GS_FS_EXPORT_ENTER, and LEAVE when it returns):
   its native stack's limit is GS_FS_HOST_STACK below the call, less w, a bound on
   the wrapper's own frame (under the Windows ABI the frame address may lie inside
   it). It uses the data stacks of the code it may have stopped (from an extern that
   code called), above their tops. Nested in such code, it first checks its stack
   pointer against the limit in force (a host that calls back without end fails
   Check::stack, which stops the processor). */
#define GS_FS_EXPORT_ENTER(w)                                                      \
    if (gs_fs_depth > 0 && !gs_fs_in_extern)                                       \
        gs_panic("an export was entered while Honk code ran outside an extern call"); \
    GS_FS_ENTRY_SAVE()                                                             \
    if (gs_fs_depth) gs_stack_check_frame();                                       \
    gs_fs_entry_limit = gs_fs_limit_below(GS_SP(), GS_FS_HOST_STACK - (w), gs_fs_depth ? gs_fs_lim_ : 0); \
    GS_SET_STACK_LIMIT(gs_fs_entry_limit);                                         \
    GS_FS_FENCE();                                                                 \
    gs_fs_depth = gs_fs_depth + 1;                                                 \
    GS_FS_EXTERN_OUT();
#define GS_FS_EXPORT_LEAVE() GS_FS_ENTRY_RESTORE()

/* A trap entry (docs/findings/trap-fn.md), which foreign code a hardware
   event runs calls on whatever native stack it gives it, maybe while other
   Honk code is stopped part-way (GS_FS_TRAP_ENTER, and LEAVE when it
   returns). It uses the trap block of data stacks, not the main one, and
   its native stack's limit is GS_FS_TRAP_STACK below the call. One may
   enter while another is stopped in an extern call (an interrupt in an
   exit's wait): it goes on above that one in the trap block, as a call
   would. If it enters where Honk code of any entry was stopped elsewhere
   (a fault, or an interrupt while Honk code runs), that code may be part
   way through the runtime (its heap, its caught failure), and trap code's
   latest data may lie above the tops it finds: such an entry must not
   return to the code it stopped, and stops the processor if it does
   (gs_fs_noret_). */
#define GS_FS_TRAP_ENTER(w)                                                        \
    int gs_fs_noret_ = gs_fs_depth > 0 && !gs_fs_in_extern;                        \
    gs_stack *gs_fs_stks_ = gs_stks;                                               \
    int64_t gs_fs_nstks_ = gs_nstks;                                               \
    GS_FS_ENTRY_SAVE()                                                             \
    gs_stks = gs_fs_trap_stks;                                                     \
    gs_nstks = gs_fs_trap_nstks;                                                   \
    gs_fs_entry_limit = gs_fs_limit_below(GS_SP(), GS_FS_TRAP_STACK - (w), gs_fs_depth ? gs_fs_lim_ : 0); \
    GS_SET_STACK_LIMIT(gs_fs_entry_limit);                                         \
    GS_FS_FENCE();                                                                 \
    gs_fs_depth = 1;                                                               \
    GS_FS_EXTERN_OUT();
#define GS_FS_TRAP_LEAVE()                                                         \
    ((void)(gs_fs_noret_ && (gs_panic("a trap fn returned to Honk code it stopped outside an extern call"), 0)), \
     GS_FS_EXTERN_IN(), gs_stks = gs_fs_stks_, gs_nstks = gs_fs_nstks_, GS_FS_ENTRY_RESTORE())

/* The trap block: as many data stacks as the main block, reserved as the
   program starts (when it has a trap fn). */
static GS_UNUSED void gs_fs_trap_block(int64_t n) {
    gs_stack *s = gs_stks;
    int64_t k = gs_nstks;
    gs_stack_block(n);
    gs_fs_trap_stks = gs_stks;
    gs_fs_trap_nstks = gs_nstks;
    gs_stks = s;
    gs_nstks = k;
}

/* ---- data stack regions ---- */
static size_t gs_fs_reserve;
static size_t gs_fs_hi0;

GS_API void gs_register_syms(const gs_fn_sym *syms, int64_t count) {
    (void)syms;
    (void)count;
}
GS_API int64_t gs_hardware_threads(void) { return 1; }

GS_API void gs_rt_start(int argc, char **argv, uint64_t reserve, uint64_t gap, uint64_t budget,
                        int64_t mainregions, int64_t workerregions) {
    (void)argc;
    (void)argv;
    (void)gap;
    (void)budget;
    (void)workerregions;
    gs_fs_reserve = (size_t)((reserve + 4095) & ~4095ull);
    if (mainregions > 0 && (uint64_t)mainregions > (gs_fs_hi - gs_fs_lo) / gs_fs_reserve)
        gs_panic("GS_FS_POOL holds fewer data stacks of GS_STACK_RESERVE bytes than the program needs");
    gs_fs_hi0 = gs_fs_hi;
    gs_fs_entry_limit = gs_fs_limit_below(GS_SP(), GS_FS_HOST_STACK - 4096, 0); /* honk_init's frame, its calls to here */
    gs_fs_depth = 1; /* honk_init is an entry until it returns */
    GS_SET_STACK_LIMIT(gs_fs_entry_limit);
}
GS_API uint8_t *gs_reserve_region(gs_stack *stack) {
    if (gs_fs_hi - gs_fs_lo < gs_fs_reserve) gs_panic("GS_FS_POOL has no room for another data stack");
    gs_fs_hi -= gs_fs_reserve;
    stack->end = gs_fs_pool + gs_fs_hi + gs_fs_reserve - GS_FS_DS_SLACK;
    return gs_fs_pool + gs_fs_hi;
}
GS_API void gs_stack_stats(int64_t stacks) { (void)stacks; }
GS_API void gs_release_regions(void) { gs_fs_hi = gs_fs_hi0; }
GS_API int64_t gs_regions_push(int64_t n) { (void)n; return (int64_t)gs_fs_hi; } /* gs_program_block's */
GS_API void gs_regions_pop(int64_t mark, int64_t n) { (void)n; gs_fs_hi = (size_t)mark; }
GS_API void gs_rt_stop(void) {
    gs_fs_hi = gs_fs_hi0;
    free(gs_fs_trap_stks);
    gs_fs_trap_stks = NULL, gs_fs_trap_nstks = 0;
}
