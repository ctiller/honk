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
    gs_nregions = i + 1;  /* Publish only the initialized entry. */
    return p;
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
   Slice pools (§5.4, `reusable[]`). The freelist holds the free (index,
   count) spans, no two of them touching, in a B+ tree ordered by index:
   leaves hold spans, and every inner entry holds the first index and the
   largest count in the subtree under it, which is what lets first fit, the
   span at or before an index, and the last span each be found by one
   descent. Nodes are GS_SPAN_NODE bytes, numbered from the freelist's base:
   node 0 is the header, and the others come off a chain of emptied nodes or
   past the last one, so the node count is the freelist's size, and the
   tree, in node numbers, is copied whole when a worker takes a copy of its
   pool. A freelist starts empty, without a header, until a span is freed.
   Every span comes from a slice of the pool, so spans stay inside the pool's
   length whatever the program frees: freeing a slice twice leaves
   overlapping spans that hand the same elements out twice, never anything
   outside the pool. */

#define GS_SPAN_LEAF ((GS_SPAN_NODE - 16) / 16)
#define GS_SPAN_FAN ((GS_SPAN_NODE - 16) / 24)
/* A full node splits into halves and an empty one leaves its parent, so
   every level a tree gains takes about GS_SPAN_FAN / 2 times the insertions
   of the one before: no freelist gets this deep. */
#define GS_SPAN_DEPTH 24

/* `link` chains emptied nodes. */
typedef struct { int64_t n, link, idx[GS_SPAN_LEAF], cnt[GS_SPAN_LEAF]; } gs_spleaf;
typedef struct { int64_t n, link, key[GS_SPAN_FAN], max[GS_SPAN_FAN], child[GS_SPAN_FAN]; } gs_spinner;
typedef struct { int64_t root, height, chain; } gs_sphead;

/* A freelist, and a path down it: the node and entry taken at each level,
   the leaf's last. */
typedef struct {
    uint8_t *base;
    int64_t *n;
    uint8_t **top;
    int64_t h, node[GS_SPAN_DEPTH], pos[GS_SPAN_DEPTH];
} gs_sppath;

#define GS_SPHEAD(p) ((gs_sphead *)(p)->base)
#define GS_SPLEAF(p, i) ((gs_spleaf *)((p)->base + (i) * GS_SPAN_NODE))
#define GS_SPINNER(p, i) ((gs_spinner *)((p)->base + (i) * GS_SPAN_NODE))

static GS_UNUSED int64_t gs_sp_newnode(gs_sppath *p) {
    int64_t i = GS_SPHEAD(p)->chain;
    if (i) {
        GS_SPHEAD(p)->chain = GS_SPLEAF(p, i)->link;
        return i;
    }
    *p->top += GS_SPAN_NODE;
    return (*p->n)++;
}

static GS_UNUSED void gs_sp_dropnode(gs_sppath *p, int64_t i) {
    GS_SPLEAF(p, i)->link = GS_SPHEAD(p)->chain;
    GS_SPHEAD(p)->chain = i;
}

/* Moves a node's entries from position s on up one, making room at s, or
   those after s down onto it. A loop over the arrays together rather than
   a memmove of each: a node holds a few entries, and the call costs more
   than moving them. */
static GS_UNUSED void gs_sp_open(gs_spleaf *lf, int64_t s) {
    int64_t j;
    for (j = lf->n; j > s; j--) {
        lf->idx[j] = lf->idx[j - 1];
        lf->cnt[j] = lf->cnt[j - 1];
    }
    lf->n++;
}

static GS_UNUSED void gs_sp_close(gs_spleaf *lf, int64_t s) {
    int64_t j;
    lf->n--;
    for (j = s; j < lf->n; j++) {
        lf->idx[j] = lf->idx[j + 1];
        lf->cnt[j] = lf->cnt[j + 1];
    }
}

static GS_UNUSED void gs_sp_openin(gs_spinner *in, int64_t s) {
    int64_t j;
    for (j = in->n; j > s; j--) {
        in->key[j] = in->key[j - 1];
        in->max[j] = in->max[j - 1];
        in->child[j] = in->child[j - 1];
    }
    in->n++;
}

static GS_UNUSED void gs_sp_closein(gs_spinner *in, int64_t s) {
    int64_t j;
    in->n--;
    for (j = s; j < in->n; j++) {
        in->key[j] = in->key[j + 1];
        in->max[j] = in->max[j + 1];
        in->child[j] = in->child[j + 1];
    }
}

