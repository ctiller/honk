/* Runs structs.honk. Hosted (-DHOSTED), and with room for it, its large
   argument and result must come back right. With LIMIT, the native stack
   its freestanding build was given (GS_FS_HOST_STACK), sums must return
   its value or stop with Check::stack's message, writing nothing below
   that either way; with -DMAIN, so must honk_init, whose program main
   runs the same calls; without either, bump_block must too. With -DCALL
   and -DWANT, the same of the export CALL of copies.honk. Use is counted
   from the frame that calls the export (`mark`). */
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#ifdef CALL
#include "copies.h"
#else
#define CALL sums
#define WANT 156
#ifndef MAIN
#define BLOCK
#endif
#include "structs.h"

static uintptr_t mark;
#define MARK() __asm__ volatile("mov %%rsp, %0" : "=r"(mark))
static int block(void) {
    static Block_g b, r;
    memset(&b, 5, sizeof b);
    MARK();
    r = bump_block(b, 19999);
    const uint8_t *rb = (const uint8_t *)&r, *bb = (const uint8_t *)&b;
    int ok = rb[19999] == 6 && rb[19998] == 5 && rb[0] == 5 && bb[19999] == 5;
    printf("%-34s %s\n", "a large argument and result", ok ? "ok" : "FAILED");
    return !ok;
}
#endif

#ifdef HOSTED
int main(void) {
    honk_init(0, NULL);
    int bad = block();
    honk_exit();
    return bad;
}
#else
extern char gs_fs_failure[256];
static uint8_t stk[2 << 20] __attribute__((aligned(16)));
static int64_t result;
void keep(int64_t n) { result = n; }
typedef struct { uint8_t x[6000]; } big;
big give(int64_t n) {
    static big r;
    memset(&r, (int)n, sizeof r);
    return r;
}
#ifndef BLOCK
static uintptr_t mark;
#define MARK() __asm__ volatile("mov %%rsp, %0" : "=r"(mark))
#endif
#ifdef MAIN
static void body(void) {
    MARK();
    honk_init(0, NULL);
}
#else
static void body(void) {
    MARK();
    result = CALL(3);
}
#endif
#ifdef BLOCK
static int block_bad;
static void block_body(void) { block_bad = block(); }
#endif
void on_stack(void *top, void (*f)(void));
__asm__(".text\n.globl on_stack\non_stack:\n push %rbp\n mov %rsp, %rbp\n mov %rdi, %rsp\n"
        " call *%rsi\n mov %rbp, %rsp\n pop %rbp\n ret\n");

static int report(const char *how, int ok) {
    size_t lo = 0;
    while (lo < sizeof stk && stk[lo] == 0xA5) lo++;
    size_t used = mark - (uintptr_t)(stk + lo);
    /* (Honk code that returns never reaches the GS_FS_SLOP kept for a failure;
       these externs' frames are tiny) */
    ok = ok && used <= (strcmp(how, "returned") == 0 ? LIMIT - (8u << 10) : LIMIT);
    printf("results in %4d KiB: %-13s %zu used%s\n", (int)(LIMIT >> 10), how, used, ok ? "" : "  FAILED");
    fflush(stdout);
    return !ok;
}
static void on_segv(int sig) {
    (void)sig;
    _exit(report("stopped", strstr(gs_fs_failure, "native call stack overflow") != NULL));
}

int main(void) {
    int bad = 0;
#ifndef MAIN
    honk_init(0, NULL);
#endif
    static uint8_t sig[64 << 10];
    stack_t alt = {.ss_sp = sig, .ss_size = sizeof sig};
    sigaltstack(&alt, NULL);
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = on_segv;
    sa.sa_flags = SA_ONSTACK;
    sigaction(SIGSEGV, &sa, NULL);
#ifdef BLOCK
    memset(stk, 0xA5, sizeof stk);
    on_stack(stk + sizeof stk, block_body);
    bad = report("returned", !block_bad);
#endif
    memset(stk, 0xA5, sizeof stk);
    on_stack(stk + sizeof stk, body);
    return report("returned", result == WANT) | bad;
}
#endif
