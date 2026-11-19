//! Spec code's exact numbers where a `runtime_check()` runs it (proofs
//! §4.6): `int` and `nat` values are integers of any size, `real` ones
//! rationals. Generated code holds each as a handle (a u64): an odd handle
//! is a small integer, its value shifted left once; an even one, nonzero,
//! indexes a thread's table of interned values (an integer's sign and
//! magnitude, or a real's numerator and positive denominator in lowest
//! terms). Equal values of one type have equal handles, so `==` on arrays
//! and structs of handles compares them by value. The table only grows.

pub const RUNTIME_EXACT: &str = r#####"
/* Spec code's exact numbers (proofs §4.6), where runtime_check() runs it. */
typedef struct { int neg; int64_t n, cap; uint32_t *d; } gs_xn;

static void gs_xn_grow(gs_xn *a, int64_t n) {
    int64_t c;
    uint32_t *d;
    if (n <= a->cap) return;
    c = a->cap ? a->cap : 4;
    while (c < n) c *= 2;
    d = (uint32_t *)realloc(a->d, (size_t)c * sizeof(uint32_t));
    if (!d) gs_panic("out of memory in spec code's exact arithmetic");
    a->d = d;
    a->cap = c;
}
static void gs_xn_free(gs_xn *a) {
    free(a->d);
    a->d = NULL;
    a->n = a->cap = 0;
    a->neg = 0;
}
static void gs_xn_trim(gs_xn *a) {
    while (a->n > 0 && a->d[a->n - 1] == 0) a->n--;
    if (a->n == 0) a->neg = 0;
}
static void gs_xn_set(gs_xn *a, uint64_t m, int neg) {
    gs_xn_grow(a, 2);
    a->d[0] = (uint32_t)m;
    a->d[1] = (uint32_t)(m >> 32);
    a->n = 2;
    a->neg = neg;
    gs_xn_trim(a);
}
static void gs_xn_copy(gs_xn *r, const gs_xn *a) {
    gs_xn_grow(r, a->n);
    if (a->n) memcpy(r->d, a->d, (size_t)a->n * 4);
    r->n = a->n;
    r->neg = a->neg;
}
static int gs_xn_cmpmag(const gs_xn *a, const gs_xn *b) {
    int64_t i;
    if (a->n != b->n) return a->n < b->n ? -1 : 1;
    for (i = a->n - 1; i >= 0; i--)
        if (a->d[i] != b->d[i]) return a->d[i] < b->d[i] ? -1 : 1;
    return 0;
}
static int64_t gs_xn_bitlen(const gs_xn *a) {
    int64_t b;
    uint32_t top;
    if (a->n == 0) return 0;
    top = a->d[a->n - 1];
    b = (a->n - 1) * 32;
    while (top) { b++; top >>= 1; }
    return b;
}
/* r = |a| + |b|, sign untouched; r may be a or b. */
static void gs_xn_addmag(gs_xn *r, const gs_xn *a, const gs_xn *b) {
    int64_t i, n = a->n > b->n ? a->n : b->n, an = a->n, bn = b->n;
    uint64_t c = 0;
    gs_xn_grow(r, n + 1);
    for (i = 0; i < n; i++) {
        uint64_t s = c + (i < an ? a->d[i] : 0) + (i < bn ? b->d[i] : 0);
        r->d[i] = (uint32_t)s;
        c = s >> 32;
    }
    r->d[n] = (uint32_t)c;
    r->n = n + 1;
    while (r->n > 0 && r->d[r->n - 1] == 0) r->n--;
}
/* r = |a| - |b| for |a| >= |b|, sign untouched; r may be a or b. */
static void gs_xn_submag(gs_xn *r, const gs_xn *a, const gs_xn *b) {
    int64_t i, n = a->n, bn = b->n;
    int64_t brw = 0;
    gs_xn_grow(r, n);
    for (i = 0; i < n; i++) {
        int64_t s = (int64_t)a->d[i] - (i < bn ? (int64_t)b->d[i] : 0) - brw;
        brw = s < 0;
        r->d[i] = (uint32_t)(s + (brw ? ((int64_t)1 << 32) : 0));
    }
    r->n = n;
    while (r->n > 0 && r->d[r->n - 1] == 0) r->n--;
}
/* r = a + (-1)^bneg |b|; r may be a or b. */
static void gs_xn_addsg(gs_xn *r, const gs_xn *a, const gs_xn *b, int bneg) {
    int an = a->neg;
    if (an == bneg) {
        gs_xn_addmag(r, a, b);
        r->neg = an;
    } else if (gs_xn_cmpmag(a, b) >= 0) {
        gs_xn_submag(r, a, b);
        r->neg = an;
    } else {
        gs_xn_submag(r, b, a);
        r->neg = bneg;
    }
    if (r->n == 0) r->neg = 0;
}
static void gs_xn_mul(gs_xn *r, const gs_xn *a, const gs_xn *b) {
    gs_xn t = {0, 0, 0, NULL};
    int64_t i, j, n = a->n + b->n;
    gs_xn_grow(&t, n ? n : 1);
    memset(t.d, 0, (size_t)(n ? n : 1) * 4);
    for (i = 0; i < a->n; i++) {
        uint64_t c = 0;
        for (j = 0; j < b->n; j++) {
            uint64_t p = (uint64_t)a->d[i] * b->d[j] + t.d[i + j] + c;
            t.d[i + j] = (uint32_t)p;
            c = p >> 32;
        }
        t.d[i + b->n] = (uint32_t)c;
    }
    t.n = n;
    t.neg = a->neg ^ b->neg;
    gs_xn_trim(&t);
    gs_xn_free(r);
    *r = t;
}
/* q = |a| / |b| and m = |a| % |b|, |b| nonzero; either may be NULL. */
static void gs_xn_divmag(gs_xn *q, gs_xn *m, const gs_xn *a, const gs_xn *b) {
    gs_xn Q = {0, 0, 0, NULL}, R = {0, 0, 0, NULL};
    int64_t i;
    gs_xn_grow(&Q, a->n ? a->n : 1);
    memset(Q.d, 0, (size_t)(a->n ? a->n : 1) * 4);
    Q.n = a->n;
    if (b->n == 1) {
        uint64_t d = b->d[0], r = 0;
        for (i = a->n - 1; i >= 0; i--) {
            uint64_t cur = (r << 32) | a->d[i];
            Q.d[i] = (uint32_t)(cur / d);
            r = cur % d;
        }
        gs_xn_set(&R, r, 0);
    } else {
        gs_xn_grow(&R, b->n + 2);
        R.n = 0;
        for (i = gs_xn_bitlen(a) - 1; i >= 0; i--) {
            uint32_t c = (a->d[i / 32] >> (i % 32)) & 1;
            int64_t k;
            for (k = 0; k < R.n; k++) {
                uint32_t hi = R.d[k] >> 31;
                R.d[k] = (R.d[k] << 1) | c;
                c = hi;
            }
            if (c) R.d[R.n++] = c;
            if (gs_xn_cmpmag(&R, b) >= 0) {
                gs_xn_submag(&R, &R, b);
                Q.d[i / 32] |= (uint32_t)1 << (i % 32);
            }
        }
    }
    Q.neg = R.neg = 0;
    gs_xn_trim(&Q);
    gs_xn_trim(&R);
    if (q) { gs_xn_free(q); *q = Q; } else gs_xn_free(&Q);
    if (m) { gs_xn_free(m); *m = R; } else gs_xn_free(&R);
}
/* r = |a| * 2^s, sign of a. */
static void gs_xn_shlmag(gs_xn *r, const gs_xn *a, int64_t s) {
    gs_xn t = {0, 0, 0, NULL};
    int64_t i, w = s / 32, b = s % 32;
    if (a->n == 0) { gs_xn_set(r, 0, 0); return; }
    gs_xn_grow(&t, a->n + w + 1);
    memset(t.d, 0, (size_t)(a->n + w + 1) * 4);
    for (i = 0; i < a->n; i++) {
        uint64_t v = (uint64_t)a->d[i] << b;
        t.d[i + w] |= (uint32_t)v;
        t.d[i + w + 1] |= (uint32_t)(v >> 32);
    }
    t.n = a->n + w + 1;
    t.neg = a->neg;
    gs_xn_trim(&t);
    gs_xn_free(r);
    *r = t;
}
/* r = floor(|a| / 2^s), sign of a. */
static void gs_xn_shrmag(gs_xn *r, const gs_xn *a, int64_t s) {
    gs_xn t = {0, 0, 0, NULL};
    int64_t i, w = s / 32, b = s % 32, n = a->n - w;
    if (n <= 0) { gs_xn_set(r, 0, 0); return; }
    gs_xn_grow(&t, n);
    for (i = 0; i < n; i++) {
        uint64_t v = a->d[i + w];
        if (i + w + 1 < a->n) v |= (uint64_t)a->d[i + w + 1] << 32;
        t.d[i] = (uint32_t)(v >> b);
    }
    t.n = n;
    t.neg = a->neg;
    gs_xn_trim(&t);
    gs_xn_free(r);
    *r = t;
}
static void gs_xn_gcd(gs_xn *r, const gs_xn *a, const gs_xn *b) {
    gs_xn x = {0, 0, 0, NULL}, y = {0, 0, 0, NULL}, m = {0, 0, 0, NULL};
    gs_xn_copy(&x, a);
    gs_xn_copy(&y, b);
    x.neg = y.neg = 0;
    while (y.n) {
        gs_xn_divmag(NULL, &m, &x, &y);
        gs_xn_free(&x);
        x = y;
        y = m;
        m.d = NULL;
        m.n = m.cap = 0;
    }
    gs_xn_free(&y);
    gs_xn_free(r);
    *r = x;
}

