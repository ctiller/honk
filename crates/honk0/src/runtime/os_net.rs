pub const RUNTIME_OS_NET: &str = r#####"
    int n = snprintf(buf, GS_OS_PATH_MAX, "%s%.*s%s%s%s", root, (int)dir, s, bare ? prefix : "",
                     leaf, bare ? suffix : "");
    return n > 0 && n < GS_OS_PATH_MAX ? n : 0;
}

GS_API void gs_dl_bind(const gs_dllib *libs, int64_t nlibs, const gs_dlbind *binds,
                       int64_t nbinds) {
    for (int64_t l = 0; l < nlibs; l++) {
        char spelling[GS_OS_PATH_MAX], msg[GS_OS_PATH_MAX + 512];
        if (!gs_dl_spelling(&libs[l], spelling)) {
            snprintf(msg, sizeof msg, "cannot load %s: its path does not fit or is not known",
                     libs[l].name);
            gs_panic(msg);
        }
#ifdef _WIN32
        sl_u8 utf8 = { (uint8_t *)spelling, (int64_t)strlen(spelling) };
        wchar_t wide[GS_OS_PATH_MAX];
        HMODULE h = NULL;
        if (gs_os_native(utf8, wide) >= 0) {
            /* A path, the resource directory's or an absolute one: the
               libraries it depends on are looked for beside it first, as
               a library shipped with its dependencies under lib/ needs.
               That search wants backslashes. A bare name keeps the
               loader's own search. */
            int path = 0;
            for (wchar_t *c = wide; *c; c++)
                if (*c == L'/' || *c == L'\\') { *c = L'\\'; path = 1; }
            h = path ? LoadLibraryExW(wide, NULL, LOAD_WITH_ALTERED_SEARCH_PATH) : LoadLibraryW(wide);
        }
        if (!h) {
            snprintf(msg, sizeof msg, "cannot load %s (%s): Windows error %u", libs[l].name,
                     spelling, (unsigned)GetLastError());
            gs_panic(msg);
        }
#else
        void *h = dlopen(spelling, RTLD_NOW | RTLD_LOCAL);
        if (!h) {
            const char *why = dlerror();
            snprintf(msg, sizeof msg, "cannot load %s (%s): %s", libs[l].name, spelling,
                     why ? why : "unknown error");
            gs_panic(msg);
        }
#endif
        for (int64_t b = 0; b < nbinds; b++) {
            if (binds[b].lib != l) continue;
#ifdef _WIN32
            FARPROC f = GetProcAddress(h, binds[b].sym);
#else
            void *f = dlsym(h, binds[b].sym);
#endif
            if (!f) {
                snprintf(msg, sizeof msg, "%s (%s) has no symbol %s", libs[l].name, spelling,
                         binds[b].sym);
                gs_panic(msg);
            }
            /* On Windows the address comes back as a function pointer.
               Copy its representation into the pointer-sized DLL slot. */
            memcpy(binds[b].slot, &f, sizeof f);
        }
    }
}

GS_API void gs_os_arg(int64_t i, gs_rref out) {
    if (i < 0 || i >= gs_argc) return;
    const char *a = gs_argv[i];
#ifdef _WIN32
    /* main's argv is in the ANSI code page. The program gets it in UTF-8,
       the encoding of its paths, by way of UTF-16, which holds every
       character of the code page. */
    int n = MultiByteToWideChar(CP_ACP, 0, a, -1, NULL, 0);
    wchar_t *w = n > 0 ? (wchar_t *)malloc((size_t)n * sizeof *w) : NULL;
    int ok = w && MultiByteToWideChar(CP_ACP, 0, a, -1, w, n) == n &&
             gs_os_append_wide(out, w, n - 1);
    free(w);
    if (ok) return;
#endif
    gs_bld_append(out, a, (int64_t)strlen(a));
}

