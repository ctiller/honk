#!/bin/sh
# The Lean export gate (README.md here): every case cases.txt names, through
# honkc, Lean and honki. Exits nonzero on a failed check or an unlisted or
# stale gap. Run it capped, from the repository root:
#   build/cap.sh 10G timeout 3600 honkc/proof/lean/gate.sh
exec python3 "$(dirname "$0")/xcheck.py" --honkc "${HONKC:-build/honkc}" --honki "${HONKI:-build/honki}" "$@"
