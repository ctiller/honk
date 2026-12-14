#!/bin/sh
# Builds the hypervisor's UEFI image, $OUT/esp/EFI/BOOT/BOOTX64.EFI: honkc
# compiles the Honk sources to one freestanding C file with its runtime in
# it, and its header (language §7.11, docs/findings/freestanding-mode.md), and clang builds that
# and the boot shim (shim/) for the UEFI target, linked by lld-link.
#   HC     a honkc binary (required)
#   OUT    where the build goes (default target/os-hv under the repository)
#   CC     clang (default clang), LLD lld-link (default lld-link)
#   CAP    a command prefix capping the honkc run's memory (default a 6 GiB
#          systemd scope; CAP= runs it uncapped)
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
HC=${HC:?set HC to a honkc binary}
OUT=${OUT:-$root/target/os-hv}
CC=${CC:-clang}
LLD=${LLD:-lld-link}
mkdir -p "$OUT/esp/EFI/BOOT"
CAP=${CAP-systemd-run --user --scope -q -p MemoryMax=6G -p MemorySwapMax=0}
$CAP timeout 300 "$HC" build --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/hv_honk.h" "$here/main.honk" -o "$OUT/hv.c"
RES=$($CC -print-resource-dir)/include
CF="-target x86_64-unknown-windows -ffreestanding -fno-stack-protector -mno-red-zone
    -mgeneral-regs-only -fshort-wchar -fno-builtin -O2 -nostdinc -isystem $RES -I$OUT"
$CC $CF -Wall -c "$here/shim/main.c" -o "$OUT/main.obj"
$CC $CF -Wall -c "$here/shim/hw.c" -o "$OUT/hw.obj"
# The shim's 1 MiB stack is Honk's, less what the shim uses: the export
# and trap fns' native stack limits (honkc's freestanding runtime).
$CC $CF "-DGS_FS_HOST_STACK=(960u << 10)" "-DGS_FS_TRAP_STACK=(512u << 10)" -w \
    -c "$OUT/hv.c" -o "$OUT/hv.obj"
$LLD /subsystem:efi_application /entry:efi_main /nodefaultlib \
    "/out:$OUT/esp/EFI/BOOT/BOOTX64.EFI" "$OUT/main.obj" "$OUT/hw.obj" "$OUT/hv.obj"