GS_API uint8_t gs_os_getenv(sl_u8 name, gs_rref out) {
    gs_os_char nm[GS_OS_PATH_MAX];
    if (gs_os_native(name, nm) < 0) return 0;
#ifdef _WIN32
    /* The environment holds UTF-16, which getenv would hand out in the ANSI
       code page. A value can change size between the calls. */
    wchar_t small[512], *v = small;
    DWORD cap = 512, len;
    for (;;) {
        SetLastError(0);
        len = GetEnvironmentVariableW(nm, v, cap);
        if (len < cap) break;
        if (v != small) free(v);
        cap = len;
        v = (wchar_t *)malloc(cap * sizeof *v);
        if (!v) return 0;
    }
    /* Zero is also the length of an empty value. */
    int ok = (len > 0 || GetLastError() != ERROR_ENVVAR_NOT_FOUND) &&
             gs_os_append_wide(out, v, (int)len);
    if (v != small) free(v);
    return ok ? 1 : 0;
#else
    const char *v = getenv(nm);
    if (!v) return 0;
    gs_bld_append(out, v, (int64_t)strlen(v));
    return 1;
#endif
}

GS_API uint8_t gs_os_setenv(sl_u8 name, sl_u8 val) {
    gs_os_char nm[GS_OS_PATH_MAX];
    if (gs_os_native(name, nm) < 0 || (val.len > 0 && memchr(val.data, 0, (size_t)val.len)))
        return 0;
#ifdef _WIN32
    int n = (int)val.len;
    wchar_t small[512], *v = small;
    if (n > 0) {
        int need = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, (const char *)val.data, n,
                                       NULL, 0);
        if (need <= 0) return 0;
        if (need >= 512) {
            v = (wchar_t *)malloc(((size_t)need + 1) * sizeof *v);
            if (!v) return 0;
        }
        n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, (const char *)val.data, n, v, need);
    }
    v[n] = 0;
    BOOL ok = SetEnvironmentVariableW(nm, v);
    if (v != small) free(v);
    return ok ? 1 : 0;
#else
    char *v = (char *)malloc((size_t)val.len + 1);
    if (!v) return 0;
    if (val.len > 0) gs_memcpy(v, val.data, (size_t)val.len);
    v[val.len] = 0;
    int ok = setenv(nm, v, 1) == 0;
    free(v);
    return ok ? 1 : 0;
#endif
}

