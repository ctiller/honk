//! `with Abort` and `with Check` regions (effects §3.3): a region pushes a
//! catch frame and setjmps on it (gs_catch_abort / gs_catch_check, macros in
//! runtime_ext.h, so the setjmp runs in the region's own frame); a failed
//! check or an abort longjmps to the nearest frame that takes it, which
//! reads what was caught (gs_caught_*). Frames are thread-local.

pub const RUNTIME_CATCH: &str = r#####"
#define GS_CATCH_MAX 64
#define GS_DEFER_MAX 4096
typedef void (*gs_thunk_fn)(void *);
typedef struct {
    jmp_buf jump;
    int check;
    int64_t prev_check;
    int64_t defer_depth;
    gs_thunk_fn handler;
    void *handler_env;
    gs_onst *onst;
} gs_catch_frame;
/* sp, limit: the depth of the frame that registered it, and the stack
   limit there; onst: the stack it is on, NULL for the thread's own. */
typedef struct {
    gs_thunk_fn fn;
    void *env;
    uintptr_t sp, limit;
    gs_onst *onst;
} gs_defer_frame;
static GS_TLS gs_catch_frame gs_catches[GS_CATCH_MAX];
static GS_TLS int64_t gs_ncatch;
static GS_TLS int64_t gs_check_top = -1;
static GS_TLS gs_defer_frame gs_defers[GS_DEFER_MAX];
static GS_TLS int64_t gs_ndefer;
static GS_TLS int gs_unwinding;
static GS_TLS int64_t gs_unwind_floor;
/* The frames below this one are not this code's to take: a trap entry's
   (honkc's --freestanding) lie above those of the code it stopped. */
static GS_TLS int64_t gs_catch_floor;
static GS_TLS int gs_caught_k;
/* The failed check's kind (GS_FAIL_KIND), whichever frame caught it. */
static GS_TLS int gs_caught_fail_k;
static GS_TLS int64_t gs_caught_a[3];
static GS_TLS uint8_t *gs_caught_text;
static GS_TLS int64_t gs_caught_len;

GS_API int64_t gs_catch_depth(void) { return gs_ncatch; }
GS_API int64_t gs_check_top_get(void) { return gs_check_top; }
GS_API int64_t gs_check_top_set(int64_t top) {
    int64_t prev = gs_check_top;
    gs_check_top = top;
    return prev;
}

GS_API void *gs_catch_push(int check) {
    if (gs_ncatch >= GS_CATCH_MAX) gs_panic("too many nested with Abort or with Check regions");
    int64_t idx = gs_ncatch++;
    gs_catches[idx].check = check;
    gs_catches[idx].prev_check = gs_check_top;
    gs_catches[idx].defer_depth = gs_ndefer;
    gs_catches[idx].handler = NULL;
    gs_catches[idx].handler_env = NULL;
    gs_catches[idx].onst = gs_onst_head;
    if (check == 1) gs_check_top = idx;
    return &gs_catches[idx].jump;
}

GS_API void gs_catch_set_handler(gs_thunk_fn fn, void *env) {
    if (gs_ncatch > 0) {
        gs_catches[gs_ncatch - 1].handler = fn;
        gs_catches[gs_ncatch - 1].handler_env = env;
    }
}

GS_API void gs_defer_push(gs_thunk_fn fn, void *env) {
    if (gs_ndefer >= GS_DEFER_MAX) gs_panic("too many active defer frames");
    gs_defers[gs_ndefer].fn = fn;
    gs_defers[gs_ndefer].env = env;
    gs_defers[gs_ndefer].sp = GS_SP();
    gs_defers[gs_ndefer].limit = gs_stack_limit;
    gs_defers[gs_ndefer].onst = gs_onst_head;
    gs_ndefer++;
}

GS_API void gs_defer_pop(void) {
    if (gs_ndefer > 0) gs_ndefer--;
}

GS_API void gs_catch_end(int64_t depth) {
    while (gs_ncatch > depth) {
        gs_ncatch--;
        if (gs_catches[gs_ncatch].check == 1) gs_check_top = gs_catches[gs_ncatch].prev_check;
    }
}

