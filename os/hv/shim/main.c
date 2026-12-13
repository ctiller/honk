/* The UEFI boot shim: loads the guest's kernel and initramfs from the boot
   volume, takes the memory the hypervisor runs in, leaves boot services,
   sets up the CPU (hw.c), and hands everything to the Honk hypervisor's
   export hv_run (os/hv/main.honk) on a stack of its own. */
#include "efi.h"
#include "hv.h"

/* honkc's shape for `u8[:]` and `const u8[:]` at an export (language
   §7.10, §7.11); honkc writes no header for exports yet. */
typedef struct {
    u8 *data;
    i64 len;
} bytes;
i64 hv_run(bytes ram, u64 ram_pa, bytes vmcb, u64 vmcb_pa, bytes npt, u64 npt_pa, bytes kernel,
           bytes initrd, u64 tsc_khz);
int honk_main(int argc, char **argv); /* honkc's C main, renamed: §7.11's honk_init */
void krt_pool(void *base, u64 size);
extern u64 gs_main_stack_limit;

#define MB (1ull << 20)
#define RAM_SIZE (256 * MB)
#define POOL_SIZE (64 * MB)
#define STACK_SIZE (1 * MB)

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
static bytes load(efi_file *root, char16 *name, const char *what) {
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
    return (bytes){buf, (i64)size};
}

struct start {
    bytes ram, vmcb, npt, kernel, initrd;
    u64 tsc_khz;
};
static void start_honk(struct start *s) {
    char *argv[] = {"hv", 0};
    honk_main(1, argv);
    i64 r = hv_run(s->ram, (u64)s->ram.data, s->vmcb, (u64)s->vmcb.data, s->npt, (u64)s->npt.data,
                   s->kernel, s->initrd, s->tsc_khz);
    ser_puts("\nshim: hv_run returned ");
    ser_hex((u64)r);
    ser_puts("\n");
    hv_exit_qemu((u8)r);
}
/* MS x64: rcx = function, rdx = its argument, r8 = the new stack's top. */
void on_stack(void (*f)(struct start *), struct start *arg, u8 *top);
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
    static struct start s;
    s.kernel = load(root, u"\\vmlinuz", "load vmlinuz");
    s.initrd = load(root, u"\\initrd", "load initrd");
    u8 *ram = pages(RAM_SIZE + 2 * MB, "guest memory");
    ram = (u8 *)(((u64)ram + 2 * MB - 1) & ~(2 * MB - 1)); /* 2 MB nested pages */
    s.ram = (bytes){ram, RAM_SIZE};
    s.vmcb = (bytes){pages(4096, "vmcb"), 4096};
    s.npt = (bytes){pages(64 * 4096, "nested tables"), 64 * 4096};
    u8 *host_vmcb = pages(4096, "host save"), *hsave = pages(4096, "host save");
    u8 *pool = pages(POOL_SIZE, "runtime pool");
    u8 *stack = pages(STACK_SIZE, "stack");
    ser_puts("shim: kernel ");
    ser_hex((u64)s.kernel.len);
    ser_puts(" initrd ");
    ser_hex((u64)s.initrd.len);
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
    s.tsc_khz = host_setup((u64)host_vmcb, (u64)hsave);
    ser_puts("shim: tsc kHz ");
    ser_hex(s.tsc_khz);
    ser_puts("\n");
    krt_pool(pool, POOL_SIZE);
    gs_main_stack_limit = (u64)stack + 64 * 1024;
    on_stack(start_honk, &s, stack + STACK_SIZE);
    return 0;
}