/* The largest of the w counts at v, or `stop` as soon as one reaches it. */
static GS_UNUSED int64_t gs_sp_most(const int64_t *v, int64_t w, int64_t stop) {
    int64_t m = 0, k;
    for (k = 0; k < w && m < stop; k++)
        if (v[k] > m) m = v[k];
    return m;
}

/* The largest count under node i, a leaf or an inner node, or `stop` as
   soon as one reaches it. */
static GS_UNUSED int64_t gs_sp_max(gs_sppath *p, int64_t i, int leaf, int64_t stop) {
    return leaf ? gs_sp_most(GS_SPLEAF(p, i)->cnt, GS_SPLEAF(p, i)->n, stop)
                : gs_sp_most(GS_SPINNER(p, i)->max, GS_SPINNER(p, i)->n, stop);
}

static GS_UNUSED int64_t gs_sp_key(gs_sppath *p, int64_t i, int leaf) {
    return leaf ? GS_SPLEAF(p, i)->idx[0] : GS_SPINNER(p, i)->key[0];
}

/* Brings the entries above level l of the path (the leaf being level h) up
   to date with the node below each, after one count in the node at level l
   went from `was` to `now` (0 for an entry added or removed), stopping at
   the first entry that is unchanged. A node's largest count is rescanned
   only where the count that held it shrank, and only until another as
   large turns up; a `was` of INT64_MAX rescans the node at level l whole,
   whatever changed in it. */
static GS_UNUSED void gs_sp_fix(gs_sppath *p, int64_t l, int64_t was, int64_t now) {
    for (; l > 0; l--) {
        gs_spinner *in = GS_SPINNER(p, p->node[l - 1]);
        int64_t k = p->pos[l - 1], c = p->node[l], m = in->max[k];
        int leaf = l == p->h;
        int64_t key = gs_sp_key(p, c, leaf);
        int64_t nm = now >= m ? now : was < m ? m : gs_sp_max(p, c, leaf, was);
        if (in->key[k] == key && nm == m) return;
        in->key[k] = key;
        in->max[k] = nm;
        was = m;
        now = nm;
    }
}

/* Descends to the leaf holding the last span that starts at or before idx,
   and returns its position there, or -1 where no span does. */
static GS_UNUSED int64_t gs_sp_find(gs_sppath *p, int64_t idx) {
    int64_t l, i = GS_SPHEAD(p)->root, k;
    gs_spleaf *lf;
    p->h = GS_SPHEAD(p)->height;
    for (l = 0; l < p->h; l++) {
        gs_spinner *in = GS_SPINNER(p, i);
        for (k = 1; k < in->n && in->key[k] <= idx; k++) {}
        p->node[l] = i;
        p->pos[l] = k - 1;
        i = in->child[k - 1];
    }
    p->node[p->h] = i;
    lf = GS_SPLEAF(p, i);
    for (k = 0; k < lf->n && lf->idx[k] <= idx; k++) {}
    p->pos[p->h] = k - 1;
    return k - 1;
}

/* A node full at the root splits under a new root of the two halves. */
static GS_UNUSED void gs_sp_newroot(gs_sppath *p, int64_t a, int64_t b, int leaf) {
    int64_t r = gs_sp_newnode(p);
    gs_spinner *rn = GS_SPINNER(p, r);
    rn->n = 2;
    rn->key[0] = gs_sp_key(p, a, leaf);
    rn->max[0] = gs_sp_max(p, a, leaf, INT64_MAX);
    rn->child[0] = a;
    rn->key[1] = gs_sp_key(p, b, leaf);
    rn->max[1] = gs_sp_max(p, b, leaf, INT64_MAX);
    rn->child[1] = b;
    GS_SPHEAD(p)->root = r;
    GS_SPHEAD(p)->height++;
}

/* Puts the entry for node `child` at position k of the inner node at level
   l of the path, splitting full nodes on the way up. */
