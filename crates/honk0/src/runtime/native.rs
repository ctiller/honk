//! The native call stack's budget (§9.3, §11.3): the check a call into a
//! recursive cycle makes (gs_stack_check, Check::stack), and the stack a
//! program with `stack(n)` runs on (gs_on_stack).

pub const RUNTIME_NATIVE: &str = r#####"
/* The native stack pointer, near enough: the frame's own address. (A
   local's address is not one under AddressSanitizer's fake stacks, which
   move address-taken locals to the heap.) */
#if defined(__GNUC__) || defined(__clang__) || defined(__TINYC__)
#define GS_SP() ((uintptr_t)__builtin_frame_address(0))
#else
static GS_UNUSED uintptr_t gs_sp_here(void) { volatile char h = 0; return (uintptr_t)&h; }
#define GS_SP() gs_sp_here()
#endif
#undef gs_stack_check
GS_API GS_NORETURN void gs_stack_check_fail(void) {
    GS_FAIL_KIND(7, 0, 0, 0);
    gs_fail("native call stack overflow", 26, NULL, 0);
}

GS_API void gs_stack_check(void) {
    if (GS_SP() < gs_stack_limit) {
        gs_stack_check_fail();
    }
}

/* The stacks gs_on_stack entered and has not left, innermost first, which a
   catch region's jump out of them releases (gs_onst_longjmp). */
typedef struct gs_onst {
    struct gs_onst *prev;
    uint8_t *base;
    size_t size;
    uintptr_t lo, hi, limit;
#ifdef _WIN32
    void *back, *fib;
    size_t need;
    void (*f)(void *);
    void *arg;
#elif defined(__linux__)
    ucontext_t back, ctx;
    void (*f)(void *);
    void *arg;
#endif
} gs_onst;
static GS_TLS gs_onst *gs_onst_head;

#ifdef __linux__
/* Stacks a jump out left while still running on them (a failure's exit, a
   catch region's throw): unmapped by the next gs_on_stack, off them. */
#define GS_ONST_DEAD 64
static GS_TLS uint8_t *gs_onst_dead_base[GS_ONST_DEAD];
static GS_TLS size_t gs_onst_dead_size[GS_ONST_DEAD];
static GS_TLS int gs_onst_ndead;

static void gs_onst_unmap(uint8_t *base, size_t size) {
    if (GS_SP() - (uintptr_t)base >= size) {
        munmap(base, size);
    } else if (gs_onst_ndead < GS_ONST_DEAD) {
        gs_onst_dead_base[gs_onst_ndead] = base;
        gs_onst_dead_size[gs_onst_ndead++] = size;
    }
}

static void gs_onst_reap(void) {
    int n = gs_onst_ndead;
    gs_onst_ndead = 0;
    for (int i = 0; i < n; i++) gs_onst_unmap(gs_onst_dead_base[i], gs_onst_dead_size[i]);
}
#endif

static void gs_onst_leave(gs_onst *s) {
    gs_onst_head = s->prev;
    #ifdef _WIN32
        DeleteFiber(s->fib);
    #else
        gs_native_lo = s->lo;
        gs_native_hi = s->hi;
        #ifdef __linux__
            gs_onst_unmap(s->base, s->size);
        #endif
    #endif
    GS_SET_STACK_LIMIT(s->limit);
}

/* gs_try_on_stack: gs_on_stack below, but 0, f not called, where no stack
   of that size can be reserved. */
#ifdef _WIN32
static GS_TLS void *gs_root_fiber;
static GS_TLS gs_onst *gs_unwind_to;
static GS_TLS jmp_buf *gs_unwind_jb;

/* A jump out to the region entered when `to` was the innermost stack.
   Windows's longjmp unwinds SEH frames within the active TEB stack bounds,
   so a cross-stack jump switches back to `to`'s fiber first. */
static GS_NORETURN void gs_onst_longjmp(gs_onst *to, jmp_buf *jb) {
    if (gs_onst_head != to) {
        gs_unwind_to = to;
        gs_unwind_jb = jb;
        SwitchToFiber(gs_onst_head->back);
    }
    gs_longjmp(*jb, 1);
}

static VOID WINAPI gs_onst_entry(LPVOID p) {
    gs_onst *s = (gs_onst *)p;
    uintptr_t lo = 0, hi = 0;
    gs_win_stack_bounds(&lo, &hi);
    if (hi > lo) {
        uintptr_t floor = lo + GS_STACK_HEADROOM;
        uintptr_t want = hi > s->need ? hi - s->need : 0;
        GS_SET_STACK_LIMIT(want > floor ? want : floor);
    }
    s->f(s->arg);
    SwitchToFiber(s->back);
}

