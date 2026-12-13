/* The kernel's runtime object: the part of honkc's separate runtime
   (GS_SEPARATE_RUNTIME, runtime.h's GS_API declarations) a hypervisor
   that is its own operating system can supply. Memory comes from one pool
   the shim hands over before ExitBootServices; data stacks are fixed,
   committed regions cut from it; any failure (an unhandled Check or Abort,
   or the runtime's own) writes its report to the serial port and stops
   the machine. Nothing here unwinds: the slice handles no failure. */
#include "krt.h"

/* ---- the C library the generated code and clang reach ---- */
void *memcpy(void *d, const void *s, size_t n) {
    u8 *a = d;
    const u8 *b = s;
    while (n--) *a++ = *b++;
    return d;
}
void *memmove(void *d, const void *s, size_t n) {
    u8 *a = d;
    const u8 *b = s;
    if (a < b) {
        while (n--) *a++ = *b++;
    } else {
        while (n--) a[n] = b[n];
    }
    return d;
}
void *memset(void *d, int c, size_t n) {
    u8 *a = d;
    while (n--) *a++ = (u8)c;
    return d;
}
int memcmp(const void *x, const void *y, size_t n) {
    const u8 *a = x, *b = y;
    for (; n; n--, a++, b++)
        if (*a != *b) return *a < *b ? -1 : 1;
    return 0;
}
size_t strlen(const char *s) {
    size_t n = 0;
    while (s[n]) n++;
    return n;
}

static u8 *pool_next, *pool_end;
void krt_pool(void *base, u64 size) {
    pool_next = base;
    pool_end = (u8 *)base + size;
}
static void *pool_take(u64 n, u64 align) {
    u8 *p = (u8 *)(((u64)pool_next + align - 1) & ~(align - 1));
    if ((u64)(pool_end - p) < n || p > pool_end) return NULL;
    pool_next = p + n;
    return p;
}
void *malloc(size_t n) { return pool_take(n ? n : 1, 16); }
void *calloc(size_t n, size_t m) {
    if (m && n > (size_t)-1 / m) return NULL;
    void *p = malloc(n * m);
    if (p) memset(p, 0, n * m);
    return p;
}
/* Never given back: nothing the slice allocates is released. */
void free(void *p) { (void)p; }

/* ---- reports ---- */
static void put_dec(i64 v) {
    char b[24];
    int i = 0;
    u64 u = v < 0 ? (u64)0 - (u64)v : (u64)v;
    do b[i++] = (char)('0' + u % 10); while ((u /= 10) && i < 23);
    if (v < 0) ser_putc('-');
    while (i) ser_putc((u8)b[--i]);
}
static GS_NORETURN void stop(const char *what, const char *file, int line) {
    ser_puts("\nhv: ");
    ser_puts(what);
    if (file) {
        ser_puts(" at ");
        ser_puts(file);
        ser_putc(':');
        put_dec(line);
    }
    ser_puts("\n");
    hv_exit_qemu(0x7f);
}
void hv_panic(const char *msg) { stop(msg, NULL, 0); }
GS_NORETURN void gs_panic(const char *msg) { stop(msg, NULL, 0); }
GS_NORETURN void gs_abort(int err, const char *file, int line) {
    ser_puts("\nhv: runtime error ");
    put_dec(err);
    stop("", file, line);
}
GS_NORETURN void gs_checkfail(int k, int64_t a, int64_t b, int64_t c, int err, const char *file,
                              int line) {
    ser_puts("\nhv: failed check, kind ");
    put_dec(k);
    ser_puts(", error ");
    put_dec(err);
    ser_puts(", args ");
    put_dec(a);
    ser_putc(' ');
    put_dec(b);
    ser_putc(' ');
    put_dec(c);
    stop("", file, line);
}
static void put_bytes(const uint8_t *m, int64_t n) {
    for (int64_t i = 0; i < n; i++) ser_putc(m[i]);
}
GS_NORETURN void gs_checkfail_msg(int k, int64_t a, int64_t b, int64_t c, const uint8_t *msg,
                                  int64_t len, const char *file, int line) {
    ser_puts("\nhv: ");
    put_bytes(msg, len);
    gs_checkfail(k, a, b, c, 0, file, line);
}
GS_NORETURN void gs_contract_fail(const uint8_t *msg, int64_t len, const char *file, int line) {
    ser_puts("\nhv: contract failed: ");
    put_bytes(msg, len);
    stop("", file, line);
}
GS_NORETURN void gs_abort_msg(const uint8_t *msg, int64_t len, const char *file, int line) {
    ser_puts("\nhv: abort: ");
    put_bytes(msg, len);
    stop("", file, line);
}
GS_NORETURN void gs_exit(int64_t code) { hv_exit_qemu((u8)code); }
GS_NORETURN void gs_stack_overflow(const void *at) {
    (void)at;
    stop("data stack overflow", NULL, 0);
}
GS_NORETURN void gs_stack_check_fail(void) { stop("native stack exhausted (Check::stack)", NULL, 0); }
GS_NORETURN void gs_idxfail(int64_t i, int64_t n, const char *file, int line) {
    ser_puts("\nhv: index ");
    put_dec(i);
    ser_puts(" out of bounds for length ");
    put_dec(n);
    stop("", file, line);
}
GS_NORETURN void gs_divfail(const char *file, int line) { stop("division by zero", file, line); }
GS_NORETURN void gs_divovf(const char *file, int line) { stop("division overflow", file, line); }
GS_NORETURN void gs_ovf(int64_t a, const char *op, int64_t b, const char *type, const char *file,
                        int line) {
    ser_puts("\nhv: overflow: ");
    put_dec(a);
    ser_puts(op);
    put_dec(b);
    ser_puts(" in ");
    ser_puts(type);
    stop("", file, line);
}
GS_NORETURN void gs_ovf_neg(int64_t a, const char *type, const char *file, int line) {
    gs_ovf(0, "-", a, type, file, line);
}
GS_NORETURN void gs_asfail_i(const char *why, int64_t v, const char *type, const char *file,
                             int line) {
    ser_puts("\nhv: as: ");
    ser_puts(why);
    ser_putc(' ');
    put_dec(v);
    ser_puts(" to ");
    ser_puts(type);
    stop("", file, line);
}
GS_NORETURN void gs_asfail_u(const char *why, uint64_t v, const char *type, const char *file,
                             int line) {
    gs_asfail_i(why, (int64_t)v, type, file, line);
}