/* The interned values: kind 0 an integer beyond the small range, kind 1 a
   real, num/den integer handles. */
typedef struct { int kind, neg; int64_t n; uint32_t *d; uint64_t num, den, hash; } gs_xo;
static GS_TLS gs_xo *gs_xos;
static GS_TLS int64_t gs_nxo, gs_capxo;
static GS_TLS int64_t *gs_xslots;
static GS_TLS int64_t gs_nxslots;

#define GS_X_LIM ((int64_t)1 << 61)
static uint64_t gs_x_mix(uint64_t h, uint64_t v) { return (h ^ v) * 1099511628211u; }
static uint64_t gs_x_hash(const gs_xo *o) {
    uint64_t h = 14695981039346656037u;
    int64_t i;
    h = gs_x_mix(h, (uint64_t)o->kind);
    if (o->kind) return gs_x_mix(gs_x_mix(h, o->num), o->den);
    h = gs_x_mix(h, (uint64_t)o->neg);
    for (i = 0; i < o->n; i++) h = gs_x_mix(h, o->d[i]);
    return h;
}
static int gs_x_same(const gs_xo *a, const gs_xo *b) {
    if (a->kind != b->kind || a->hash != b->hash) return 0;
    if (a->kind) return a->num == b->num && a->den == b->den;
    return a->neg == b->neg && a->n == b->n &&
           (a->n == 0 || memcmp(a->d, b->d, (size_t)a->n * 4) == 0);
}
/* The handle of o, interning it; owns o's limbs. */
static uint64_t gs_x_intern(gs_xo *o) {
    int64_t i, k;
    o->hash = gs_x_hash(o);
    if ((gs_nxo + 1) * 2 > gs_nxslots) {
        int64_t ns = gs_nxslots ? gs_nxslots * 2 : 256;
        int64_t *sl = (int64_t *)calloc((size_t)ns, sizeof(int64_t));
        if (!sl) gs_panic("out of memory in spec code's exact arithmetic");
        for (i = 1; i < gs_nxo; i++) {
            k = (int64_t)(gs_xos[i].hash & (uint64_t)(ns - 1));
            while (sl[k]) k = (k + 1) & (ns - 1);
            sl[k] = i;
        }
        free(gs_xslots);
        gs_xslots = sl;
        gs_nxslots = ns;
    }
    if (gs_nxo == 0) gs_nxo = 1; /* handle 0 is none */
    k = (int64_t)(o->hash & (uint64_t)(gs_nxslots - 1));
    while (gs_xslots[k]) {
        if (gs_x_same(&gs_xos[gs_xslots[k]], o)) {
            free(o->d);
            return (uint64_t)gs_xslots[k] << 1;
        }
        k = (k + 1) & (gs_nxslots - 1);
    }
    if (gs_nxo >= gs_capxo) {
        int64_t nc = gs_capxo ? gs_capxo * 2 : 256;
        gs_xo *nx = (gs_xo *)realloc(gs_xos, (size_t)nc * sizeof(gs_xo));
        if (!nx) gs_panic("out of memory in spec code's exact arithmetic");
        gs_xos = nx;
        gs_capxo = nc;
    }
    gs_xos[gs_nxo] = *o;
    gs_xslots[k] = gs_nxo;
    return (uint64_t)(gs_nxo++) << 1;
}
/* The integer handle of a, which this takes. */
static uint64_t gs_x_put(gs_xn *a) {
    gs_xo o;
    gs_xn_trim(a);
    if (a->n <= 2) {
        uint64_t m = a->n == 0 ? 0 : a->n == 1 ? a->d[0] : ((uint64_t)a->d[1] << 32 | a->d[0]);
        if (m < (uint64_t)GS_X_LIM) {
            int64_t v = a->neg ? -(int64_t)m : (int64_t)m;
            gs_xn_free(a);
            return ((uint64_t)v << 1) | 1;
        }
    }
    o.kind = 0;
    o.neg = a->neg;
    o.n = a->n;
    o.d = a->d;
    o.num = o.den = 0;
    a->d = NULL;
    gs_xn_free(a);
    return gs_x_intern(&o);
}
/* The integer at handle h, into a. */
static void gs_x_get(gs_xn *a, uint64_t h) {
    if (h & 1) {
        int64_t v = (int64_t)h >> 1;
        gs_xn_set(a, v < 0 ? (uint64_t)0 - (uint64_t)v : (uint64_t)v, v < 0);
        return;
    }
    {
        const gs_xo *o = &gs_xos[h >> 1];
        gs_xn_grow(a, o->n);
        if (o->n) memcpy(a->d, o->d, (size_t)o->n * 4);
        a->n = o->n;
        a->neg = o->neg;
    }
}
static GS_NORETURN void gs_x_divzero(void) {
    gs_failf("spec code", 0, "division by zero in spec code's exact arithmetic");
}

