pub const RUNTIME_H_DEFS: &str = r#####"
/* Goose runtime — the part every compiler-generated C file starts with.
   Plain C99 (+ #pragma pack, alignment typedefs); compiles with MSVC,
   gcc, clang, and tcc. Kept deliberately small: per-operation behavior (push,
   indexing, field access) is emitted inline by the compiler; only genuinely
   shared machinery lives in the runtime (data stacks, varints, printing,
   aborts, threads/queues, byte search).

   This file holds what a program's own translation unit needs: types,
   macros, the configuration, the helpers that must inline (arithmetic,
   checks, varints), the data stack state the emitted code reads, and
   declarations of the rest. That rest (runtime_impl.h,
   runtime_threads.h, and runtime_os.h after runtime_ext.h) needs the
   platform's headers, which no program's unit includes, and is built one
   of two ways:

   - Standalone (`goose --standalone`): one translation
     unit holds it all, and everything the runtime defines is static.
   - Separate (JIT and `goose -o`'s default): the program's unit declares the rest
     extern (GS_SEPARATE_RUNTIME), and `goose --emit-runtime` writes it out
     as a C file of its own (GS_RUNTIME_OBJECT), compiled once and linked
     with every program. JIT uses the same interface to the runtime built
     into Goose. That object takes no configuration of its own: the
     program hands it the data stack sizes as it starts (gs_rt_init), it
     always supports threads, and it holds the checks of debug and release
     builds alike, so one object serves every program a compiler emits.
     GS_RUNTIME_VERSION names gs_rt_start after the runtime's text, so a
     program linked with another compiler's runtime fails to link. */

/* SRW locks, condition variables, and GetTickCount64 require Windows Vista.
   Set the target before any system header can supply an older default. */
#ifdef _WIN32
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0600
#elif _WIN32_WINNT < 0x0600
#error "Goose requires Windows Vista or later (_WIN32_WINNT >= 0x0600)"
#endif
#endif

/* The OS layer (runtime_os.h) opens files on Windows with _wfopen, which the
   Microsoft CRT deprecates in favour of its own _s variant. */
#ifndef _CRT_SECURE_NO_WARNINGS
#define _CRT_SECURE_NO_WARNINGS 1
#endif

/* The POSIX and BSD declarations the runtime uses (sigaltstack, stack_t,
   MAP_ANONYMOUS, ...) are what glibc's headers declare by default, but a
   strict ISO mode (-std=c11, -std=c23) hides them unless this comes before
   the first system header. */
#if !defined(_WIN32) && !defined(_DEFAULT_SOURCE)
#define _DEFAULT_SOURCE 1
#endif

#ifndef GS_EMBEDDED_JIT
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <stdio.h>
#include <stdlib.h>
#include <math.h>
#endif

/* Goose values can start at any byte, including scalars reached through a
   reference or slice. GCC and Clang must retain that alignment on the
   pointee type, even after taking a packed member's address. MSVC and
   TinyCC already permit these accesses on the supported targets. The
   aliases keep the underlying C types and their calling conventions. */
#if (defined(__GNUC__) || defined(__clang__)) && !defined(__TINYC__)
#define GS_ALIGN1 __attribute__((aligned(1)))
#else
#define GS_ALIGN1
#endif
typedef int16_t gs_i16 GS_ALIGN1;
typedef int32_t gs_i32 GS_ALIGN1;
typedef int64_t gs_i64 GS_ALIGN1;
typedef uint16_t gs_u16 GS_ALIGN1;
typedef uint32_t gs_u32 GS_ALIGN1;
typedef uint64_t gs_u64 GS_ALIGN1;
typedef float gs_f32 GS_ALIGN1;
typedef double gs_f64 GS_ALIGN1;

/* Every float operation rounds on its own. A C compiler may otherwise
   contract a multiply and an add into one fused rounding wherever the target
   has FMA (arm64, and x86-64 once AVX-512 or -march=native turns it on):
   clang within one expression, gcc across statements too. The program would
   then print other digits there than TinyCC and other targets give it. */
