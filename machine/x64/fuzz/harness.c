/* Native x86-64 hardware oracle harness for machine/x64 (x64m).
 *
 * Reads test cases on stdin (one line per case):
 *   <hex_code> <rflags_hex> <r0_hex> ... <r15_hex> <hex_64B_mem>
 * Executes each code sequence natively at CODE_BASE (0x100000) with DATA_BASE
 * (0x200000, 64B) and STACK_BASE (0x300000, 4 KiB) mapped at fixed addresses,
 * captures final registers/RFLAGS/RIP/memory or faulting signal, and prints:
 *   <halt_id> <rip_hex> <rflags_hex> <r0_hex> ... <r15_hex> <hex_64B_mem>
 *
 * Halt IDs match x64m::Halt: 1=Ok, 3=Ud2, 4=Int3, 5=DivideError, 6=PageFault.
 */
#define _GNU_SOURCE
#include <setjmp.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <ucontext.h>
#include <unistd.h>

#define CODE_BASE 0x100000ULL
#define DATA_BASE 0x200000ULL
#define STACK_BASE 0x300000ULL
#define PAGE_SIZE 0x1000ULL
#define OBS_MEM_LEN 64
#define RFLAGS_STATUS_MASK 0x8d5ULL
#define RFLAGS_FIXED 0x2ULL

#define HALT_OK 1
#define HALT_UD2 3
#define HALT_INT3 4
#define HALT_DIV 5
#define HALT_PF 6

typedef struct {
    uint64_t regs[16];
    uint64_t rip;
    uint64_t rflags;
    int halt;
} HwState;

_Static_assert(offsetof(HwState, rip) == 128, "rip offset");
_Static_assert(offsetof(HwState, rflags) == 136, "rflags offset");
_Static_assert(offsetof(HwState, halt) == 144, "halt offset");

static HwState g_in __attribute__((used));
static HwState g_out __attribute__((used));
static uint64_t g_host_rsp __attribute__((used));
static uint64_t g_guest_rsp_tmp __attribute__((used));
static uint64_t g_code_end __attribute__((used));
static uint8_t g_tramp_stack[4096] __attribute__((aligned(16), used));
static uint8_t g_alt_stack[32768] __attribute__((aligned(16)));
static sigjmp_buf g_jmp;
static volatile sig_atomic_t g_in_guest = 0;

/* Assembly bridge: saves host state, loads g_in regs & status RFLAGS, jumps to
 * CODE_BASE. Reaching g_epilogue saves guest regs/RFLAGS into g_out and returns. */
extern void hw_enter_guest(void);
extern void hw_epilogue(void);