GS_API uint64_t gs_x_i64(int64_t v) {
    gs_xn a = {0, 0, 0, NULL};
    if (v > -GS_X_LIM && v < GS_X_LIM) return ((uint64_t)v << 1) | 1;
    gs_xn_set(&a, v < 0 ? (uint64_t)0 - (uint64_t)v : (uint64_t)v, v < 0);
    return gs_x_put(&a);
}
GS_API uint64_t gs_x_u64(uint64_t v) {
    gs_xn a = {0, 0, 0, NULL};
    gs_xn_set(&a, v, 0);
    return gs_x_put(&a);
}
/* Two small integers' values, without the table. */
#define GS_X_SMALLS(x, y) ((x) & (y) & 1)
#define GS_X_VAL(h) ((int64_t)(h) >> 1)
#define GS_X_HANDLE(v) (((uint64_t)(v) << 1) | 1)
GS_API uint64_t gs_x_add(uint64_t x, uint64_t y) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL};
    if (GS_X_SMALLS(x, y)) {
        int64_t v = GS_X_VAL(x) + GS_X_VAL(y);
        if (v > -GS_X_LIM && v < GS_X_LIM) return GS_X_HANDLE(v);
    }
    gs_x_get(&a, x);
    gs_x_get(&b, y);
    gs_xn_addsg(&a, &a, &b, b.neg);
    gs_xn_free(&b);
    return gs_x_put(&a);
}
GS_API uint64_t gs_x_sub(uint64_t x, uint64_t y) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL};
    if (GS_X_SMALLS(x, y)) {
        int64_t v = GS_X_VAL(x) - GS_X_VAL(y);
        if (v > -GS_X_LIM && v < GS_X_LIM) return GS_X_HANDLE(v);
    }
    gs_x_get(&a, x);
    gs_x_get(&b, y);
    gs_xn_addsg(&a, &a, &b, !b.neg && b.n);
    gs_xn_free(&b);
    return gs_x_put(&a);
}
GS_API uint64_t gs_x_mul(uint64_t x, uint64_t y) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL};
    if (GS_X_SMALLS(x, y)) {
        int64_t p = GS_X_VAL(x), q = GS_X_VAL(y);
        if (p > -((int64_t)1 << 30) && p < ((int64_t)1 << 30) && q > -((int64_t)1 << 30) &&
            q < ((int64_t)1 << 30))
            return GS_X_HANDLE(p * q);
    }
    gs_x_get(&a, x);
    gs_x_get(&b, y);
    gs_xn_mul(&a, &a, &b);
    gs_xn_free(&b);
    return gs_x_put(&a);
}
/* Truncating toward zero, as language §6.2's. */
static uint64_t gs_x_divmod(uint64_t x, uint64_t y, int rem) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL}, r = {0, 0, 0, NULL};
    int an, bn;
    gs_x_get(&a, x);
    gs_x_get(&b, y);
    if (b.n == 0) gs_x_divzero();
    an = a.neg;
    bn = b.neg;
    if (rem) {
        gs_xn_divmag(NULL, &r, &a, &b);
        r.neg = an;
    } else {
        gs_xn_divmag(&r, NULL, &a, &b);
        r.neg = an ^ bn;
    }
    if (r.n == 0) r.neg = 0;
    gs_xn_free(&a);
    gs_xn_free(&b);
    return gs_x_put(&r);
}
GS_API uint64_t gs_x_div(uint64_t x, uint64_t y) { return gs_x_divmod(x, y, 0); }
GS_API uint64_t gs_x_mod(uint64_t x, uint64_t y) { return gs_x_divmod(x, y, 1); }
GS_API uint64_t gs_x_neg(uint64_t x) {
    gs_xn a = {0, 0, 0, NULL};
    if (x & 1) return GS_X_HANDLE(-GS_X_VAL(x));
    gs_x_get(&a, x);
    a.neg = !a.neg && a.n;
    return gs_x_put(&a);
}
GS_API int64_t gs_x_cmp(uint64_t x, uint64_t y) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL};
    int c;
    if (x == y) return 0;
    if (GS_X_SMALLS(x, y)) return GS_X_VAL(x) < GS_X_VAL(y) ? -1 : 1;
    gs_x_get(&a, x);
    gs_x_get(&b, y);
    if (a.neg != b.neg) c = a.neg ? -1 : 1;
    else c = a.neg ? -gs_xn_cmpmag(&a, &b) : gs_xn_cmpmag(&a, &b);
    gs_xn_free(&a);
    gs_xn_free(&b);
    return c;
}
/* Infinite two's complement (proofs §4.6): x in w limbs, w > x's. */
static void gs_x_tc(uint32_t *out, const gs_xn *x, int64_t w) {
    int64_t i;
    for (i = 0; i < w; i++) out[i] = i < x->n ? x->d[i] : 0;
    if (x->neg) {
        uint64_t c = 1;
        for (i = 0; i < w; i++) {
            uint64_t s = (uint64_t)(uint32_t)~out[i] + c;
            out[i] = (uint32_t)s;
            c = s >> 32;
        }
    }
}
static uint64_t gs_x_untc(uint32_t *v, int64_t w) {
    gs_xn r = {0, 0, 0, NULL};
    int neg = (int)(v[w - 1] >> 31);
    int64_t i;
    if (neg) {
        uint64_t c = 1;
        for (i = 0; i < w; i++) {
            uint64_t s = (uint64_t)(uint32_t)~v[i] + c;
            v[i] = (uint32_t)s;
            c = s >> 32;
        }
    }
    gs_xn_grow(&r, w);
    memcpy(r.d, v, (size_t)w * 4);
    r.n = w;
    r.neg = neg;
    return gs_x_put(&r);
}
static uint64_t gs_x_bitop(uint64_t x, uint64_t y, int op) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL};
    int64_t i, w;
    uint32_t *p, *q;
    uint64_t h;
    gs_x_get(&a, x);
    gs_x_get(&b, y);
    w = (a.n > b.n ? a.n : b.n) + 1;
    p = (uint32_t *)malloc((size_t)w * 8);
    if (!p) gs_panic("out of memory in spec code's exact arithmetic");
    q = p + w;
    gs_x_tc(p, &a, w);
    gs_x_tc(q, &b, w);
    for (i = 0; i < w; i++) p[i] = op == 0 ? (p[i] & q[i]) : op == 1 ? (p[i] | q[i]) : (p[i] ^ q[i]);
    h = gs_x_untc(p, w);
    free(p);
    gs_xn_free(&a);
    gs_xn_free(&b);
    return h;
}
GS_API uint64_t gs_x_and(uint64_t x, uint64_t y) { return gs_x_bitop(x, y, 0); }
GS_API uint64_t gs_x_or(uint64_t x, uint64_t y) { return gs_x_bitop(x, y, 1); }
GS_API uint64_t gs_x_xor(uint64_t x, uint64_t y) { return gs_x_bitop(x, y, 2); }
GS_API uint64_t gs_x_not(uint64_t x) { return gs_x_sub(gs_x_neg(x), 3); }
/* floor(x * 2^n) for any integer n (proofs §4.6). */
GS_API uint64_t gs_x_shl(uint64_t x, uint64_t n) {
    gs_xn a = {0, 0, 0, NULL}, s = {0, 0, 0, NULL};
    int64_t k;
    int big;
    if (x == 1) return 1; /* 0 << n */
    gs_x_get(&s, n);
    big = gs_xn_bitlen(&s) > 40;
    k = big ? 0 : (int64_t)(s.n == 0 ? 0 : s.n == 1 ? s.d[0] : ((uint64_t)s.d[1] << 32 | s.d[0]));
    gs_x_get(&a, x);
    if (!s.neg) {
        if (big) gs_panic("spec code shifts a nonzero integer by more than 2^40 bits");
        gs_xn_free(&s);
        gs_xn_shlmag(&a, &a, k);
        return gs_x_put(&a);
    }
    gs_xn_free(&s);
    if (!a.neg) {
        if (big) { gs_xn_free(&a); return 1; }
        gs_xn_shrmag(&a, &a, k);
        return gs_x_put(&a);
    }
    /* floor(-m / 2^k) = -((m - 1) >> k) - 1 */
    if (big) { gs_xn_free(&a); return gs_x_i64(-1); }
    {
        gs_xn one = {0, 0, 0, NULL};
        gs_xn_set(&one, 1, 0);
        a.neg = 0;
        gs_xn_submag(&a, &a, &one);
        gs_xn_free(&one);
        gs_xn_shrmag(&a, &a, k);
        a.neg = 0;
        return gs_x_sub(gs_x_neg(gs_x_put(&a)), 3);
    }
}
GS_API uint64_t gs_x_shr(uint64_t x, uint64_t n) { return gs_x_shl(x, gs_x_neg(n)); }

