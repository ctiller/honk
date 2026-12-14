/* The hardware operations the Honk hypervisor calls as `extern fn`s
   (os/hv/hw.honk), the guest's VMRUN, and the host CPU's setup: interrupt
   table, local APIC timer, legacy PIC mask, TSC rate. The interrupt and
   exception stubs enter the hypervisor's trap fns (os/hv/main.honk). Host
   code never touches SSE or x87 state (built -mgeneral-regs-only), so a
   guest's vector registers stay in the CPU across exits and need no
   saving, and the stubs save only the general registers a call may
   change. */
#include "hv.h"

/* honkc's shape for `T[:]` at a foreign boundary (language §7.10). */
typedef struct {
    u32 *data;
    i64 len;
} sl_u32;

void outb(u16 p, u8 v) { __asm__ volatile("outb %0, %1" ::"a"(v), "Nd"(p)); }
u8 inb(u16 p) {
    u8 v;
    __asm__ volatile("inb %1, %0" : "=a"(v) : "Nd"(p));
    return v;
}
u64 rdmsr(u32 m) {
    u32 lo, hi;
    __asm__ volatile("rdmsr" : "=a"(lo), "=d"(hi) : "c"(m));
    return ((u64)hi << 32) | lo;
}
void wrmsr(u32 m, u64 v) { __asm__ volatile("wrmsr" ::"c"(m), "a"((u32)v), "d"((u32)(v >> 32))); }
u64 rdtsc(void) {
    u32 lo, hi;
    __asm__ volatile("rdtsc" : "=a"(lo), "=d"(hi));
    return ((u64)hi << 32) | lo;
}
void cpuid(u32 leaf, u32 sub, u32 out[4]) {
    __asm__ volatile("cpuid" : "=a"(out[0]), "=b"(out[1]), "=c"(out[2]), "=d"(out[3]) : "a"(leaf), "c"(sub));
}

void ser_putc(u8 c) {
    while (!(inb(0x3fd) & 0x20)) {
    }
    outb(0x3f8, c);
}
void ser_puts(const char *s) {
    for (; *s; s++) {
        if (*s == '\n') ser_putc('\r');
        ser_putc((u8)*s);
    }
}
void ser_hex(u64 v) {
    ser_puts("0x");
    for (int i = 0; i < 16; i++) {
        int d = (v >> (60 - 4 * i)) & 15;
        ser_putc((u8)(d < 10 ? '0' + d : 'a' + d - 10));
    }
}
void hv_panic(const char *msg) {
    ser_puts("\nshim: ");
    ser_puts(msg);
    ser_puts("\n");
    hv_exit_qemu(0x7f);
}
void hv_exit_qemu(u8 status) {
    outb(0xf4, status); /* isa-debug-exit: QEMU exits (status << 1) | 1 */
    for (;;) __asm__ volatile("cli; hlt");
}

/* ---- the externs (os/hv/hw.honk) ---- */
u64 hw_rdtsc(void) { return rdtsc(); }
void hw_cpuid(u32 leaf, u32 sub, sl_u32 out) {
    u32 r[4];
    cpuid(leaf, sub, r);
    for (int i = 0; i < 4 && i < out.len; i++) out.data[i] = r[i];
}
void hw_serial_out(u8 c) { ser_putc(c); }
i32 hw_serial_in(void) { return (inb(0x3fd) & 1) ? inb(0x3f8) : -1; }

/* x2APIC TSC-deadline timer, vector 0x20; an exit for it (INTR) is
   acknowledged by letting the interrupt in for one instruction. */
void hw_timer_at(u64 tsc) { wrmsr(0x6e0, tsc); }
void hw_ack_intr(void) { __asm__ volatile("sti; nop; cli"); }
void hw_wait(void) { __asm__ volatile("sti; hlt; cli"); }
void hw_eoi(void) { wrmsr(0x80b, 0); }