static int gs_try_on_stack(int64_t budget, void (*f)(void *), void *arg) {
    size_t page = gs_page_size ? gs_page_size : 4096;
    size_t need = budget > 0 ? (size_t)budget : 0;
    size_t total = (page + GS_STACK_HEADROOM + need + page - 1) & ~(page - 1);
    if (!gs_root_fiber) {
        gs_root_fiber = ConvertThreadToFiber(NULL);
        if (!gs_root_fiber) gs_root_fiber = GetCurrentFiber();
        if (!gs_root_fiber) gs_panic("cannot convert thread to fiber");
    }
    gs_onst s;
    s.prev = gs_onst_head;
    s.limit = gs_stack_limit;
    s.back = gs_onst_head ? gs_onst_head->fib : gs_root_fiber;
    s.need = need;
    s.f = f;
    s.arg = arg;
    #ifdef __TINYC__
        LPVOID (WINAPI *create_ex)(SIZE_T, SIZE_T, DWORD, LPFIBER_START_ROUTINE, LPVOID) =
            (LPVOID (WINAPI *)(SIZE_T, SIZE_T, DWORD, LPFIBER_START_ROUTINE, LPVOID))
            GetProcAddress(GetModuleHandleA("kernel32.dll"), "CreateFiberEx");
    #else
        LPVOID (WINAPI *create_ex)(SIZE_T, SIZE_T, DWORD, LPFIBER_START_ROUTINE, LPVOID) =
            CreateFiberEx;
    #endif
    s.fib = NULL;
    for (size_t res = total; create_ex; res /= 2) {
        s.fib = create_ex(page, res, 0, gs_onst_entry, &s);
        if (s.fib || res <= (256u << 20)) break;
    }
    if (!s.fib) return 0;
    gs_onst_head = &s;
    SwitchToFiber(s.fib);
    gs_onst_leave(&s);
    if (gs_unwind_jb) {
        jmp_buf *jb = gs_unwind_jb;
        gs_unwind_jb = NULL;
        gs_onst_longjmp(gs_unwind_to, jb);
    }
    return 1;
}
#elif defined(__linux__)
/* The jump gs_onst_longjmp makes: it goes back to the stack that entered
   each stack it leaves before jumping, since a longjmp may only go up the
   stack it runs on (glibc checks it), and an entered stack can lie above
   the one the jump's target is on. */
static GS_TLS gs_onst *gs_unwind_to;
static GS_TLS jmp_buf *gs_unwind_jb;

/* A jump out to the region entered when `to` was the innermost stack. */
static GS_NORETURN void gs_onst_longjmp(gs_onst *to, jmp_buf *jb) {
    if (gs_onst_head != to) {
        gs_unwind_to = to;
        gs_unwind_jb = jb;
        setcontext(&gs_onst_head->back);
        gs_panic("cannot leave the program's native stack");
    }
    gs_longjmp(*jb, 1);
}

static void gs_onst_entry(void) {
    gs_onst *s = gs_onst_head;
    s->f(s->arg);
}

static int gs_try_on_stack(int64_t budget, void (*f)(void *), void *arg) {
    gs_onst_reap();
    size_t page = gs_page_size ? gs_page_size : 4096;
    size_t need = budget > 0 ? (size_t)budget : 0;
    size_t total = (page + GS_STACK_HEADROOM + need + page - 1) & ~(page - 1);
    uint8_t *base = (uint8_t *)mmap(NULL, total, PROT_READ | PROT_WRITE,
                                    MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    if (base == (uint8_t *)MAP_FAILED) return 0;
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
    GS_SET_STACK_LIMIT((uintptr_t)base + page + GS_STACK_HEADROOM);
    swapcontext(&s.back, &s.ctx);
    gs_onst_leave(&s);
    if (gs_unwind_jb) {
        jmp_buf *jb = gs_unwind_jb;
        gs_unwind_jb = NULL;
        gs_onst_longjmp(gs_unwind_to, jb);
    }
    return 1;
}
#else
/* A jump out to the region entered when `to` was the innermost stack. */
static GS_NORETURN void gs_onst_longjmp(gs_onst *to, jmp_buf *jb) {
    while (gs_onst_head != to) gs_onst_leave(gs_onst_head);
    gs_longjmp(*jb, 1);
}

/* Without a stack to switch to, the budget bounds the calls on this one. */
static int gs_try_on_stack(int64_t budget, void (*f)(void *), void *arg) {
    uintptr_t sp = GS_SP(), saved = gs_stack_limit;
    uintptr_t want = budget > 0 && sp > (uintptr_t)budget ? sp - (uintptr_t)budget : sp;
    if (want > gs_stack_limit) GS_SET_STACK_LIMIT(want);
    f(arg);
    GS_SET_STACK_LIMIT(saved);
    return 1;
}
#endif

/* f(arg) on a stack of its own with `budget` bytes of call frames. */
GS_API void gs_on_stack(int64_t budget, void (*f)(void *), void *arg) {
    if (budget > ((int64_t)1 << 46)) gs_panic("the program's stack budget is too large");
    if (!gs_try_on_stack(budget, f, arg)) gs_panic("cannot reserve the program's native stack");
}
"#####;
