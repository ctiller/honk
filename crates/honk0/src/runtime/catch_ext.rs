//! The catch frames' declarations for generated code (runtime_ext.h); see
//! catch.rs.

pub const RUNTIME_CATCH_EXT: &str = r#####"
/* A catch region reads after the jump only locals set before it, so GCC's
   -Wclobbered, which cannot see that, is off. */
#if defined(__GNUC__) && !defined(__clang__) && !defined(__TINYC__)
#pragma GCC diagnostic ignored "-Wclobbered"
#endif
#if defined(GS_FREESTANDING)
#define gs_catch_setjmp(p) gs_fs_setjmp((void *)(p))
#elif defined(GS_EMBEDDED_JIT)
#ifdef _WIN32
int _setjmp(void *, void *);
#define gs_catch_setjmp(p) _setjmp((p), 0)
#else
int _setjmp(void *);
#define gs_catch_setjmp(p) _setjmp(p)
#endif
#else
#include <setjmp.h>
#ifdef _WIN32
#define gs_catch_setjmp(p) setjmp(*(jmp_buf *)(p))
#else
#define gs_catch_setjmp(p) _setjmp(*(jmp_buf *)(p))
#endif
#endif
GS_API int64_t gs_catch_depth(void);
GS_API int64_t gs_check_top_get(void);
GS_API int64_t gs_check_top_set(int64_t top);
GS_API void *gs_catch_push(int check);
GS_API void gs_catch_set_handler(void (*fn)(void *), void *env);
static GS_UNUSED GS_NOINLINE int gs_catch_try(void *p, void (*fn)(void *), void *env) {
    void (*volatile vfn)(void *) = fn;
    void *volatile venv = env;
    if (gs_catch_setjmp(p) == 0) {
        vfn(venv);
        return 0;
    }
    return 1;
}
GS_API void gs_defer_push(void (*fn)(void *), void *env);
GS_API void gs_defer_pop(void);
GS_API void gs_catch_end(int64_t depth);
GS_API int64_t gs_caught_kind(void);
GS_API int64_t gs_caught_fail_kind(void);
/* Global initializers evaluated at compile time (language §11.1): honk0
   runs the program's initialization under gs_eval_globals_entry, where an
   atomic's change is an error. */
static int gs_eval_mode;
static GS_UNUSED void gs_atomic_written(sl_u8 name) {
    static const char pre[] = "changes the atomic ";
    static const char post[] = ", which is constant until the program starts";
    char m[512];
    int64_t n = name.len < 400 ? name.len : 400;
    if (!gs_eval_mode) return;
    memcpy(m, pre, sizeof pre - 1);
    memcpy(m + sizeof pre - 1, name.data, (size_t)n);
    memcpy(m + sizeof pre - 1 + n, post, sizeof post - 1);
    gs_abort_msg((const uint8_t *)m, (int64_t)(sizeof pre - 1 + n + sizeof post - 1), NULL, 0);
}
/* An atomic's operations (language §11.1), on the integer or bool its
   pointer's type sizes, sequentially consistent: its value, and whether it
   held e and now holds v. Type-generic, so macros; the arguments are
   evaluated without side effects (the prelude's platform::atomic_*). */
#if defined(_MSC_VER) && !defined(__clang__)
#include <intrin.h>
#define gs_atomic_load(p)                                                     \
    (sizeof *(p) == 1   ? (int64_t)_InterlockedOr8((volatile char *)(p), 0)   \
     : sizeof *(p) == 2 ? (int64_t)_InterlockedOr16((volatile short *)(p), 0) \
     : sizeof *(p) == 4 ? (int64_t)_InterlockedOr((volatile long *)(p), 0)    \
                        : (int64_t)_InterlockedOr64((volatile __int64 *)(p), 0))
#define gs_atomic_cas(p, e, v)                                                         \
    (sizeof *(p) == 1 ? _InterlockedCompareExchange8((volatile char *)(p), (char)(v),  \
                                                     (char)(e)) == (char)(e)           \
     : sizeof *(p) == 2                                                                \
         ? _InterlockedCompareExchange16((volatile short *)(p), (short)(v), (short)(e)) \
               == (short)(e)                                                           \
     : sizeof *(p) == 4                                                                \
         ? _InterlockedCompareExchange((volatile long *)(p), (long)(v), (long)(e))     \
               == (long)(e)                                                            \
         : _InterlockedCompareExchange64((volatile __int64 *)(p), (__int64)(v),        \
                                         (__int64)(e)) == (__int64)(e))
#elif defined(__TINYC__)
#define gs_atomic_load(p) \
    __extension__({ __typeof__(*(p)) gs_v_; __atomic_load((p), &gs_v_, 5); gs_v_; })
#define gs_atomic_cas(p, e, v) \
    __atomic_compare_exchange((p), &(__typeof__(*(p))){e}, &(__typeof__(*(p))){v}, 0, 5, 5)
#else
#define gs_atomic_load(p) __atomic_load_n((p), __ATOMIC_SEQ_CST)
#define gs_atomic_cas(p, e, v) \
    __atomic_compare_exchange_n((p), &(__typeof__(*(p))){e}, (v), 0, __ATOMIC_SEQ_CST, \
                                __ATOMIC_SEQ_CST)
#endif
GS_API int64_t gs_caught_arg(int64_t i);
GS_API const uint8_t *gs_caught_data(void);
GS_API int64_t gs_caught_size(void);
GS_API const uint8_t *gs_caught_dup(void);
static GS_UNUSED void gs_caught_msg(gs_rref out) {
    gs_bld_append(out, gs_caught_data(), gs_caught_size());
}
static GS_UNUSED sl_u8 gs_caught_slice(void) {
    return (sl_u8){ .data = (uint8_t *)gs_caught_dup(), .len = gs_caught_size() };
}
#define gs_catch_abort() (gs_catch_setjmp(gs_catch_push(0)) == 0)
#define gs_catch_check() (gs_catch_setjmp(gs_catch_push(1)) == 0)
"#####;
