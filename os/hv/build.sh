#!/bin/sh
# Builds the hypervisor's UEFI image, $OUT/esp/EFI/BOOT/BOOTX64.EFI: honkc
# compiles the Honk sources to C against its separate runtime, and clang
# builds that, the kernel runtime (krt/) and the boot shim (shim/)
# freestanding for the UEFI target, linked by lld-link.
#   HC     a honkc binary (required)
#   OUT    where the build goes (default target/os-hv under the repository)
#   CC     clang (default clang), LINK lld-link (default lld-link)
#   CAP    a command prefix capping the honkc run's memory (default a 6 GiB
#          systemd scope; CAP= runs it uncapped)
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
HC=${HC:?set HC to a honkc binary}
OUT=${OUT:-$root/target/os-hv}
CC=${CC:-clang}
LINK=${LINK:-lld-link}
mkdir -p "$OUT/esp/EFI/BOOT"
CAP=${CAP-systemd-run --user --scope -q -p MemoryMax=6G -p MemorySwapMax=0}
$CAP timeout 300 "$HC" build --trust=unverified --stdlib "$root/stdlib" "$here/main.honk" -o "$OUT/hv.c"
# runtime.h as honkc emitted it, for the kernel runtime's declarations
ver=$(sed -n 's/^#define GS_RUNTIME_VERSION //p' "$OUT/hv.c")
{
    echo "#define GS_RUNTIME_VERSION $ver"
    sed -n '/^\/\* ==== runtime.h ==== \*\//,/^\/\* ==== runtime_ext.h ==== \*\//p' "$OUT/hv.c" | sed '$d'
} > "$OUT/gs_rt.h"
RES=$($CC -print-resource-dir)/include
CF="-target x86_64-unknown-windows -ffreestanding -fno-stack-protector -mno-red-zone
    -mgeneral-regs-only -fshort-wchar -fno-builtin -O2 -nostdinc -isystem $RES
    -isystem $here/krt/include -I$OUT"
$CC $CF -Wall -c "$here/shim/main.c" -o "$OUT/main.obj"
$CC $CF -Wall -c "$here/shim/hw.c" -o "$OUT/hw.obj"
$CC $CF -Wall -Wno-unused-function -c "$here/krt/krt.c" -o "$OUT/krt.obj"
# honkc's C main is renamed: the shim calls it as language §7.11's honk_init
$CC $CF -Dmain=honk_main "-DGS_STACK_RESERVE=(4ull<<20)" -w -c "$OUT/hv.c" -o "$OUT/hv.obj"
$LINK /subsystem:efi_application /entry:efi_main /nodefaultlib \
    "/out:$OUT/esp/EFI/BOOT/BOOTX64.EFI" "$OUT/main.obj" "$OUT/hw.obj" "$OUT/krt.obj" "$OUT/hv.obj"
