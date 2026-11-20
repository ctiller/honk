#!/bin/bash
# Times be/opt's configurations on these programs, natively (--backend x64).
#   honkc/be/opt/bench/run.sh <honkc> <out dir> [programs...]
# Per program, in one capped scope (build/cap.sh): compiles it with
# HONKC_OPT_TRUST=none, proven, all, and --admit with all (every
# obligation assumed: the "speed of light"), checks nothing but that each
# runs, and prints each executable's best user+system CPU time of five
# runs, the five, its output's start and be/opt's statistics.
set -u
if [ "${1:-}" = --one ]; then
  H=$2; O=$3; p=$4
  n=$(basename $p .honk)
  for cfg in none proven all admit-all; do
    env=(HONKC_X64_KEEP=1 HONKC_OPT_STATS=1)
    extra=()
    case $cfg in
      none) env+=(HONKC_OPT_TRUST=none);;
      proven) env+=(HONKC_OPT_TRUST=proven);;
      all) env+=(HONKC_OPT_TRUST=all);;
      admit-all) env+=(HONKC_OPT_TRUST=all); extra=(--admit);;
    esac
    env "${env[@]}" timeout 900 $H run --backend x64 "${extra[@]}" $p </dev/null > $O/$n.$cfg.out 2> $O/$n.$cfg.err
    d=$(grep -a "^x64: kept" $O/$n.$cfg.err | awk '{print $3}')
    if [ -z "$d" ] || [ ! -x "$d/prog" ]; then echo "$n $cfg FAILED $(grep -a -m2 . $O/$n.$cfg.err | tr '\n' ' ' | head -c 300)"; continue; fi
    cp $d/prog $O/$n.$cfg.exe; rm -rf $d
  done
  for k in 1 2 3 4 5; do
    for cfg in none proven all admit-all; do
      [ -x $O/$n.$cfg.exe ] || continue
      /usr/bin/time -o $O/$n.$cfg.t -f "%U %S" timeout 300 $O/$n.$cfg.exe </dev/null > $O/$n.$cfg.run 2>&1
      awk '{printf "%d\n", ($1 + $2) * 1000}' $O/$n.$cfg.t >> $O/$n.$cfg.ms
    done
  done
  for cfg in none proven all admit-all; do
    [ -f $O/$n.$cfg.ms ] || continue
    echo "$n $cfg $(sort -n $O/$n.$cfg.ms | head -1)ms [$(tr '\n' ' ' < $O/$n.$cfg.ms)] out=$(head -c 40 $O/$n.$cfg.run | tr '\n' ' ') $(grep -a 'be/opt' $O/$n.$cfg.err | head -1)"
  done
  exit 0
fi
H=$(realpath $1); O=$(realpath -m $2); shift 2
mkdir -p $O; rm -f $O/*.ms
me=$(realpath $0)
cd "$(dirname $me)/../../../.."
progs=("$@")
[ ${#progs[@]} -eq 0 ] && progs=(honkc/be/opt/bench/*.honk)
for p in "${progs[@]}"; do
  build/cap.sh 8G $me --one $H $O $(realpath $p)
done
