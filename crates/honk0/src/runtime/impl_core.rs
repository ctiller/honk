pub const RUNTIME_IMPL_CORE: &str = r#####"
/* Goose runtime — what runtime.h declares and leaves to the runtime: aborts,
   the data stack regions and the faults that reach them, slice pool
   freelists, byte search, text forms and printing. Follows runtime.h, in a
   standalone program's unit or in the runtime object (runtime.h has the
   two); this, runtime_threads.h and runtime_os.h are the only parts of
   either that include the platform's headers. */

static const char *gs_errmsgs[] = {
    "limited array capacity exceeded",
    "slice bounds out of range",
    "relative reference offset overflow",
    "assert failed",
    "invalid capacity",
    "resize growth requires a fill value",
    "resize to a negative length",
    "pop on empty array",
    "thread_wait on an unknown thread id",
    "thread_wait on the current thread",
    "corrupt ADT tag",
    "serialization needs a little-endian host (not supported yet)",
    "invalid slice length",
    "slice not from this pool",
    "non-null relative reference encodes as null",
    "pop_n count negative or beyond the array's length",
    "queue limit of zero or less",
    "invalid array length",
    "slice not within this array",
    "slice pool span tree is corrupt",
    "resize with a fill value below the length",
    "move_from lengths differ",
};

/* Ends the process with `code`, its streams flushed: exit() and every
   runtime error but a contained worker's abort come here. The first thread
   to call it ends the process without the C library's teardown, which two
   threads running at once crash in on Windows, and which nothing of the
   program needs; any later caller waits for that. Under TinyCC the program
   runs inside the compiler, where exit() on the main thread returns to it
   instead. */
static GS_NORETURN void gs_end(int code);

#include <setjmp.h>
#include <stdarg.h>
/* No abort is raised in a signal handler, so the jump leaves the signal
   state alone. */
#ifdef _WIN32
#define gs_setjmp(b)  setjmp(b)
#define gs_longjmp    longjmp
#else
#define gs_setjmp(b)  _setjmp(b)
#define gs_longjmp    _longjmp
#endif

/* The lowest stack address the thread's calls may reach (native.rs), 0 where
   it is not known. */
#define GS_STACK_HEADROOM (128u << 10)
static GS_TLS uintptr_t gs_stack_limit;
#ifdef GS_RUNTIME_OBJECT
uintptr_t gs_main_stack_limit;
#else
static GS_UNUSED uintptr_t gs_main_stack_limit;
#endif
#define GS_SET_STACK_LIMIT(v) do { \
    uintptr_t gs_lim_ = (v); \
    gs_stack_limit = gs_lim_; \
    if (gs_current_thread_id < 0) gs_main_stack_limit = gs_lim_; \
} while (0)

/* The failed check a gs_fail reports (effects §3.3): its Check member
   (gs_catch.rs's GS_K_*, 0 for an abort) and arguments, for a with Check
   or with Abort region to catch (gs_catch_throw). */
static GS_TLS int gs_fail_kind;
static GS_TLS int64_t gs_fail_args[3];
static void gs_catch_throw(const void *msg, int64_t len);
#define GS_FAIL_KIND(k, a, b, c) \
    (gs_fail_kind = (k), gs_fail_args[0] = (a), gs_fail_args[1] = (b), gs_fail_args[2] = (c))

static const gs_fn_sym *gs_fn_syms_tab;
static int64_t gs_fn_syms_len;
static void gs_print_stack_trace(void);

GS_API void gs_register_syms(const gs_fn_sym *syms, int64_t count) {
    gs_fn_syms_tab = syms;
    gs_fn_syms_len = count;
}

GS_API GS_NORETURN void gs_panic(const char *msg) {
    fprintf(stderr, "honk runtime error: %s\n", msg);
    gs_print_stack_trace();
    gs_end(70);
}

/* Where an abort in a contained worker returns to (gs_run_contained), and
   the message it leaves there for thread_wait; NULL on every other thread. */