/* Runs the guest whose VMCB is at vmcb_pa until its next exit. Guest
   RAX..R15 in encoding order at regs[0..16] (RAX and RSP live in the VMCB;
   their slots are unused). Microsoft x64 convention: rcx, rdx, r8. */
__asm__(".globl svm_enter\n"
        "svm_enter:\n"
        "  push %rbx; push %rbp; push %rdi; push %rsi\n"
        "  push %r12; push %r13; push %r14; push %r15\n"
        "  push %r8\n"           /* host save area */
        "  push %rdx\n"          /* regs */
        "  push %rcx\n"          /* guest vmcb */
        "  mov %rcx, %rax\n"
        "  mov 8(%rdx), %rcx; mov 24(%rdx), %rbx; mov 40(%rdx), %rbp\n"
        "  mov 48(%rdx), %rsi; mov 56(%rdx), %rdi\n"
        "  mov 64(%rdx), %r8; mov 72(%rdx), %r9; mov 80(%rdx), %r10; mov 88(%rdx), %r11\n"
        "  mov 96(%rdx), %r12; mov 104(%rdx), %r13; mov 112(%rdx), %r14; mov 120(%rdx), %r15\n"
        "  mov 16(%rdx), %rdx\n"
        /* With V_INTR_MASKING the host's IF at VMRUN admits physical
           interrupts into the guest, where they exit; GIF = 0 holds one
           that comes outside VMRUN until hw_ack_intr takes it. */
        "  clgi\n"
        "  sti\n"
        "  vmload %rax\n"
        "  vmrun %rax\n"
        "  vmsave %rax\n"
        "  cli\n"
        "  push %rdx\n"
        "  mov 16(%rsp), %rdx\n" /* regs */
        "  mov %rcx, 8(%rdx); mov %rbx, 24(%rdx); mov %rbp, 40(%rdx)\n"
        "  mov %rsi, 48(%rdx); mov %rdi, 56(%rdx)\n"
        "  mov %r8, 64(%rdx); mov %r9, 72(%rdx); mov %r10, 80(%rdx); mov %r11, 88(%rdx)\n"
        "  mov %r12, 96(%rdx); mov %r13, 104(%rdx); mov %r14, 112(%rdx); mov %r15, 120(%rdx)\n"
        "  pop %rax; mov %rax, 16(%rdx)\n"
        "  mov 16(%rsp), %rax\n" /* host save area */
        "  vmload %rax\n"
        "  stgi\n"
        "  add $24, %rsp\n"
        "  pop %r15; pop %r14; pop %r13; pop %r12\n"
        "  pop %rsi; pop %rdi; pop %rbp; pop %rbx\n"
        "  ret\n");

/* ---- host interrupt table ---- */
struct idt_entry {
    u16 off0, sel;
    u8 ist, attr;
    u16 off1;
    u32 off2, zero;
} __attribute__((packed));
static struct idt_entry idt[256] __attribute__((aligned(16)));
extern char isr_timer[], isr_nmi[], isr_spurious[], isr_faults[];
/* The timer's stub calls the trap fn hv_timer, which acknowledges it; a
   fault's stub (32 of them, 16 bytes apart, from isr_faults) pushes its
   vector after the CPU's error code (or a zero for one without) and calls
   hv_fault with the vector, the code and RIP, then stops the machine. Each
   aligns the stack, leaves the 32 bytes the Microsoft x64 convention
   gives the callee, and clears the direction flag the convention wants
   clear (the runtime's memmove sets it while it copies). */