/* Machine integer types by code: 0..3 i8..i64, 4..7 u8..u64. */
static int gs_x_in(uint64_t x, int64_t code) {
    gs_xn a = {0, 0, 0, NULL};
    int w = 8 << (code & 3), fits;
    uint64_t m;
    gs_x_get(&a, x);
    if (a.n > 2) { gs_xn_free(&a); return 0; }
    m = a.n == 0 ? 0 : a.n == 1 ? a.d[0] : ((uint64_t)a.d[1] << 32 | a.d[0]);
    if (code >= 4) fits = !a.neg && (w == 64 || m < ((uint64_t)1 << w));
    else if (a.neg) fits = m <= ((uint64_t)1 << (w - 1));
    else fits = m < ((uint64_t)1 << (w - 1));
    gs_xn_free(&a);
    return fits;
}
GS_API int64_t gs_x_fits(uint64_t x, int64_t code) { return gs_x_in(x, code); }
/* x's two's complement bits modulo 2^64 (`as!`, language §6.3). */
GS_API uint64_t gs_x_bits(uint64_t x) {
    gs_xn a = {0, 0, 0, NULL};
    uint64_t m;
    gs_x_get(&a, x);
    m = a.n == 0 ? 0 : a.n == 1 ? a.d[0] : ((uint64_t)a.d[1] << 32 | a.d[0]);
    if (a.neg) m = (uint64_t)0 - m;
    gs_xn_free(&a);
    return m;
}
/* x converted to the machine type code (proofs §4.6): its obligation that
   x fits fails as a contract would. */