#if defined(__clang__)
#pragma clang fp contract(off)
#elif defined(__GNUC__) && !defined(__TINYC__)
#pragma GCC optimize("fp-contract=off")
#elif defined(_MSC_VER)
#pragma fp_contract(off)
#endif

/* The function a dynamic extern is called through (§7.10). Its pointer has
   the Goose declaration's C types, which match the library's in layout but
   not in name (struct Point_g for the library's Point), so clang's
   -fsanitize=function would report a call that the ABI makes sound. */
#if defined(__clang__)
#define GS_DL_CALL __attribute__((no_sanitize("function")))
#else
#define GS_DL_CALL
#endif

#ifndef GS_NEED_THREADS
#define GS_NEED_THREADS 0
#endif
#ifndef GS_DEBUG
#define GS_DEBUG 0          /* 1: overflow, `as` range, and tag checks (§9.3). */
#endif

/* Configuration; all overridable from the compile command line. */
/* The most data stacks the compiler lets one thread program use at once:
   a static count past this is a compile error. The runtime takes the
   counts from the program and never checks this itself. */
#ifndef GS_MAX_STACKS
#define GS_MAX_STACKS 1024
#endif
#ifndef GS_STACK_RESERVE
#define GS_STACK_RESERVE (2048ull << 20)  /* Address space reserved per stack. */
#endif
#ifndef GS_STACK_GAP
#define GS_STACK_GAP (1ull << 20)   /* Unmapped tail so runaway growth aborts. */
#endif
/* The address space the program means to spend on data stack regions over
   every thread program at once, which is what caps hardware_threads()
   (§11.2): the regions it holds, less the main program's, divided by a
   worker's. Not enforced at reservation; what the platform refuses is
   retried smaller (gs_reserve_region). */
#ifndef GS_STACK_BUDGET
#define GS_STACK_BUDGET (32ull << 40)
#endif
#ifndef GS_STACK_STATS
#define GS_STACK_STATS 0    /* 1: each thread program reports its stack use as it ends. */
#endif
/* §10.4 caps a stack reservation at 2^48 bytes, which is what lets the
   compiler treat every size, count and index as fitting in 48 bits: the
   guard region enforces it, so no growth path needs its own check. */
#if GS_STACK_RESERVE > (1ull << 48)
#error "GS_STACK_RESERVE exceeds the 2^48 limit (goose_spec.md 10.4)"
#endif

#ifdef _MSC_VER
#define GS_NORETURN __declspec(noreturn)
#define GS_NOINLINE __declspec(noinline)
#else
#define GS_NORETURN __attribute__((noreturn))
#define GS_NOINLINE __attribute__((noinline))
#endif
/* Inlined at every call: the byte search's helpers (runtime_impl.h), and a
   function Goose wanted to inline but could not (FnSpec::cinline). */
#if defined(__GNUC__) || defined(__clang__)
#define GS_INLINE __attribute__((always_inline)) inline
#elif defined(_MSC_VER)
#define GS_INLINE __forceinline
#else
#define GS_INLINE inline
#endif

#if GS_NEED_THREADS
#ifdef _MSC_VER
#define GS_TLS __declspec(thread)
#else
#define GS_TLS __thread
#endif
#else
#define GS_TLS
#endif

/* The linkage of everything the runtime defines outside this file. */
#ifdef GS_SEPARATE_RUNTIME
#define GS_API extern
#else
#define GS_API static
#endif

#define GS_CAT_(a, b) a##b
#define GS_CAT(a, b) GS_CAT_(a, b)
#ifdef GS_RUNTIME_VERSION
#define gs_rt_start GS_CAT(gs_rt_start_, GS_RUNTIME_VERSION)
#endif