typedef struct {
    jmp_buf jump;
    uint8_t *msg;
    int64_t len;
} gs_contained;
static GS_TLS gs_contained *gs_contain;
/* Releases the program stacks (native.rs) a jump out of them leaves. */
struct gs_onst;
static GS_NORETURN void gs_onst_longjmp(struct gs_onst *to, jmp_buf *jb);

/* The end of a failed check or abort(msg) (§9.3), whose message is `len`
   bytes at `msg` and the location after it. A contained worker's keeps the
   message, without the "honk runtime error: " every printed one starts
   with, and ends that worker; anything else's prints it and ends the
   process. A NULL file is a check the runtime makes on its own, which has
   no Goose location to print. */
static GS_UNUSED GS_NORETURN void gs_fail(const void *msg, int64_t len, const char *file, int line) {
    static const char lead[] = "honk runtime error: ";
    int64_t pre = sizeof lead - 1;
    gs_catch_throw(msg, len);
    int64_t loc = file ? snprintf(NULL, 0, " (%s:%d)\n", file, line) : 1;
    uint8_t *text = (uint8_t *)malloc((size_t)(pre + len + loc + 1));
    if (!text) {
        if (gs_contain) gs_panic("out of memory recording an aborted thread");
        fputs(lead, stderr);
        fwrite(msg, 1, (size_t)len, stderr);
        if (file) fprintf(stderr, " (%s:%d)\n", file, line);
        else fputc('\n', stderr);
        gs_print_stack_trace();
        gs_end(70);
    }
    memcpy(text, lead, (size_t)pre);
    if (len) memcpy(text + pre, msg, (size_t)len);
    if (file) snprintf((char *)text + pre + len, (size_t)loc + 1, " (%s:%d)\n", file, line);
    else memcpy(text + pre + len, "\n", 2);
    if (gs_contain) {
        memmove(text, text + pre, (size_t)(len + loc - 1));
        gs_contain->msg = text;
        gs_contain->len = len + loc - 1;
        gs_onst_longjmp(NULL, &gs_contain->jump);
    }
    fwrite(text, 1, (size_t)(pre + len + loc), stderr);
    free(text);
    gs_print_stack_trace();
    gs_end(70);
}

