#!/bin/bash
# Regenerates honkc/kernel/testdata/{pos,neg,tamper}.ndjson (README, tests)
# from KFix/*.lean with Lean v4.34.1 and lean4export (built under
# target/lean4export/src, README). Run from the repository root.
set -e
R=$PWD
L=$R/target/lean4export/src/.lake/build/bin/lean4export
export PATH=/srv/ci/elan/bin:$PATH ELAN_HOME=/srv/ci/elan
W=$R/target/kfix
mkdir -p $W
cp -r $R/honkc/kernel/testdata/lean/. $W/
cd $W
$R/build/cap.sh 8G timeout 1200 lake build </dev/null
$R/build/cap.sh 8G timeout 600 lake env lean --run Names.lean KFix.Pos </dev/null | sort > pos_names.txt
$R/build/cap.sh 8G timeout 600 lake env lean --run Names.lean KFix.Neg </dev/null | sort \
  | grep -v -x 'KFix.Neg.bad\|KFix.Neg.bad.match_[0-9]*\|KFix.Neg.term\|KFix.Neg.thm\|KFix.Neg.dfn' > neg_names.txt
$R/build/cap.sh 8G timeout 600 lake env $L KFix -- $(cat pos_names.txt) > pos.ndjson </dev/null
$R/build/cap.sh 8G timeout 600 lake env $L KFix -- $(cat neg_names.txt) > neg.ndjson </dev/null
$R/build/cap.sh 8G timeout 600 lake env $L KFix -- KFix.p_eta KFix.pand_l KFix.vec_len KFix.W.depth KFix.q_lift > tbase.ndjson </dev/null
python3 -I $R/honkc/kernel/testdata/lean/gen_neg.py tbase.ndjson tamper.ndjson
cp pos.ndjson neg.ndjson tamper.ndjson $R/honkc/kernel/testdata/
# The agreement case (testdata/agree/README.md).
mkdir -p $R/honkc/kernel/testdata/agree
$R/build/cap.sh 8G timeout 600 lake env $L KFix -- Honk.ob.values Honk.ob.wrong > $R/honkc/kernel/testdata/agree/ordinary_return_ok.ndjson </dev/null
$R/build/cap.sh 8G timeout 600 lake env lean KFix/Agree.lean </dev/null | grep -A3 "Lean rejects" > $R/honkc/kernel/testdata/agree/ordinary_return_ok.lean.txt || true
cd $W && $R/build/cap.sh 8G timeout 600 lake env lean KFix/Neg.lean </dev/null | grep -A3 "Lean rejects" > $R/honkc/kernel/testdata/lean/lean_rejects.txt || true
