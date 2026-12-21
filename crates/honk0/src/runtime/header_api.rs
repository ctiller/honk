pub const RUNTIME_H_API: &str = r#####"
     : (int64_t)(a) / (int64_t)(b))
/* i64.min % -1 would trap, and is exactly 0 as every x % -1 is. */
#define gs_mod_i64(t, a, b, f, l) \
    ((void)(t), (int64_t)(b) == 0 ? (gs_divfail((f), (l)), (int64_t)0) \
     : (int64_t)(b) == -1 ? (int64_t)0 \
     : (int64_t)(a) % (int64_t)(b))

#if GS_DEBUG
#define GS_DIVOPS_S(SFX, T, MIN, MAX) \
static GS_UNUSED T gs_div_##SFX(T a, T b, const char *file, int line) { \
    if (b == 0) gs_divfail(file, line); \
    int64_t r = (int64_t)a / (int64_t)b; \
    if (r < (MIN) || r > (MAX)) gs_ovf(a, "/", b, #SFX, file, line); \
    return (T)r; }
GS_DIVOPS_S(i8, int8_t, -128, 127)
GS_DIVOPS_S(i16, int16_t, -32768, 32767)
GS_DIVOPS_S(i32, int32_t, INT32_MIN, INT32_MAX)
#else
#define gs_div_i8(a, b, f, l)  GS_DIVS(int8_t, a, b, f, l)
#define gs_div_i16(a, b, f, l) GS_DIVS(int16_t, a, b, f, l)
#define gs_div_i32(a, b, f, l) GS_DIVS(int32_t, a, b, f, l)
#endif

#if GS_DEBUG

/* Signed narrow types (8/16/32 bits): 64-bit signed math covers every
   intermediate result. */
#define GS_INTOPS_S(SFX, T, MIN, MAX, BITS) \
static GS_INLINE GS_UNUSED T gs_add_##SFX(T a, T b, const char *file, int line) { \
    int64_t r = (int64_t)a + (int64_t)b; \
    if (r < MIN || r > MAX) gs_ovf(a, "+", b, #SFX, file, line); \
    return (T)r; } \
static GS_INLINE GS_UNUSED T gs_sub_##SFX(T a, T b, const char *file, int line) { \
    int64_t r = (int64_t)a - (int64_t)b; \
    if (r < MIN || r > MAX) gs_ovf(a, "-", b, #SFX, file, line); \
    return (T)r; } \
static GS_INLINE GS_UNUSED T gs_mul_##SFX(T a, T b, const char *file, int line) { \
    int64_t r = (int64_t)a * (int64_t)b; \
    if (r < MIN || r > MAX) gs_ovf(a, "*", b, #SFX, file, line); \
    return (T)r; } \
static GS_INLINE GS_UNUSED T gs_neg_##SFX(T a, const char *file, int line) { \
    int64_t r = -(int64_t)a; \
    if (r < MIN || r > MAX) gs_ovf_neg(a, #SFX, file, line); \
    return (T)r; } \
static GS_INLINE GS_UNUSED T gs_shl_##SFX(T a, int64_t n) { \
    return (T)((uint64_t)a << (n & (BITS - 1))); } \
static GS_INLINE GS_UNUSED T gs_shr_##SFX(T a, int64_t n) { \
    return (T)((int64_t)a >> (n & (BITS - 1))); }

/* Unsigned types wrap modulo 2^width by definition (§6.2) in every build:
   plain C unsigned arithmetic, truncated back to the width. */
#define GS_INTOPS_U(SFX, T, MAX, BITS) \
static GS_INLINE GS_UNUSED T gs_add_##SFX(T a, T b) { return (T)(a + b); } \
static GS_INLINE GS_UNUSED T gs_sub_##SFX(T a, T b) { return (T)(a - b); } \
static GS_INLINE GS_UNUSED T gs_mul_##SFX(T a, T b) { return (T)((uint64_t)a * (uint64_t)b); } \
static GS_INLINE GS_UNUSED T gs_shl_##SFX(T a, int64_t n) { \
    return (T)((uint64_t)a << (n & (BITS - 1))); } \
static GS_INLINE GS_UNUSED T gs_shr_##SFX(T a, int64_t n) { \
    return (T)((uint64_t)a >> (n & (BITS - 1))); }

GS_INTOPS_S(i8,  int8_t,  -128, 127, 8)
GS_INTOPS_S(i16, int16_t, -32768, 32767, 16)
GS_INTOPS_S(i32, int32_t, INT32_MIN, INT32_MAX, 32)
GS_INTOPS_U(u8,  uint8_t,  255u, 8)
GS_INTOPS_U(u16, uint16_t, 65535u, 16)
GS_INTOPS_U(u32, uint32_t, 4294967295u, 32)

