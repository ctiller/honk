#!/bin/bash
# Checks HonkCert.lean and the certificate examples (README.md here).
#
# Each file in cases/ and reject/ is checked twice:
#   inline:   the export's set_option lines, HonkCert.lean pasted, the file
#             (what honkc writes: one self-contained file, bare `lean x.lean`);
#   imported: `import HonkCert` against HonkCert.olean (a dev convenience).
# Each file in fail/ must be rejected (a wrong certificate in a theorem).
# HonkCert.sound, HonkCert.tied and every theorem in cases/ may depend only
# on propext, Classical.choice and Quot.sound.
#
# Env: LEAN (default /srv/ci/elan/bin/lean), CAP (default the host's cap.sh
# with 6G and a 600 s timeout), OUT (default <repo>/build/certtest).
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../../.." && pwd)
LEAN=${LEAN:-/srv/ci/elan/bin/lean}
CAP=${CAP:-$ROOT/build/cap.sh 6G timeout 600}
OUT=${OUT:-$ROOT/build/certtest}
LIB=$("$LEAN" --print-libdir)
mkdir -p "$OUT/olean" "$OUT/inline" "$OUT/imported" "$OUT/fail"
fails=0

# run <label> <file> [env...]: checks a file, prints its time; returns lean's status.
run() {
  local label=$1 file=$2; shift 2
  local log="${file%.lean}.log"
  $CAP env "$@" /usr/bin/time -f "%e %U" -o "$log.time" "$LEAN" "$file" < /dev/null > "$log" 2>&1
  local rc=$?
  printf '%-34s %-9s %5ss wall %5ss user  rc=%d\n' "$(basename "$file" .lean)" "$label" \
    "$(tail -1 "$log.time" | cut -d' ' -f1)" "$(tail -1 "$log.time" | cut -d' ' -f2)" $rc
  return $rc
}

HDR='set_option linter.unusedVariables false
set_option linter.unusedSimpArgs false
set_option maxRecDepth 8192
'

# The checker alone: inline cost per file, and the olean.
{ printf '%s\n' "$HDR"; cat "$HERE/../HonkCert.lean"; echo '#print axioms HonkCert.sound'; echo '#print axioms HonkCert.tied'; } > "$OUT/inline/HonkCert_only.lean"
run inline "$OUT/inline/HonkCert_only.lean" || fails=$((fails + 1))
if [ "$(grep -c "depends on axioms: \[propext, Classical.choice, Quot.sound\]" "$OUT/inline/HonkCert_only.log")" != 2 ]; then
  echo "FAIL: HonkCert.sound, HonkCert.tied axioms:"; cat "$OUT/inline/HonkCert_only.log"; fails=$((fails + 1))
fi
echo "" > "$OUT/inline/empty.lean"
run baseline "$OUT/inline/empty.lean"
(cd "$HERE/.." && $CAP "$LEAN" -o "$OUT/olean/HonkCert.olean" HonkCert.lean < /dev/null) || { echo "FAIL: HonkCert.olean"; exit 1; }

for f in "$HERE"/cases/*.lean "$HERE"/reject/*.lean; do
  kind=$(basename "$(dirname "$f")")
  n=$kind-$(basename "$f" .lean)
  axioms=""
  if [ "$kind" = cases ]; then
    axioms=$(sed -n 's/^theorem \([A-Za-z0-9_]*\) .*/#print axioms \1/p' "$f")
  fi
  { printf '%s\n' "$HDR"; cat "$HERE/../HonkCert.lean"; echo; cat "$f"; echo "$axioms"; } > "$OUT/inline/$n.lean"
  { echo "import HonkCert"; cat "$f"; echo "$axioms"; } > "$OUT/imported/$n.lean"
  run inline "$OUT/inline/$n.lean" || { fails=$((fails + 1)); head -20 "$OUT/inline/$n.log"; }
  run imported "$OUT/imported/$n.lean" "LEAN_PATH=$OUT/olean:$LIB" || { fails=$((fails + 1)); head -20 "$OUT/imported/$n.log"; }
  if [ -n "$axioms" ] && grep "depends on axioms" "$OUT/imported/$n.log" | grep -qv "depends on axioms: \[propext, Classical.choice, Quot.sound\]"; then
    echo "FAIL: $n axioms"; grep "axioms" "$OUT/imported/$n.log"; fails=$((fails + 1))
  fi
done

for f in "$HERE"/fail/*.lean; do
  n=$(basename "$f" .lean)
  { echo "import HonkCert"; cat "$f"; } > "$OUT/fail/$n.lean"
  if run must-fail "$OUT/fail/$n.lean" "LEAN_PATH=$OUT/olean:$LIB"; then
    echo "FAIL: $n was accepted"; fails=$((fails + 1))
  elif ! grep -q "decide" "$OUT/fail/$n.log"; then
    echo "FAIL: $n failed for another reason:"; head -20 "$OUT/fail/$n.log"; fails=$((fails + 1))
  fi
done

echo "failures: $fails"
[ "$fails" -eq 0 ]