/* ---------------------------------------------------------------------------
   Aborts (§9.3). Not catchable; message + nonzero exit, or in a contained
   worker message + the end of that worker. Compiler-emitted checks carry an
   error id plus a file (a static string in the generated code) and line;
   runtime-internal failures use gs_panic, which always exits. The int64_t
   returns let checks sit inside expressions. */

enum {
    GS_E_CAPACITY,     /* limited array capacity exceeded */
    GS_E_SLICE,        /* slice bounds out of range */
    GS_E_RELOFF,       /* relative reference offset overflow */
    GS_E_ASSERT,       /* assert failed */
    GS_E_CAPRANGE,     /* invalid capacity */
    GS_E_RESIZEFILL,   /* resize growth requires a fill value */
    GS_E_RESIZENEG,    /* resize to a negative length */
    GS_E_POP,          /* pop on empty array */
    GS_E_THREADID,     /* thread_wait on an unknown thread id */
    GS_E_THREADSELF,   /* a worker cannot wait for itself */
    GS_E_TAG,          /* corrupt ADT tag (debug builds only) */
    GS_E_ENDIAN,       /* serialization on a big-endian host */
    GS_E_SLICELEN,     /* slice pool length negative or beyond any data stack */
    GS_E_POOLSLICE,    /* a slice handed to a slice pool is not one of its runs */
    GS_E_RELNULL,      /* a non-null optional self-relative target has offset zero */
    GS_E_POPN,         /* pop_n of a negative count or more than the length */
    GS_E_QBOUND,       /* a queue limit of zero or less */
    GS_E_ARRAYLEN,     /* array element count negative or beyond a data stack */
    GS_E_ARRAYSLICE,   /* a nonempty slice is not wholly inside the array */
    GS_E_SPANTREE,     /* a stdlib slice_pool's nodes and tree are no span tree */
};

/* A place in the program's source: where a standard library function
   called from there reports its failures (codegen.h CallerLoc). */
typedef struct {
    const char *file;
    int line;
} gs_loc;

GS_API GS_NORETURN void gs_panic(const char *msg);
GS_API GS_NORETURN void gs_abort(int err, const char *file, int line);
/* The program's own abort(msg) (§9.3): the message is Goose bytes, not a C
   string, so it goes out with an explicit length. */
GS_API GS_NORETURN void gs_abort_msg(const uint8_t *msg, int64_t len, const char *file,
                                     int line);
GS_API GS_NORETURN void gs_exit(int64_t code);
/* Growth from the data stack whose top is `at` that no region could hold,
   reported as the fault handler reports an overrun into the guard gap. */
GS_API GS_NORETURN void gs_stack_overflow(const void *at);
GS_API GS_NORETURN void gs_idxfail(int64_t i, int64_t n, const char *file, int line);
GS_API GS_NORETURN void gs_divfail(const char *file, int line);
GS_API GS_NORETURN void gs_divovf(const char *file, int line);
/* The debug build's failing overflow and `as` checks. */
GS_API GS_NORETURN void gs_ovf(int64_t a, const char *op, int64_t b, const char *type,
                               const char *file, int line);
GS_API GS_NORETURN void gs_ovf_neg(int64_t a, const char *type, const char *file, int line);
GS_API GS_NORETURN void gs_asfail_i(const char *why, int64_t v, const char *type,
                                    const char *file, int line);
GS_API GS_NORETURN void gs_asfail_u(const char *why, uint64_t v, const char *type,
                                    const char *file, int line);
/* f32: d is an f32's value, and takes that type's text form. */
GS_API GS_NORETURN void gs_asfail_f(const char *why, double d, int f32, const char *type,
                                    const char *file, int line);

/* Bounds check as one unsigned compare; the index operand must be side-effect
   free (the compiler guarantees this at emission). The failing arm's int64_t
   gives the result the type of (i) and an int64_t together, and its call is
   one the C compiler knows does not return, also where gs_idxfail is in the
   runtime object. */
#define GS_IDX(i, n, f, l) \
    ((uint64_t)(i) < (uint64_t)(n) ? (i) \
                                   : (gs_idxfail((int64_t)(i), (n), (f), (l)), (int64_t)0))