/* The 64-bit types detect overflow on the value itself. */
static GS_INLINE GS_UNUSED int64_t gs_add_i64(int64_t a, int64_t b, const char *file, int line) {
    int64_t r = (int64_t)((uint64_t)a + (uint64_t)b);
    if (((a ^ r) & (b ^ r)) < 0) gs_ovf(a, "+", b, "i64", file, line);
    return r;
}
static GS_INLINE GS_UNUSED int64_t gs_sub_i64(int64_t a, int64_t b, const char *file, int line) {
    int64_t r = (int64_t)((uint64_t)a - (uint64_t)b);
    if (((a ^ b) & (a ^ r)) < 0) gs_ovf(a, "-", b, "i64", file, line);
    return r;
}
static GS_INLINE GS_UNUSED int64_t gs_mul_i64(int64_t a, int64_t b, const char *file, int line) {
    int64_t r = (int64_t)((uint64_t)a * (uint64_t)b);
    if (a && b &&
        ((a == -1 && b == INT64_MIN) || (b == -1 && a == INT64_MIN) || r / b != a))
        gs_ovf(a, "*", b, "i64", file, line);
    return r;
}
static GS_INLINE GS_UNUSED int64_t gs_neg_i64(int64_t a, const char *file, int line) {
    if (a == INT64_MIN) gs_ovf_neg(a, "i64", file, line);
    return (int64_t)(0u - (uint64_t)a);
}
static GS_INLINE GS_UNUSED int64_t gs_shl_i64(int64_t a, int64_t n) {
    return (int64_t)((uint64_t)a << (n & 63));
}
static GS_INLINE GS_UNUSED int64_t gs_shr_i64(int64_t a, int64_t n) { return a >> (n & 63); }
static GS_INLINE GS_UNUSED uint64_t gs_add_u64(uint64_t a, uint64_t b) { return a + b; }
static GS_INLINE GS_UNUSED uint64_t gs_sub_u64(uint64_t a, uint64_t b) { return a - b; }
static GS_INLINE GS_UNUSED uint64_t gs_mul_u64(uint64_t a, uint64_t b) { return a * b; }
static GS_INLINE GS_UNUSED uint64_t gs_shl_u64(uint64_t a, int64_t n) { return a << (n & 63); }
static GS_INLINE GS_UNUSED uint64_t gs_shr_u64(uint64_t a, int64_t n) { return a >> (n & 63); }

#else  /* GS_DEBUG=0: each operation is the expression the function returned */

#define gs_add_i8(a, b, f, l)  ((int8_t)((int64_t)(a) + (int64_t)(b)))
#define gs_sub_i8(a, b, f, l)  ((int8_t)((int64_t)(a) - (int64_t)(b)))
#define gs_mul_i8(a, b, f, l)  ((int8_t)((int64_t)(a) * (int64_t)(b)))
#define gs_neg_i8(a, f, l)     ((int8_t)(-(int64_t)(a)))
#define gs_shl_i8(a, n)  ((int8_t)((uint64_t)(a) << ((n) & 7)))
#define gs_shr_i8(a, n)  ((int8_t)((int64_t)(a) >> ((n) & 7)))

#define gs_add_i16(a, b, f, l) ((int16_t)((int64_t)(a) + (int64_t)(b)))
#define gs_sub_i16(a, b, f, l) ((int16_t)((int64_t)(a) - (int64_t)(b)))
#define gs_mul_i16(a, b, f, l) ((int16_t)((int64_t)(a) * (int64_t)(b)))
#define gs_neg_i16(a, f, l)    ((int16_t)(-(int64_t)(a)))
#define gs_shl_i16(a, n) ((int16_t)((uint64_t)(a) << ((n) & 15)))
#define gs_shr_i16(a, n) ((int16_t)((int64_t)(a) >> ((n) & 15)))

#define gs_add_i32(a, b, f, l) ((int32_t)((int64_t)(a) + (int64_t)(b)))
#define gs_sub_i32(a, b, f, l) ((int32_t)((int64_t)(a) - (int64_t)(b)))
#define gs_mul_i32(a, b, f, l) ((int32_t)((int64_t)(a) * (int64_t)(b)))
#define gs_neg_i32(a, f, l)    ((int32_t)(-(int64_t)(a)))
#define gs_shl_i32(a, n) ((int32_t)((uint64_t)(a) << ((n) & 31)))
#define gs_shr_i32(a, n) ((int32_t)((int64_t)(a) >> ((n) & 31)))

