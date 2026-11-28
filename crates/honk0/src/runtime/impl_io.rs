pub const RUNTIME_IMPL_IO: &str = r#####"
    sigaltstack(&ss, NULL);
    free(gs_sigstack);
    gs_sigstack = NULL;
}

/* Address space for one region, or NULL where the platform has none left
   to give: its address space or an address-space limit exhausted, or
   strict overcommit accounting, which counts even a MAP_NORESERVE mapping.
   Commit-on-touch via overcommit; the gap at the end stays PROT_NONE. */
static GS_UNUSED uint8_t *gs_os_reserve(size_t usable, size_t size) {
    void *p = mmap(NULL, size, PROT_READ | PROT_WRITE,
                   MAP_PRIVATE | MAP_ANONYMOUS
                   #ifdef MAP_NORESERVE
                       | MAP_NORESERVE
                   #endif
                   , -1, 0);
    if (p == MAP_FAILED) return NULL;
    if (mprotect((uint8_t *)p + usable, size - usable, PROT_NONE)) {
        munmap(p, size);
        gs_panic("cannot protect data stack guard gap");
    }
    /* Most stacks hold a few bytes, which a transparent huge page at the
       start would commit 2 MB for. */
    #ifdef MADV_NOHUGEPAGE
        madvise(p, usable < (2u << 20) ? usable : (2u << 20), MADV_NOHUGEPAGE);
    #endif
    return (uint8_t *)p;
}

static GS_UNUSED void gs_release_region(const gs_region *r) {
    if (munmap(r->base, r->size)) gs_panic("cannot release data stack address space");
}

/* Faults are handled as before gs_regions_init (gs_rt_stop). */
static GS_UNUSED void gs_fault_uninstall(void) {
    if (gs_fault_installed & 1) sigaction(SIGSEGV, &gs_prev_segv, NULL);
    #ifdef SIGBUS
        if (gs_fault_installed & 2) sigaction(SIGBUS, &gs_prev_bus, NULL);
    #endif
    gs_fault_installed = 0;
}

/* Whether this is the first call of gs_end; and where the later ones wait.
   TinyCC names the memory orders in its stdatomic.h alone. */
#ifndef __ATOMIC_SEQ_CST
#define __ATOMIC_SEQ_CST 5
#endif
static GS_UNUSED int gs_end_first(void) {
    static int ended;
    return !__atomic_fetch_add(&ended, 1, __ATOMIC_SEQ_CST);
}
static GS_UNUSED GS_NORETURN void gs_park(void) {
    for (;;) pause();
}

#endif

static GS_UNUSED void gs_err_write(const char *buf, size_t len) {
    if (!len) return;
#ifdef _WIN32
    DWORD written;
    WriteFile(GetStdHandle(STD_ERROR_HANDLE), buf, (DWORD)len, &written, NULL);
#else
    ssize_t w = write(2, buf, len);
    (void)w;
#endif
}

static GS_UNUSED const gs_fn_sym *gs_lookup_sym(uintptr_t pc) {
    const gs_fn_sym *best = NULL;
    uintptr_t best_addr = 0;
    for (int64_t i = 0; i < gs_fn_syms_len; i++) {
        uintptr_t a = (uintptr_t)gs_fn_syms_tab[i].addr;
        if (a <= pc && a >= best_addr) {
            best = &gs_fn_syms_tab[i];
            best_addr = a;
        }
    }
    if (!best || !best->name || pc - best_addr > (512u << 10)) return NULL;
    return best;
}

static GS_UNUSED void gs_write_sym_frame(const gs_fn_sym *sym, int rep) {
    char line[512];
    char *p = gs_text(line, "  at ");
    const char *nm = sym->name ? sym->name : "<unknown>";
    for (int k = 0; nm[k] && p < line + 220; k++) *p++ = nm[k];
    if (sym->file && sym->file[0]) {
        p = gs_text(p, " (");
        const char *fl = sym->file;
        for (int k = 0; fl[k] && p < line + 440; k++) *p++ = fl[k];
        if (sym->line > 0) {
            *p++ = ':';
            p = gs_dec(p, (uint64_t)sym->line);
        }
        *p++ = ')';
    }
    if (rep > 1) {
        p = gs_text(p, " (repeated ");
        p = gs_dec(p, (uint64_t)rep);
        p = gs_text(p, " times)");
    }
    *p++ = '\n';
    gs_err_write(line, (size_t)(p - line));
}