/* Statically unreachable spots (e.g. an ADT tag no variant matches): checked
   in debug builds, an optimizer hint in release. */
#if GS_DEBUG
#define GS_UNREACHABLE(f, l) gs_abort(GS_E_TAG, (f), (l))
#elif defined(_MSC_VER)
#define GS_UNREACHABLE(f, l) __assume(0)
#elif defined(__GNUC__)
#define GS_UNREACHABLE(f, l) __builtin_unreachable()
#else
#define GS_UNREACHABLE(f, l) ((void)0)
#endif

/* simd functions (§7.12): the compiler writes each one's body once per
   instruction-set level, the baseline under the function's name, and the
   baseline calls the highest version the CPU supports. GS_SIMD is the
   highest level built: 0 just the baseline, 1 adds an AVX2 version (with
   FMA, BMI1, BMI2, LZCNT and POPCNT, which the check below asks for one by
   one), 2 an AVX-512 one as well (F, BW, CD, DQ and VL: x86-64-v4). The
   versions are built by clang on x86-64, through its target attribute and
   inline assembly for cpuid; the contraction pragma above keeps their float
   results the baseline's, though both have FMA: only math's mul_add uses
   it (GS_MUL_ADD_MODE, below). Elsewhere the versions are left out, and so
   is the choice. -DGS_SIMD=0 or 1 lowers the level; nothing raises it. */
/* Whole-vector elementwise arithmetic (spec §6.1). Where the C compiler has
   GCC's vector extensions, an elementwise operation on a struct or fixed
   array of 2 to 16 floats of one width, 16, 32 or 64 bytes with no padding,
   is one operation on a vector type of the same layout. Lane by lane it
   computes what the members do. Elsewhere (MSVC, TinyCC, or -DGS_VEC=0) the
   operation stays member by member.

   The vector types are aligned(1), since such a value may sit at any
   address (structs are packed), and may_alias, since the generated code
   reads and writes the value's memory through them. It uses them only
   inside expressions: GS_VLD, GS_VST and vector literals, never as a local
   (the generated code gathers declarations at the top of a function,
   outside the GS_VEC test) and never as a parameter or result, so code
   built for one instruction set never hands a vector to code built for
   another, which the x86-64 ABI forbids for wide vectors. */
#if !defined(GS_VEC) && (defined(__clang__) || defined(__GNUC__)) && !defined(__TINYC__)
#define GS_VEC 1
#endif
#if GS_VEC
typedef double gs_vf64_2 __attribute__((vector_size(16), aligned(1), may_alias));
typedef double gs_vf64_4 __attribute__((vector_size(32), aligned(1), may_alias));
typedef double gs_vf64_8 __attribute__((vector_size(64), aligned(1), may_alias));
typedef float gs_vf32_4 __attribute__((vector_size(16), aligned(1), may_alias));
typedef float gs_vf32_8 __attribute__((vector_size(32), aligned(1), may_alias));
typedef float gs_vf32_16 __attribute__((vector_size(64), aligned(1), may_alias));
#define GS_VLD(V, p) (*(const V *)(const void *)(p))
#define GS_VST(V, p, x) ((void)(*(V *)(void *)(p) = (x)))
#else
#undef GS_VEC
#define GS_VEC 0
#endif

#if defined(__clang__) && (defined(__x86_64__) || defined(_M_X64)) && !defined(__TINYC__)
#ifndef GS_SIMD
#define GS_SIMD 2
#endif
#else
#undef GS_SIMD
#define GS_SIMD 0
#endif
#if GS_SIMD >= 1
#define GS_SIMD_TARGET1 __attribute__((target("avx2,fma,bmi,bmi2,lzcnt,popcnt")))
#define GS_SIMD_TARGET2 \
    __attribute__((target("avx512f,avx512bw,avx512cd,avx512dq,avx512vl,avx2,fma,bmi,bmi2,lzcnt,popcnt")))