#define gs_add_u8(a, b)  ((uint8_t)((a) + (b)))
#define gs_sub_u8(a, b)  ((uint8_t)((a) - (b)))
#define gs_mul_u8(a, b)  ((uint8_t)((uint64_t)(a) * (uint64_t)(b)))
#define gs_shl_u8(a, n)  ((uint8_t)((uint64_t)(a) << ((n) & 7)))
#define gs_shr_u8(a, n)  ((uint8_t)((uint64_t)(a) >> ((n) & 7)))

#define gs_add_u16(a, b) ((uint16_t)((a) + (b)))
#define gs_sub_u16(a, b) ((uint16_t)((a) - (b)))
#define gs_mul_u16(a, b) ((uint16_t)((uint64_t)(a) * (uint64_t)(b)))
#define gs_shl_u16(a, n) ((uint16_t)((uint64_t)(a) << ((n) & 15)))
#define gs_shr_u16(a, n) ((uint16_t)((uint64_t)(a) >> ((n) & 15)))

#define gs_add_u32(a, b) ((uint32_t)((a) + (b)))
#define gs_sub_u32(a, b) ((uint32_t)((a) - (b)))
#define gs_mul_u32(a, b) ((uint32_t)((uint64_t)(a) * (uint64_t)(b)))
#define gs_shl_u32(a, n) ((uint32_t)((uint64_t)(a) << ((n) & 31)))
#define gs_shr_u32(a, n) ((uint32_t)((uint64_t)(a) >> ((n) & 31)))

#define gs_add_i64(a, b, f, l) ((int64_t)((uint64_t)(a) + (uint64_t)(b)))
#define gs_sub_i64(a, b, f, l) ((int64_t)((uint64_t)(a) - (uint64_t)(b)))
#define gs_mul_i64(a, b, f, l) ((int64_t)((uint64_t)(a) * (uint64_t)(b)))
#define gs_neg_i64(a, f, l)    ((int64_t)(0u - (uint64_t)(a)))
#define gs_shl_i64(a, n) ((int64_t)((uint64_t)(a) << ((n) & 63)))
#define gs_shr_i64(a, n) ((int64_t)((a) >> ((n) & 63)))

#define gs_add_u64(a, b) ((uint64_t)((a) + (b)))
#define gs_sub_u64(a, b) ((uint64_t)((a) - (b)))
#define gs_mul_u64(a, b) ((uint64_t)((a) * (b)))
#define gs_shl_u64(a, n) ((uint64_t)((a) << ((n) & 63)))
#define gs_shr_u64(a, n) ((uint64_t)((a) >> ((n) & 63)))

#endif  /* GS_DEBUG */

/* Unsigned division by a divisor a loop does not change, in libdivide's
   form: computed once before the loop (gs_divu_gen), x / d is then the high
   half of a product, adjusted where GS_DIVU_ADD is in `more` and shifted
   (gs_divu_q). A zero divisor, and a C compiler without 128-bit products,
   get GS_DIVU_NONE, and their divisions the plain operator, which reports a
   zero divisor where the division is. */
#define GS_DIVU_NONE 255
#define GS_DIVU_ADD 64
#define GS_DIVU_SHIFT 63
#if defined(__TINYC__)
#define GS_HAVE_U128 0
#elif defined(__SIZEOF_INT128__)
#define GS_HAVE_U128 1
__extension__ typedef unsigned __int128 gs_u128;
static GS_UNUSED uint64_t gs_mulhi_u64(uint64_t a, uint64_t b) {
    return (uint64_t)(((gs_u128)a * b) >> 64);
}
/* (hi * 2^64) / d and its remainder, for hi < d. Clang targeting the
   Microsoft ABI links no 128-bit division routine, so x86-64 divides with
   the instruction itself. */
static GS_UNUSED uint64_t gs_div128_u64(uint64_t hi, uint64_t d, uint64_t *rem) {
#if defined(__x86_64__)
    uint64_t q, r;
    __asm__("divq %[d]" : "=a"(q), "=d"(r) : [d] "r"(d), "a"((uint64_t)0), "d"(hi));
    *rem = r;
    return q;
#else
    gs_u128 n = (gs_u128)hi << 64;
    *rem = (uint64_t)(n % d);
    return (uint64_t)(n / d);
#endif
}
#elif defined(_MSC_VER) && _MSC_VER >= 1920 && defined(_M_X64)
#include <intrin.h>
#define GS_HAVE_U128 1
static GS_UNUSED uint64_t gs_mulhi_u64(uint64_t a, uint64_t b) { return __umulh(a, b); }
static GS_UNUSED uint64_t gs_div128_u64(uint64_t hi, uint64_t d, uint64_t *rem) {
    return _udiv128(hi, 0, d, rem);
}
#else
#define GS_HAVE_U128 0
#endif

