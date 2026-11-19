//! Spec code's exact numbers, continued (exact.rs): the conversion to
//! `nat`, reals as rationals in lowest terms, their rounding to a float, and
//! a constant's exact value.

pub const RUNTIME_EXACT_REAL: &str = r#####"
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
