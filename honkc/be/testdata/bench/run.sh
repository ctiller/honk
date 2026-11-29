#!/bin/bash
# The backend benchmarks: honkc's C path against --backend x64 under each
# optimization level: none -O0, proven -O1, all -O2 (and admit, --admit
# with -O2, the "speed of light").
#   honkc/be/testdata/bench/run.sh [-n RUNS] [-c CONFIGS] [-r] <honkc> <out dir> [programs...]
# Programs default to this directory's *.honk and the ports' benchmarks in
# PORTS below. Per program it builds one executable per configuration
# (c: `honkc build`; x64-*: `honkc run --backend x64` with HONKC_X64_KEEP,
# which runs it once), runs each RUNS times (default 5, the configurations
# interleaved so that load hits them alike), every run capped
# (build/cap.sh) and its stdout compared with the oracle: <name>.out here,
# the C path's output (`build/honkc run <name>.honk`). A port benchmark
# prints timings, so only its exit status and its lines without digits
# are compared, with the C path's run as the oracle. Prints a table of
# median user+system CPU milliseconds, the spread (max-min over the
# median, in percent) after each, and FAIL/BAD for a build or output
# that failed; the raw times are in the out dir (<name>.<cfg>.ms). With -r
# it only prints the table again from an earlier run's out dir. Builds
# run under build/cap.sh; the timed runs too, unless BENCH_RUNCAP is set:
# then each runs in its own 2 GB scope in honk.slice (still capped, but
# not waiting for one of cap.sh's slots, which long jobs may hold).
set -u
RUNS=5
CFGS="c none proven all admit"
REPORT=0
while [ $# -gt 0 ]; do
  case "$1" in
    -n) RUNS=$2; shift 2;;
    -c) CFGS=$2; shift 2;;
    -r) REPORT=1; shift;;
    *) break;;
  esac
done
if [ $# -lt 2 ]; then
  echo "usage: $0 [-n RUNS] [-c CONFIGS] <honkc> <out dir> [programs...]" >&2
  exit 2
fi
H=$(realpath $1); O=$(realpath -m $2); shift 2
me=$(realpath $0)
here=$(dirname $me)
cd "$here/../../../.."
CAP=build/cap.sh
RUNCAP="$CAP 4G"
if [ -n "${BENCH_RUNCAP:-}" ]; then
  RUNCAP="systemd-run --user --scope -q --slice=honk.slice -p MemoryMax=2G -p MemorySwapMax=0"
fi
PORTS=(ports/digest/bench.honk)
progs=("$@")
if [ ${#progs[@]} -eq 0 ]; then
  progs=($here/*.honk "${PORTS[@]}")
fi
mkdir -p $O

name_of() {
  case "$1" in
    */bench.honk) echo "port_$(basename $(dirname $1))";;
    *) basename $1 .honk;;
  esac
}

# The output to compare: a port's lines without digits, else all of it.
filtered() {
  case "$2" in
    port_*) grep -av '[0-9]' "$1";;
    *) cat "$1";;
  esac
}

build() {
  local p=$1 n=$2 cfg=$3 exe=$O/$2.$3.exe
  rm -f $exe
  if [ $cfg = c ]; then
    $CAP 10G timeout 1200 $H build $p -o $exe </dev/null > $O/$n.$cfg.build 2>&1
    return
  fi
  local extra=()
  case $cfg in
    none) extra=(-O0);;
    proven) extra=(-O1);;
    all) extra=(-O2);;
    admit) extra=(-O2 --admit);;
  esac
  HONKC_X64_KEEP=1 $CAP 10G timeout 1200 $H run --backend x64 "${extra[@]}" $p </dev/null > $O/$n.$cfg.first 2> $O/$n.$cfg.build
  local d=$(grep -a "^x64: kept" $O/$n.$cfg.build | awk '{print $3}')
  if [ -n "$d" ] && [ -x "$d/prog" ]; then
    cp $d/prog $exe
  fi
  [ -n "$d" ] && rm -rf "$d"
}

printf "%-16s" program
for cfg in $CFGS; do printf "%16s" $cfg; done
echo
for p in "${progs[@]}"; do
  n=$(name_of $p)
  [ $REPORT = 1 ] || for cfg in $CFGS; do
    rm -f $O/$n.$cfg.ms $O/$n.$cfg.bad
    build $p $n $cfg
  done
  # The oracle: the .out file, or a port's C-path run.
  exp=$O/$n.expected
  if [ -f $here/$n.out ]; then
    cp $here/$n.out $exp
  elif [ -x $O/$n.c.exe ]; then
    $RUNCAP timeout 300 $O/$n.c.exe </dev/null > $O/$n.c.oracle 2>/dev/null
    filtered $O/$n.c.oracle $n > $exp
  else
    : > $exp
  fi
  [ $REPORT = 1 ] || for k in $(seq 1 $RUNS); do
    for cfg in $CFGS; do
      exe=$O/$n.$cfg.exe
      [ -x $exe ] || continue
      $RUNCAP /usr/bin/time -o $O/$n.$cfg.t -f "%U %S %x" timeout 300 $exe </dev/null > $O/$n.$cfg.run 2>/dev/null
      if ! filtered $O/$n.$cfg.run $n | cmp -s - $exp || [ "$(awk '{print $3}' $O/$n.$cfg.t | tail -1)" != 0 ]; then
        touch $O/$n.$cfg.bad
      fi
      tail -1 $O/$n.$cfg.t | awk '{printf "%d\n", ($1 + $2) * 1000}' >> $O/$n.$cfg.ms
    done
  done
  printf "%-16s" $n
  for cfg in $CFGS; do
    if [ ! -x $O/$n.$cfg.exe ]; then
      printf "%16s" FAIL
    elif [ -e $O/$n.$cfg.bad ]; then
      printf "%16s" BAD
    else
      printf "%16s" "$(sort -n $O/$n.$cfg.ms | awk '{a[NR]=$1} END {m=a[int((NR+1)/2)]; s = 0; if (m > 0) s = 100 * (a[NR] - a[1]) / m; printf "%d (%d%%)", m, s}')"
    fi
  done
  echo
done