/* Wall-clock time in nanoseconds since the Unix epoch. */
GS_API int64_t gs_os_time_ns(void) {
    /* Neither branch uses C11's timespec_get: the Microsoft C runtime tcc
       links against does not have it, and glibc hides it from a compiler
       announcing C99, which tcc also is. */
#ifdef _WIN32
    /* Windows counts 100 ns ticks from 1601; the offset to the Unix epoch is
       a constant. */
    FILETIME ft;
    GetSystemTimeAsFileTime(&ft);
    uint64_t t = ((uint64_t)ft.dwHighDateTime << 32) | ft.dwLowDateTime;
    return (int64_t)(t - 116444736000000000ull) * 100;
#else
    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    return (int64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
#endif
}

/* A monotonic clock in nanoseconds, for measuring intervals. */
GS_API int64_t gs_os_clock_ns(void) {
#ifdef _WIN32
    LARGE_INTEGER f, c;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&c);
    return (int64_t)((double)c.QuadPart * (1000000000.0 / (double)f.QuadPart));
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (int64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
#endif
}

GS_API void gs_os_sleep_ms(int64_t ms) {
    if (ms <= 0) return;
#ifdef _WIN32
    /* Sleep takes 32 bits, the largest of them meaning INFINITE: a longer
       sleep goes in parts. */
    while (ms > 0) {
        DWORD part = ms > 0x7fffffff ? 0x7fffffff : (DWORD)ms;
        Sleep(part);
        ms -= part;
    }
#else
    struct timespec ts;
    ts.tv_sec = (time_t)(ms / 1000);
    ts.tv_nsec = (long)((ms % 1000) * 1000000);
    nanosleep(&ts, NULL);
#endif
}

/* Entropy for seeding a PRNG (not cryptographic): /dev/urandom where there
   is one; on Windows a splitmix64 mix of the clocks, the process id and an
   address, which needs no library beyond the runtime's. */
static GS_UNUSED uint64_t gs_os_mix64(uint64_t x) {
    x += 0x9e3779b97f4a7c15u;
    x = (x ^ (x >> 30)) * 0xbf58476d1ce4e5b9u;
    x = (x ^ (x >> 27)) * 0x94d049bb133111ebu;
    return x ^ (x >> 31);
}

GS_API uint64_t gs_os_random_u64(void) {
#ifndef _WIN32
    FILE *f = fopen("/dev/urandom", "rb");
    if (f) {
        uint64_t v = 0;
        size_t n = fread(&v, 1, sizeof v, f);
        fclose(f);
        if (n == sizeof v) return v;
    }
#endif
    /* Which call this is, counted atomically: workers calling at once each
       get a count of their own. */
#ifdef _WIN32
    static volatile LONG64 counter;
    uint64_t count = (uint64_t)InterlockedIncrement64(&counter);
#else
    static uint64_t counter;
    uint64_t count = __atomic_add_fetch(&counter, 1, __ATOMIC_SEQ_CST);
#endif
    uint64_t seed = (uint64_t)gs_os_time_ns();
    seed = gs_os_mix64(seed ^ (uint64_t)gs_os_clock_ns());
#ifdef _WIN32
    seed = gs_os_mix64(seed ^ (uint64_t)GetCurrentProcessId());
#endif
    seed = gs_os_mix64(seed ^ (uint64_t)(uintptr_t)&counter);
    return gs_os_mix64(seed ^ count);
}

/* ---------------------------------------------------------------------------
   std's slice_pool (stdlib/slice_pool_internal.goose) keeps a span tree
   (runtime_impl.h) in nodes of its own and a `tree` field for the header,
   both of which the program can write. These are those
   functions, taking the nodes as its externs pass them and the header
   apart from them, as `hd`, and with everything read from the tree checked
   before it is used: a node number must be one of the nodes past node 0
   (GS_SPBADNUM), an entry count must fit the node it is read from as a leaf
   or inner node, a height must fit a path, and an entry moved into or out
   of a node must be one it has room for or holds. A node reached at two
   levels of a path, or one the chain hands out while it is in the tree,
   keeps every access inside the nodes: each count these write fits a leaf,
   and the counts that index an inner node's children are checked where
   they are read. Sums of stored indices and counts wrap. A check that fails
   aborts (GS_E_SPANTREE); a wrong tree that passes them hands out wrong
   spans, which slice_pool checks against its length. New nodes start
   zeroed, as a pushed `node { .. }` would. They are here, not beside the
   tree's layout, because the externs take a gs_rref, which runtime_ext.h
   defines. */

typedef struct {
    gs_sphead *hd;
    uint8_t *base;
    int64_t *n;
    uint8_t **top;
    const gs_loc *at;    /* The call that a corrupt tree is reported at. */
    int64_t h, node[GS_SPAN_DEPTH], pos[GS_SPAN_DEPTH];
} gs_spcpath;

#define GS_SPCHEAD(p) ((p)->hd)
#define GS_SPSUM(a, b) ((int64_t)((uint64_t)(a) + (uint64_t)(b)))

/* Macros rather than functions, which TinyCC would call at every level. */
#define GS_SPBADNUM(p, i) ((uint64_t)(i) - 1 >= (uint64_t)*(p)->n - 1)
#define GS_SPBADIN(p, i) (GS_SPBADNUM(p, i) || (uint64_t)GS_SPINNER(p, i)->n - 1 >= GS_SPAN_FAN)
#define GS_SPBADLEAF(p, i) (GS_SPBADNUM(p, i) || (uint64_t)GS_SPLEAF(p, i)->n > GS_SPAN_LEAF)
#define GS_SPBADH(h) ((uint64_t)(h) >= GS_SPAN_DEPTH)

static GS_UNUSED GS_NORETURN void gs_spc_corrupt(const gs_spcpath *p) {
    gs_abort(GS_E_SPANTREE, p->at->file, p->at->line);
}

#define GS_SPSTART(p, tree, nodes, loc) \
    ((p)->hd = (gs_sphead *)(tree), (p)->base = (nodes).hdr->base, (p)->n = &(nodes).hdr->len, \
     (p)->top = &(nodes).stk->top, (p)->at = (loc))

static GS_UNUSED int64_t gs_spc_newnode(gs_spcpath *p) {
    int64_t i = GS_SPCHEAD(p)->chain;
    if (i) {
        if (GS_SPBADNUM(p, i)) gs_spc_corrupt(p);
        GS_SPCHEAD(p)->chain = GS_SPLEAF(p, i)->link;
        return i;
    }
    i = (*p->n)++;
    memset(GS_SPLEAF(p, i), 0, GS_SPAN_NODE);
    *p->top += GS_SPAN_NODE;
    return i;
}

static GS_UNUSED void gs_spc_dropnode(gs_spcpath *p, int64_t i) {
    GS_SPLEAF(p, i)->link = GS_SPCHEAD(p)->chain;
    GS_SPCHEAD(p)->chain = i;
}

static GS_UNUSED void gs_spc_open(const gs_spcpath *p, gs_spleaf *lf, int64_t s) {
    int64_t j;
    if ((uint64_t)lf->n >= GS_SPAN_LEAF || (uint64_t)s > (uint64_t)lf->n) gs_spc_corrupt(p);
    for (j = lf->n; j > s; j--) {
        lf->idx[j] = lf->idx[j - 1];
        lf->cnt[j] = lf->cnt[j - 1];
    }
    lf->n++;
}

static GS_UNUSED void gs_spc_close(const gs_spcpath *p, gs_spleaf *lf, int64_t s) {
    int64_t j;
    if ((uint64_t)s >= (uint64_t)lf->n) gs_spc_corrupt(p);
    lf->n--;
    for (j = s; j < lf->n; j++) {
        lf->idx[j] = lf->idx[j + 1];
        lf->cnt[j] = lf->cnt[j + 1];
    }
}

static GS_UNUSED void gs_spc_openin(const gs_spcpath *p, gs_spinner *in, int64_t s) {
    int64_t j;
    if ((uint64_t)in->n >= GS_SPAN_FAN || (uint64_t)s > (uint64_t)in->n) gs_spc_corrupt(p);
    for (j = in->n; j > s; j--) {
        in->key[j] = in->key[j - 1];
        in->max[j] = in->max[j - 1];
        in->child[j] = in->child[j - 1];
    }
    in->n++;
}

static GS_UNUSED void gs_spc_closein(const gs_spcpath *p, gs_spinner *in, int64_t s) {
    int64_t j;
    if (in->n > GS_SPAN_FAN || (uint64_t)s >= (uint64_t)in->n) gs_spc_corrupt(p);
    in->n--;
    for (j = s; j < in->n; j++) {
        in->key[j] = in->key[j + 1];
        in->max[j] = in->max[j + 1];
        in->child[j] = in->child[j + 1];
    }
}

static GS_UNUSED int64_t gs_spc_max(gs_spcpath *p, int64_t i, int leaf, int64_t stop) {
    return leaf ? gs_sp_most(GS_SPLEAF(p, i)->cnt, GS_SPLEAF(p, i)->n, stop)
                : gs_sp_most(GS_SPINNER(p, i)->max, GS_SPINNER(p, i)->n, stop);
}

static GS_UNUSED int64_t gs_spc_key(gs_spcpath *p, int64_t i, int leaf) {
    return leaf ? GS_SPLEAF(p, i)->idx[0] : GS_SPINNER(p, i)->key[0];
}

static GS_UNUSED void gs_spc_fix(gs_spcpath *p, int64_t l, int64_t was, int64_t now) {
    for (; l > 0; l--) {
        gs_spinner *in = GS_SPINNER(p, p->node[l - 1]);
        int64_t k = p->pos[l - 1], c = p->node[l], m = in->max[k];
        int leaf = l == p->h;
        int64_t key = gs_spc_key(p, c, leaf);
        int64_t nm = now >= m ? now : was < m ? m : gs_spc_max(p, c, leaf, was);
        if (in->key[k] == key && nm == m) return;
        in->key[k] = key;
        in->max[k] = nm;
        was = m;
        now = nm;
    }
}

static GS_UNUSED int64_t gs_spc_find(gs_spcpath *p, int64_t idx) {
    int64_t l, i = GS_SPCHEAD(p)->root, k;
    gs_spleaf *lf;
    p->h = GS_SPCHEAD(p)->height;
    if (GS_SPBADH(p->h)) gs_spc_corrupt(p);
    for (l = 0; l < p->h; l++) {
        gs_spinner *in;
        if (GS_SPBADIN(p, i)) gs_spc_corrupt(p);
        in = GS_SPINNER(p, i);
        for (k = 1; k < in->n && in->key[k] <= idx; k++) {}
        p->node[l] = i;
        p->pos[l] = k - 1;
        i = in->child[k - 1];
    }
    p->node[p->h] = i;
    if (GS_SPBADLEAF(p, i)) gs_spc_corrupt(p);
    lf = GS_SPLEAF(p, i);
    for (k = 0; k < lf->n && lf->idx[k] <= idx; k++) {}
    p->pos[p->h] = k - 1;
    return k - 1;
}

static GS_UNUSED void gs_spc_newroot(gs_spcpath *p, int64_t a, int64_t b, int leaf) {
    int64_t r = gs_spc_newnode(p);
    gs_spinner *rn = GS_SPINNER(p, r);
    rn->n = 2;
    rn->key[0] = gs_spc_key(p, a, leaf);
    rn->max[0] = gs_spc_max(p, a, leaf, INT64_MAX);
    rn->child[0] = a;
    rn->key[1] = gs_spc_key(p, b, leaf);
    rn->max[1] = gs_spc_max(p, b, leaf, INT64_MAX);
    rn->child[1] = b;
    GS_SPCHEAD(p)->root = r;
    GS_SPCHEAD(p)->height++;
}

static GS_UNUSED void gs_spc_addchild(gs_spcpath *p, int64_t l, int64_t k, int64_t child, int leaf) {
    for (;;) {
        gs_spinner *in = GS_SPINNER(p, p->node[l]), *o = in;
        int64_t key = gs_spc_key(p, child, leaf), max = gs_spc_max(p, child, leaf, INT64_MAX);
        int64_t s = k, nn = 0;
        if (in->n == GS_SPAN_FAN) {
            int64_t half = GS_SPAN_FAN / 2;
            gs_spinner *r;
            nn = gs_spc_newnode(p);
            if (nn == p->node[l]) gs_spc_corrupt(p);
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
        gs_spc_openin(p, o, s);
        o->key[s] = key;
        o->max[s] = max;
        o->child[s] = child;
        if (!nn) {
            gs_spc_fix(p, l, 0, max);
            return;
        }
        if (l == 0) {
            gs_spc_newroot(p, p->node[0], nn, 0);
            return;
        }
        gs_spc_fix(p, l, INT64_MAX, 0);
        child = nn;
        leaf = 0;
        k = p->pos[l - 1] + 1;
        l--;
    }
}

static GS_UNUSED void gs_spc_insert(gs_spcpath *p, int64_t k, int64_t idx, int64_t cnt) {
    gs_spleaf *lf = GS_SPLEAF(p, p->node[p->h]), *o = lf;
    int64_t s = k, nn = 0;
    if (lf->n == GS_SPAN_LEAF) {
        int64_t half = GS_SPAN_LEAF / 2;
        gs_spleaf *r;
        nn = gs_spc_newnode(p);
        if (nn == p->node[p->h]) gs_spc_corrupt(p);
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
    gs_spc_open(p, o, s);
    o->idx[s] = idx;
    o->cnt[s] = cnt;
    if (!nn) {
        gs_spc_fix(p, p->h, 0, cnt);
    } else if (p->h == 0) {
        gs_spc_newroot(p, p->node[0], nn, 1);
    } else {
        gs_spc_fix(p, p->h, INT64_MAX, 0);
        gs_spc_addchild(p, p->h - 1, p->pos[p->h - 1] + 1, nn, 1);
    }
}

static GS_UNUSED void gs_spc_delete(gs_spcpath *p, int64_t k) {
    gs_spleaf *lf = GS_SPLEAF(p, p->node[p->h]);
    int64_t c = lf->cnt[k], l;
    gs_spc_close(p, lf, k);
    if (lf->n > 0 || p->h == 0) {
        gs_spc_fix(p, p->h, c, 0);
        return;
    }
    gs_spc_dropnode(p, p->node[p->h]);
    for (l = p->h - 1;; l--) {
        gs_spinner *in = GS_SPINNER(p, p->node[l]);
        int64_t e = p->pos[l], m = in->max[e];
        gs_spc_closein(p, in, e);
        if (in->n > 0) {
            gs_spc_fix(p, l, m, 0);
            break;
        }
        /* A root of one child, which the functions never leave. */
        if (l == 0) gs_spc_corrupt(p);
        gs_spc_dropnode(p, p->node[l]);
    }
    while (GS_SPCHEAD(p)->height > 0) {
        int64_t r = GS_SPCHEAD(p)->root;
        if (GS_SPBADNUM(p, r)) gs_spc_corrupt(p);
        if (GS_SPINNER(p, r)->n != 1) break;
        GS_SPCHEAD(p)->root = GS_SPINNER(p, r)->child[0];
        GS_SPCHEAD(p)->height--;
        gs_spc_dropnode(p, r);
    }
}

static GS_UNUSED void gs_spc_take(gs_spcpath *p, int64_t k, int64_t cnt) {
    gs_spleaf *lf = GS_SPLEAF(p, p->node[p->h]);
    int64_t c = lf->cnt[k];
    if (c <= cnt) {
        gs_spc_delete(p, k);
        return;
    }
    lf->idx[k] = GS_SPSUM(lf->idx[k], cnt);
    lf->cnt[k] = c - cnt;
    gs_spc_fix(p, p->h, c, c - cnt);
}

GS_API int64_t gs_slice_pool_place(gs_rref nodes, void *tree, int64_t len, int64_t cnt,
                                   const gs_loc *at) {
    gs_spcpath p;
    int64_t l, i, k = 0, j, m, c, now, idx, before[GS_SPAN_DEPTH];
    gs_spleaf *lf = NULL;
    if (cnt == 0 || nodes.hdr->len == 0) return len;
    GS_SPSTART(&p, tree, nodes, at);
    p.h = GS_SPCHEAD(&p)->height;
    if (GS_SPBADH(p.h)) gs_spc_corrupt(&p);
    i = GS_SPCHEAD(&p)->root;
    for (l = 0; l < p.h; l++) {
        gs_spinner *in;
        if (GS_SPBADIN(&p, i)) gs_spc_corrupt(&p);
        in = GS_SPINNER(&p, i);
        for (k = 0, m = 0; k < in->n && in->max[k] < cnt; k++)
            if (in->max[k] > m) m = in->max[k];
        if (k == in->n) break;
        p.node[l] = i;
        p.pos[l] = k;
        before[l] = m;
        i = in->child[k];
    }
    if (l == p.h) {
        if (GS_SPBADLEAF(&p, i)) gs_spc_corrupt(&p);
        lf = GS_SPLEAF(&p, i);
        for (k = 0, m = 0; k < lf->n && lf->cnt[k] < cnt; k++)
            if (lf->cnt[k] > m) m = lf->cnt[k];
        before[l] = m;
    }
    if (l < p.h || k == lf->n) {
        for (l = 0, i = GS_SPCHEAD(&p)->root; l < p.h; l++) {
            gs_spinner *in;
            if (GS_SPBADIN(&p, i)) gs_spc_corrupt(&p);
            in = GS_SPINNER(&p, i);
            p.node[l] = i;
            p.pos[l] = in->n - 1;
            i = in->child[in->n - 1];
        }
        p.node[p.h] = i;
        if (GS_SPBADLEAF(&p, i)) gs_spc_corrupt(&p);
        lf = GS_SPLEAF(&p, i);
        k = lf->n - 1;
        if (k < 0 || GS_SPSUM(lf->idx[k], lf->cnt[k]) != len) return len;
        idx = lf->idx[k];
        gs_spc_take(&p, k, cnt);
        return idx;
    }
    p.node[p.h] = i;
    p.pos[p.h] = k;
    idx = lf->idx[k];
    c = lf->cnt[k];
    if (c > cnt) {
        lf->idx[k] = GS_SPSUM(idx, cnt);
        lf->cnt[k] = now = c - cnt;
        j = k + 1;
    } else if (lf->n > 1 || p.h == 0) {
        gs_spc_close(&p, lf, k);
        now = 0;
        j = k;
    } else {
        gs_spc_delete(&p, k);
        return idx;
    }
    for (l = p.h; l > 0; l--) {
        gs_spinner *in = GS_SPINNER(&p, p.node[l - 1]);
        int64_t e = p.pos[l - 1], mx = in->max[e], nm = mx;
        int64_t key = gs_spc_key(&p, p.node[l], l == p.h);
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

typedef struct {
    gs_spleaf *lf, *nl;
    int64_t k, nk;
    gs_spcpath *np;
} gs_spcnear;

static GS_UNUSED void gs_spc_near(gs_spcpath *p, gs_spcpath *q, int64_t idx, int64_t end, gs_spcnear *s) {
    int64_t l;
    s->k = gs_spc_find(p, idx);
    s->lf = GS_SPLEAF(p, p->node[p->h]);
    s->nl = NULL;
    s->nk = -1;
    s->np = p;
    if (s->k + 1 < s->lf->n) {
        s->nl = s->lf;
        s->nk = s->k + 1;
        return;
    }
    for (l = p->h - 1; l >= 0 && p->pos[l] + 1 >= GS_SPINNER(p, p->node[l])->n; l--) {}
    if (l < 0 || GS_SPINNER(p, p->node[l])->key[p->pos[l] + 1] != end) return;
    q->hd = p->hd;
    q->base = p->base;
    q->n = p->n;
    q->top = p->top;
    q->at = p->at;
    q->h = p->h;
    memcpy(q->node, p->node, (size_t)(l + 1) * 8);
    memcpy(q->pos, p->pos, (size_t)(l + 1) * 8);
    for (q->pos[l]++; l < q->h; l++) {
        int64_t c = GS_SPINNER(q, q->node[l])->child[q->pos[l]];
        if (l + 1 < q->h ? GS_SPBADIN(q, c) : GS_SPBADLEAF(q, c)) gs_spc_corrupt(q);
        q->node[l + 1] = c;
        q->pos[l + 1] = 0;
    }
    s->np = q;
    s->nl = GS_SPLEAF(q, q->node[q->h]);
    s->nk = 0;
}

static GS_UNUSED void gs_spc_release(gs_spcpath *p, gs_spcnear *s, int64_t idx, int64_t cnt) {
    gs_spleaf *lf = s->lf, *nl = s->nl;
    int64_t k = s->k, nk = s->nk;
    int prev = k >= 0 && GS_SPSUM(lf->idx[k], lf->cnt[k]) == idx;
    int next = nl && idx + cnt == nl->idx[nk];
    if (prev) {
        int64_t c = lf->cnt[k], m = GS_SPSUM(GS_SPSUM(c, cnt), next ? nl->cnt[nk] : 0);
        lf->cnt[k] = m;
        if (next && nl == lf) gs_spc_close(p, lf, nk);
        gs_spc_fix(p, p->h, c, m);
        if (next && nl != lf) gs_spc_delete(s->np, nk);
    } else if (next) {
        int64_t c = nl->cnt[nk];
        nl->idx[nk] = idx;
        nl->cnt[nk] = GS_SPSUM(c, cnt);
        gs_spc_fix(s->np, s->np->h, c, nl->cnt[nk]);
    } else {
        gs_spc_insert(p, k + 1, idx, cnt);
    }
}

GS_API void gs_slice_pool_free(gs_rref nodes, void *tree, int64_t idx, int64_t cnt,
                               const gs_loc *at) {
    gs_spcpath p, q;
    gs_spcnear s;
    if (cnt <= 0) return;
    GS_SPSTART(&p, tree, nodes, at);
    if (*p.n == 0) {
        /* Node 0 stays zero, the chain's end. */
        memset(p.base, 0, GS_SPAN_NODE);
        *p.n = 1;
        *p.top = p.base + GS_SPAN_NODE;
        p.hd->chain = 0;
        p.hd->height = 0;
        p.hd->root = gs_spc_newnode(&p);
    }
    gs_spc_near(&p, &q, idx, idx + cnt, &s);
    gs_spc_release(&p, &s, idx, cnt);
}

GS_API int64_t gs_slice_pool_regrow(gs_rref nodes, void *tree, int64_t len, int64_t idx,
                                    int64_t ol, int64_t cnt, const gs_loc *at) {
    gs_spcpath p, q;
    gs_spcnear s;
    int64_t end = idx + ol;
    if (nodes.hdr->len == 0) {
        gs_slice_pool_free(nodes, tree, idx, ol, at);
        return gs_slice_pool_place(nodes, tree, len, cnt, at);
    }
    GS_SPSTART(&p, tree, nodes, at);
    gs_spc_near(&p, &q, idx, end, &s);
    if (s.nl && s.nl->idx[s.nk] == end &&
        (s.nl->cnt[s.nk] >= cnt - ol || GS_SPSUM(end, s.nl->cnt[s.nk]) == len)) {
        gs_spc_take(s.np, s.nk, cnt - ol);
        return idx;
    }
    gs_spc_release(&p, &s, idx, ol);
    return gs_slice_pool_place(nodes, tree, len, cnt, at);
}
"#####;
