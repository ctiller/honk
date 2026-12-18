#!/bin/sh
# Builds fstest.honk (then reenter, trapret, structs and copies.honk) with `honkc build --freestanding` and runs it under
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
# (honkc's -O0 keeps every call; sums' bound lies between two of the sizes.)
$CAP timeout 300 "$HC" build -O0 --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/structs.h" "$here/structs.honk" -o "$OUT/structs.c"
for k in 64 96 128 160 192 224 256 320 384 512; do
    $CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
        -DGS_FS_HOST_STACK="(${k}u << 10)" -c "$OUT/structs.c" -o "$OUT/structs.o"
    $CC -O1 -DLIMIT="(${k}u << 10)" -I"$OUT" "$here/structs_host.c" "$OUT/structs.o" -o "$OUT/structs"
    "$OUT/structs"
done
$CAP timeout 300 "$HC" build -O0 --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/copies.h" "$here/copies.honk" -o "$OUT/copies.c"
for k in 64 72 80 88 96 104 112 120 128 256; do
    $CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
        -DGS_FS_HOST_STACK="(${k}u << 10)" -c "$OUT/copies.c" -o "$OUT/copies.o"
    for c in args:24 gives:52 trees:101; do
        $CC -O1 -DCALL=${c%:*} -DWANT=${c#*:} -DLIMIT="(${k}u << 10)" -I"$OUT" \
            "$here/structs_host.c" "$OUT/copies.o" -o "$OUT/copies"
        printf '%-6s ' ${c%:*}
        "$OUT/copies"
    done
done
# The same chain from program main, which honk_init runs.
{ cat "$here/structs.honk"
  printf 'extern fn keep(n: i64);\n\nprogram main() / { Foreign } {\n    keep(sum1(3));\n}\n'; } > "$OUT/main.honk"
$CAP timeout 300 "$HC" build -O0 --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/main.h" "$OUT/main.honk" -o "$OUT/main.c"
for k in 64 128 224 256 512; do
    $CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
        -DGS_FS_HOST_STACK="(${k}u << 10)" -c "$OUT/main.c" -o "$OUT/main.o"
    $CC -O1 -DMAIN -DLIMIT="(${k}u << 10)" -I"$OUT" "$here/structs_host.c" "$OUT/main.o" -o "$OUT/main"
    "$OUT/main"
done
if $CC -ffreestanding -w -DGS_FS_HOST_STACK="(40u << 10)" -c "$OUT/structs.c" -o "$OUT/small.o" 2> "$OUT/small.log" ||
    ! grep -q "no room for the result of bump_block" "$OUT/small.log"; then
    echo "a result past the native stack did not fail to compile  FAILED"; exit 1
fi
$CAP timeout 300 "$HC" build --lib --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/structs.h" "$here/structs.honk" -o "$OUT/libstructs.a"
$CC -O1 -DHOSTED -I"$OUT" "$here/structs_host.c" "$OUT/libstructs.a" -lm -lpthread -ldl -o "$OUT/hosted"
"$OUT/hosted"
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