static GS_UNUSED uint64_t gs_divu_gen(uint64_t d, uint8_t *more) {
#if GS_HAVE_U128
    int k = 63;
    uint64_t rem, m;
    if (d == 0) { *more = GS_DIVU_NONE; return 0; }
    while (!(d >> k)) k--;
    if (!(d & (d - 1))) { *more = (uint8_t)k; return 0; }
    /* floor(2^(64+k) / d), which fits since d > 2^k; then the smallest
       power that works, or the 65-bit form one past it. */
    m = gs_div128_u64((uint64_t)1 << k, d, &rem);
    if (d - rem < ((uint64_t)1 << k)) {
        *more = (uint8_t)k;
    } else {
        uint64_t twice = rem + rem;
        m += m;
        if (twice >= d || twice < rem) m++;
        *more = (uint8_t)(k | GS_DIVU_ADD);
    }
    return m + 1;
#else
    (void)d;
    *more = GS_DIVU_NONE;
    return 0;
#endif
}

static GS_UNUSED uint64_t gs_divu_q(uint64_t x, uint64_t magic, uint8_t more) {
#if GS_HAVE_U128
    uint64_t q;
    if (!magic) return x >> more;
    q = gs_mulhi_u64(magic, x);
    if (more & GS_DIVU_ADD) return (((x - q) >> 1) + q) >> (more & GS_DIVU_SHIFT);
    return q >> more;
#else
    (void)magic;
    return x >> more;   /* Never called: GS_DIVU_NONE takes the operator. */
#endif
}

/* The same for a dividend and divisor that fit in 32 bits, with a 32-bit
   magic: x / d is the high half of a 32x32 product, which a C compiler
   vectorizes where it keeps the 64x64 one scalar, and which needs no
   128-bit arithmetic, so only a zero divisor gets GS_DIVU_NONE. */
static GS_UNUSED uint32_t gs_divu32_gen(uint32_t d, uint8_t *more) {
    int k = 31;
    uint64_t n;
    uint32_t m, rem;
    if (d == 0) { *more = GS_DIVU_NONE; return 0; }
    while (!(d >> k)) k--;
    if (!(d & (d - 1))) { *more = (uint8_t)k; return 0; }
    n = (uint64_t)1 << (32 + k);
    m = (uint32_t)(n / d);
    rem = (uint32_t)(n % d);
    if (d - rem < ((uint32_t)1 << k)) {
        *more = (uint8_t)k;
    } else {
        uint32_t twice = rem + rem;
        m += m;
        if (twice >= d || twice < rem) m++;
        *more = (uint8_t)(k | GS_DIVU_ADD);
    }
    return m + 1;
}

static GS_UNUSED uint32_t gs_divu32_q(uint32_t x, uint32_t magic, uint8_t more) {
    uint32_t q;
    if (!magic) return x >> more;
    q = (uint32_t)(((uint64_t)magic * x) >> 32);
    if (more & GS_DIVU_ADD) return (((x - q) >> 1) + q) >> (more & GS_DIVU_SHIFT);
    return q >> more;
}

/* `as!` float-to-int: truncate toward zero, wrap modulo 2^64 (§6.3). Defined
   the same on every platform, unlike a raw C cast of an out-of-range value.
   A value lies in the i64 range exactly when its truncation does, and there
   the C cast truncates by itself (one hardware conversion, where trunc() is
   a libm call on baseline x86-64), so only NaN, the infinities and the
   values beyond the range take the wrap, out of line; the first two give 0.
   A freestanding unit, built without floating-point registers, has none of
   the float helpers: a float there fails to compile at its use. */
#ifndef GS_FREESTANDING
static GS_UNUSED GS_NOINLINE int64_t gs_f2iwrap_slow(double d) {
    if (d - d != 0.0) return 0; /* NaN or an infinity, where d - d is NaN */
    d = fmod(trunc(d), 18446744073709551616.0);
    if (d < 0) d += 18446744073709551616.0;
    return (int64_t)(uint64_t)d;
}
static GS_UNUSED int64_t gs_f2iwrap(double d) {
    if (d >= -9223372036854775808.0 && d < 9223372036854775808.0) return (int64_t)d;
    return gs_f2iwrap_slow(d);
}
#endif

/* `as` conversion checks (§6.3): abort under GS_DEBUG (the default) whenever the
   conversion would change the value, naming the value, the target type and
   the cast's file and line; identity/plain casts with GS_DEBUG=0, which drop all
   three unevaluated. A conversion to a float is a plain C cast in every build
   and has none. */
#if GS_DEBUG

