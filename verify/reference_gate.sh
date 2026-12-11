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
"$HONKC" build --admit --stdlib stdlib honkc/reference/main.honk -o "$RT" 2> "$TMP/rt.err" || {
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
  "$HONKC" build --backend honki "--reference-rt=$RT" --stdlib stdlib "$w" -o "$TMP/exe" 2> "$TMP/err" || {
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

# What honki does not define stops the run and says so (never another answer).
cat > "$TMP/fs.honk" <<'EOF'
import os;
program main(args: const u8[:][:]) -> i64 / { Os, Foreign } {
    print("before");
    match Fs::read_file("x.txt") {
        Ok r => { print("read"); },
        Err e => { print("no file"); }
    }
    return 0;
}
EOF
"$HONKC" build --backend honki "--reference-rt=$RT" --stdlib stdlib "$TMP/fs.honk" -o "$TMP/exe" 2> /dev/null
status=0
(cd / && "$TMP/exe") > "$TMP/got" 2> "$TMP/err" || status=$?
if [ "$status" -ne 2 ] || ! grep -q 'not defined by honki yet' "$TMP/err" || [ "$(cat "$TMP/got")" != "before" ]; then
  echo "reference_gate: FAIL a program using Fs must print what came before, say honki does not define it, and exit 2 (got status $status)" >&2
  exit 1
fi
rm -f "$TMP/exe"
# What honkc rejects is not built.
printf 'program main() -> i64 / {} { return "x"; }\n' > "$TMP/bad.honk"
if "$HONKC" build --backend honki "--reference-rt=$RT" --stdlib stdlib "$TMP/bad.honk" -o "$TMP/exe" > /dev/null 2>&1 || [ -e "$TMP/exe" ]; then
  echo "reference_gate: FAIL a program honkc rejects was built" >&2
  exit 1
fi
# What honki rejects is not built, whatever honkc says of it.
printf 'program main() -> i64 / {} { return "x"; }\n' > "$TMP/bad2.honk"
if "$RT" pack "$TMP/bad2.honk" --stdlib stdlib -o "$TMP/exe" > /dev/null 2>&1 || [ -e "$TMP/exe" ]; then
  echo "reference_gate: FAIL the reference runtime packed a program honki rejects" >&2
  exit 1
fi
echo "reference_gate: undefined and rejected programs are refused"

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
"$HONKC" build --admit --stdlib "$WS/stdlib" "$WS/honkc/reference/main.honk" -o "$TMP/rt-control" > /dev/null 2>&1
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
  "$HONKC" build --admit --stdlib "$WS/stdlib" "$WS/honkc/reference/main.honk" -o "$TMP/rt-mutant" > /dev/null 2>&1 || {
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

interp_must_change "hrun: standard output goes to standard error" honki/run/state.honk \
  "st.trace.push(Wr { stream: stream, first: st.bytes.len, n: text.len });" \
  "st.trace.push(Wr { stream: 2, first: st.bytes.len, n: text.len });" \
  tests/effects/abort_unwind_defer_cancels_return.honk

echo "reference_gate: passed (binding block, ${#WITNESSES[@]} witnesses, refusals, 4 honki mutations)"
