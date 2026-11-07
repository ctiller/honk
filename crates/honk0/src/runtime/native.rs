//! The native call stack's budget (§9.3, §11.3): the check a call into a
//! recursive cycle makes (gs_stack_check, Check::stack), and the stack a
//! program with `stack(n)` runs on (gs_on_stack).

pub const RUNTIME_NATIVE: &str = r#####"
GS_API void gs_stack_check(void) {
    char here;
    if ((uintptr_t)&here < gs_stack_limit) {
        GS_FAIL_KIND(7, 0, 0, 0);
        gs_fail("native call stack overflow", 26, NULL, 0);
    }
}

/* The stacks gs_on_stack entered and has not left, innermost first, which a
   catch region's jump out of them releases (gs_onst_unwind). */
typedef struct gs_onst {
    struct gs_onst *prev;
    uint8_t *base;
    size_t size;
    uintptr_t lo, hi, limit;
#if !defined(_WIN32) && defined(__linux__)
    ucontext_t back, ctx;
    void (*f)(void *);
    void *arg;
#endif
} gs_onst;
static GS_TLS gs_onst *gs_onst_head;

static void gs_onst_leave(gs_onst *s) {
    gs_onst_head = s->prev;
    #ifndef _WIN32
        gs_native_lo = s->lo;
        gs_native_hi = s->hi;
    #endif
    gs_stack_limit = s->limit;
    #if !defined(_WIN32) && defined(__linux__)
        munmap(s->base, s->size);
    #endif
}

/* A jump out to the region entered when `to` was the innermost stack. */
static void gs_onst_unwind(gs_onst *to) {
    while (gs_onst_head != to) gs_onst_leave(gs_onst_head);
}

#if !defined(_WIN32) && defined(__linux__)
static void gs_onst_entry(void) {
    gs_onst *s = gs_onst_head;
    s->f(s->arg);
}

GS_API void gs_on_stack(int64_t budget, void (*f)(void *), void *arg) {
    size_t page = gs_page_size ? gs_page_size : 4096;
    size_t need = budget > 0 ? (size_t)budget : 0;
    if (need > ((size_t)1 << 46)) gs_panic("the program's stack budget is too large");
    size_t total = (page + GS_STACK_HEADROOM + need + page - 1) & ~(page - 1);
    uint8_t *base = (uint8_t *)mmap(NULL, total, PROT_READ | PROT_WRITE,
                                    MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    if (base == (uint8_t *)MAP_FAILED) gs_panic("cannot reserve the program's native stack");
    mprotect(base, page, PROT_NONE);
    gs_onst s;
    s.prev = gs_onst_head;
    s.base = base;
    s.size = total;
    s.lo = gs_native_lo;
    s.hi = gs_native_hi;
    s.limit = gs_stack_limit;
    s.f = f;
    s.arg = arg;
    getcontext(&s.ctx);
    s.ctx.uc_stack.ss_sp = base + page;
    s.ctx.uc_stack.ss_size = total - page;
    s.ctx.uc_link = &s.back;
    makecontext(&s.ctx, gs_onst_entry, 0);
    gs_onst_head = &s;
    gs_native_lo = (uintptr_t)base;
    gs_native_hi = (uintptr_t)base + total;
    gs_stack_limit = (uintptr_t)base + page + GS_STACK_HEADROOM;
    swapcontext(&s.back, &s.ctx);
    gs_onst_leave(&s);
}
#else
/* Without a stack to switch to, the budget bounds the calls on this one. */
GS_API void gs_on_stack(int64_t budget, void (*f)(void *), void *arg) {
    char here;
    uintptr_t sp = (uintptr_t)&here, saved = gs_stack_limit;
    uintptr_t want = budget > 0 && sp > (uintptr_t)budget ? sp - (uintptr_t)budget : sp;
    if (want > gs_stack_limit) gs_stack_limit = want;
    f(arg);
    gs_stack_limit = saved;
}
#endif
"#####;