static GS_UNUSED int64_t gs_rangechk(int64_t v, int64_t lo, int64_t hi, const char *type,
                           const char *file, int line) {
    if (v < lo || v > hi) gs_asfail_i("out of range", v, type, file, line);
    return v;
}
static GS_UNUSED uint64_t gs_rangechk_u(uint64_t v, uint64_t hi, const char *type, const char *file,
                              int line) {
    if (v > hi) gs_asfail_u("out of range", v, type, file, line);
    return v;
}
/* To a signed type or a narrower unsigned one, whose range is lo..hi. */
#ifndef GS_FREESTANDING
static GS_UNUSED int64_t gs_f2ichk(double d, int f32, int64_t lo, int64_t hi, const char *type,
                         const char *file, int line) {
    if (!(d >= -9223372036854775808.0 && d < 9223372036854775808.0))
        gs_asfail_f("out of range", d, f32, type, file, line);
    int64_t v = (int64_t)d;
    if (v < lo || v > hi) gs_asfail_f("out of range", d, f32, type, file, line);
    if ((double)v != d) gs_asfail_f("changes the value", d, f32, type, file, line);
    return v;
}
static GS_UNUSED uint64_t gs_f2uchk(double d, int f32, const char *file, int line) {
    if (!(d >= 0 && d < 18446744073709551616.0))
        gs_asfail_f("out of range", d, f32, "u64", file, line);
    uint64_t v = (uint64_t)d;
    if ((double)v != d) gs_asfail_f("changes the value", d, f32, "u64", file, line);
    return v;
}
#endif
#define GS_RANGE(v, lo, hi, t, f, l) gs_rangechk((v), (lo), (hi), (t), (f), (l))
#define GS_RANGE_U(v, hi, t, f, l)   gs_rangechk_u((v), (hi), (t), (f), (l))
#define GS_F2I(d, s, lo, hi, t, f, l) gs_f2ichk((d), (s), (lo), (hi), (t), (f), (l))
#define GS_F2U(d, s, f, l)            gs_f2uchk((d), (s), (f), (l))

#else

#define GS_RANGE(v, lo, hi, t, f, l) (v)
#define GS_RANGE_U(v, hi, t, f, l)   (v)
/* Deterministic truncation with GS_DEBUG=0 too. */
#define GS_F2I(d, s, lo, hi, t, f, l) gs_f2iwrap(d)
#define GS_F2U(d, s, f, l)            ((uint64_t)gs_f2iwrap(d))

#endif

/* ---------------------------------------------------------------------------
   Data stacks (§1.2, Appendix C.1/C.4): large reserved regions, committed on
   use, bump-pointer allocation, watermark restore on scope exit. Emitted code
   holds them per thread program via gs_stks (index = the hidden gs_sp
   argument plus a per-function constant); globals own dedicated stacks. The
   regions themselves, and what tells a fault in one from a crash, are the
   runtime's (runtime_impl.h). */

typedef struct {
    uint8_t *top;
#ifdef GS_FREESTANDING
    uint8_t *end;   /* the region's end: growth past it fails Check::capacity */
#endif
} gs_stack;

/* The program defines what goose.h gives C compiled on its own (gs_stack
   here, gs_rhdr, gs_rref and gs_bld_append after the generated types), so
   an --include header including it gets nothing more. */
#define GOOSE_H 1

/* Starts the runtime on main's thread: the program's arguments, each
   region's usable reservation and trailing guard gap, the address space
   budgeted for regions over the whole program, and the most regions the
   main program and any one worker hold (the compiler's static counts),
   which size their registries and give hardware_threads() its cap. */
GS_API void gs_rt_start(int argc, char **argv, uint64_t reserve, uint64_t gap,
                        uint64_t budget, int64_t mainregions, int64_t workerregions);
/* A fresh region, registered to the calling thread program. */
GS_API uint8_t *gs_reserve_region(gs_stack *stack);
/* A region its owner mapped and guards, registered to the calling thread
   program but never unmapped by the runtime; and the owner's unregistering
   of those starting in the n bytes from lo, before it unmaps them. */
GS_API void gs_track_region(gs_stack *stack, uint8_t *base, int64_t usable, int64_t size);
GS_API void gs_forget_regions(const uint8_t *lo, int64_t n);
/* Room for a block of n more regions in the calling thread program, a
   program's that a handle runs, and the regions held before it; and the
   release of those after mark, with the room (runtime_impl.h). */
GS_API int64_t gs_regions_push(int64_t n);
GS_API void gs_regions_pop(int64_t mark, int64_t n);
/* The calling thread program's stack use, on stderr (GS_STACK_STATS):
   `stacks` is how many of its indexed data stacks exist. */
GS_API void gs_stack_stats(int64_t stacks);
/* Releases every region of the calling thread program, and what else the
   runtime keeps for its thread. */
GS_API void gs_release_regions(void);
/* Ends the main program, gs_rt_start's inverse, for a host that may start
   a program again in this process (goose_exit): releases its regions, and
   what handled faults before the runtime started does again. A thread
   program still running is a runtime error. */
GS_API void gs_rt_stop(void);