static inline void gs_cpuid(uint32_t leaf, uint32_t r[4]) {
    __asm__ volatile("cpuid" : "=a"(r[0]), "=b"(r[1]), "=c"(r[2]), "=d"(r[3]) : "a"(leaf), "c"(0));
}

/* The highest level both the CPU and the operating system support (the OS
   has to save the wider registers: XGETBV's XCR0), capped at GS_SIMD. */
static inline int gs_simd_detect(void) {
    uint32_t r[4], b7, xcr0, xhi;
    gs_cpuid(0, r);
    if (r[0] < 7) return 0;
    gs_cpuid(1, r);
    /* OSXSAVE, AVX, POPCNT, FMA. */
    if ((r[2] & (1u << 27 | 1u << 28 | 1u << 23 | 1u << 12)) !=
        (1u << 27 | 1u << 28 | 1u << 23 | 1u << 12))
        return 0;
    __asm__ volatile("xgetbv" : "=a"(xcr0), "=d"(xhi) : "c"(0));
    (void)xhi;
    if ((xcr0 & 0x6) != 0x6) return 0;                  /* XMM and YMM state. */
    gs_cpuid(7, r);
    b7 = r[1];
    if ((b7 & (1u << 5 | 1u << 3 | 1u << 8)) != (1u << 5 | 1u << 3 | 1u << 8))
        return 0;                                       /* AVX2, BMI1, BMI2. */
    gs_cpuid(0x80000000u, r);
    if (r[0] < 0x80000001u) return 0;
    gs_cpuid(0x80000001u, r);
    if (!(r[2] & (1u << 5))) return 0;                  /* LZCNT. */
    if (GS_SIMD < 2 || (xcr0 & 0xe0) != 0xe0) return 1; /* Opmask and ZMM state. */
    /* AVX512F, DQ, CD, BW, VL. */
    if ((b7 & (1u << 16 | 1u << 17 | 1u << 28 | 1u << 30 | 1u << 31)) !=
        (1u << 16 | 1u << 17 | 1u << 28 | 1u << 30 | 1u << 31))
        return 1;
    return 2;
}

/* Detected at the first call and kept. Every thread computes the same
   level, so a relaxed atomic is all a race between two first calls needs. */
static inline int gs_simd_level(void) {
    static int level = -1;
    int l = __atomic_load_n(&level, __ATOMIC_RELAXED);
    if (l < 0) {
        l = gs_simd_detect();
        __atomic_store_n(&level, l, __ATOMIC_RELAXED);
    }
    return l;
}
#endif

/* math's mul_add (runtime_ext.h): x * y + z, rounded once where the code
   is built for FMA and twice where it is not, so its results are the
   implementation's (§7.12). GS_MUL_ADD_BASE says which for code built for
   the target as a whole: fused on arm64 and on x86-64 built for AVX2 or
   past it (-march=x86-64-v3, clang-cl's /arch:AVX2), separate everywhere
   else, under TinyCC and under MSVC. MSVC compiles fma() to a call into the
   C library, even with /arch:AVX2, which also keeps a loop around it from
   vectorizing: a matrix multiply ran 2.7x slower fused than separate. A
   simd function's AVX2 and AVX-512 versions have FMA whatever the target,
   so the compiler sets GS_MUL_ADD_MODE to fused around them, and back to
   the base after (EmitSimdVersions). */
#if !defined(__TINYC__) && !(defined(_MSC_VER) && !defined(__clang__)) && \
    (defined(__FMA__) || defined(__aarch64__) || defined(_M_ARM64))
#define GS_MUL_ADD_BASE fused
#else
#define GS_MUL_ADD_BASE separate
#endif
#define GS_MUL_ADD_MODE GS_MUL_ADD_BASE