static GS_UNUSED void gs_print_stack_trace(void) {
    void *pcs[64];
    int n = 0;
#ifdef _WIN32
    #ifndef __TINYC__
        n = (int)CaptureStackBackTrace(0, 64, pcs, NULL);
    #endif
#elif defined(GS_HAS_BACKTRACE)
    n = backtrace(pcs, 64);
#endif
    if (n <= 0) return;
    fflush(stderr);
    if (!gs_fn_syms_tab || gs_fn_syms_len <= 0) {
#if defined(GS_HAS_BACKTRACE)
        backtrace_symbols_fd(pcs, n, 2);
#endif
        return;
    }
    const gs_fn_sym *prev = NULL;
    int rep = 0, shown = 0;
    for (int i = 0; i < n; i++) {
        const gs_fn_sym *sym = gs_lookup_sym((uintptr_t)pcs[i]);
        if (!sym) continue;
        if (sym == prev) {
            rep++;
            continue;
        }
        if (prev) {
            if (shown < 24) gs_write_sym_frame(prev, rep);
            shown++;
        }
        prev = sym;
        rep = 1;
    }
    if (prev && shown < 24) {
        gs_write_sym_frame(prev, rep);
        shown++;
    } else if (prev) {
        shown++;
    }
    if (shown > 24) {
        char tail[80];
        char *p = gs_text(tail, "  ... (");
        p = gs_dec(p, (uint64_t)(shown - 24));
        p = gs_text(p, " more frames)\n");
        gs_err_write(tail, (size_t)(p - tail));
    }
}

static GS_UNUSED GS_NORETURN void gs_end(int code) {
#ifdef GS_HOSTED_JIT
    gs_jit_exit(code);
#else
    if (!gs_end_first()) gs_park();
    fflush(NULL);
    #ifdef __TINYC__
        if (gs_current_thread_id < 0) exit(code);
    #endif
    _Exit(code);
#endif
}

/* The smallest a region gets before a refusal is fatal. */
#define GS_REGION_MIN (1u << 20)

/* A region of the size new ones currently get. Where the platform refuses
   one, every region from then on is half as large, in whole pages, down to
   GS_REGION_MIN: a smaller region is always safe, since the checks the
   compiler leaves out assume no more than GS_STACK_RESERVE bytes in a
   stack, and the guard gap behind a smaller one aborts growth that much
   sooner. Workers racing through a refusal may each halve the size once
   more than needed, or restore a larger one for a moment; it only ever
   settles downward. */
GS_API uint8_t *gs_reserve_region(gs_stack *stack) {
    if (gs_nregions >= gs_regions_cap)
        gs_panic("too many data stack regions");
    size_t usable = gs_region_usable;
    uint8_t *p;
    for (;;) {
        p = gs_os_reserve(usable, usable + gs_region_gap);
        if (p) break;
        if (usable <= GS_REGION_MIN) gs_panic("cannot reserve data stack address space");
        usable /= 2;
        usable -= usable % gs_region_page;
        gs_region_usable = usable;
    }
    long i = gs_nregions;
    gs_regions[i].base = p;
    gs_regions[i].usable = usable;
    gs_regions[i].size = usable + gs_region_gap;
    gs_regions[i].stack = stack;
    gs_regions[i].committed = p;
    gs_regions[i].foreign = 0;
    gs_nregions = i + 1;  /* Publish only the initialized entry. */
    return p;
}

/* A region its owner mapped and guards itself (honkc's x64 data stacks,
   laid out in one mapping), registered as gs_reserve_region's are, for the
   fault handler, gs_stack_overflow and gs_trim_memory: usable bytes from
   base, size with the guard gap. The runtime never unmaps it; the owner
   forgets it (gs_forget_regions) before unmapping it. */
GS_API void gs_track_region(gs_stack *stack, uint8_t *base, int64_t usable, int64_t size) {
    if (gs_nregions >= gs_regions_cap)
        gs_panic("too many data stack regions");
    long i = gs_nregions;
    gs_regions[i].base = base;
    gs_regions[i].usable = (size_t)usable;
    gs_regions[i].size = (size_t)size;
    gs_regions[i].stack = stack;
    gs_regions[i].committed = base;
    gs_regions[i].foreign = 1;
    gs_nregions = i + 1;
}

/* Unregisters the calling thread program's regions that start in the n
   bytes from lo, as their owner is about to unmap them. */
GS_API void gs_forget_regions(const uint8_t *lo, int64_t n) {
    long k = 0;
    for (long i = 0; i < gs_nregions; i++) {
        if ((uintptr_t)gs_regions[i].base - (uintptr_t)lo < (uintptr_t)n) continue;
        gs_regions[k++] = gs_regions[i];
    }
    gs_nregions = k;
}