/* ---------------------------------------------------------------------------
   Dynamic externs (§7.10): the shared libraries the program's extern blocks
   name, and the functions it calls through them, bound by name as the
   program starts (docs/design/dynamic_externs.md). */

/* A library: the name its block gives, from which the platform derives
   its spelling (name.dll, libname.dylib, libname.so). */
typedef struct gs_dllib {
    const char *name;
} gs_dllib;
/* One function: its library's index in the table, the symbol the library
   is asked for, and the pointer the generated code calls through. */
typedef struct gs_dlbind {
    int32_t lib;
    const char *sym;
    void **slot;
} gs_dlbind;
/* Opens each library once and fills every slot, on the main thread before
   the globals are initialized. A library that does not load, or a symbol it
   does not have, is a runtime error naming both. */
GS_API void gs_dl_bind(const gs_dllib *libs, int64_t nlibs, const gs_dlbind *binds,
                       int64_t nbinds);

/* ---------------------------------------------------------------------------
   Threads and typed queues (§11.2), runtime_threads.h. */

GS_API int64_t gs_hardware_threads(void);
#if GS_NEED_THREADS || defined(GS_SEPARATE_RUNTIME)
/* Runs run(entry, args) and then release() on a new thread, args a copy of
   argsize bytes, and returns the worker's id. In a contained worker an
   abort ends run early. */
GS_API int64_t gs_thread_start(void (*run)(void (*)(uint8_t *), uint8_t *),
                               void (*release)(void), void (*entry)(uint8_t *),
                               const void *args, int64_t argsize, int contained);
/* Whether the worker returned rather than aborted, once it has ended. Where
   `msg` is not NULL, the first such wait for a worker that aborted takes its
   message: `msg` and `len` are set to it, which the caller frees with
   gs_free_msg, or to NULL and no bytes. */
GS_API uint8_t gs_thread_wait(int64_t id, uint8_t **msg, int64_t *len,
                               const char *file, int line);
GS_API void gs_free_msg(uint8_t *msg);
#endif

/* One queue per flat element type the program uses (the compiler emits a
   gs_queue global per type, which main sets up before anything can use it).
   Values are contiguous byte images: gs_qget, gs_qwait and gs_qpoll return a
   malloc'd node the caller copies from and frees, gs_qwait and gs_qpoll NULL
   when nothing came. gs_qput returns 0, queueing nothing, when the queue is
   at its limit. */
typedef struct gs_qnode {
    struct gs_qnode *next;
    int64_t size;
    /* Value bytes follow the header. */
} gs_qnode;

typedef struct gs_qstate *gs_queue;
#define GS_QUEUE_INIT NULL

#if GS_NEED_THREADS || defined(GS_SEPARATE_RUNTIME)
GS_API void gs_qinit(gs_queue *q);
GS_API uint8_t gs_qput(gs_queue *q, const void *data, int64_t size);
GS_API gs_qnode *gs_qget(gs_queue *q);
GS_API gs_qnode *gs_qwait(gs_queue *q, int64_t ms);
GS_API gs_qnode *gs_qpoll(gs_queue *q);
GS_API void gs_qlimit(gs_queue *q, int64_t n, const char *file, int line);
/* Frees a queue and the messages left in it, once no thread program can
   use it (goose_exit); gs_qinit makes it again. */
GS_API void gs_qfree(gs_queue *q);
#endif

#ifndef GS_RUNTIME_OBJECT

/* The linkage of the program's own statics below: a program compiled as
   several C units defines them in one unit and declares them extern in the
   others (honkc's driver/stage_split.honk). */
#ifndef GS_PROGRAM_STATE
#define GS_PROGRAM_STATE static
#endif

/* The current thread program's stack block: every stack the compiler
   counted for it, reserved as the program starts (gs_stack_block).
   gs_sp-relative indices resolve through it. */
GS_PROGRAM_STATE GS_TLS gs_stack *gs_stks;
GS_PROGRAM_STATE GS_TLS int64_t gs_nstks;

#define GS(i) (&gs_stks[i])

static GS_UNUSED void gs_stack_init(gs_stack *s) {
    s->top = gs_reserve_region(s);
}

/* The calling thread program's block of n stacks, each with its region:
   main's from gs_rt_init, a worker's from its entry thunk. */
static GS_UNUSED void gs_stack_block(int64_t n) {
    gs_stks = (gs_stack *)calloc((size_t)(n > 0 ? n : 1), sizeof(gs_stack));
    if (!gs_stks) gs_panic("out of memory allocating stack block");
    for (int64_t i = 0; i < n; i++) gs_stack_init(&gs_stks[i]);
    gs_nstks = n;
}