/* The generated code's memcpy and memset of zeros. Most move or clear the
   1 to 32 bytes of a field, an element or a reference, a constant size the
   optimizing backends turn into a few moves. TinyCC calls the C library for
   every memcpy and memset, so under it a constant size of up to 32 bytes
   is written out as loads and stores, overlapping where the size is not a
   power of two (which needs the runs not to overlap, as memcpy's do not).
   TinyCC generates only the arm a constant condition selects, so these
   macros compile to the stores alone or to the library call alone; the
   stores name d and s several times, which the compiler's operands allow
   (addresses of locals, fields, elements and data-stack tops). */
#ifdef __TINYC__
#define GS_KSZ(n, lo, hi) (__builtin_constant_p(n) && (n) >= (lo) && (n) <= (hi))
#define GS_AT(T, p, k) (*(T *)((uint8_t *)(p) + (k)))
#define GS_CP(T, d, s, k) (GS_AT(T, d, k) = GS_AT(const T, s, k))
#define GS_MEMCPY(d, s, n) \
    (GS_KSZ(n, 8, 8) ? (void)GS_CP(uint64_t, d, s, 0) \
     : GS_KSZ(n, 4, 4) ? (void)GS_CP(uint32_t, d, s, 0) \
     : GS_KSZ(n, 1, 1) ? (void)GS_CP(uint8_t, d, s, 0) \
     : GS_KSZ(n, 2, 2) ? (void)GS_CP(uint16_t, d, s, 0) \
     : GS_KSZ(n, 3, 3) ? (void)(GS_CP(uint16_t, d, s, 0), GS_CP(uint8_t, d, s, 2)) \
     : GS_KSZ(n, 5, 7) ? (void)(GS_CP(uint32_t, d, s, 0), GS_CP(uint32_t, d, s, (n) - 4)) \
     : GS_KSZ(n, 9, 16) ? (void)(GS_CP(uint64_t, d, s, 0), GS_CP(uint64_t, d, s, (n) - 8)) \
     : GS_KSZ(n, 17, 32) ? (void)(GS_CP(uint64_t, d, s, 0), GS_CP(uint64_t, d, s, 8), \
                                  GS_CP(uint64_t, d, s, (n) - 16), GS_CP(uint64_t, d, s, (n) - 8)) \
     : (void)memcpy((d), (s), (n)))
#define GS_MEMZERO(d, n) \
    (GS_KSZ(n, 8, 8) ? (void)(GS_AT(uint64_t, d, 0) = 0) \
     : GS_KSZ(n, 4, 4) ? (void)(GS_AT(uint32_t, d, 0) = 0) \
     : GS_KSZ(n, 1, 1) ? (void)(GS_AT(uint8_t, d, 0) = 0) \
     : GS_KSZ(n, 2, 2) ? (void)(GS_AT(uint16_t, d, 0) = 0) \
     : GS_KSZ(n, 3, 3) ? (void)(GS_AT(uint16_t, d, 0) = 0, GS_AT(uint8_t, d, 2) = 0) \
     : GS_KSZ(n, 5, 7) ? (void)(GS_AT(uint32_t, d, 0) = 0, GS_AT(uint32_t, d, (n) - 4) = 0) \
     : GS_KSZ(n, 9, 16) ? (void)(GS_AT(uint64_t, d, 0) = 0, GS_AT(uint64_t, d, (n) - 8) = 0) \
     : GS_KSZ(n, 17, 32) ? (void)(GS_AT(uint64_t, d, 0) = 0, GS_AT(uint64_t, d, 8) = 0, \
                                  GS_AT(uint64_t, d, (n) - 16) = 0, GS_AT(uint64_t, d, (n) - 8) = 0) \
     : (void)memset((d), 0, (n)))
#else
#define GS_MEMCPY(d, s, n) memcpy((d), (s), (n))
#define GS_MEMZERO(d, n) memset((d), 0, (n))
#endif

/* Unaligned loads of 4 and 8 bytes. */
#ifdef __TINYC__
#define gs_ld32(p) GS_AT(const uint32_t, p, 0)
#define gs_ld64(p) GS_AT(const uint64_t, p, 0)
#else
static uint32_t gs_ld32(const void *p) { uint32_t v; memcpy(&v, p, 4); return v; }
static uint64_t gs_ld64(const void *p) { uint64_t v; memcpy(&v, p, 8); return v; }
#endif