/* gs_fail with the message printf formats. */
static GS_UNUSED GS_NORETURN void gs_failf(const char *file, int line, const char *fmt, ...) {
    char buf[512];
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(buf, sizeof buf, fmt, ap);
    va_end(ap);
    gs_fail(buf, n < 0 ? 0 : n < (int)sizeof buf ? n : (int)sizeof buf - 1, file, line);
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

/* A failed check (effects §3.3) whose Check member is k (GS_FAIL_KIND)
   with operands a, b and c; the default abort reports err's message. */
GS_API GS_NORETURN void gs_checkfail(int k, int64_t a, int64_t b, int64_t c, int err,
                                     const char *file, int line) {
    GS_FAIL_KIND(k, a, b, c);
    gs_fail(gs_errmsgs[err], (int64_t)strlen(gs_errmsgs[err]), file, line);
}

/* gs_checkfail with the caller's message (range_index, check_length). */
GS_API GS_NORETURN void gs_checkfail_msg(int k, int64_t a, int64_t b, int64_t c,
                                         const uint8_t *msg, int64_t len, const char *file,
                                         int line) {
    GS_FAIL_KIND(k, a, b, c);
    gs_fail(msg, len, file, line);
}

GS_API GS_NORETURN void gs_contract_fail(const uint8_t *msg, int64_t len, const char *file, int line) {
    GS_FAIL_KIND(8, 0, 0, 0);
    gs_fail((const char *)msg, len, file, line);
}

GS_API GS_NORETURN void gs_abort_msg(const uint8_t *msg, int64_t len, const char *file,
                                     int line) {
    gs_fail(msg, len, file, line);
}

GS_API GS_NORETURN void gs_exit(int64_t code) {
    gs_end((int)code);
}

GS_API GS_NORETURN void gs_idxfail(int64_t i, int64_t n, const char *file, int line) {
    GS_FAIL_KIND(1, i, n, 0);
    gs_failf(file, line, "index %lld out of bounds (length %lld)", (long long)i, (long long)n);
}

GS_API GS_NORETURN void gs_divfail(const char *file, int line) {
    GS_FAIL_KIND(5, 0, 0, 0);
    gs_failf(file, line, "division by zero");
}

GS_API GS_NORETURN void gs_divovf(const char *file, int line) {
    GS_FAIL_KIND(4, 0, 0, 0);
    gs_failf(file, line, "integer overflow in division");
}

GS_API GS_NORETURN void gs_ovf(int64_t a, const char *op, int64_t b, const char *type,
                               const char *file, int line) {
    GS_FAIL_KIND(4, 0, 0, 0);
    gs_failf(file, line, "integer overflow: %lld %s %lld at %s", (long long)a, op,
             (long long)b, type);
}

GS_API GS_NORETURN void gs_ovf_neg(int64_t a, const char *type, const char *file, int line) {
    GS_FAIL_KIND(4, 0, 0, 0);
    gs_failf(file, line, "integer overflow: -(%lld) at %s", (long long)a, type);
}

/* The message of a failing `as` check, with the source value as text. */
static GS_UNUSED GS_NORETURN void gs_asfail(const char *why, const char *num, const char *type,
                                  const char *file, int line) {
    gs_failf(file, line, "as conversion %s: %s as %s", why, num, type);
}

GS_API GS_NORETURN void gs_asfail_i(const char *why, int64_t v, const char *type,
                                    const char *file, int line) {
    char num[24];
    GS_FAIL_KIND(6, v, 0, 0);
    snprintf(num, sizeof(num), "%lld", (long long)v);
    gs_asfail(why, num, type, file, line);
}

GS_API GS_NORETURN void gs_asfail_u(const char *why, uint64_t v, const char *type,
                                    const char *file, int line) {
    char num[24];
    GS_FAIL_KIND(6, (int64_t)v, 0, 0);
    snprintf(num, sizeof(num), "%llu", (unsigned long long)v);
    gs_asfail(why, num, type, file, line);
}

GS_API GS_NORETURN void gs_asfail_f(const char *why, double d, int f32, const char *type,
                                    const char *file, int line) {
    uint8_t num[32];
    uint64_t bits = 0;
    if (f32) {
        float fv = (float)d;
        uint32_t b32 = 0;
        memcpy(&b32, &fv, sizeof b32);
        bits = (uint64_t)b32;
    } else {
        memcpy(&bits, &d, sizeof bits);
    }
    GS_FAIL_KIND(6, (int64_t)bits, 0, 0);
    num[f32 ? gs_fmt_f32(num, (float)d) : gs_fmt_f64(num, d)] = 0;
    gs_asfail(why, (const char *)num, type, file, line);
}

/* ---------------------------------------------------------------------------
   Data stack regions (runtime.h): the program's configuration, handed over
   by gs_rt_start, and every region owned by the current thread program, so
   the fault handler can tell "commit more" from a genuine crash and
   guard-gap overruns abort with a message. Goose workers cannot access
   another thread's storage. Keeping this registry thread-local avoids both
   races with fault handlers and signal-unsafe locks when a different worker
   allocates or exits. */

/* The program's arguments, for stdlib/os.goose (runtime_os.h). */
static int gs_argc;
static char **gs_argv;

/* What a new region reserves: the usable part, which halves whenever the
   platform refuses one (gs_reserve_region), and the guard gap behind it;
   the usable part as configured, for the reports; and the page size, a
   whole number of which the usable part always is (gs_rt_start). */
static size_t gs_region_usable, gs_region_gap, gs_region_reserve, gs_region_page;
/* The worker running on this thread, main's being -1 (runtime_threads.h). */
static GS_TLS int64_t gs_current_thread_id = -1;
/* The program's address space budget for regions and the most regions its
   main program and any one worker can hold, as gs_rt_start was told, and
   the workers that leaves room for: what hardware_threads() reports at
   most. */
static uint64_t gs_stack_budget;
static int64_t gs_mainregions, gs_workerregions;
static int64_t gs_thread_cap = INT64_MAX;

/* A region's own sizes travel with it: those reserved before a refusal
   halved the size are larger than those after. */
typedef struct {
    uint8_t *base;
    size_t usable, size;    /* size: with the guard gap */
    gs_stack *stack;       /* Stable descriptor of the owning data stack. */
    /* Windows: one past the highest page the fault handler has
       committed, so gs_trim_memory releases only what was ever committed
       rather than walking the whole reservation. Unused on POSIX, where
       the kernel supplies pages on touch. */
    uint8_t *committed;
    /* Mapped and unmapped by its owner, not the runtime (gs_track_region). */
    int foreign;
} gs_region;
static GS_TLS gs_region *gs_regions;
static GS_TLS volatile long gs_nregions;
/* The registry's size: the thread program's region count, as the compiler
   worked it out, so a reservation past it is a compiler bug. */
static GS_TLS long gs_regions_cap;
/* The registry's allocated entries: the count, and those the blocks of the
   programs running in the thread program add to it (gs_regions_push). */
static GS_TLS long gs_regions_room;

/* Text without stdio, which a fault handler may not call (nor malloc):
   decimal digits, a size in the largest unit that holds it exactly, and a
   string. Each returns the end of what it wrote. */
static GS_UNUSED char *gs_dec(char *p, uint64_t v) {
    char d[24];
    int n = 0;
    do {
        d[n++] = (char)('0' + v % 10);
        v /= 10;
    } while (v);
    while (n) *p++ = d[--n];
    return p;
}
static GS_UNUSED char *gs_size(char *p, uint64_t bytes) {
    static const char *const units[] = { " bytes", " KB", " MB", " GB", " TB" };
    int u = 0;
    while (u < 4 && bytes && bytes % 1024 == 0) {
        bytes /= 1024;
        u++;
    }
    p = gs_dec(p, bytes);
    for (const char *s = units[u]; *s; s++) *p++ = *s;
    return p;
}
static GS_UNUSED char *gs_text(char *p, const char *s) {
    while (*s) *p++ = *s++;
    return p;
}

/* The report of a data stack overrunning its region into the guard gap,
   for one write from the fault handler: whose stacks, past how much, and
   what raises it. Fits GS_OVERFLOW_TEXT. */
#define GS_OVERFLOW_TEXT 320
static GS_UNUSED size_t gs_overflow_text(char *buf, const gs_region *r) {
    char *p = gs_text(buf, "honk runtime error: data stack overflow: a value on ");
    if (gs_current_thread_id < 0) {
        p = gs_text(p, "main's");
    } else {
        p = gs_text(p, "worker ");
        p = gs_dec(p, (uint64_t)gs_current_thread_id);
        p = gs_text(p, "'s");
    }
    p = gs_text(p, " data stacks grew past the ");
    p = gs_size(p, r->usable);
    p = gs_text(p, " reserved for it");
    if (r->usable < gs_region_reserve) {
        p = gs_text(p, " (halved from ");
        p = gs_size(p, gs_region_reserve);
        p = gs_text(p, " when the platform ran out of address space)");
    }
    p = gs_text(p, "; --stack-reserve or -DGS_STACK_RESERVE raises the reservation, "
                   "up to 256 TB\n");
    return (size_t)(p - buf);
}

GS_API GS_NORETURN void gs_stack_overflow(const void *at) {
    for (long i = 0; i < gs_nregions; i++) {
        const gs_region *r = &gs_regions[i];
        if ((uintptr_t)at - (uintptr_t)r->base < r->size) {
            char msg[GS_OVERFLOW_TEXT];
            fwrite(msg, 1, gs_overflow_text(msg, r), stderr);
            gs_print_stack_trace();
            gs_end(70);
        }
    }
    gs_panic("data stack overflow");
}

/* The calling thread program's registry, empty, as it starts. */
static GS_UNUSED void gs_regions_begin(int64_t capacity) {
    gs_regions_cap = (long)capacity;
    gs_regions_room = (long)(capacity > 0 ? capacity : 1);
    gs_regions = (gs_region *)calloc((size_t)gs_regions_room, sizeof(gs_region));
    if (!gs_regions) gs_panic("out of memory allocating the data stack registry");
    gs_nregions = 0;
}

static void gs_release_region(const gs_region *r);
static void gs_native_stack_free(void);

/* Unregister before unmapping, then drop the registry. */
GS_API void gs_release_regions(void) {
    while (gs_nregions) {
        long i = gs_nregions - 1;
        gs_region r = gs_regions[i];
        gs_nregions = i;
        gs_regions[i].base = NULL;
        if (!r.foreign) gs_release_region(&r);
    }
    free(gs_regions);
    gs_regions = NULL;
    gs_native_stack_free();
}

/* A program a handle runs (language §11.3) has stacks of its own: a block
   of n regions past the thread program's count, reserved as it starts and
   given back as it returns or an abort out of it unwinds (runtime.h's
   gs_program_block). gs_regions_push makes room for them and returns the
   regions held before them; gs_regions_pop releases those after that and
   the room. Programs nest, so their blocks come and go in reverse order. */
GS_API int64_t gs_regions_push(int64_t n) {
    long want = gs_regions_cap + (long)n;
    if (want > gs_regions_room) {
        long room = gs_regions_room * 2 > want ? gs_regions_room * 2 : want;
        gs_region *r = (gs_region *)calloc((size_t)room, sizeof(gs_region));
        if (!r) gs_panic("out of memory allocating the data stack registry");
        if (gs_nregions) memcpy(r, gs_regions, (size_t)gs_nregions * sizeof(gs_region));
        gs_region *old = gs_regions;
        gs_regions = r;
        gs_regions_room = room;
        free(old);
    }
    gs_regions_cap = want;
    return (int64_t)gs_nregions;
}
GS_API void gs_regions_pop(int64_t mark, int64_t n) {
    while (gs_nregions > (long)mark) {
        long i = gs_nregions - 1;
        gs_region r = gs_regions[i];
        gs_nregions = i;
        gs_regions[i].base = NULL;
        if (!r.foreign) gs_release_region(&r);
    }
    gs_regions_cap -= (long)n;
}

#ifdef _WIN32

#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <io.h>
#include <fcntl.h>

static size_t gs_page_size = 0;
/* The vectored handler gs_regions_init registered, for gs_fault_uninstall. */
static void *gs_fault_handle;
#define GS_COMMIT_CHUNK (1u << 20)
/* What each thread program keeps of its native stack for reporting that
   stack's overflow (gs_native_stack_init). */
#define GS_STACK_GUARANTEE (64u << 10)

static GS_UNUSED LONG WINAPI gs_fault_filter(EXCEPTION_POINTERS *ep) {
    DWORD code = ep->ExceptionRecord->ExceptionCode;
    if (code == EXCEPTION_STACK_OVERFLOW) {
        /* On the little stack the guarantee kept: WriteFile rather than
           stdio, which could want more. */
        static const char msg[] = "honk runtime error: native call stack overflow\n";
        DWORD written;
        WriteFile(GetStdHandle(STD_ERROR_HANDLE), msg, sizeof(msg) - 1, &written, NULL);
        gs_print_stack_trace();
        ExitProcess(70);
    }
    if (code != STATUS_ACCESS_VIOLATION)
        return EXCEPTION_CONTINUE_SEARCH;
    uint8_t *hit = (uint8_t *)ep->ExceptionRecord->ExceptionInformation[1];
    for (long i = 0; i < gs_nregions; i++) {
        gs_region *r = &gs_regions[i];
        if ((uintptr_t)hit - (uintptr_t)r->base < r->size) {
            /* Within the usable part: commit another chunk (clamped to the
               region) and resume, or where the system has no more memory to
               commit, say so. Within the gap: a data stack overran. */
            if (hit < r->base + r->usable) {
                uint8_t *page = (uint8_t *)((size_t)hit & ~(gs_page_size - 1));
                size_t n = GS_COMMIT_CHUNK;
                if (page + n > r->base + r->usable)
                    n = (size_t)(r->base + r->usable - page);
                if (VirtualAlloc(page, n, MEM_COMMIT, PAGE_READWRITE)) {
                    if (page + n > r->committed) r->committed = page + n;
                    return EXCEPTION_CONTINUE_EXECUTION;
                }
                static const char nomem[] =
                    "honk runtime error: out of memory committing a data stack\n";
                DWORD written;
                WriteFile(GetStdHandle(STD_ERROR_HANDLE), nomem, sizeof(nomem) - 1, &written,
                          NULL);
                gs_print_stack_trace();
                ExitProcess(70);
            }
            char msg[GS_OVERFLOW_TEXT];
            DWORD written;
            WriteFile(GetStdHandle(STD_ERROR_HANDLE), msg, (DWORD)gs_overflow_text(msg, r),
                      &written, NULL);
            gs_print_stack_trace();
            ExitProcess(70);
        }
    }
    gs_print_stack_trace();
    return EXCEPTION_CONTINUE_SEARCH;
}

/* The unit memory is committed and protected in. */
static GS_UNUSED size_t gs_os_page_size(void) {
    SYSTEM_INFO si;
    GetSystemInfo(&si);
    return si.dwPageSize;
}

/* Installed by main as the runtime starts, before any worker can. */
static GS_UNUSED void gs_regions_init(void) {
    gs_page_size = gs_os_page_size();
    gs_fault_handle = AddVectoredExceptionHandler(1, gs_fault_filter);
    if (!gs_fault_handle)
        gs_panic("cannot install data stack fault handler");
}

/* Sets the calling stack's fault guarantee and returns its [lo, hi) bounds.
   TinyCC's kernel32.def lists neither, so a program it builds looks them up. */
static GS_UNUSED void gs_win_stack_bounds(uintptr_t *lo, uintptr_t *hi) {
    ULONG room = GS_STACK_GUARANTEE;
    ULONG_PTR low = 0, high = 0;
    #ifdef __TINYC__
        HMODULE k32 = GetModuleHandleA("kernel32.dll");
        BOOL (WINAPI *guarantee)(PULONG) = (BOOL (WINAPI *)(PULONG))GetProcAddress(
            k32, "SetThreadStackGuarantee");
        void (WINAPI *limits)(PULONG_PTR, PULONG_PTR) =
            (void (WINAPI *)(PULONG_PTR, PULONG_PTR))GetProcAddress(
                k32, "GetCurrentThreadStackLimits");
        if (guarantee) guarantee(&room);
        if (limits) limits(&low, &high);
    #else
        SetThreadStackGuarantee(&room);
        GetCurrentThreadStackLimits(&low, &high);
    #endif
    *lo = (uintptr_t)low;
    *hi = (uintptr_t)high;
}

/* Run by each thread program's thread as it starts. */
static GS_UNUSED void gs_native_stack_init(void) {
    uintptr_t lo = 0, hi = 0;
    gs_win_stack_bounds(&lo, &hi);
    if (hi > lo) {
        size_t room = hi - lo < 4 * (size_t)GS_STACK_HEADROOM ? (hi - lo) / 4 : GS_STACK_HEADROOM;
        GS_SET_STACK_LIMIT(lo + room);
    }
}

static GS_UNUSED void gs_native_stack_free(void) {}

/* Address space for one region, or NULL where the platform has none left
   to give: nothing is committed until the fault handler is asked. */
static GS_UNUSED uint8_t *gs_os_reserve(size_t usable, size_t size) {
    (void)usable;
    return (uint8_t *)VirtualAlloc(0, size, MEM_RESERVE, PAGE_READWRITE);
}

static GS_UNUSED void gs_release_region(const gs_region *r) {
    if (!VirtualFree(r->base, 0, MEM_RELEASE))
        gs_panic("cannot release data stack address space");
}

/* Faults are handled as before gs_regions_init (gs_rt_stop). TinyCC's
   kernel32.def does not list RemoveVectoredExceptionHandler, so a program
   it builds looks it up, as gs_native_stack_init does. */
static GS_UNUSED void gs_fault_uninstall(void) {
    if (gs_fault_handle) {
        #ifdef __TINYC__
            ULONG (WINAPI *remove)(PVOID) = (ULONG (WINAPI *)(PVOID))GetProcAddress(
                GetModuleHandleA("kernel32.dll"), "RemoveVectoredExceptionHandler");
            if (remove) remove(gs_fault_handle);
        #else
            RemoveVectoredExceptionHandler(gs_fault_handle);
        #endif
    }
    gs_fault_handle = NULL;
}

/* Whether this is the first call of gs_end; and where the later ones wait. */
static GS_UNUSED int gs_end_first(void) {
    static volatile LONG ended;
    return !InterlockedExchange(&ended, 1);
}
static GS_UNUSED GS_NORETURN void gs_park(void) {
    for (;;) Sleep(INFINITE);
}

#else  /* posix */

#include <sys/mman.h>
#include <unistd.h>
#ifdef __linux__
#include <ucontext.h>
#endif
#if (defined(__linux__) || defined(__APPLE__)) && !defined(__TINYC__)
#include <execinfo.h>
#define GS_HAS_BACKTRACE 1
#endif
#include <signal.h>
#include <pthread.h>

/* The calling thread's native stack, from GS_NATIVE_SLOP below its lowest
   usable address up to its top: a fault in there is that stack overflowing,
   whether on the guard below it or at a limit the kernel would not grow it
   past. The slop covers a frame larger than the guard reaching over it.
   Empty where the platform cannot tell. */
#define GS_NATIVE_SLOP (64u << 10)
static GS_TLS uintptr_t gs_native_lo, gs_native_hi;
/* The alternate signal stack gs_native_stack_init allocated, if it did. */
static GS_TLS void *gs_sigstack;
#define GS_SIGSTACK_MIN (64u << 10)
/* What the fault handler replaced, for the faults that are not its own,
   and which of them it did (1: SIGSEGV, 2: SIGBUS), for gs_fault_uninstall. */
static struct sigaction gs_prev_segv, gs_prev_bus;
static int gs_fault_installed;

/* For gs_trim_memory, which discards whole pages only. */
static size_t gs_page_size = 0;

static GS_UNUSED void gs_fault_handler(int sig, siginfo_t *info, void *ctx) {
    (void)ctx;
    uint8_t *hit = (uint8_t *)info->si_addr;
    for (long i = 0; i < gs_nregions; i++) {
        gs_region *r = &gs_regions[i];
        if ((uintptr_t)hit - (uintptr_t)r->base < r->size) {
            char msg[GS_OVERFLOW_TEXT];
            ssize_t w = write(2, msg, gs_overflow_text(msg, r));
            (void)w;
            gs_print_stack_trace();
            _exit(70);
        }
    }
    if ((uintptr_t)hit - gs_native_lo < gs_native_hi - gs_native_lo) {
        static const char msg[] = "honk runtime error: native call stack overflow\n";
        ssize_t w = write(2, msg, sizeof(msg) - 1);
        (void)w;
        gs_print_stack_trace();
        _exit(70);
    }
    /* Not ours: report the stack trace and let the access fault again under
       what handled it before, the default action or a sanitizer's report. */
    gs_print_stack_trace();
    sigaction(sig, sig == SIGSEGV ? &gs_prev_segv : &gs_prev_bus, NULL);
}

/* The unit memory is mapped and protected in. */
static GS_UNUSED size_t gs_os_page_size(void) {
    long n = sysconf(_SC_PAGESIZE);
    return n > 0 ? (size_t)n : 4096;
}

static GS_UNUSED void gs_regions_init(void) {
    gs_page_size = gs_os_page_size();
    #ifdef GS_HAS_BACKTRACE
    {
        void *bt_warm[1];
        (void)backtrace(bt_warm, 1);
    }
    #endif
    struct sigaction sa;
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = gs_fault_handler;
    /* A native stack overflow leaves the handler no room on the thread's own. */
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    if (sigaction(SIGSEGV, &sa, &gs_prev_segv))
        gs_panic("cannot install data stack fault handler");
    gs_fault_installed = 1;
    #ifdef SIGBUS
        if (sigaction(SIGBUS, &sa, &gs_prev_bus))
            gs_panic("cannot install data stack fault handler");
        gs_fault_installed |= 2;
    #endif
}

#ifdef __linux__
/* pthread.h declares it only under _GNU_SOURCE, which would have to come
   before every system header a file includes. */
int pthread_getattr_np(pthread_t, pthread_attr_t *);
#endif

static GS_UNUSED size_t gs_sigstack_size(void) {
    return SIGSTKSZ > GS_SIGSTACK_MIN ? (size_t)SIGSTKSZ : (size_t)GS_SIGSTACK_MIN;
}

/* Run by each thread program's thread as it starts: an alternate stack for
   the fault handler, unless the thread has one (ASan gives every thread its
   own), and the bounds of the thread's stack. */
static GS_UNUSED void gs_native_stack_init(void) {
    stack_t ss;
    uintptr_t lo = 0, hi = 0;
    if (!sigaltstack(NULL, &ss) && (ss.ss_flags & SS_DISABLE)) {
        ss.ss_size = gs_sigstack_size();
        ss.ss_sp = malloc(ss.ss_size);
        ss.ss_flags = 0;
        if (ss.ss_sp && !sigaltstack(&ss, NULL)) gs_sigstack = ss.ss_sp;
        else free(ss.ss_sp);
    }
    #if defined(__APPLE__)
        hi = (uintptr_t)pthread_get_stackaddr_np(pthread_self());
        lo = hi - pthread_get_stacksize_np(pthread_self());
    #elif defined(__linux__)
        pthread_attr_t attr;
        void *base;
        size_t size;
        if (!pthread_getattr_np(pthread_self(), &attr)) {
            if (!pthread_attr_getstack(&attr, &base, &size)) {
                lo = (uintptr_t)base;
                hi = lo + size;
            }
            pthread_attr_destroy(&attr);
        }
    #endif
    if (lo > GS_NATIVE_SLOP) {
        gs_native_lo = lo - GS_NATIVE_SLOP;
        gs_native_hi = hi;
        /* A thread stack too small for the headroom keeps a quarter. */
        size_t room = hi - lo < 4 * (size_t)GS_STACK_HEADROOM ? (hi - lo) / 4 : GS_STACK_HEADROOM;
        GS_SET_STACK_LIMIT(lo + room);
    }
}

/* At a thread program's end, the alternate stack gs_native_stack_init gave
   it. */
static GS_UNUSED void gs_native_stack_free(void) {
    stack_t ss;
    if (!gs_sigstack) return;
    memset(&ss, 0, sizeof(ss));
    ss.ss_flags = SS_DISABLE;
    ss.ss_size = gs_sigstack_size();"#####;
