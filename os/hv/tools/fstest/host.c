/* The host of fstest.honk: calls honk_init, then each export and trap fn,
   and prints a line per check; exits 0 when every one held. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <signal.h>
#include <unistd.h>
#include "fstest.h"

uint64_t on_event(uint64_t code);
uint64_t on_fatal(uint64_t code);
extern char gs_fs_failure[256];

static int bad;
static void expect(const char *what, int64_t got, int64_t want) {
    printf("%-34s %lld%s\n", what, (long long)got, got == want ? "" : "  FAILED");
    if (got != want) bad = 1;
}

uint64_t host_raise(uint64_t code) { return on_event(code); }
int64_t host_call_inner(int64_t n) { return inner(n); }
uint64_t held_tinner(uint64_t n);
uint64_t held_touter(uint64_t n);
int64_t host_cb(int64_t n) { return held_inner(n); }
uint64_t host_irq(uint64_t n) { return held_tinner(n); }

/* caught(f) on a stack of known contents: how far below its top the
   export wrote, which the export's limit (GS_FS_HOST_STACK, 64 KiB) bounds. */
static uint8_t frames_stk[1 << 20] __attribute__((aligned(16)));
static int64_t frames_f, frames_result;
static void frames_body(void) {
    frames_result = frames_f == 100 ? after_stack(0) : frames_f == 101 ? defer_after(0) : caught(frames_f);
}
void fs_call_on(void *top, void (*f)(void));
__asm__(".text\n.globl fs_call_on\nfs_call_on:\n push %rbp\n mov %rsp, %rbp\n mov %rdi, %rsp\n"
        " call *%rsi\n mov %rbp, %rsp\n pop %rbp\n ret\n");
static int64_t frames_depth(int64_t f) {
    frames_f = f;
    memset(frames_stk, 0xA5, sizeof frames_stk);
    fs_call_on(frames_stk + sizeof frames_stk, frames_body);
    size_t lo = 0;
    while (lo < sizeof frames_stk && frames_stk[lo] == 0xA5) lo++;
    return (int64_t)(sizeof frames_stk - lo);
}

/* The runtime stops the processor with cli; hlt, which a process may not
   run: the fault is the stop. */
static void on_segv(int sig) {
    (void)sig;
    printf("%-34s %s\n", "unhandled failure in a trap stops", gs_fs_failure);
    _exit(bad || strstr(gs_fs_failure, "index 5 out of bounds") == NULL);
}

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    honk_init(0, NULL);
    expect("index check caught", caught(0), -1);
    expect("overflow check caught", caught(1), -4);
    expect("native stack check caught", caught(2), -7);
    expect("data stack exhaustion caught", caught(3), -3);
    expect("exhaustion by resize caught", caught(4), -3);
    expect("exhaustion by interpolation caught", caught(5), -3);
    expect("integer and bool text", caught(6), 9);
    expect("no failure", caught(9), 4);
    expect("find_any and find_pair", caught(10), 404);
    expect("100000 caught failures keep no text", many_caught(100000), -100000);
    expect("abort caught", aborted(1), 7);
    expect("no abort", aborted(0), 0);
    uint64_t buf[4] = {1, 2, 3, 4};
    expect("PhysMem sum", (int64_t)sum_phys((uint64_t)(uintptr_t)buf, 4), 10);
    expect("PhysMem wrote", (int64_t)buf[3], 8);
    expect("trap catches its own failure", (int64_t)on_event(0), -1);
    expect("trap fn from an extern, caught", nested(2), -7);
    expect("trap fn from an extern, clean", nested(9), 4);
    expect("export usable after the traps", caught(0), -1);
    expect("nested export handles its own", outer(0), 0);
    expect("export usable after nesting", caught(9), 4);
    expect("export's data kept across a nested export", held_outer(1), 123);
    expect("trap's data kept across a nested trap", (int64_t)held_touter(1), 123);
    expect("capacity caught, then pushes again", cap_again(1000000, 3), -6);
    static Block_g block;
    memset(&block, 5, sizeof block);
    Block_g bumped = bump_block(block, 5999);
    expect("a large argument and result", ((uint8_t *)&bumped)[5999] * 10 + ((uint8_t *)&bumped)[5998], 65);
    expect("the host's argument is its own", ((uint8_t *)&block)[5999], 5);
    int64_t depth = frames_depth(7);
    expect("large recursive frames caught", frames_result, -7);
    expect("large frames stay in the limit", depth <= (64 << 10), 1);
    depth = frames_depth(8);
    expect("frames of many values caught", frames_result, -7);
    expect("those frames stay in the limit", depth <= (64 << 10), 1);
    depth = frames_depth(11);
    expect("ordinary calls under a recursion caught", frames_result, -7);
    expect("their frames stay in the limit", depth <= (64 << 10), 1);
    depth = frames_depth(12);
    expect("format calls under a recursion caught", frames_result, -7);
    expect("format frames stay in the limit", depth <= (64 << 10), 1);
    depth = frames_depth(13);
    expect("tail calls under a recursion caught", frames_result, -7);
    expect("tail call frames stay in the limit", depth <= (64 << 10), 1);
    depth = frames_depth(100);
    expect("a handler after Check::stack", frames_result, 10);
    expect("it stays in the limit", depth <= (64 << 10), 1);
    depth = frames_depth(101);
    expect("a defer after Check::stack", frames_result, -7 + 11);
    expect("it stays in the limit too", depth <= (64 << 10), 1);
#ifdef FSTEST_O0
    expect("large values up a recursion caught", huge_ret(), -7);
#else
    expect("large values returned up a recursion", huge_ret(), 3);
#endif
    signal(SIGSEGV, on_segv);
    on_fatal(5);
    printf("unhandled failure returned  FAILED\n");
    return 1;
}