__asm__(
    ".text\n"
    ".globl hw_enter_guest\n"
    ".type hw_enter_guest, @function\n"
    "hw_enter_guest:\n"
    "  pushq %rbx\n"
    "  pushq %rbp\n"
    "  pushq %r12\n"
    "  pushq %r13\n"
    "  pushq %r14\n"
    "  pushq %r15\n"
    "  movq %rsp, g_host_rsp(%rip)\n"
    /* Zero XMM0..XMM15 so initial XMM state matches Machine.xmm = [0; 32]. */
    "  pxor %xmm0, %xmm0\n"
    "  pxor %xmm1, %xmm1\n"
    "  pxor %xmm2, %xmm2\n"
    "  pxor %xmm3, %xmm3\n"
    "  pxor %xmm4, %xmm4\n"
    "  pxor %xmm5, %xmm5\n"
    "  pxor %xmm6, %xmm6\n"
    "  pxor %xmm7, %xmm7\n"
    "  pxor %xmm8, %xmm8\n"
    "  pxor %xmm9, %xmm9\n"
    "  pxor %xmm10, %xmm10\n"
    "  pxor %xmm11, %xmm11\n"
    "  pxor %xmm12, %xmm12\n"
    "  pxor %xmm13, %xmm13\n"
    "  pxor %xmm14, %xmm14\n"
    "  pxor %xmm15, %xmm15\n"
    /* Load guest status flags via pushfq/popfq on host stack before switching RSP. */
    "  pushfq\n"
    "  popq %rax\n"
    "  andq $~0x8d5, %rax\n"
    "  orq g_in+136(%rip), %rax\n"
    "  pushq %rax\n"
    "  popfq\n"
    /* Load guest GPRs (RAX..R15 at g_in+0..120). */
    "  movq g_in+0(%rip), %rax\n"
    "  movq g_in+8(%rip), %rcx\n"
    "  movq g_in+16(%rip), %rdx\n"
    "  movq g_in+24(%rip), %rbx\n"
    "  movq g_in+40(%rip), %rbp\n"
    "  movq g_in+48(%rip), %rsi\n"
    "  movq g_in+56(%rip), %rdi\n"
    "  movq g_in+64(%rip), %r8\n"
    "  movq g_in+72(%rip), %r9\n"
    "  movq g_in+80(%rip), %r10\n"
    "  movq g_in+88(%rip), %r11\n"
    "  movq g_in+96(%rip), %r12\n"
    "  movq g_in+104(%rip), %r13\n"
    "  movq g_in+112(%rip), %r14\n"
    "  movq g_in+120(%rip), %r15\n"
    "  movq g_in+32(%rip), %rsp\n"
    "  jmp *g_in+128(%rip)\n"
    ".size hw_enter_guest, .-hw_enter_guest\n"
    "\n"
    ".globl hw_epilogue\n"
    ".type hw_epilogue, @function\n"
    "hw_epilogue:\n"
    /* Save guest RSP without clobbering any flag, switch to scratch stack for pushfq. */
    "  movq %rsp, g_guest_rsp_tmp(%rip)\n"
    "  leaq g_tramp_stack+4080(%rip), %rsp\n"
    "  pushfq\n"
    "  popq g_out+136(%rip)\n"
    "  movq %rax, g_out+0(%rip)\n"
    "  movq %rcx, g_out+8(%rip)\n"
    "  movq %rdx, g_out+16(%rip)\n"
    "  movq %rbx, g_out+24(%rip)\n"
    "  movq g_guest_rsp_tmp(%rip), %rax\n"
    "  movq %rax, g_out+32(%rip)\n"
    "  movq %rbp, g_out+40(%rip)\n"
    "  movq %rsi, g_out+48(%rip)\n"
    "  movq %rdi, g_out+56(%rip)\n"
    "  movq %r8, g_out+64(%rip)\n"
    "  movq %r9, g_out+72(%rip)\n"
    "  movq %r10, g_out+80(%rip)\n"
    "  movq %r11, g_out+88(%rip)\n"
    "  movq %r12, g_out+96(%rip)\n"
    "  movq %r13, g_out+104(%rip)\n"
    "  movq %r14, g_out+112(%rip)\n"
    "  movq %r15, g_out+120(%rip)\n"
    "  movq g_code_end(%rip), %rax\n"
    "  movq %rax, g_out+128(%rip)\n"
    "  movl $1, g_out+144(%rip)\n"
    "  movq g_host_rsp(%rip), %rsp\n"
    "  popq %r15\n"
    "  popq %r14\n"
    "  popq %r13\n"
    "  popq %r12\n"
    "  popq %rbp\n"
    "  popq %rbx\n"
    "  ret\n"
    ".size hw_epilogue, .-hw_epilogue\n"
);

static void fault_handler(int sig, siginfo_t *si, void *ucontext) {
    (void)si;
    if (!g_in_guest) {
        _exit(128 + sig);
    }
    ucontext_t *uc = (ucontext_t *)ucontext;
    greg_t *gr = uc->uc_mcontext.gregs;
    g_out.regs[0] = (uint64_t)gr[REG_RAX];
    g_out.regs[1] = (uint64_t)gr[REG_RCX];
    g_out.regs[2] = (uint64_t)gr[REG_RDX];
    g_out.regs[3] = (uint64_t)gr[REG_RBX];
    g_out.regs[4] = (uint64_t)gr[REG_RSP];
    g_out.regs[5] = (uint64_t)gr[REG_RBP];
    g_out.regs[6] = (uint64_t)gr[REG_RSI];
    g_out.regs[7] = (uint64_t)gr[REG_RDI];
    g_out.regs[8] = (uint64_t)gr[REG_R8];
    g_out.regs[9] = (uint64_t)gr[REG_R9];
    g_out.regs[10] = (uint64_t)gr[REG_R10];
    g_out.regs[11] = (uint64_t)gr[REG_R11];
    g_out.regs[12] = (uint64_t)gr[REG_R12];
    g_out.regs[13] = (uint64_t)gr[REG_R13];
    g_out.regs[14] = (uint64_t)gr[REG_R14];
    g_out.regs[15] = (uint64_t)gr[REG_R15];
    g_out.rip = (uint64_t)gr[REG_RIP];
    g_out.rflags = (uint64_t)gr[REG_EFL];
    if (sig == SIGILL) {
        g_out.halt = HALT_UD2;
    } else if (sig == SIGTRAP) {
        g_out.halt = HALT_INT3;
    } else if (sig == SIGFPE) {
        g_out.halt = HALT_DIV;
    } else {
        g_out.halt = HALT_PF;
    }
    g_in_guest = 0;
    siglongjmp(g_jmp, 1);
}

static int hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static int parse_hex_bytes(const char *s, uint8_t *out, size_t max_len) {
    size_t n = strlen(s);
    if (n % 2 != 0 || n / 2 > max_len) return -1;
    for (size_t i = 0; i < n / 2; i++) {
        int hi = hex_val(s[2 * i]);
        int lo = hex_val(s[2 * i + 1]);
        if (hi < 0 || lo < 0) return -1;
        out[i] = (uint8_t)((hi << 4) | lo);
    }
    return (int)(n / 2);
}