/* Explicit rather than on every rewind: short-lived scratch can reuse its
   pages cheaply, while a long-running application can give them back after
   replacing a large document. Keep the virtual reservation and the partly
   used final page; limited-array capacity and live borrowed values are below
   the synchronized top and remain intact. Each worker has its own registry.

   Eager on purpose: Windows decommits, which returns the commit charge as
   well as the physical pages (DiscardVirtualMemory and MEM_RESET keep the
   charge), and Linux's MADV_DONTNEED drops the pages from RSS at once,
   where MADV_FREE leaves them counted until the kernel is short of memory.
   On macOS MADV_DONTNEED reclaims nothing reliably, so replace the unused
   suffix with fresh anonymous memory. MAP_FIXED replaces it atomically,
   without making the address range available to another thread. Trimming
   covers the full unused reservation; ordinary growth needs no tracking
   or signal handler, and neither does growth into the replacement mapping.

   Only generated code may call this, through os.trim_memory, whose callers
   publish their cached tops first (SFunction::readsalltops). C reached
   from Goose through another extern must not: tops cached by the Goose
   frames above it would still be stale, and live pages above them lost. */
GS_API uint8_t gs_trim_memory(void) {
    uintptr_t page = (uintptr_t)gs_page_size;
    int ok = 1;
    for (long i = 0; i < gs_nregions; i++) {
        gs_region *r = &gs_regions[i];
        uintptr_t base = (uintptr_t)r->base, top = (uintptr_t)r->stack->top;
        /* A top outside its own region is a compiler or runtime bug, not
           something the OS refused: carrying on could discard live data. */
        if (top < base || top - base > r->usable)
            gs_panic("data stack top outside its region in trim_memory");
        uintptr_t start = (top + page - 1) / page * page;
        uintptr_t end = (base + r->usable) / page * page;
#ifdef _WIN32
        /* Nothing above the commit mark was ever committed (base is
           allocation-aligned and the mark page-aligned). */
        if ((uintptr_t)r->committed < end) end = (uintptr_t)r->committed;
#endif
        if (start >= end) continue;
        size_t len = (size_t)(end - start);
#ifdef _WIN32
        /* The access-fault handler commits the pages again on growth. */
        if (VirtualFree((void *)start, len, MEM_DECOMMIT))
            r->committed = (uint8_t *)start;
        else
            ok = 0;
#elif defined(__APPLE__)
        if (mmap((void *)start, len, PROT_READ | PROT_WRITE,
                 MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED, -1, 0) == MAP_FAILED)
            ok = 0;
#else
        /* Linux walks only the page tables that were ever populated, so the
           untouched rest of the reservation costs it little. */
        if (madvise((void *)start, len, MADV_DONTNEED)) ok = 0;
#endif
    }
    return (uint8_t)ok;
}

/* ---------------------------------------------------------------------------
   The layout of a span tree, which std's slice_pool keeps its free (index,
   count) spans in (runtime_os.h has its functions): a B+ tree ordered by
   index, whose leaves hold spans, and whose every inner entry holds the
   first index and the largest count in the subtree under it. Nodes are
   GS_SPAN_NODE bytes, numbered from the nodes' base. */

#define GS_SPAN_LEAF ((GS_SPAN_NODE - 16) / 16)
#define GS_SPAN_FAN ((GS_SPAN_NODE - 16) / 24)
/* A full node splits into halves and an empty one leaves its parent, so
   every level a tree gains takes about GS_SPAN_FAN / 2 times the insertions
   of the one before: no tree gets this deep. */
#define GS_SPAN_DEPTH 24

/* `link` chains emptied nodes. */
typedef struct { int64_t n, link, idx[GS_SPAN_LEAF], cnt[GS_SPAN_LEAF]; } gs_spleaf;
typedef struct { int64_t n, link, key[GS_SPAN_FAN], max[GS_SPAN_FAN], child[GS_SPAN_FAN]; } gs_spinner;
typedef struct { int64_t root, height, chain; } gs_sphead;

#define GS_SPLEAF(p, i) ((gs_spleaf *)((p)->base + (i) * GS_SPAN_NODE))
#define GS_SPINNER(p, i) ((gs_spinner *)((p)->base + (i) * GS_SPAN_NODE))

/* The largest of the w counts at v, or `stop` as soon as one reaches it. */
static GS_UNUSED int64_t gs_sp_most(const int64_t *v, int64_t w, int64_t stop) {
    int64_t m = 0, k;
    for (k = 0; k < w && m < stop; k++)
        if (v[k] > m) m = v[k];
    return m;
}
"#####;
