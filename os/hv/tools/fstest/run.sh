#!/bin/sh
# Builds fstest.honk (then reenter.honk) with `honkc build --freestanding` and runs it under
# host.c in this process's own memory; exits 0 when every check holds.
#   HC  a honkc binary (required); OUT where the build goes; CC (default cc)
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
HC=${HC:?set HC to a honkc binary}
OUT=${OUT:-$root/target/os-fstest}
CC=${CC:-cc}
CAP=${CAP-systemd-run --user --scope -q -p MemoryMax=6G -p MemorySwapMax=0}
mkdir -p "$OUT"
$CAP timeout 300 "$HC" build --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/fstest.h" "$here/fstest.honk" -o "$OUT/fstest.c"
$CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only -O2 -w \
    -c "$OUT/fstest.c" -o "$OUT/fstest.o"
$CC -O1 -I"$OUT" "$here/host.c" "$OUT/fstest.o" -o "$OUT/fstest"
"$OUT/fstest"
$CAP timeout 300 "$HC" build --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/reenter.h" "$here/reenter.honk" -o "$OUT/reenter.c"
$CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only -O2 -w \
    -c "$OUT/reenter.c" -o "$OUT/reenter.o"
$CC -O1 -I"$OUT" "$here/reenter_host.c" "$OUT/reenter.o" -o "$OUT/reenter"
"$OUT/reenter"