GS_API uint64_t gs_x_to(uint64_t x, int64_t code) {
    static const char *names[8] = {"i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"};
    if (!gs_x_in(x, code))
        gs_failf("spec code", 0, "spec code's integer does not fit %s where it converts to it",
                 names[code & 7]);
    return gs_x_bits(x);
}

/* x converted to nat: its obligation that x is not negative. */
GS_API uint64_t gs_x_nat(uint64_t x) {
    if (gs_x_cmp(x, 1) < 0)
        gs_failf("spec code", 0, "spec code's integer is negative where it converts to nat");
    return x;
}

/* Reals: num/den in lowest terms, den > 0. */
static uint64_t gs_x_rput(gs_xn *num, gs_xn *den) {
    gs_xn g = {0, 0, 0, NULL};
    gs_xo o;
    if (den->n == 0) gs_x_divzero();
    if (den->neg) {
        num->neg = !num->neg && num->n;
        den->neg = 0;
    }
    if (num->n == 0) {
        gs_xn_set(den, 1, 0);
    } else {
        gs_xn_gcd(&g, num, den);
        if (!(g.n == 1 && g.d[0] == 1)) {
            int nn = num->neg;
            gs_xn_divmag(num, NULL, num, &g);
            num->neg = nn;
            gs_xn_divmag(den, NULL, den, &g);
        }
        gs_xn_free(&g);
    }
    o.kind = 1;
    o.neg = 0;
    o.n = 0;
    o.d = NULL;
    o.num = gs_x_put(num);
    o.den = gs_x_put(den);
    return gs_x_intern(&o);
}
static void gs_x_rget(gs_xn *num, gs_xn *den, uint64_t r) {
    gs_x_get(num, gs_xos[r >> 1].num);
    gs_x_get(den, gs_xos[r >> 1].den);
}
GS_API uint64_t gs_x_r_int(uint64_t x) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL};
    gs_x_get(&a, x);
    gs_xn_set(&b, 1, 0);
    return gs_x_rput(&a, &b);
}
/* A finite float's exact value (proofs §4.6: `is_finite(it)`). */
GS_API uint64_t gs_x_r_f64(double d) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL};
    int e = 0;
    double m;
    int64_t mi;
    if (d != d || d - d != 0)
        gs_failf("spec code", 0, "spec code converts a float that is not finite to real");
    m = frexp(d, &e);
    mi = (int64_t)ldexp(m, 53);
    e -= 53;
    gs_xn_set(&a, mi < 0 ? (uint64_t)0 - (uint64_t)mi : (uint64_t)mi, mi < 0);
    gs_xn_set(&b, 1, 0);
    if (e >= 0) gs_xn_shlmag(&a, &a, e);
    else gs_xn_shlmag(&b, &b, -e);
    return gs_x_rput(&a, &b);
}
static uint64_t gs_x_rop(uint64_t x, uint64_t y, int op) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL}, c = {0, 0, 0, NULL}, d = {0, 0, 0, NULL};
    gs_xn t = {0, 0, 0, NULL};
    gs_x_rget(&a, &b, x);
    gs_x_rget(&c, &d, y);
    if (op <= 1) { /* a/b +- c/d = (ad +- cb) / bd */
        gs_xn_mul(&t, &c, &b);
        gs_xn_mul(&a, &a, &d);
        gs_xn_addsg(&a, &a, &t, op ? (!t.neg && t.n) : t.neg);
        gs_xn_mul(&b, &b, &d);
    } else if (op == 2) {
        gs_xn_mul(&a, &a, &c);
        gs_xn_mul(&b, &b, &d);
    } else {
        if (c.n == 0) gs_x_divzero();
        gs_xn_mul(&a, &a, &d);
        gs_xn_mul(&b, &b, &c);
    }
    gs_xn_free(&c);
    gs_xn_free(&d);
    gs_xn_free(&t);
    return gs_x_rput(&a, &b);
}
GS_API uint64_t gs_x_radd(uint64_t x, uint64_t y) { return gs_x_rop(x, y, 0); }
GS_API uint64_t gs_x_rsub(uint64_t x, uint64_t y) { return gs_x_rop(x, y, 1); }
GS_API uint64_t gs_x_rmul(uint64_t x, uint64_t y) { return gs_x_rop(x, y, 2); }
GS_API uint64_t gs_x_rdiv(uint64_t x, uint64_t y) { return gs_x_rop(x, y, 3); }
GS_API uint64_t gs_x_rneg(uint64_t x) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL};
    gs_x_rget(&a, &b, x);
    a.neg = !a.neg && a.n;
    return gs_x_rput(&a, &b);
}
GS_API int64_t gs_x_rcmp(uint64_t x, uint64_t y) {
    gs_xn a = {0, 0, 0, NULL}, b = {0, 0, 0, NULL}, c = {0, 0, 0, NULL}, d = {0, 0, 0, NULL};
    int r;
    if (x == y) return 0;
    gs_x_rget(&a, &b, x);
    gs_x_rget(&c, &d, y);
    gs_xn_mul(&a, &a, &d);
    gs_xn_mul(&c, &c, &b);
    if (a.neg != c.neg) r = a.neg ? -1 : 1;
    else r = a.neg ? -gs_xn_cmpmag(&a, &c) : gs_xn_cmpmag(&a, &c);
    gs_xn_free(&a);
    gs_xn_free(&b);
    gs_xn_free(&c);
    gs_xn_free(&d);
    return r;
}
/* The float nearest real x, ties to even (language §6.3): prec significant
   bits, emin the least exponent of the last bit, emax past the largest. */