static void *map_fixed(uint64_t addr, size_t len, int prot) {
    void *p = mmap((void *)(uintptr_t)addr, len, prot,
                   MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0);
    if (p == MAP_FAILED || (uint64_t)(uintptr_t)p != addr) {
        fprintf(stderr, "harness: failed to mmap fixed 0x%llx\n", (unsigned long long)addr);
        exit(2);
    }
    return p;
}

int main(void) {
    uint8_t *code_mem = (uint8_t *)map_fixed(CODE_BASE, PAGE_SIZE, PROT_READ | PROT_WRITE | PROT_EXEC);
    uint8_t *data_mem = (uint8_t *)map_fixed(DATA_BASE, PAGE_SIZE, PROT_READ | PROT_WRITE);
    uint8_t *stack_mem = (uint8_t *)map_fixed(STACK_BASE, PAGE_SIZE, PROT_READ | PROT_WRITE);

    stack_t ss;
    ss.ss_sp = g_alt_stack;
    ss.ss_size = sizeof(g_alt_stack);
    ss.ss_flags = 0;
    if (sigaltstack(&ss, NULL) != 0) {
        perror("sigaltstack");
        return 2;
    }

    struct sigaction sa;
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = fault_handler;
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&sa.sa_mask);
    int sigs[5] = {SIGILL, SIGTRAP, SIGFPE, SIGSEGV, SIGBUS};
    for (int i = 0; i < 5; i++) {
        if (sigaction(sigs[i], &sa, NULL) != 0) {
            perror("sigaction");
            return 2;
        }
    }

    char code_hex[4096];
    char mem_hex[256];
    unsigned long long rf_in;
    unsigned long long regs_in[16];

    while (scanf("%4095s %llx", code_hex, &rf_in) == 2) {
        for (int i = 0; i < 16; i++) {
            if (scanf("%llx", &regs_in[i]) != 1) return 3;
        }
        if (scanf("%255s", mem_hex) != 1) return 3;

        uint8_t code_buf[1024];
        int code_len = parse_hex_bytes(code_hex, code_buf, sizeof(code_buf));
        if (code_len < 0 || code_len > 2048) return 4;

        uint8_t init_mem[OBS_MEM_LEN];
        if (parse_hex_bytes(mem_hex, init_mem, OBS_MEM_LEN) != OBS_MEM_LEN) return 4;

        /* Layout code page: guest code followed by absolute jmp to hw_epilogue:
         *   ff 25 00 00 00 00 <8-byte addr of hw_epilogue> (rip-rel jmp [rip+0], touches NO regs/flags!). */
        memset(code_mem, 0x90, PAGE_SIZE);
        memcpy(code_mem, code_buf, (size_t)code_len);
        uint64_t ep_addr = (uint64_t)(uintptr_t)&hw_epilogue;
        code_mem[code_len + 0] = 0xff;
        code_mem[code_len + 1] = 0x25;
        code_mem[code_len + 2] = 0x00;
        code_mem[code_len + 3] = 0x00;
        code_mem[code_len + 4] = 0x00;
        code_mem[code_len + 5] = 0x00;
        memcpy(code_mem + code_len + 6, &ep_addr, 8);
        __builtin___clear_cache((char *)code_mem, (char *)(code_mem + code_len + 14));

        /* Layout data and stack pages. */
        memset(data_mem, 0, PAGE_SIZE);
        memcpy(data_mem, init_mem, OBS_MEM_LEN);
        memset(stack_mem, 0, PAGE_SIZE);

        g_code_end = CODE_BASE + (uint64_t)code_len;
        for (int i = 0; i < 16; i++) g_in.regs[i] = (uint64_t)regs_in[i];
        if (g_in.regs[4] == 0) {
            g_in.regs[4] = STACK_BASE + PAGE_SIZE - 8;
            memcpy(stack_mem + PAGE_SIZE - 8, &g_code_end, 8);
        }
        g_in.rip = CODE_BASE;
        g_in.rflags = ((uint64_t)rf_in & RFLAGS_STATUS_MASK) | RFLAGS_FIXED;

        memset(&g_out, 0, sizeof(g_out));
        if (sigsetjmp(g_jmp, 1) == 0) {
            g_in_guest = 1;
            hw_enter_guest();
            g_in_guest = 0;
        }

        uint64_t out_rf = (g_out.rflags & RFLAGS_STATUS_MASK) | RFLAGS_FIXED;
        printf("%d %016llx %016llx", g_out.halt,
               (unsigned long long)g_out.rip, (unsigned long long)out_rf);
        for (int i = 0; i < 16; i++) {
            printf(" %016llx", (unsigned long long)g_out.regs[i]);
        }
        printf(" ");
        for (int i = 0; i < OBS_MEM_LEN; i++) {
            printf("%02x", data_mem[i]);
        }
        printf("\n");
        fflush(stdout);
    }
    return 0;
}