/* The low k bytes of a word set (none for k <= 0, all for k >= 8): which
   bytes of a little-endian load lie within a length. */
static uint64_t gs_bytemask(int64_t k) {
    return k >= 8 ? ~(uint64_t)0 : k <= 0 ? 0 : ((uint64_t)1 << (k * 8)) - 1;
}

/* memcpy, memmove and memcmp for a slice's elements. An empty slice's data
   pointer is NULL where the slice was zero-filled (default<T>(), a default
   element), and C leaves all three undefined on a null pointer even for
   zero bytes. A copy of up to 16 bytes loads both overlapping halves before
   it stores them, and one of up to 256 bytes moves 16 at a time, the last 16
   overlapping, where the library's memcpy would take a call and a dispatch
   on the length; as the C library's memcpy, it takes runs that do not
   overlap. */
static void gs_memcpy(void *dst, const void *src, size_t n) {
    uint8_t *d = (uint8_t *)dst;
    const uint8_t *s = (const uint8_t *)src;
    if (n <= 16) {
        if (n >= 8) {
            uint64_t a = gs_ld64(s), b = gs_ld64(s + n - 8);
            GS_MEMCPY(d, &a, 8);
            GS_MEMCPY(d + n - 8, &b, 8);
        } else if (n >= 4) {
            uint32_t a = gs_ld32(s), b = gs_ld32(s + n - 4);
            GS_MEMCPY(d, &a, 4);
            GS_MEMCPY(d + n - 4, &b, 4);
        } else if (n) {
            uint8_t a = s[0], b = s[n >> 1], c = s[n - 1];
            d[0] = a;
            d[n >> 1] = b;
            d[n - 1] = c;
        }
        return;
    }
    if (n <= 256) {
        for (size_t i = 0; i + 16 < n; i += 16) GS_MEMCPY(d + i, s + i, 16);
        GS_MEMCPY(d + n - 16, s + n - 16, 16);
        return;
    }
    memcpy(dst, src, n);
}

static void gs_memmove(void *dst, const void *src, size_t n) {
    if (n) memmove(dst, src, n);
}

/* Whether n bytes at a and b are equal: two overlapping loads per side up
   to 16 bytes, where keys and names mostly are, then 16 bytes a step with
   the last 16 overlapping, up to 256, the library's memcmp beyond. Below
   that a call and memcmp's own dispatch cost more than the compare. The
   longer compares are a function of their own, so that gs_memeq stays small
   enough for the C compiler to inline where the length is known. */
static GS_NOINLINE int gs_memeq_long(const uint8_t *p, const uint8_t *q, size_t n) {
    if (n > 256) return memcmp(p, q, n) == 0;
    for (size_t i = 0; i + 16 < n; i += 16)
        if ((gs_ld64(p + i) ^ gs_ld64(q + i)) | (gs_ld64(p + i + 8) ^ gs_ld64(q + i + 8)))
            return 0;
    return ((gs_ld64(p + n - 16) ^ gs_ld64(q + n - 16)) |
            (gs_ld64(p + n - 8) ^ gs_ld64(q + n - 8))) == 0;
}

static int gs_memeq(const void *a, const void *b, size_t n) {
    const uint8_t *p = (const uint8_t *)a, *q = (const uint8_t *)b;
    if (n >= 8 && n <= 16)
        return ((gs_ld64(p) ^ gs_ld64(q)) | (gs_ld64(p + n - 8) ^ gs_ld64(q + n - 8))) == 0;
    if (n >= 4 && n < 8)
        return ((gs_ld32(p) ^ gs_ld32(q)) | (gs_ld32(p + n - 4) ^ gs_ld32(q + n - 4))) == 0;
    if (n < 4)
        return n == 0 || ((p[0] ^ q[0]) | (p[n >> 1] ^ q[n >> 1]) | (p[n - 1] ^ q[n - 1])) == 0;
    return gs_memeq_long(p, q, n);
}