static uintptr_t gs_less(uintptr_t a, uintptr_t b) { return a > b ? a - b : 0; }

/* An unwind's `defer`s run once the frames their own frame called are
   unwound (language §6.6), so each has the rest of the budget (§10.4) at
   that frame's depth. Those frames still lie on the stack here: the limit
   goes down by their size, as far as GS_DEFER_SLACK into the headroom below
   the stack's own limit, and past that the `defer`s run on another stack.
   A thread's own stack can be as good as unbounded (`ulimit -s unlimited`):
   GS_DEFER_ROOM is the most another stack makes up of it.
   gs_defer_credit: how far the limit is below the stack's own. */
#ifndef GS_FREESTANDING
#define GS_DEFER_SLACK (GS_STACK_HEADROOM / 4)
#define GS_DEFER_ROOM ((uintptr_t)1 << 30)
static GS_TLS uintptr_t gs_defer_credit;

static void gs_run_defers(void *target) {
    uintptr_t here = GS_SP(), limit = gs_stack_limit, credit = gs_defer_credit;
    uintptr_t floor = gs_less(limit + credit, GS_DEFER_SLACK);
    while (gs_ndefer > *(int64_t *)target) {
        gs_defer_frame d = gs_defers[--gs_ndefer];
        uintptr_t to = gs_less(here, gs_less(d.sp, d.limit));
        if (to < floor) to = floor;
        gs_defer_credit = limit + credit - to;
        GS_SET_STACK_LIMIT(to);
        if (d.fn) d.fn(d.env);
    }
    gs_defer_credit = credit;
    GS_SET_STACK_LIMIT(limit);
}

static void gs_unwind_defers(int64_t target) {
    uintptr_t room = 0, credit = gs_defer_credit;
    for (int64_t i = target; i < gs_ndefer; i++) {
        uintptr_t r = gs_less(gs_defers[i].sp, gs_defers[i].limit);
        if (!gs_defers[i].onst && r > GS_DEFER_ROOM) r = GS_DEFER_ROOM;
        if (r > room) room = r;
    }
    /* What is left here; a smaller stack than the one wanted, where that
       cannot be reserved, is still worth its switch while it has more. */
    uintptr_t left = gs_less(GS_SP(), gs_less(gs_stack_limit + credit, GS_DEFER_SLACK));
    gs_defer_credit = 0;
    for (; room > left; room /= 2) {
        if (gs_try_on_stack((int64_t)room, gs_run_defers, &target)) {
            gs_defer_credit = credit;
            return;
        }
    }
    gs_defer_credit = credit;
    gs_run_defers(&target);
}
#else
/* Under build --freestanding the same, on a stack from the pool
   (freestanding_rt.h's gs_fs_on_stack) where too little is left here.
   Where the pool has no room, the `defer`s run here: each thunk moves its
   body to the unwind stack where it has no room for its bound
   (gs_fs_thunk_call). */
static void gs_run_defers(void *target) {
    uintptr_t here = GS_SP(), limit = gs_stack_limit;
    while (gs_ndefer > *(int64_t *)target) {
        gs_defer_frame d = gs_defers[--gs_ndefer];
        uintptr_t to = gs_less(here, gs_less(d.sp, d.limit));
        /* (a stack record with no memory of its own: a failure a region in
           the defer catches puts back the defer's limit, not the stack's) */
        gs_onst s = {gs_onst_head, NULL, limit, to < limit ? limit : to, 0};
        gs_onst_head = &s;
        GS_SET_STACK_LIMIT(s.inner);
        if (d.fn) d.fn(d.env);
        gs_onst_head = s.prev;
    }
    GS_SET_STACK_LIMIT(limit);
}

