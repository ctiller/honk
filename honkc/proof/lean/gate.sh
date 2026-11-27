#!/bin/sh
# The Lean export gate (README.md here): honki's trace leaves runs as they
# were (honki/tools/obtrace_check.sh), and every case cases.txt names goes
# through honkc, Lean and honki. Exits nonzero on a failed check or an unlisted or
# stale gap. Run it capped, from the repository root:
#   build/cap.sh 10G timeout 3600 honkc/proof/lean/gate.sh
python3 "$(dirname "$0")/certheader.py" --check || exit 1
"$(dirname "$0")/../../../honki/tools/obtrace_check.sh" "${HONKI:-build/honki}" || exit 1
exec python3 "$(dirname "$0")/xcheck.py" --honkc "${HONKC:-build/honkc}" --honki "${HONKI:-build/honki}" "$@"