/* ---------------------------------------------------------------------------
   Integer semantics (§6.2): every operation runs at its operands' type. The
   operations compute wide (so wrap is defined in C), truncate back, and — when
   the generated C is compiled with -DGS_DEBUG=1 — abort when the wide result
   does not fit the type. Shifts mask their count to the width; division is
   zero-checked always.

   In a release build every operation is a macro whose body is the
   expression the debug function would have returned. An optimizing backend
   inlines either form to the same instruction, but a backend that does not
   inline (libtcc, or any -O0 build) would otherwise pay a call for every
   arithmetic operation in the program — which measured as 13-37% of total
   runtime across the benchmarks.

   The signed types' add, sub, mul and neg also take the file and line of the
   operation, for the debug build's overflow message; the release macros
   drop them unevaluated. */

/* Division and modulo, both builds: the zero check is not optional, `%` is
   Euclidean, and i64.min / -1 aborts. They are macros for the reason the
   other operations are, but each names its operands more than once, so the
   compiler passes side-effect-free ones (as GS_IDX's index); a signed
   modulo also takes t, an int64_t of the caller's that holds the C
   remainder while its sign is fixed. Operands convert to the operation's
   type first, as a function's parameters would. Only the debug build's
   narrow signed division, which also checks that the quotient fits (-128 /
   -1 in i8), is a function. */
#define GS_DIVU(T, a, b, f, l) \
    ((T)(b) ? (T)((T)(a) / (T)(b)) : (gs_divfail((f), (l)), (T)0))
#define GS_MODU(T, a, b, f, l) \
    ((T)(b) ? (T)((T)(a) % (T)(b)) : (gs_divfail((f), (l)), (T)0))
#define GS_DIVS(T, a, b, f, l) \
    ((T)(b) ? (T)((int64_t)(T)(a) / (int64_t)(T)(b)) : (gs_divfail((f), (l)), (T)0))
#define GS_MODS(T, t, a, b, f, l) \
    ((T)(b) == 0 ? (gs_divfail((f), (l)), (T)0) \
     : (T)(((t) = (int64_t)(T)(a) % (int64_t)(T)(b)) < 0 \
               ? (t) + ((T)(b) < 0 ? -(int64_t)(T)(b) : (int64_t)(T)(b)) : (t)))

#define gs_div_u8(a, b, f, l)  GS_DIVU(uint8_t, a, b, f, l)
#define gs_div_u16(a, b, f, l) GS_DIVU(uint16_t, a, b, f, l)
#define gs_div_u32(a, b, f, l) GS_DIVU(uint32_t, a, b, f, l)
#define gs_div_u64(a, b, f, l) GS_DIVU(uint64_t, a, b, f, l)
#define gs_mod_u8(a, b, f, l)  GS_MODU(uint8_t, a, b, f, l)
#define gs_mod_u16(a, b, f, l) GS_MODU(uint16_t, a, b, f, l)
#define gs_mod_u32(a, b, f, l) GS_MODU(uint32_t, a, b, f, l)
#define gs_mod_u64(a, b, f, l) GS_MODU(uint64_t, a, b, f, l)
#define gs_mod_i8(t, a, b, f, l)  GS_MODS(int8_t, t, a, b, f, l)
#define gs_mod_i16(t, a, b, f, l) GS_MODS(int16_t, t, a, b, f, l)
#define gs_mod_i32(t, a, b, f, l) GS_MODS(int32_t, t, a, b, f, l)
#define gs_div_i64(a, b, f, l) \
    ((int64_t)(b) == 0 ? (gs_divfail((f), (l)), (int64_t)0) \
     : (int64_t)(a) == INT64_MIN && (int64_t)(b) == -1 ? (gs_divovf((f), (l)), (int64_t)0) \"#####;