/* A program a handle runs (language §11.3) runs on stacks of its own: its
   wrapper opens a block of n for it, from which its gs_sp counts, and
   closes it as the program returns, or, as a defer frame of the wrapper's,
   as an abort out of it unwinds; the caller's block is put back then. */
typedef struct {
    gs_stack *stks;
    int64_t nstks, mark, n;
} gs_block_save;

static GS_UNUSED void gs_program_block(gs_block_save *b, int64_t n) {
    b->stks = gs_stks;
    b->nstks = gs_nstks;
    b->n = n;
    b->mark = gs_regions_push(n);
    gs_stack_block(n);
}

static GS_UNUSED void gs_program_block_end(void *v) {
    gs_block_save *b = (gs_block_save *)v;
    free(gs_stks);
    gs_regions_pop(b->mark, b->n);
    gs_stks = b->stks;
    gs_nstks = b->nstks;
}

/* The compiler passes the main program's stack count and the most regions
   it and any one worker hold: their stacks plus the dedicated ones of the
   globals and of a worker's arguments. */
static GS_UNUSED void gs_rt_init(int argc, char **argv, int64_t mainstacks, int64_t mainregions,
                       int64_t workerregions) {
    gs_rt_start(argc, argv, GS_STACK_RESERVE, GS_STACK_GAP, GS_STACK_BUDGET, mainregions,
                workerregions);
    gs_stack_block(mainstacks);
}

/* What a thread program reports as it ends under GS_STACK_STATS. */
static GS_UNUSED void gs_rt_stats(void) {
#if GS_STACK_STATS
    gs_stack_stats(gs_nstks);
#endif
}

#if GS_NEED_THREADS
/* A worker's thread program: its entry thunk opens the stack block, whose
   count the compiler knows; it uses the program's one globals instance. */
static GS_UNUSED void gs_thread_run(void (*entry)(uint8_t *), uint8_t *args) {
    entry(args);
    gs_rt_stats();
}

/* What the thread program holds once it has returned or aborted; the
   runtime releases the regions after this. */
static GS_UNUSED void gs_thread_release(void) {
    free(gs_stks);
    gs_stks = NULL;
    gs_nstks = 0;
}

static GS_UNUSED int64_t gs_thread_spawn(void (*entry)(uint8_t *), const void *args, int64_t argsize,
                               int contained) {
    return gs_thread_start(gs_thread_run, gs_thread_release, entry, args, argsize, contained);
}
#endif

#endif  /* GS_RUNTIME_OBJECT */

/* The size of a span tree's node (runtime_impl.h), which std's slice_pool
   keeps on a node[>..]. */

#define GS_SPAN_NODE 512

/* ---------------------------------------------------------------------------
   varint (§3.6): ULEB128; struct/payload/offset values additionally zigzag. */

static GS_UNUSED int64_t gs_uleb_read(const uint8_t *p) {
    uint64_t v = 0;
    int shift = 0;
    for (;;) {
        uint8_t b = *p++;
        v |= (uint64_t)(b & 0x7f) << shift;
        if (!(b & 0x80)) return (int64_t)v;
        shift += 7;
    }
}

static GS_UNUSED int64_t gs_uleb_size(const uint8_t *p) {
    const uint8_t *q = p;
    while (*q & 0x80) q++;
    return (int64_t)(q - p) + 1;
}

/* An inline array's length prefix is one byte unless the array holds 128
   elements or more, so the two macros below are what the compiler emits for
   it: a load, a test, and the byte. The continuation is a call the caller's
   loop does not contain, and reaching it means there is a large array to
   walk, against which the call costs nothing. Both read the pointer twice,
   which the emitting sites already assume (they form the element address
   from the same text). A varint *value*, by contrast, is whatever the
   program stored, so scalar fields and relative offsets keep the loop above
   inline, where the compilers peel the first byte themselves. */

static GS_UNUSED GS_NOINLINE int64_t gs_uleb_read_slow(const uint8_t *p) {
    return gs_uleb_read(p);
}

static GS_UNUSED GS_NOINLINE int64_t gs_uleb_size_slow(const uint8_t *p) {
    return gs_uleb_size(p);
}

#define GS_ULEB_READ(p) ((*(p) & 0x80) ? gs_uleb_read_slow(p) : (int64_t)*(p))
#define GS_ULEB_SIZE(p) ((*(p) & 0x80) ? gs_uleb_size_slow(p) : (int64_t)1)

static GS_UNUSED int64_t gs_uleb_write(uint8_t *p, uint64_t v) {
    uint8_t *q = p;
    for (;;) {
        uint8_t b = v & 0x7f;
        v >>= 7;
        if (v) *q++ = b | 0x80; else { *q++ = b; break; }
    }
    return (int64_t)(q - p);
}

