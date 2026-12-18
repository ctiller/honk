#!/bin/sh
# Builds fstest.honk (then reenter, trapret, structs, copies and rooms.honk) with `honkc build --freestanding` and runs it under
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
rm -f "$OUT"/*.ladder
# Each sweep of stack sizes must hold at every size (its output goes
# through tee), and both stop at some size and return at another.
both() {
    if grep -q FAILED "$OUT/$1.ladder" || ! grep -q " stopped " "$OUT/$1.ladder" ||
        ! grep -q " returned " "$OUT/$1.ladder"; then
        echo "the sizes for $1 did not both stop and return  FAILED"; exit 1
    fi
}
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
# (honkc's -O0 keeps every call, so sums' bound lies between two of the sizes.)
$CAP timeout 300 "$HC" build -O0 --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/structs.h" "$here/structs.honk" -o "$OUT/structs.c"
for k in 64 96 128 160 192 224 256 320 384 512; do
    $CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
        -DGS_FS_HOST_STACK="(${k}u << 10)" -c "$OUT/structs.c" -o "$OUT/structs.o"
    $CC -O1 -DLIMIT="(${k}u << 10)" -I"$OUT" "$here/structs_host.c" "$OUT/structs.o" -o "$OUT/structs"
    "$OUT/structs" | tee -a "$OUT/structs.ladder"
done
both structs
$CAP timeout 300 "$HC" build -O0 --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/copies.h" "$here/copies.honk" -o "$OUT/copies.c"
for k in 64 72 80 88 96 104 112 120 128 256; do
    $CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
        -DGS_FS_HOST_STACK="(${k}u << 10)" -c "$OUT/copies.c" -o "$OUT/copies.o"
    for c in args:24 gives:52 trees:101; do
        $CC -O1 -DCALL=${c%:*} -DWANT=${c#*:} -DLIMIT="(${k}u << 10)" -I"$OUT" \
            "$here/structs_host.c" "$OUT/copies.o" -o "$OUT/copies"
        printf '%-6s ' ${c%:*}
        "$OUT/copies" | tee -a "$OUT/${c%:*}.ladder"
    done
done
both args
both gives
if grep -q FAILED "$OUT/trees.ladder" || ! grep -q "256 KiB: returned" "$OUT/trees.ladder"; then
    echo "the sizes for trees did not all hold, or did not return at 256 KiB  FAILED"; exit 1
fi
$CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
    -DGS_FS_HOST_STACK="(512u << 10)" -c "$OUT/copies.c" -o "$OUT/copies.o"
$CC -O1 -DCALL=unwound -DWANT=41 -DLIMIT="(512u << 10)" -I"$OUT" \
    "$here/structs_host.c" "$OUT/copies.o" -o "$OUT/unwound"
printf 'unwound '
"$OUT/unwound" | tee "$OUT/unwound.log"
if grep -q FAILED "$OUT/unwound.log" || ! grep -q " returned " "$OUT/unwound.log"; then
    echo "an unwind's defer did not have its frame's room  FAILED"; exit 1
fi
$CAP timeout 300 "$HC" build --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/rooms.h" "$here/rooms.honk" -o "$OUT/rooms.c"
$CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
    -DGS_FS_HOST_STACK="(512u << 10)" -c "$OUT/rooms.c" -o "$OUT/rooms.o"
$CC -O1 -I"$OUT" "$here/rooms_host.c" "$OUT/rooms.o" -o "$OUT/rooms"
"$OUT/rooms"
# The same chain from program main, which honk_init runs.
{ cat "$here/structs.honk"
  printf 'extern fn keep(n: i64);\n\nprogram main() / { Foreign } {\n    keep(sum1(3));\n}\n'; } > "$OUT/main.honk"
$CAP timeout 300 "$HC" build -O0 --freestanding --trust=unverified --stdlib "$root/stdlib" \
    --header "$OUT/main.h" "$OUT/main.honk" -o "$OUT/main.c"
for k in 64 128 224 256 512; do
    $CC -ffreestanding -fno-builtin -fno-stack-protector -mgeneral-regs-only $OPT -w \
        -DGS_FS_HOST_STACK="(${k}u << 10)" -c "$OUT/main.c" -o "$OUT/main.o"
    $CC -O1 -DMAIN -DLIMIT="(${k}u << 10)" -I"$OUT" "$here/structs_host.c" "$OUT/main.o" -o "$OUT/main"
    "$OUT/main" | tee -a "$OUT/main.ladder"
done
both main
if $CC -ffreestanding -w -DGS_FS_HOST_STACK="(40u << 10)" -c "$OUT/structs.c" -o "$OUT/small.o" 2> "$OUT/small.log" ||
    ! grep -q "no room for the arguments and result of bump_block" "$OUT/small.log"; then
    echo "a result past the native stack did not fail to compile  FAILED"; exit 1
fi
# (arguments a C compiler may copy into the export's own frame, past 64 KiB)
{ printf 'struct A {\n    x: u8[4000],\n}\n\nexport fn many('
  for i in $(seq 0 17); do printf 'a%d: A, ' $i; done
  printf 'n: i64) -> i64 {\n    return a0.x[n] + a17.x[n];\n}\n'; } > "$OUT/many.honk"
$CAP timeout 300 "$HC" build --freestanding --trust=unverified --stdlib "$root/stdlib" \
    "$OUT/many.honk" -o "$OUT/many.c"
if $CC -ffreestanding -w -c "$OUT/many.c" -o "$OUT/many.o" 2> "$OUT/many.log" ||
    ! grep -q "no room for the arguments and result of many" "$OUT/many.log"; then
    echo "arguments past the native stack did not fail to compile  FAILED"; exit 1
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
