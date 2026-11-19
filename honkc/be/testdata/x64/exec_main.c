/* The oracle of honkc/be/x64's exec check: C calls code that test_exec.honk
   assembled (linked from a .s of .byte lines, each function a symbol at its
   offset) through the System V AMD64 convention, and checks each result
   against the value C itself defines. Prints each failure; exits with the
   number of them. */
#include <stdio.h>

long hk_sum6(long a, long b, long c, long d, long e, long f);
double hk_fsum8(double a, double b, double c, double d, double e, double f, double g, double h);
long hk_divmod(long a, long b);
long hk_tri(long n);
long hk_lt(long a, long b);
long hk_ult(unsigned long a, unsigned long b);
long hk_trunc(double x);
double hk_sqrt(double x);
double hk_abs(double x);
double hk_const(void);
long hk_shift(long a, long n);
double hk_cvt(long i);
long hk_ext(long x);
long hk_call(long (*f)(long), long x);
long hk_feq(double a, double b);

static int bad;
static void check(int ok, const char *what) {
    if (!ok) {
        printf("%s\n", what);
        bad++;
    }
}

static long twice(long x) { return 2 * x; }

int main(void) {
    check(hk_sum6(1, 2, 3, 4, 5, 6) == 1 + 4 + 9 + 16 + 25 + 36, "sum6");
    check(hk_sum6(-1, 0, 0, 0, 0, 100) == 599, "sum6 sign");
    check(hk_fsum8(1, 1, 1, 1, 1, 1, 1, 1) == 36.0, "fsum8");
    check(hk_fsum8(0.5, 0, 0, 0, 0, 0, 0, 0.25) == 2.5, "fsum8 ends");
    check(hk_divmod(17, 5) == (17 / 5) * 1000 + 17 % 5, "divmod");
    check(hk_divmod(-7, 2) == (-7 / 2) * 1000 + (-7 % 2), "divmod neg");
    check(hk_tri(100) == 5050, "tri");
    check(hk_tri(0) == 0, "tri 0");
    check(hk_tri(-5) == 0, "tri neg");
    check(hk_lt(-1, 0) == 1 && hk_lt(0, -1) == 0 && hk_lt(3, 3) == 0, "lt");
    check(hk_ult(1, (unsigned long)-1) == 1 && hk_ult((unsigned long)-1, 1) == 0, "ult");
    check(hk_trunc(-2.75) == -2 && hk_trunc(1e10) == 10000000000L, "trunc");
    check(hk_sqrt(2.25) == 1.5, "sqrt");
    check(hk_abs(-3.5) == 3.5 && hk_abs(4.0) == 4.0, "abs");
    check(hk_const() == 2.5, "const");
    check(hk_shift(1, 10) == (1L << 10) >> 3 && hk_shift(-64, 1) == (-128L) >> 3, "shift");
    check(hk_cvt(3) == 3.0 && hk_cvt(16777217) == 16777216.0, "cvt");
    check(hk_ext(0x1ff80) == (long)(signed char)0x80 + (long)(unsigned short)0xff80, "ext");
    check(hk_call(twice, 20) == 41, "call");
    check(hk_feq(1.0, 1.0) == 1 && hk_feq(1.0, 2.0) == 0 && hk_feq(0.0 / 0.0, 0.0 / 0.0) == 0, "feq");
    return bad;
}
