#!/bin/sh
# Builds fstest.honk (then reenter.honk and trapret.honk) with `honkc build --freestanding` and runs it under
# host.c in this process's own memory; exits 0 when every check holds.
#   HC  a honkc binary (required); OUT where the build goes; CC (default cc);
#   OPT the level the generated C is built at (default -O2)
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
HC=${HC:?set HC to a honkc binary}
OUT=${OUT:-$root/target/os-fstest}
CC=${CC:-cc}
OPT=${OPT:--O2}
CAP=${CAP-systemd-run --user --scope -q -p MemoryMax=6G -p MemorySwapMax=0}
mkdir -p "$OUT"
$CAP timeout 300 "$HC" build --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/fstest.h" "$here/fstest.honk" -o "$OUT/fstest.c"
# (Its trap fns call the dispatcher of every case, whose frame bound is
# more than the default 64 KiB a trap's native stack has.)
$CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
    -DGS_FS_TRAP_STACK="(256u << 10)" -c "$OUT/fstest.c" -o "$OUT/fstest.o"
$CC -O1 $([ "$OPT" = -O0 ] && echo -DFSTEST_O0) -I"$OUT" "$here/host.c" "$OUT/fstest.o" -o "$OUT/fstest"
"$OUT/fstest"
$CAP timeout 300 "$HC" build --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/reenter.h" "$here/reenter.honk" -o "$OUT/reenter.c"
$CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
    -c "$OUT/reenter.c" -o "$OUT/reenter.o"
$CC -O1 -I"$OUT" "$here/reenter_host.c" "$OUT/reenter.o" -o "$OUT/reenter"
"$OUT/reenter"
"$OUT/reenter" deep
"$OUT/reenter" exit
$CAP timeout 300 "$HC" build --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/trapret.h" "$here/trapret.honk" -o "$OUT/trapret.c"
$CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
    -c "$OUT/trapret.c" -o "$OUT/trapret.o"
$CC -O1 -I"$OUT" "$here/trapret_host.c" "$OUT/trapret.o" -o "$OUT/trapret"
timeout 60 "$OUT/trapret" trap
timeout 60 "$OUT/trapret" export
# What --freestanding rejects: an extern taking a builder, and a C name the runtime defines.
printf 'extern fn fill(out: u8[>..]&);\nexport fn f() -> i64 {\n    var a: u8[>..] = [];\n    fill(a);\n    return a.len;\n}\n' > "$OUT/rej1.honk"
printf 'export fn memcpy(n: i64) -> i64 {\n    return n;\n}\n' > "$OUT/rej2.honk"
sed 's/fill(out: u8\[>..\]&);/fill(out: u8[>..]\&) \/ {} = "gs_myfill";/' "$OUT/rej1.honk" > "$OUT/rej3.honk"
for r in rej1:capacity-checked rej2:runtime rej3:capacity-checked; do
    n=${r%%:*}
    if $CAP timeout 300 "$HC" build --freestanding --trust=unverified --stdlib "$root/stdlib" \
        "$OUT/$n.honk" -o "$OUT/$n.c" > "$OUT/$n.log" 2>&1; then built=1; else built=0; fi
    if [ $built = 0 ] && grep -q "${r#*:}" "$OUT/$n.log"; then
        printf '%-34s ok\n' "rejects $n"
    else
        printf '%-34s FAILED\n' "rejects $n"; cat "$OUT/$n.log"; exit 1
    fi
done