__asm__(".globl isr_timer\n"
        "isr_timer:\n"
        "  push %rax; push %rcx; push %rdx; push %r8; push %r9; push %r10; push %r11\n"
        "  push %rbp; mov %rsp, %rbp; and $-16, %rsp; sub $32, %rsp\n"
        "  cld\n"
        "  call hv_timer\n"
        "  mov %rbp, %rsp; pop %rbp\n"
        "  pop %r11; pop %r10; pop %r9; pop %r8; pop %rdx; pop %rcx; pop %rax\n"
        "  iretq\n"
        /* the APIC's spurious vector takes no EOI */
        ".globl isr_spurious\n"
        "isr_spurious:\n"
        "  iretq\n"
        /* an NMI, after an NMI exit or while the host runs: nothing to do */
        ".globl isr_nmi\n"
        "isr_nmi:\n"
        "  iretq\n"
        ".globl isr_faults\n"
        ".p2align 4\n"
        "isr_faults:\n"
        "  .irp v, 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31\n"
        "  .p2align 4\n"
        "  .if (\\v == 8) || (\\v >= 10 && \\v <= 14) || (\\v == 17) || (\\v == 21) || (\\v == 29) || (\\v == 30)\n"
        "  .else\n"
        "  pushq $0\n"
        "  .endif\n"
        "  pushq $\\v\n"
        "  jmp isr_fault_common\n"
        "  .endr\n"
        "isr_fault_common:\n"
        "  mov 0(%rsp), %rcx\n"   /* vector */
        "  mov 8(%rsp), %rdx\n"   /* error code */
        "  mov 16(%rsp), %r8\n"   /* RIP */
        "  and $-16, %rsp; sub $32, %rsp\n"
        "  cld\n"
        "  call hv_fault\n"
        "  call host_fault_stop\n"
        "1: hlt; jmp 1b\n");
void hv_timer(void);
void hv_fault(u64 vector, u64 code, u64 rip);
void host_fault_stop(void) { hv_exit_qemu(0x7e); }
static void set_gate(int v, void *h, u16 cs) {
    u64 a = (u64)h;
    idt[v] = (struct idt_entry){(u16)a, cs, 0, 0x8e, (u16)(a >> 16), (u32)(a >> 32), 0};
}

u64 host_setup(u64 host_vmcb, u64 hsave) {
    u16 cs;
    __asm__ volatile("mov %%cs, %0" : "=r"(cs));
    for (int v = 0; v < 256; v++) set_gate(v, v < 32 ? isr_faults + 16 * v : isr_timer, cs);
    set_gate(2, isr_nmi, cs);
    set_gate(0xff, isr_spurious, cs);
    struct {
        u16 lim;
        u64 base;
    } __attribute__((packed)) d = {sizeof idt - 1, (u64)idt};
    __asm__ volatile("lidt %0" ::"m"(d));
    outb(0x21, 0xff); /* mask the legacy PICs */
    outb(0xa1, 0xff);
    u32 r[4];
    cpuid(1, 0, r);
    if (!(r[2] & (1u << 24))) hv_panic("no TSC-deadline timer");
    if (!(r[2] & (1u << 21))) hv_panic("no x2APIC");
    wrmsr(0x1b, rdmsr(0x1b) | (3u << 10)); /* x2APIC on */
    wrmsr(0x80f, 0x1ff);                  /* enabled, spurious vector 0xff */
    wrmsr(0x832, 0x20 | (2u << 17));      /* timer: vector 0x20, TSC-deadline */
    cpuid(0x80000001, 0, r);
    if (!(r[2] & (1u << 2))) hv_panic("no SVM");
    wrmsr(0xc0000080, rdmsr(0xc0000080) | (1u << 12)); /* EFER.SVME */
    wrmsr(0xc0010117, hsave);
    __asm__ volatile("vmsave %0" ::"a"(host_vmcb) : "memory");
    /* TSC rate against the PIT's channel 2 over 10 ms. */
    u16 latch = 11932;
    outb(0x61, (inb(0x61) & ~0x02) | 0x01);
    outb(0x43, 0xb0);
    outb(0x42, (u8)latch);
    outb(0x42, (u8)(latch >> 8));
    u64 t0 = rdtsc();
    while (!(inb(0x61) & 0x20)) {
    }
    return (rdtsc() - t0) / 10; /* kHz */
}