static GS_UNUSED void gs_sp_addchild(gs_sppath *p, int64_t l, int64_t k, int64_t child, int leaf) {
    for (;;) {
        gs_spinner *in = GS_SPINNER(p, p->node[l]), *o = in;
        int64_t key = gs_sp_key(p, child, leaf), max = gs_sp_max(p, child, leaf, INT64_MAX);
        int64_t s = k, nn = 0;
        if (in->n == GS_SPAN_FAN) {
            int64_t half = GS_SPAN_FAN / 2;
            gs_spinner *r;
            nn = gs_sp_newnode(p);
            r = GS_SPINNER(p, nn);
            r->n = in->n - half;
            memcpy(r->key, in->key + half, (size_t)r->n * 8);
            memcpy(r->max, in->max + half, (size_t)r->n * 8);
            memcpy(r->child, in->child + half, (size_t)r->n * 8);
            in->n = half;
            if (k > half) {
                o = r;
                s = k - half;
            }
        }
        gs_sp_openin(o, s);
        o->key[s] = key;
        o->max[s] = max;
        o->child[s] = child;
        if (!nn) {
            gs_sp_fix(p, l, 0, max);
            return;
        }
        if (l == 0) {
            gs_sp_newroot(p, p->node[0], nn, 0);
            return;
        }
        /* The node keeps its place above, and its new right half goes
           after it. */
        gs_sp_fix(p, l, INT64_MAX, 0);
        child = nn;
        leaf = 0;
        k = p->pos[l - 1] + 1;
        l--;
    }
}

/* Puts span (idx, cnt) at position k of the path's leaf. */
static GS_UNUSED void gs_sp_insert(gs_sppath *p, int64_t k, int64_t idx, int64_t cnt) {
    gs_spleaf *lf = GS_SPLEAF(p, p->node[p->h]), *o = lf;
    int64_t s = k, nn = 0;
    if (lf->n == GS_SPAN_LEAF) {
        int64_t half = GS_SPAN_LEAF / 2;
        gs_spleaf *r;
        nn = gs_sp_newnode(p);
        r = GS_SPLEAF(p, nn);
        r->n = lf->n - half;
        memcpy(r->idx, lf->idx + half, (size_t)r->n * 8);
        memcpy(r->cnt, lf->cnt + half, (size_t)r->n * 8);
        lf->n = half;
        if (k > half) {
            o = r;
            s = k - half;
        }
    }
    gs_sp_open(o, s);
    o->idx[s] = idx;
    o->cnt[s] = cnt;
    if (!nn) {
        gs_sp_fix(p, p->h, 0, cnt);
    } else if (p->h == 0) {
        gs_sp_newroot(p, p->node[0], nn, 1);
    } else {
        gs_sp_fix(p, p->h, INT64_MAX, 0);
        gs_sp_addchild(p, p->h - 1, p->pos[p->h - 1] + 1, nn, 1);
    }
}

/* Removes the span at position k of the path's leaf. An emptied node
   leaves its parent, and a root left with one child hands the root down. */
static GS_UNUSED void gs_sp_delete(gs_sppath *p, int64_t k) {
    gs_spleaf *lf = GS_SPLEAF(p, p->node[p->h]);
    int64_t c = lf->cnt[k], l;
    gs_sp_close(lf, k);
    if (lf->n > 0 || p->h == 0) {
        gs_sp_fix(p, p->h, c, 0);
        return;
    }
    gs_sp_dropnode(p, p->node[p->h]);
    for (l = p->h - 1;; l--) {
        gs_spinner *in = GS_SPINNER(p, p->node[l]);
        int64_t e = p->pos[l], m = in->max[e];
        gs_sp_closein(in, e);
        if (in->n > 0) {
            gs_sp_fix(p, l, m, 0);
            break;
        }
        /* Never the root: a root of one child is handed down below, so
           every root has two or more. */
        gs_sp_dropnode(p, p->node[l]);
    }
    while (GS_SPHEAD(p)->height > 0 && GS_SPINNER(p, GS_SPHEAD(p)->root)->n == 1) {
        int64_t r = GS_SPHEAD(p)->root;
        GS_SPHEAD(p)->root = GS_SPINNER(p, r)->child[0];
        GS_SPHEAD(p)->height--;
        gs_sp_dropnode(p, r);
    }
}

/* Takes cnt elements off the front of the span at position k of the path's
   leaf, or the whole span where it holds no more. */
static GS_UNUSED void gs_sp_take(gs_sppath *p, int64_t k, int64_t cnt) {
    gs_spleaf *lf = GS_SPLEAF(p, p->node[p->h]);
    int64_t c = lf->cnt[k];
    if (c <= cnt) {
        gs_sp_delete(p, k);
        return;
    }
    lf->idx[k] += cnt;
    lf->cnt[k] = c - cnt;
    gs_sp_fix(p, p->h, c, c - cnt);
}

