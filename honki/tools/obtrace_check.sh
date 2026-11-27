#!/bin/bash
# obtrace_check.sh <honki>: the obligation trace (honki/run/obtrace.honk)
# leaves the run as it was: the same outcome, exit status and obligations
# held with and without --obs-out, including at the least fuel a run needs
# to end normally;
# and a name a block rebinds is not given the inner binding's value. Run it
# capped: build/cap.sh 2G timeout 600 honki/tools/obtrace_check.sh build/honki
H=${1:?usage: obtrace_check.sh <honki>}
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
cat > "$D/p.honk" <<'EOF'
spec fn small(k: i32) -> bool { k < 100 }
spec fn natp(k: nat) -> bool { k >= 0 }
fn conv(n: i64) {
    assert small(n);
    assert natp(n);
}
fn sum(n: i64) -> i64 requires n >= 0; {
    var s = 0;
    var i = 0;
    while i < n {
        invariant 0 <= i && i <= n && s >= 0;
        s += i;
        i++;
    }
    return s;
}
fn shadow(n: i64) {
    let y = n;
    assert ({ let y = n + 10; y }) > y;
}
fn big(b: u64) {
    assert b > 5;
}
program main(args: const u8[:][:]) / {} { conv(3); }
EOF
fail=0
run() { "$H" "$@" < /dev/null 2>&1 | grep -E '^(obligation|outcome|honki:)'; echo "status ${PIPESTATUS[0]}"; }
for c in "conv 3" "conv 300" "sum 50" "shadow 2" "big 9223372036854775808" "big 18446744073709551615"; do
    a=$(run call "$D/p.honk" $c)
    b=$(run call --obs-out "$D/t" "$D/p.honk" $c)
    [ "$a" = "$b" ] || { echo "FAIL $c: the trace changes the run"; diff <(echo "$a") <(echo "$b"); fail=1; }
done
# The least fuel sum(50) needs: enough with the trace too.
lo=1; hi=1000000
while [ $lo -lt $hi ]; do
    m=$(( (lo + hi) / 2 ))
    if "$H" call --fuel $m "$D/p.honk" sum 50 < /dev/null 2>&1 | grep -q '^outcome normal'; then hi=$m; else lo=$((m + 1)); fi
done
"$H" call --fuel $lo --obs-out "$D/t" "$D/p.honk" sum 50 < /dev/null 2>&1 | grep -q '^outcome normal' \
    || { echo "FAIL: sum(50) ends normally at --fuel $lo, not with the trace"; fail=1; }
"$H" call --obs-out "$D/t" "$D/p.honk" shadow 2 < /dev/null > /dev/null 2>&1
line=$(grep -P '^ob\tassert\t19:5' "$D/t")
case "$line" in
    *$'\t?'*$'\ty=2'*) ;;
    *) echo "FAIL shadow: expected a ? mark and the outer y=2: $line"; fail=1 ;;
esac
for v in 9223372036854775808 18446744073709551615; do
    "$H" call --obs-out "$D/t" "$D/p.honk" big "$v" < /dev/null > /dev/null 2>&1
    line=$(grep -P '^ob\tassert\t22:5' "$D/t")
    case "$line" in
        *$'\tb='"$v"*) ;;
        *) echo "FAIL big $v: expected b=$v: $line"; fail=1 ;;
    esac
done
[ $fail = 0 ] && echo "obtrace check: ok"
exit $fail