static double gs_x_round(uint64_t x, int64_t prec, int64_t emin, int64_t emax) {
    gs_xn n = {0, 0, 0, NULL}, d = {0, 0, 0, NULL}, A = {0, 0, 0, NULL}, B = {0, 0, 0, NULL};
    gs_xn q = {0, 0, 0, NULL}, r = {0, 0, 0, NULL};
    int neg, c, tries;
    int64_t e;
    double v;
    gs_x_rget(&n, &d, x);
    neg = n.neg;
    n.neg = 0;
    if (n.n == 0) { gs_xn_free(&d); return 0.0; }
    e = gs_xn_bitlen(&n) - gs_xn_bitlen(&d) - prec;
    for (tries = 0; tries < 4; tries++) {
        int64_t ee = e < emin ? emin : e, bl;
        gs_xn_copy(&A, &n);
        gs_xn_copy(&B, &d);
        if (ee <= 0) gs_xn_shlmag(&A, &A, -ee);
        else gs_xn_shlmag(&B, &B, ee);
        gs_xn_divmag(&q, &r, &A, &B);
        bl = gs_xn_bitlen(&q);
        if (ee == e && bl > prec) { e++; continue; }
        if (ee == e && bl < prec && e > emin) { e--; continue; }
        e = ee;
        break;
    }
    gs_xn_shlmag(&r, &r, 1);
    c = gs_xn_cmpmag(&r, &B);
    if (c > 0 || (c == 0 && q.n && (q.d[0] & 1))) {
        gs_xn one = {0, 0, 0, NULL};
        gs_xn_set(&one, 1, 0);
        gs_xn_addmag(&q, &q, &one);
        gs_xn_free(&one);
    }
    if (gs_xn_bitlen(&q) > prec) {
        gs_xn_shrmag(&q, &q, 1);
        e++;
    }
    if (gs_xn_bitlen(&q) + e > emax) v = HUGE_VAL;
    else {
        uint64_t m = q.n == 0 ? 0 : q.n == 1 ? q.d[0] : ((uint64_t)q.d[1] << 32 | q.d[0]);
        v = ldexp((double)m, (int)e);
    }
    gs_xn_free(&n);
    gs_xn_free(&d);
    gs_xn_free(&A);
    gs_xn_free(&B);
    gs_xn_free(&q);
    gs_xn_free(&r);
    return neg ? -v : v;
}
GS_API double gs_x_f64(uint64_t x) { return gs_x_round(x, 53, -1074, 1024); }
GS_API float gs_x_f32(uint64_t x) { return (float)gs_x_round(x, 24, -149, 128); }
/* A decimal or hexadecimal constant's exact value: an integer, or with
   real set a real (a float constant meeting real, proofs §4.6). */