/* The front of the first span holding cnt, in index order, else the end of
   the array, where a free span that reaches the end starts the run. The
   caller grows the array to the returned index plus cnt. First fit rather
   than best: in index order it packs runs toward the start and leaves the
   end free. */
GS_API int64_t gs_spans_alloc(uint8_t *base, int64_t *n, uint8_t **top, int64_t len,
                              int64_t cnt) {
    gs_sppath p;
    int64_t l, i, k = 0, j, m, c, now, idx, before[GS_SPAN_DEPTH];
    gs_spleaf *lf = NULL;
    if (cnt == 0 || *n == 0) return len;
    p.base = base;
    p.n = n;
    p.top = top;
    p.h = GS_SPHEAD(&p)->height;
    i = GS_SPHEAD(&p)->root;
    /* Down the first entry at each level whose largest count holds cnt,
       noting the largest count of the ones before it, all smaller than
       cnt, for bringing the entries up to date once the span is taken
       from. Where the root holds none, down to the last span. */
    for (l = 0; l < p.h; l++) {
        gs_spinner *in = GS_SPINNER(&p, i);
        for (k = 0, m = 0; k < in->n && in->max[k] < cnt; k++)
            if (in->max[k] > m) m = in->max[k];
        if (k == in->n) break;
        p.node[l] = i;
        p.pos[l] = k;
        before[l] = m;
        i = in->child[k];
    }
    if (l == p.h) {
        lf = GS_SPLEAF(&p, i);
        for (k = 0, m = 0; k < lf->n && lf->cnt[k] < cnt; k++)
            if (lf->cnt[k] > m) m = lf->cnt[k];
        before[l] = m;
    }
    if (l < p.h || k == lf->n) {
        for (l = 0, i = GS_SPHEAD(&p)->root; l < p.h; l++) {
            gs_spinner *in = GS_SPINNER(&p, i);
            p.node[l] = i;
            p.pos[l] = in->n - 1;
            i = in->child[in->n - 1];
        }
        p.node[p.h] = i;
        lf = GS_SPLEAF(&p, i);
        k = lf->n - 1;
        if (k < 0 || lf->idx[k] + lf->cnt[k] != len) return len;
        idx = lf->idx[k];
        gs_sp_take(&p, k, cnt);
        return idx;
    }
    p.node[p.h] = i;
    p.pos[p.h] = k;
    idx = lf->idx[k];
    c = lf->cnt[k];
    if (c > cnt) {
        lf->idx[k] = idx + cnt;
        lf->cnt[k] = now = c - cnt;
        j = k + 1;
    } else if (lf->n > 1 || p.h == 0) {
        gs_sp_close(lf, k);
        now = 0;
        j = k;
    } else {
        gs_sp_delete(&p, k);
        return idx;
    }
    /* As gs_sp_fix, with what the descent noted: the count on the path at
       level l went from c to `now`, and the node's other entries are the
       ones before, smaller than cnt, and those from j on, which need
       scanning only where c was the node's largest. */
    for (l = p.h; l > 0; l--) {
        gs_spinner *in = GS_SPINNER(&p, p.node[l - 1]);
        int64_t e = p.pos[l - 1], mx = in->max[e], nm = mx;
        int64_t key = gs_sp_key(&p, p.node[l], l == p.h);
        if (c == mx) {
            const int64_t *v = l == p.h ? lf->cnt : GS_SPINNER(&p, p.node[l])->max;
            int64_t w = l == p.h ? lf->n : GS_SPINNER(&p, p.node[l])->n;
            nm = before[l] > now ? before[l] : now;
            for (; j < w && nm < c; j++)
                if (v[j] > nm) nm = v[j];
        }
        if (in->key[e] == key && nm == mx) break;
        in->key[e] = key;
        in->max[e] = nm;
        c = mx;
        now = nm;
        j = e + 1;
    }
    return idx;
}

/* The spans around a run [idx, end): the path to the leaf holding the last
   span that starts at or before idx (its position k there, or -1), and the
   span after that one where it follows in the same leaf, or where it starts
   the next leaf and at end (nl and nk, reached by the path np). A next
   leaf's first index is the key of the entry that leads to it, so a path
   to it is only made where its first span touches the run. */
typedef struct {
    gs_spleaf *lf, *nl;
    int64_t k, nk;
    gs_sppath *np;
} gs_spnear;
"#####;
