#!/usr/bin/env bash
# What follows honki, checked (verify/ARCHITECTURE.md §4, rules 1 to 3):
#   1. the honki-binding block of ARCHITECTURE.md is verify/honki_binding.py's
#      output, so the document claims no binding the proofs' imports lack;
#   2. the reference runtime, built from the tree, gives each witness case
#      its oracle through `honkc build --backend honki` (run from another
#      directory) and `honkc run --backend honki`, and refuses what honki
#      rejects or does not define;
#   3. the honki-mutation rule: breaking a honki function the lemmas name
#      fails a proof module, and breaking the interpreter changes what a
#      reference executable prints.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HONKC="${HONKC:?reference_gate: HONKC names the honkc binary}"
case "$HONKC" in /*) ;; *) HONKC="$PWD/$HONKC" ;; esac
cd "$ROOT"
TMP="$(mktemp -d /tmp/honk-ref-gate-XXXXXX)"
trap 'rm -rf "$TMP"' EXIT

# 1. The binding block.
python3 verify/honki_binding.py > "$TMP/binding.txt"
python3 - verify/ARCHITECTURE.md "$TMP/binding.txt" <<'PY'
import re, sys
doc = open(sys.argv[1]).read()
m = re.search(r'<!-- honki-binding:begin -->\n```text\n(.*?)```\n<!-- honki-binding:end -->', doc, re.S)
if not m:
    sys.exit("reference_gate: FAIL verify/ARCHITECTURE.md has no honki-binding block")
if m.group(1) != open(sys.argv[2]).read():
    sys.exit("reference_gate: FAIL verify/ARCHITECTURE.md's honki-binding block is not verify/honki_binding.py's output")
PY
echo "reference_gate: honki-binding block matches ($(sed -n 2p "$TMP/binding.txt"); $(tail -n 2 "$TMP/binding.txt" | head -n 1))"

# 2. The reference runtime and its witnesses.
RT="$TMP/honk-reference"
"$HONKC" build --admit --trust=unverified -O0 --stdlib stdlib honkc/reference/main.honk -o "$RT" 2> "$TMP/rt.err" || {
  cat "$TMP/rt.err" >&2
  echo "reference_gate: FAIL the reference runtime does not build" >&2
  exit 1
}

# A case's stdout oracle (testing.md): its frontmatter's stdout, dedented.
oracle() {
  python3 - "$1" <<'PY'
import re, sys
s = open(sys.argv[1], encoding="utf-8").read()
m = re.search(r'^stdout: """\n(.*?)\n[ \t]*"""', s, re.S | re.M)
if not m:
    sys.exit(f"reference_gate: {sys.argv[1]} has no stdout oracle")
lines = m.group(1).split("\n")
pad = min((len(l) - len(l.lstrip()) for l in lines if l.strip()), default=0)
sys.stdout.write("\n".join(l[pad:] for l in lines))
PY
}

WITNESSES=(
  tests/effects/abort_unwind_defer_cancels_return.honk
  tests/effects/abort_unwind_defer_cancels_nested_return.honk
  tests/effects/abort_unwind_defer_cancels_resizable_return.honk
  tests/effects/abort_unwind_defer_cancels_return_handler_value.honk
  tests/effects/defer_call_returns_during_return.honk
  tests/effects/defer_call_returns_during_return_from.honk
  tests/effects/unwind_bare_region_returns_ok.honk
  tests/effects/fs_fake.honk
)
for w in "${WITNESSES[@]}"; do
  oracle "$w" > "$TMP/want"
  "$HONKC" build --trust=unverified --backend honki "--reference-rt=$RT" --stdlib stdlib "$w" -o "$TMP/exe" 2> "$TMP/err" || {
    grep -v 'warning:' "$TMP/err" >&2
    echo "reference_gate: FAIL build --backend honki $w" >&2
    exit 1
  }
  # From another directory: nothing but the executable's bundle is read.
  (cd / && "$TMP/exe") > "$TMP/got" 2> "$TMP/err" || {
    cat "$TMP/err" >&2
    echo "reference_gate: FAIL the reference executable of $w exits nonzero" >&2
    exit 1
  }
  cmp -s "$TMP/want" "$TMP/got" || {
    echo "reference_gate: FAIL the reference executable of $w does not print its oracle" >&2
    diff "$TMP/want" "$TMP/got" >&2 || true
    exit 1
  }
  "$HONKC" run --backend honki "--reference-rt=$RT" --stdlib stdlib "$w" > "$TMP/got" 2> /dev/null
  cmp -s "$TMP/want" "$TMP/got" || {
    echo "reference_gate: FAIL run --backend honki $w does not print its oracle" >&2
    exit 1
  }
  rm -f "$TMP/exe"
done
echo "reference_gate: ${#WITNESSES[@]} witness cases print their oracle as reference executables"

# The platform is a reference executable's host: standard input, files, the
# environment, processes, the clocks, arguments and the exit status. Each
# case of verify/reference prints its expected text and status as a
# reference executable and, a differential test of that backend, built by
# the C backend.
printf 'one\ntwo\nabcdefgh\nlast' > "$TMP/in.stdin_lines"
printf 'hello\n' > "$TMP/in.interactive"
: > "$TMP/in.files"
: > "$TMP/in.env_process"
# host_run <exe> <case> <args...>: its output and status, in a fresh directory.
host_run() {
  local exe="$1" name="$2"
  shift 2
  rm -rf "$TMP/cwd"
  mkdir "$TMP/cwd"
  (
    set +e
    cd "$TMP/cwd" || exit 1
    HONK_REFERENCE_CASE=set "$exe" "$@" < "$TMP/in.$name" > "$TMP/got" 2> "$TMP/err"
    echo "status $?" >> "$TMP/got"
  )
}
host_case() {
  local name="$1"
  shift
  "$HONKC" build --trust=unverified --backend honki "--reference-rt=$RT" --stdlib stdlib "verify/reference/$name.honk" -o "$TMP/exe.$name" 2> /dev/null
  "$HONKC" build --trust=unverified -O0 --stdlib stdlib "verify/reference/$name.honk" -o "$TMP/exe-c.$name" 2> /dev/null
  for exe in "$TMP/exe.$name" "$TMP/exe-c.$name"; do
    host_run "$exe" "$name" "$@"
    cmp -s "verify/reference/$name.out" "$TMP/got" || {
      echo "reference_gate: FAIL host case $name ($(basename "$exe")) does not print verify/reference/$name.out" >&2
      diff "verify/reference/$name.out" "$TMP/got" >&2 || true
      cat "$TMP/err" >&2
      exit 1
    }
  done
}
host_case stdin_lines
host_case files
host_case env_process alpha "beta gamma"
host_case interactive
# Output reaches the host as the run goes: `ready` is on standard output
# before the line the program then reads is written.
mkfifo "$TMP/fifo"
"$TMP/exe.interactive" < "$TMP/fifo" > "$TMP/stream" &
exec 9> "$TMP/fifo"
for _ in $(seq 100); do
  grep -q ready "$TMP/stream" && break
  sleep 0.1
done
grep -q ready "$TMP/stream" || {
  echo "reference_gate: FAIL a reference executable's output did not reach the host before it read its input" >&2
  exit 1
}
echo hello >&9
exec 9>&-
wait
[ "$(cat "$TMP/stream")" = "ready
got hello" ] || {
  echo "reference_gate: FAIL the interactive case's output" >&2
  exit 1
}
echo "reference_gate: 4 host cases print their expected text as reference executables and from the C backend; output is not held to the end"

# What honkc rejects is not built.
printf 'program main() -> i64 / {} { return "x"; }\n' > "$TMP/bad.honk"
if "$HONKC" build --trust=unverified --backend honki "--reference-rt=$RT" --stdlib stdlib "$TMP/bad.honk" -o "$TMP/exe" > /dev/null 2>&1 || [ -e "$TMP/exe" ]; then
  echo "reference_gate: FAIL a program honkc rejects was built" >&2
  exit 1
fi
# What honki rejects is not built, whatever honkc says of it.
printf 'program main() -> i64 / {} { return "x"; }\n' > "$TMP/bad2.honk"
if "$RT" pack "$TMP/bad2.honk" --stdlib stdlib -o "$TMP/exe" > /dev/null 2>&1 || [ -e "$TMP/exe" ]; then
  echo "reference_gate: FAIL the reference runtime packed a program honki rejects" >&2
  exit 1
fi
echo "reference_gate: rejected programs are refused"

# --trust=verified is hard (tools §7.1): no pass that lowers a program is
# proved against honki, so a verified build, run or test (build's default
# trust) lowers nothing: it fails, writes no file and prints nothing.
OK_CASE="$ROOT/${WITNESSES[0]}"
hard_refuses() {
  local label="$1"
  shift
  rm -rf "$TMP/hard"
  mkdir "$TMP/hard"
  local st=0
  (cd "$TMP/hard" && "$@" > "$TMP/hard.out" 2> /dev/null) || st=$?
  if [ "$st" = 0 ] || [ -n "$(ls -A "$TMP/hard")" ] || [ -s "$TMP/hard.out" ]; then
    echo "reference_gate: FAIL --trust=verified $label (status $st, wrote: $(ls -A "$TMP/hard" | tr '\n' ' '), printed $(wc -c < "$TMP/hard.out") bytes)" >&2
    exit 1
  fi
}
hard_refuses "built an executable by default" "$HONKC" build --stdlib "$ROOT/stdlib" "$OK_CASE" -o out
hard_refuses "built an executable" "$HONKC" build --trust=verified -O0 --stdlib "$ROOT/stdlib" "$OK_CASE" -o out
hard_refuses "wrote C99" "$HONKC" build --stdlib "$ROOT/stdlib" "$OK_CASE" -o out.c
hard_refuses "built with --backend x64" "$HONKC" build --backend x64 -O0 --stdlib "$ROOT/stdlib" "$OK_CASE" -o out
hard_refuses "ran a program" "$HONKC" run --trust=verified --stdlib "$ROOT/stdlib" "$OK_CASE"
hard_refuses "ran a program with --backend ir" "$HONKC" run --trust=verified --backend ir --stdlib "$ROOT/stdlib" "$OK_CASE"
hard_refuses "ran the suite" "$HONKC" test --trust=verified --root "$ROOT" --stdlib "$ROOT/stdlib"
hard_refuses "built a reference executable by default" "$HONKC" build --backend honki "--reference-rt=$RT" --stdlib "$ROOT/stdlib" "$OK_CASE" -o out
hard_refuses "ran a program on the reference runtime" "$HONKC" run --trust=verified --backend honki "--reference-rt=$RT" --stdlib "$ROOT/stdlib" "$OK_CASE"
rm -rf "$TMP/hard" "$TMP/hard.out"
echo "reference_gate: --trust=verified is hard: it builds, writes and runs nothing (9 command lines)"

# The host is asked through the capabilities alone: the names honki's own
# `os` text asks it by are no program's to write, and a program's extern
# under one of their C names is not honki's. outside <runtime> <case>: 0 if
# the run does not end normally and writes no file.
outside() {
  local rt="$1" name="$2"
  rm -rf "$TMP/cwd"
  mkdir "$TMP/cwd"
  if (cd "$TMP/cwd" && "$rt" run "$ROOT/verify/reference/$name.honk" --stdlib "$ROOT/stdlib" > /dev/null 2>&1 < /dev/null); then
    return 1
  fi
  [ -z "$(ls -A "$TMP/cwd")" ]
}
for name in outside_word outside_extern; do
  outside "$RT" "$name" || {
    echo "reference_gate: FAIL verify/reference/$name.honk reached the host outside the capabilities" >&2
    exit 1
  }
done
echo "reference_gate: a program reaches the host through the capabilities alone (2 cases)"

# The acceptance suite's ok cases as reference runs (verify/reference_suite.py),
# against `honki test` built from the same tree: no case honki passes may
# fail. REFERENCE_GATE_SUITE=0 skips it (about ten minutes of the gate).
if [ "${REFERENCE_GATE_SUITE:-1}" != "0" ]; then
  "$HONKC" build --admit --trust=unverified -O0 --stdlib stdlib honki/driver/main.honk -o "$TMP/honki" 2> /dev/null || {
    echo "reference_gate: FAIL honki's driver does not build" >&2
    exit 1
  }
  JOBS="$(nproc)"
  python3 -B honkc/land/par.py shards "$JOBS" "$TMP/honki" test --root "$ROOT" --failing --shard '{k}' --shards '{n}' > "$TMP/honki-test.txt" 2>&1 || true
  if [ "$(grep -c '^honki test: ' "$TMP/honki-test.txt")" != "$JOBS" ]; then
    echo "reference_gate: FAIL honki test: a shard gave no summary" >&2
    exit 1
  fi
  python3 -B verify/reference_suite.py --rt "$RT" --honki-failing "$TMP/honki-test.txt" --jobs "$JOBS" > "$TMP/suite.txt" || {
    cat "$TMP/suite.txt" >&2
    echo "reference_gate: FAIL a case honki test passes fails as a reference run" >&2
    exit 1
  }
  sed 's/^reference_suite: /reference_gate: suite: /' "$TMP/suite.txt" | grep '^reference_gate'
fi

# 3. The honki-mutation rule, in a copy of the tree.
WS="$TMP/ws"
mkdir "$WS"
cp -a honkc honki verify machine "$WS/"
ln -s "$ROOT/stdlib" "$WS/stdlib"

mutate() {
  python3 - "$WS/$1" "$2" "$3" <<'PY'
import sys
path, old, new = sys.argv[1:4]
s = open(path).read()
if s.count(old) != 1:
    sys.exit(f"reference_gate: mutation pattern occurs {s.count(old)} times in {path}: {old!r}")
open(path, "w").write(s.replace(old, new))
PY
}

# Controls, so that a failure below is the mutation's: in the copy, unmutated,
# the proof modules pass and the runtime gives a witness its oracle.
for proof in verify/proofs/l0_to_l1_front.honk verify/proofs/l1_to_l2_lower.honk; do
  "$HONKC" check --stdlib "$WS/stdlib" "$WS/$proof" > /dev/null 2>&1 || {
    echo "reference_gate: FAIL control: $proof does not pass in the unmutated copy" >&2
    exit 1
  }
done
"$HONKC" build --admit --trust=unverified -O0 --stdlib "$WS/stdlib" "$WS/honkc/reference/main.honk" -o "$TMP/rt-control" > /dev/null 2>&1
for w in tests/effects/defer_call_returns_during_return.honk tests/effects/abort_unwind_defer_cancels_return.honk; do
  oracle "$w" > "$TMP/want"
  "$TMP/rt-control" run "$w" --stdlib stdlib > "$TMP/got" 2> /dev/null
  cmp -s "$TMP/want" "$TMP/got" || {
    echo "reference_gate: FAIL control: the copy's unmutated runtime does not give $w its oracle" >&2
    exit 1
  }
done
rm -f "$TMP/rt-control"
echo "reference_gate: controls pass in the unmutated copy"

# A function the lemmas name: one of the proof modules must fail.
bound_must_fail() {
  local label="$1" file="$2" old="$3" new="$4"
  shift 4
  grep -qx "  $file" "$TMP/binding.txt" || {
    echo "reference_gate: FAIL [$label] $file is not in the proofs' import closure" >&2
    exit 1
  }
  cp "$WS/$file" "$TMP/bak"
  mutate "$file" "$old" "$new"
  local killer=""
  for proof in "$@"; do
    if ! "$HONKC" check --stdlib "$WS/stdlib" "$WS/$proof" > /dev/null 2>&1; then
      killer="$proof"
      break
    fi
  done
  cp "$TMP/bak" "$WS/$file"
  if [ -z "$killer" ]; then
    echo "reference_gate: FAIL honki-mutation [$label] SURVIVED: breaking $file failed no proof module" >&2
    exit 1
  fi
  echo "reference_gate: honki-mutation [$label] fails $killer"
}

# The interpreter: no proof module can see it (the binding block), and the
# reference executable must follow it.
interp_must_change() {
  local label="$1" file="$2" old="$3" new="$4" witness="$5"
  if grep -qx "  $file" "$TMP/binding.txt"; then
    echo "reference_gate: FAIL [$label] $file is in the proofs' import closure: give it a proof that must fail" >&2
    exit 1
  fi
  cp "$WS/$file" "$TMP/bak"
  mutate "$file" "$old" "$new"
  "$HONKC" build --admit --trust=unverified -O0 --stdlib "$WS/stdlib" "$WS/honkc/reference/main.honk" -o "$TMP/rt-mutant" > /dev/null 2>&1 || {
    echo "reference_gate: FAIL [$label] the mutated runtime does not build" >&2
    exit 1
  }
  cp "$TMP/bak" "$WS/$file"
  oracle "$witness" > "$TMP/want"
  "$TMP/rt-mutant" run "$witness" --stdlib stdlib > "$TMP/got" 2> /dev/null || true
  rm -f "$TMP/rt-mutant"
  if cmp -s "$TMP/want" "$TMP/got"; then
    echo "reference_gate: FAIL honki-mutation [$label] SURVIVED: breaking $file left the reference executable's output on $witness unchanged" >&2
    exit 1
  fi
  echo "reference_gate: honki-mutation [$label] changes the reference executable on $witness; no proof module imports $file"
}

bound_must_fail "hval::norm drops sign extension" honki/run/value.honk \
  "        return x | ~mask;" \
  "        return x;" \
  verify/proofs/l0_to_l1_front.honk verify/proofs/l1_to_l2_lower.honk

bound_must_fail "hval::fits off by one" honki/run/value.honk \
  "    return b <= max_of(t);" \
  "    return b < max_of(t);" \
  verify/proofs/l1_to_l2_lower.honk verify/proofs/l0_to_l1_front.honk

interp_must_change "hrun: a block's defers never run" honki/run/stmt.honk \
  "Defer d => { push_defer(st, d.stmt); continue; }" \
  "Defer d => { continue; }" \
  tests/effects/defer_call_returns_during_return.honk

interp_must_change "hrun: print writes to standard error" honki/run/effects.honk \
  "emit(st, 1, st.text[first..st.ttop]);" \
  "emit(st, 2, st.text[first..st.ttop]);" \
  tests/effects/abort_unwind_defer_cancels_return.honk

# The host path: a mutation of honki's host calls changes what a reference
# executable reads from the platform.
cp "$WS/honki/run/hostcall.honk" "$TMP/bak"
mutate honki/run/hostcall.honk "st.vs[base + 1], out[..], pos" "st.vs[base + 1], out[..0], pos"
"$HONKC" build --admit --trust=unverified -O0 --stdlib "$WS/stdlib" "$WS/honkc/reference/main.honk" -o "$TMP/rt-mutant" > /dev/null 2>&1 || {
  echo "reference_gate: FAIL [hostcall] the mutated runtime does not build" >&2
  exit 1
}
cp "$TMP/bak" "$WS/honki/run/hostcall.honk"
host_run "$TMP/rt-mutant" files run "$ROOT/verify/reference/files.honk" --stdlib "$ROOT/stdlib"
rm -f "$TMP/rt-mutant"
if cmp -s verify/reference/files.out "$TMP/got"; then
  echo "reference_gate: FAIL honki-mutation [hostcall: a file read gives no bytes] SURVIVED" >&2
  exit 1
fi
echo "reference_gate: honki-mutation [hostcall: a file read gives no bytes] changes the reference executable on verify/reference/files.honk"

# The confinement: letting any text spell honki's own names, or any file's
# extern ask the host, lets the cases above write their file.
confined_must_break() {
  local label="$1" file="$2" old="$3" new="$4" name="$5"
  cp "$WS/$file" "$TMP/bak"
  mutate "$file" "$old" "$new"
  "$HONKC" build --admit --trust=unverified -O0 --stdlib "$WS/stdlib" "$WS/honkc/reference/main.honk" -o "$TMP/rt-mutant" > /dev/null 2>&1 || {
    echo "reference_gate: FAIL [$label] the mutated runtime does not build" >&2
    exit 1
  }
  cp "$TMP/bak" "$WS/$file"
  if outside "$TMP/rt-mutant" "$name"; then
    echo "reference_gate: FAIL honki-mutation [$label] SURVIVED: verify/reference/$name.honk still cannot reach the host" >&2
    exit 1
  fi
  rm -f "$TMP/rt-mutant"
  echo "reference_gate: honki-mutation [$label] lets verify/reference/$name.honk reach the host"
}
confined_must_break "parser: every text may spell honki's own names" honki/syntax/parser.honk \
  "    return parse_text(a, src, start, false);" \
  "    return parse_text(a, src, start, true);" \
  outside_word
confined_must_break "checker: any file's extern asks the host" honki/check/collectfn.honk \
  "ext < X_HOST + N_HOST && !own_at(g, a, pos)" \
  "ext < X_HOST + N_HOST && false" \
  outside_extern

echo "reference_gate: passed (binding block, ${#WITNESSES[@]} witnesses, 4 host cases, confinement, refusals, 7 honki mutations)"