/* (4096: the call into gs_run_defers, above the room the defers had) */
static void gs_unwind_defers(int64_t target) {
    uintptr_t room = 0;
    for (int64_t i = target; i < gs_ndefer; i++) {
        uintptr_t r = gs_less(gs_defers[i].sp, gs_defers[i].limit);
        if (r > room) room = r;
    }
    if (gs_less(GS_SP(), gs_stack_limit) < room && gs_fs_on_stack(room + 4096, gs_run_defers, &target)) return;
    gs_run_defers(&target);
}
#endif

/* A failed check goes to the active Check frame (gs_check_top); failing that,
   any check other than Check::stack (kind 7) and an abort go to the nearest
   Abort frame (or the compile-time evaluator's outer frame). */
static void gs_catch_throw(const void *msg, int64_t len) {
    int kind = gs_fail_kind;
    gs_fail_kind = 0;
    int64_t at = -1;
    if (kind != 0) {
        if (gs_check_top >= gs_catch_floor && gs_check_top < gs_ncatch &&
            gs_catches[gs_check_top].check == 1)
            at = gs_check_top;
    }
    for (int64_t i = gs_ncatch - 1; i >= gs_catch_floor && at < 0; i--)
        if (gs_catches[i].check != 1 && (kind != 7 || gs_catches[i].check == 2)) at = i;
    if (gs_unwinding && (at < 0 || at < gs_unwind_floor)) {
        gs_unwinding = 0;
        gs_ncatch = 0;
        gs_check_top = -1;
        gs_ndefer = 0;
        gs_abort_msg((const uint8_t *)"unwind out of defer during unwind", 33, NULL, 0);
    }
    if (at < 0) return;
    free(gs_caught_text);
    gs_caught_text = (uint8_t *)malloc((size_t)(len > 0 ? len : 1));
    if (!gs_caught_text) gs_panic("out of memory recording an abort");
    if (len) memcpy(gs_caught_text, msg, (size_t)len);
    gs_caught_len = len;
    gs_caught_k = gs_catches[at].check == 1 ? kind : 0;
    gs_caught_fail_k = kind;
    for (int i = 0; i < 3; i++) gs_caught_a[i] = gs_fail_args[i];
    gs_thunk_fn hfn = gs_catches[at].handler;
    void *henv = gs_catches[at].handler_env;
    int64_t target_defer = gs_catches[at].defer_depth;
    int64_t saved_check = gs_catches[at].prev_check;
    gs_onst *target_onst = gs_catches[at].onst;
    /* The handler and the defers below may push catch frames of their own
       into slot `at` and on (a region in a handler): its jump is put back
       before jumping. */
    jmp_buf target_jump;
    memcpy(&target_jump, &gs_catches[at].jump, sizeof(jmp_buf));
    gs_ncatch = at;
    gs_check_top = saved_check;
    if (hfn) {
        hfn(henv);
    }
    int prev_unw = gs_unwinding;
    int64_t prev_floor = gs_unwind_floor;
    gs_unwinding = 1;
    gs_unwind_floor = at;
    gs_unwind_defers(target_defer);
    gs_unwinding = prev_unw;
    gs_unwind_floor = prev_floor;
    gs_ncatch = at;
    gs_check_top = saved_check;
    memcpy(&gs_catches[at].jump, &target_jump, sizeof(jmp_buf));
    gs_onst_longjmp(target_onst, &gs_catches[at].jump);
}

GS_API int64_t gs_caught_kind(void) { return gs_caught_k; }
GS_API int64_t gs_caught_fail_kind(void) { return gs_caught_fail_k; }
GS_API int64_t gs_caught_arg(int64_t i) { return i >= 0 && i < 3 ? gs_caught_a[i] : 0; }
GS_API const uint8_t *gs_caught_data(void) { return gs_caught_text; }
GS_API int64_t gs_caught_size(void) { return gs_caught_len; }
GS_API const uint8_t *gs_caught_dup(void) {
    if (gs_caught_len <= 0) return (const uint8_t *)"";
    uint8_t *p = (uint8_t *)malloc((size_t)gs_caught_len);
    if (!p) gs_panic("out of memory recording an abort");
    memcpy(p, gs_caught_text, (size_t)gs_caught_len);
    return p;
}
"#####;
