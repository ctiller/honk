#!/bin/bash
# Runs a smoke (verify/correspond_smoke.honk) with --quick on each program
# of a list (acceptance tests, or files without a header), and then the
# tally (verify/correspond_memory.honk) of what the runs printed:
#   * how many programs' memory was compared, so that what is only partly
#     compared is seen: <n> programs: <f> fully compared, <p> partly (<P> of
#     <N> points), <z> not at all, <o> that owe none, <s> skipped, <x> with
#     no result; <k> locals spent, <h> not shown, and of both those for
#     an enum's tag or an array's length the code no longer had;
#   * the programs skipped, and why, as honki says it;
#   * honki's fuel limit and the programs that agree until honki's run is
#     out of it, which are not fully compared, so that a change in what
#     honki charges fuel for shows as a change in what is compared;
#   * the acceptance tests on which honki and honkc agree and the test does
#     not: agreeing says nothing of which is right, nor that either is;
#   * the acceptance tests honkc refuses, as they expect, and honki accepts:
#     those refused in the proof phase, which honki does not check, and
#     those tests/baseline/honki.txt lists, apart, and not failures.
# It fails where a program otherwise disagrees, its memory differs, a rerun was not the
# same run or it has no result (a compiled run out of its fuel gives none),
# and where fewer programs are fully compared than the record says (a line
# `full <n>` in <record>). A run with more than the record, and no failure,
# writes the new number there.
#   usage: verify/correspond_memory.sh <smoke> <tally> <list> <record> [jobs] [seconds]
#   env:   OUT (a directory to keep each program's output in; those already
#          there are not run again)
# Run it from the root, the list's paths being from there, under a memory
# cap: a program's run takes up to 1.5 GB.
set -u
[ $# -ge 4 ] || { sed -n '2,28p' "$0"; exit 2; }
export SMOKE=$1 SECS=${6:-900}
hold=
[ -n "${OUT:-}" ] || { OUT=$(mktemp -d); hold=$OUT; trap 'rm -rf "$hold"' EXIT; }
export OUT
mkdir -p "$OUT"
one() {
    local o=$OUT/${1//\//_}.txt rc=0
    grep -qs '^rc=' "$o" && return
    timeout "$SECS" "$SMOKE" --quick "$1" > "$o" 2>&1 < /dev/null || rc=$?
    printf '\nrc=%s\n' "$rc" >> "$o"
}
export -f one
xargs -P "${5:-4}" -I{} bash -c 'one "$1"' _ {} < "$3"
"$2" "$3" "$OUT" "$4" verify/correspond_known.txt