/* ---- start and data stacks ---- */
uintptr_t gs_main_stack_limit;
static u64 region_size;
void gs_register_syms(const gs_fn_sym *syms, int64_t count) {
    (void)syms;
    (void)count;
}
/* Every region is region_size bytes, committed; there is no guard gap,
   so growth past one is not caught (docs/findings/kernel-runtime-stand-in.md). */
void gs_rt_start(int argc, char **argv, uint64_t reserve, uint64_t gap, uint64_t budget,
                 int64_t mainregions, int64_t workerregions) {
    (void)argc;
    (void)argv;
    (void)gap;
    (void)budget;
    (void)mainregions;
    (void)workerregions;
    region_size = reserve;
}
uint8_t *gs_reserve_region(gs_stack *stack) {
    (void)stack;
    u8 *p = pool_take(region_size, 4096);
    if (!p) stop("out of memory for a data stack", NULL, 0);
    return p;
}
/* Runs f on the stack already in use: the shim's own 1 MiB, whatever the
   budget. Check::stack is the shim's gs_main_stack_limit, 64 KiB above
   that stack's base; crossing it stops the machine (gs_stack_check_fail). */
void gs_on_stack(int64_t budget, void (*f)(void *), void *arg) {
    (void)budget;
    f(arg);
}

/* ---- catch frames: kept so the generated code links; never jumped to ---- */
#define KRT_CATCH_MAX 64
static jmp_buf catches[KRT_CATCH_MAX];
static int64_t ncatch;
int64_t gs_catch_depth(void) { return ncatch; }
void *gs_catch_push(int check) {
    (void)check;
    if (ncatch >= KRT_CATCH_MAX) gs_panic("too many nested with Abort or with Check regions");
    return &catches[ncatch++];
}
void gs_catch_end(int64_t depth) {
    if (depth < ncatch) ncatch = depth;
}
int64_t gs_caught_fail_kind(void) { return 0; }
int64_t gs_caught_arg(int64_t i) {
    (void)i;
    return 0;
}
const uint8_t *gs_caught_data(void) { return (const uint8_t *)""; }
int64_t gs_caught_size(void) { return 0; }

/* MS x64: rcx = buffer. rbx rbp rdi rsi r12-r15, rsp, return address. */
__asm__(".globl setjmp\n"
        "setjmp:\n"
        "  mov %rbx, 0(%rcx); mov %rbp, 8(%rcx); mov %rdi, 16(%rcx); mov %rsi, 24(%rcx)\n"
        "  mov %r12, 32(%rcx); mov %r13, 40(%rcx); mov %r14, 48(%rcx); mov %r15, 56(%rcx)\n"
        "  lea 8(%rsp), %rdx; mov %rdx, 64(%rcx); mov (%rsp), %rdx; mov %rdx, 72(%rcx)\n"
        "  xor %eax, %eax; ret\n"
        ".globl longjmp\n"
        "longjmp:\n"
        "  mov 0(%rcx), %rbx; mov 8(%rcx), %rbp; mov 16(%rcx), %rdi; mov 24(%rcx), %rsi\n"
        "  mov 32(%rcx), %r12; mov 40(%rcx), %r13; mov 48(%rcx), %r14; mov 56(%rcx), %r15\n"
        "  mov 64(%rcx), %rsp; mov %edx, %eax; test %eax, %eax; jnz 1f; inc %eax\n"
        "1: jmp *72(%rcx)\n");
