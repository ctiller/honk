//! The catch frames' declarations for generated code (runtime_ext.h); see
//! catch.rs.

pub const RUNTIME_CATCH_EXT: &str = r#####"
/* A catch region reads after the jump only locals set before it, so GCC's
   -Wclobbered, which cannot see that, is off. */
#if defined(__GNUC__) && !defined(__clang__) && !defined(__TINYC__)
#pragma GCC diagnostic ignored "-Wclobbered"
#endif
#ifdef GS_EMBEDDED_JIT
int _setjmp(void *);
#define gs_catch_setjmp(p) _setjmp(p)
#else
#include <setjmp.h>
#ifdef _WIN32
#define gs_catch_setjmp(p) setjmp(*(jmp_buf *)(p))
#else
#define gs_catch_setjmp(p) _setjmp(*(jmp_buf *)(p))
#endif
#endif
GS_API int64_t gs_catch_depth(void);
GS_API void *gs_catch_push(int check);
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
GS_API int64_t gs_caught_arg(int64_t i);
GS_API const uint8_t *gs_caught_data(void);
GS_API int64_t gs_caught_size(void);
static GS_UNUSED void gs_caught_msg(gs_rref out) {
    gs_bld_append(out, gs_caught_data(), gs_caught_size());
}
#define gs_catch_abort() (gs_catch_setjmp(gs_catch_push(0)) == 0)
#define gs_catch_check() (gs_catch_setjmp(gs_catch_push(1)) == 0)
"#####;
