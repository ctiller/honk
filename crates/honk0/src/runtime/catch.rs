//! `with Abort` and `with Check` regions (effects §3.3): a region pushes a
//! catch frame and setjmps on it (gs_catch_abort / gs_catch_check, macros in
//! runtime_ext.h, so the setjmp runs in the region's own frame); a failed
//! check or an abort longjmps to the nearest frame that takes it, which
//! reads what was caught (gs_caught_*). Frames are thread-local.

pub const RUNTIME_CATCH: &str = r#####"
#define GS_CATCH_MAX 64
typedef struct {
    jmp_buf jump;
    int check;
    gs_onst *onst;
} gs_catch_frame;
static GS_TLS gs_catch_frame gs_catches[GS_CATCH_MAX];
static GS_TLS int64_t gs_ncatch;
static GS_TLS int gs_caught_k;
/* The failed check's kind (GS_FAIL_KIND), whichever frame caught it. */
static GS_TLS int gs_caught_fail_k;
static GS_TLS int64_t gs_caught_a[3];
static GS_TLS uint8_t *gs_caught_text;
static GS_TLS int64_t gs_caught_len;

GS_API int64_t gs_catch_depth(void) { return gs_ncatch; }

GS_API void *gs_catch_push(int check) {
    if (gs_ncatch >= GS_CATCH_MAX) gs_panic("too many nested with Abort or with Check regions");
    gs_catches[gs_ncatch].check = check;
    gs_catches[gs_ncatch].onst = gs_onst_head;
    return &gs_catches[gs_ncatch++].jump;
}

GS_API void gs_catch_end(int64_t depth) {
    if (gs_ncatch > depth) gs_ncatch = depth;
}

/* A failed check goes to the nearest Check frame; failing that, any check
   other than Check::stack (kind 7) and an abort go to the nearest Abort
   frame (or the compile-time evaluator's outer frame). */
static void gs_catch_throw(const void *msg, int64_t len) {
    int kind = gs_fail_kind;
    gs_fail_kind = 0;
    int64_t at = -1;
    if (kind != 0) {
        for (int64_t i = gs_ncatch - 1; i >= 0 && at < 0; i--)
            if (gs_catches[i].check == 1) at = i;
    }
    for (int64_t i = gs_ncatch - 1; i >= 0 && at < 0; i--)
        if (gs_catches[i].check != 1 && (kind != 7 || gs_catches[i].check == 2)) at = i;
    if (at < 0) return;
    free(gs_caught_text);
    gs_caught_text = (uint8_t *)malloc((size_t)(len > 0 ? len : 1));
    if (!gs_caught_text) gs_panic("out of memory recording an abort");
    if (len) memcpy(gs_caught_text, msg, (size_t)len);
    gs_caught_len = len;
    gs_caught_k = gs_catches[at].check == 1 ? kind : 0;
    gs_caught_fail_k = kind;
    for (int i = 0; i < 3; i++) gs_caught_a[i] = gs_fail_args[i];
    gs_ncatch = at;
    gs_onst_longjmp(gs_catches[at].onst, &gs_catches[at].jump);
}

GS_API int64_t gs_caught_kind(void) { return gs_caught_k; }
GS_API int64_t gs_caught_fail_kind(void) { return gs_caught_fail_k; }
GS_API int64_t gs_caught_arg(int64_t i) { return i >= 0 && i < 3 ? gs_caught_a[i] : 0; }
GS_API const uint8_t *gs_caught_data(void) { return gs_caught_text; }
GS_API int64_t gs_caught_size(void) { return gs_caught_len; }
"#####;
