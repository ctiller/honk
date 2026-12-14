/* What the shim's C files share: fixed-width names, the serial port, the
   stop. */
#ifndef HV_H
#define HV_H
typedef unsigned long long u64;
typedef unsigned int u32;
typedef unsigned short u16;
typedef unsigned char u8;
typedef long long i64;
typedef int i32;
void ser_putc(u8 c);
void ser_puts(const char *s);
void ser_hex(u64 v);
__attribute__((noreturn)) void hv_exit_qemu(u8 status);
__attribute__((noreturn)) void hv_panic(const char *msg);
u64 rdtsc(void);
u64 host_setup(u64 host_vmcb, u64 hsave);
void svm_enter(u64 vmcb_pa, u64 *regs, u64 host_pa);
#endif