GS_API uint64_t gs_x_lit_text(const uint8_t *p, int64_t len, int64_t real) {
    gs_xn m = {0, 0, 0, NULL}, t = {0, 0, 0, NULL}, den = {0, 0, 0, NULL};
    int64_t i = 0, frac = 0, ex = 0, base = 10, esign = 1;
    int dot = 0;
    gs_xn_set(&m, 0, 0);
    if (len >= 2 && p[0] == '0' && (p[1] == 'x' || p[1] == 'X')) { base = 16; i = 2; }
    else if (len >= 2 && p[0] == '0' && (p[1] == 'b' || p[1] == 'B')) { base = 2; i = 2; }
    else if (len >= 2 && p[0] == '0' && (p[1] == 'o' || p[1] == 'O')) { base = 8; i = 2; }
    for (; i < len; i++) {
        int c = p[i], v;
        if (c == '_') continue;
        if (c == '.') { dot = 1; continue; }
        if (c >= '0' && c <= '9') v = c - '0';
        else if (base == 16 && c >= 'a' && c <= 'f') v = c - 'a' + 10;
        else if (base == 16 && c >= 'A' && c <= 'F') v = c - 'A' + 10;
        else break;
        gs_xn_set(&t, (uint64_t)base, 0);
        gs_xn_mul(&m, &m, &t);
        gs_xn_set(&t, (uint64_t)v, 0);
        gs_xn_addmag(&m, &m, &t);
        if (dot) frac++;
    }
    if (i < len && ((base == 10 && (p[i] == 'e' || p[i] == 'E')) ||
                    (base == 16 && (p[i] == 'p' || p[i] == 'P')))) {
        i++;
        if (i < len && (p[i] == '-' || p[i] == '+')) { esign = p[i] == '-' ? -1 : 1; i++; }
        for (; i < len && ((p[i] >= '0' && p[i] <= '9') || p[i] == '_'); i++)
            if (p[i] != '_') ex = ex * 10 + (p[i] - '0');
    }
    ex *= esign;
    gs_xn_set(&den, 1, 0);
    {
        /* m * base^-frac * (10 or 2)^ex */
        int64_t k;
        int64_t step = base == 16 ? 2 : base;
        int64_t pw = base == 16 ? ex - 4 * frac : base == 10 ? ex - frac : -frac;
        if (base == 2 || base == 8) step = base;
        for (k = 0; k < (pw < 0 ? -pw : pw); k++) {
            gs_xn_set(&t, (uint64_t)step, 0);
            if (pw < 0) gs_xn_mul(&den, &den, &t);
            else gs_xn_mul(&m, &m, &t);
        }
    }
    gs_xn_free(&t);
    if (!real) {
        gs_xn q = {0, 0, 0, NULL};
        gs_xn_divmag(&q, NULL, &m, &den);
        gs_xn_free(&m);
        gs_xn_free(&den);
        return gs_x_put(&q);
    }
    return gs_x_rput(&m, &den);
}
"#####;