static GS_UNUSED int64_t gs_zig_read(const uint8_t *p) {
    uint64_t u = (uint64_t)gs_uleb_read(p);
    return (int64_t)((u >> 1) ^ (0u - (u & 1)));
}

static GS_UNUSED int64_t gs_zig_write(uint8_t *p, int64_t v) {
    return gs_uleb_write(p, ((uint64_t)v << 1) ^ (uint64_t)(v >> 63));
}

/* ---------------------------------------------------------------------------
   Verified loading (docs/design/serialization.md): what the generated
   gs_verify_<T> walkers are built from. The bytes are untrusted until the
   walk finishes, so every read here is bounded by the image end and reports
   a malformed encoding instead of running past it. */

/* The ULEB128 at p, or 0 if it runs past `end`, past ten bytes, or carries
   payload bits above the 64th, or is not shortest. The result is the byte count. */
static GS_UNUSED int64_t gs_uleb_check(const uint8_t *p, const uint8_t *end, uint64_t *out) {
    uint64_t v = 0;
    int shift = 0;
    const uint8_t *q = p;
    for (;;) {
        uint8_t b;
        if (q >= end) return 0;
        b = *q++;
        if (shift > 63 || (shift == 63 && (b & 0x7e))) return 0;
        v |= (uint64_t)(b & 0x7f) << shift;
        if (!(b & 0x80)) {
            if (shift && !b) return 0;  /* Redundant high zero group. */
            break;
        }
        shift += 7;
    }
    *out = v;
    return (int64_t)(q - p);
}

/* The same for a signed (zigzag) varint: a value field or a self-relative
   offset of varint width (3.6). */
static GS_UNUSED int64_t gs_zig_check(const uint8_t *p, const uint8_t *end, int64_t *out) {
    uint64_t u = 0;
    int64_t k = gs_uleb_check(p, end, &u);
    if (k) *out = (int64_t)((u >> 1) ^ (0u - (u & 1)));
    return k;
}

/* Element starts, one bit per image byte: the framing pass sets them and the
   link pass asks whether an offset is one. Only images of variable-size
   elements need it -- for fixed ones a start is a multiple of the size. The
   bitmap is one data stack's worth of scratch, so the largest image that can
   be verified is eight times a stack's reservation; from_bytes rejects a
   larger one rather than growing into the guard region. */
#define GS_BM_SET(bm, i) ((bm)[(uint64_t)(i) >> 3] |= (uint8_t)(1u << ((i) & 7)))
#define GS_BM_GET(bm, i) (((bm)[(uint64_t)(i) >> 3] >> ((i) & 7)) & 1)
#define GS_BM_MAX ((int64_t)(GS_STACK_RESERVE))

/* An image is little-endian by definition (serialization.md 7), which every
   target this compiles for is. The test is a constant to any optimizer; it is
   here so that a big-endian host fails loudly instead of writing bytes that
   only it can read back. */
static GS_UNUSED int gs_is_le(void) {
    const uint16_t one = 1;
    return *(const uint8_t *)&one == 1;
}

/* ---------------------------------------------------------------------------
   Text forms (§3.7): the gs_fmt_* functions write a value's text at dst and
   return the byte count (at most GS_FMT_MAX); print/str/format are built on
   them. A float takes the shortest form that still round-trips. */

#define GS_FMT_MAX 32

GS_API int64_t gs_fmt_i64(uint8_t *dst, int64_t v);
GS_API int64_t gs_fmt_u64(uint8_t *dst, uint64_t v);
GS_API int64_t gs_fmt_f64(uint8_t *dst, double v);
GS_API int64_t gs_fmt_f32(uint8_t *dst, float v);
GS_API int64_t gs_fmt_bool(uint8_t *dst, int64_t v);
/* A u8 array inside an aggregate: quoted, with the escapes Goose reads. */
GS_API int64_t gs_fmt_quoted(uint8_t *dst, const uint8_t *s, int64_t n);

/* print(...) (§3.7): the whole line, rendered first, in one write. */
GS_API void gs_out_bytes(const uint8_t *p, int64_t len);

/* Byte search behind std's find_any and find_pair (runtime_impl.h): the
   first i < n with p[i] in the set, or with p[i] in a and p[i + d] in b
   (i + d < n); -1 if there is none. A set is std's ByteSet. */
GS_API int64_t gs_scan_any(const uint8_t *p, int64_t n, const void *set);
GS_API int64_t gs_scan_pair(const uint8_t *p, int64_t n, const void *a, int64_t d,
                            const void *b);
/* Experimental source-counter profiles; only instrumented builds call these. */
GS_API void *gs_coverage_open(const unsigned char *manifest, size_t len, size_t count);
GS_API void gs_coverage_hit(void *state, size_t id);
GS_API void gs_coverage_close(void *state);

"#####;
