/* The UEFI boot shim: loads the guest's kernel and initramfs from the boot
   volume, takes the memory the hypervisor runs in, leaves boot services,
   sets up the CPU (hw.c), and starts the Honk hypervisor (os/hv/main.honk)
   on a stack of its own: honk_init, the export hv_boot with the physical
   address of an info page naming that memory, then the VMRUN loop, which
   enters the trap fn hv_exit at each exit. Firmware's page tables map
   memory one to one, so a pointer here is its physical address. */
#include "efi.h"
#include "hv.h"
#include "hv_honk.h" /* honkc's header for main.honk (language §7.11) */

#define MB (1ull << 20)
#define RAM_SIZE (256 * MB)
#define STACK_SIZE (1 * MB)
#define STATE_SIZE (16 * 4096)

static efi_boot_services *bs;
static void check(efi_status s, const char *what) {
    if (s != EFI_SUCCESS) {
        ser_puts("shim: ");
        ser_puts(what);
        ser_puts(" failed: ");
        ser_hex(s);
        ser_puts("\n");
        hv_exit_qemu(0x7d);
    }
}
static u8 *pages(u64 bytes, const char *what) {
    u64 addr = 0;
    check(bs->allocate_pages(0 /* AnyPages */, 2 /* LoaderData */, (bytes + 4095) / 4096, &addr),
          what);
    u8 *p = (u8 *)addr;
    for (u64 i = 0; i < bytes; i++) p[i] = 0;
    return p;
}
typedef struct {
    u8 *data;
    u64 len;
} blob;
static blob load(efi_file *root, char16 *name, const char *what) {
    efi_file *f;
    check(root->open(root, &f, name, 1 /* read */, 0), what);
    efi_guid info_guid = EFI_FILE_INFO_GUID;
    u8 info[512];
    u64 n = sizeof info;
    check(f->get_info(f, &info_guid, &n, info), what);
    u64 size = ((efi_file_info *)info)->file_size;
    u8 *buf = pages(size, what);
    u64 got = size;
    check(f->read(f, &got, buf), what);
    if (got != size) check(1, what);
    f->close(f);
    return (blob){buf, size};
}

/* The info page main.honk reads, at its I_ offsets. */
struct info {
    u64 ram, ram_size, vmcb, ctl, regs, state, state_size, kernel, kernel_len, initrd, initrd_len,
        tsc_khz;
};
static u64 host_vmcb_pa;
static void stop_with(u64 r) {
    ser_puts("\nshim: stop ");
    ser_hex(r - 1);
    ser_puts("\n");
    hv_exit_qemu((u8)(r - 1));
}
static void start_honk(struct info *in) {
    char *argv[] = {"hv", 0};
    honk_init(1, argv);
    u64 r = hv_boot((u64)in);
    if (r) stop_with(r);
    for (;;) {
        svm_enter(in->vmcb, (u64 *)in->regs, host_vmcb_pa);
        r = hv_exit((u64)in);
        if (r) stop_with(r);
    }
}
/* MS x64: rcx = function, rdx = its argument, r8 = the new stack's top. */
void on_stack(void (*f)(struct info *), struct info *arg, u8 *top);
__asm__(".globl on_stack\n"
        "on_stack:\n"
        "  mov %r8, %rsp\n"
        "  sub $32, %rsp\n"
        "  mov %rcx, %rax\n"
        "  mov %rdx, %rcx\n"
        "  call *%rax\n"
        "1: hlt; jmp 1b\n");

efi_status EFIAPI efi_main(efi_handle image, efi_system_table *st) {
    bs = st->boot_services;
    ser_puts("shim: start\n");
    efi_guid li_guid = EFI_LOADED_IMAGE_GUID, fs_guid = EFI_SIMPLE_FS_GUID;
    efi_loaded_image *li;
    check(bs->handle_protocol(image, &li_guid, (void **)&li), "loaded image");
    efi_simple_fs *fs;
    check(bs->handle_protocol(li->device, &fs_guid, (void **)&fs), "file system");
    efi_file *root;
    check(fs->open_volume(fs, &root), "open volume");
    struct info *s = (struct info *)pages(4096, "info page");
    blob kernel = load(root, u"\\vmlinuz", "load vmlinuz");
    blob initrd = load(root, u"\\initrd", "load initrd");
    s->kernel = (u64)kernel.data;
    s->kernel_len = kernel.len;
    s->initrd = (u64)initrd.data;
    s->initrd_len = initrd.len;
    u8 *ram = pages(RAM_SIZE + 2 * MB, "guest memory");
    ram = (u8 *)(((u64)ram + 2 * MB - 1) & ~(2 * MB - 1)); /* 2 MB nested pages */
    s->ram = (u64)ram;
    s->ram_size = RAM_SIZE;
    s->vmcb = (u64)pages(4096, "vmcb");
    s->ctl = (u64)pages(22 * 4096, "nested tables and maps");
    s->regs = (u64)pages(4096, "guest registers");
    s->state = (u64)pages(STATE_SIZE, "hypervisor state");
    s->state_size = STATE_SIZE;
    u8 *host_vmcb = pages(4096, "host save"), *hsave = pages(4096, "host save");
    u8 *stack = pages(STACK_SIZE, "stack");
    ser_puts("shim: kernel ");
    ser_hex(s->kernel_len);
    ser_puts(" initrd ");
    ser_hex(s->initrd_len);
    ser_puts(" ram ");
    ser_hex((u64)ram);
    ser_puts("\n");

    static u8 map[64 * 1024];
    for (int tries = 0;; tries++) {
        u64 size = sizeof map, key, dsize;
        u32 dver;
        check(bs->get_memory_map(&size, (efi_memory_descriptor *)map, &key, &dsize, &dver),
              "memory map");
        if (bs->exit_boot_services(image, key) == EFI_SUCCESS) break;
        if (tries > 3) check(1, "exit boot services");
    }
    __asm__ volatile("cli");
    s->tsc_khz = host_setup((u64)host_vmcb, (u64)hsave);
    host_vmcb_pa = (u64)host_vmcb;
    ser_puts("shim: tsc kHz ");
    ser_hex(s->tsc_khz);
    ser_puts("\n");
    on_stack(start_honk, s, stack + STACK_SIZE);
    return 0;
}
