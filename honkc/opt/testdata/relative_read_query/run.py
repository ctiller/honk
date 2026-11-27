#!/usr/bin/env python3
"""Read-only proof requests exclude assignment places and retain store requests."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--compiler', type=Path, required=True)
ap.add_argument('--baseline', type=Path, required=True)
ap.add_argument('--out', type=Path, required=True)
a = ap.parse_args()
a.compiler = a.compiler.resolve()
a.baseline = a.baseline.resolve()
a.out.mkdir(parents=True, exist_ok=False)
a.out = a.out.resolve()
here = Path(__file__).resolve().parent
root = here.parents[3]
env = {k: v for k, v in os.environ.items()
       if not k.startswith('HONKC_') and k != 'HONK_STDLIB'}
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
rows = []


def invoke(name, label, compiler, args, source):
    cmd = [str(compiler), *args, str(source)]
    stem = a.out / (name + '-' + label)
    stem.with_suffix('.command.json').write_text(json.dumps(cmd) + '\n')
    q = subprocess.run(cmd, cwd=root, env=env, capture_output=True,
                       text=True, timeout=60)
    stem.with_suffix('.stdout').write_text(q.stdout)
    stem.with_suffix('.stderr').write_text(q.stderr)
    assert q.returncode == 0, (name, label, q.returncode, q.stderr)
    assert 'MUST_NOT_EXECUTE' not in q.stdout
    return q.stdout


def query(name, label, compiler, source):
    output = invoke(name, label, compiler, ['opt-obligations', '--json'], source)
    data = [json.loads(line) for line in output.splitlines()]
    summaries = [x for x in data if x.get('kind') == 'summary']
    assert len(summaries) == 1
    summary = summaries[0]
    assert summary['execution'] == 'none' and not summary['truncated']
    assert summary['candidate_counts_complete'] is True
    found = [x for x in data if x.get('kind') == 'opportunity']
    reads = [x for x in found if x['transform'] == 'relative_null_guard']
    others = [x for x in found if x['transform'] != 'relative_null_guard']
    assert summary['relative_null_opportunities'] == len(reads)
    assert summary['opportunities'] == len(found)
    return output, reads, others


for name, store_count in [('store_only', 2), ('read_and_store', 2),
                          ('indexed_read', 1)]:
    source = here / 'fixtures' / (name + '.honk')
    lines = source.read_text().splitlines()
    expected_reads = [n for n, line in enumerate(lines, 1) if '// READ' in line]
    store_lines = [n for n, line in enumerate(lines, 1) if '// STORE_ONLY' in line]
    for label, compiler in [('candidate', a.compiler), ('baseline', a.baseline)]:
        invoke(name, label + '-check', compiler, ['check'], source)
    _, _, old_other = query(name, 'baseline', a.baseline, source)
    outputs = []
    for repeat in range(2):
        output, reads, others = query(name, str(repeat), a.compiler, source)
        actual = sorted(x['source']['line'] for x in reads)
        assert actual == expected_reads, (name, 'read-proof lines', actual,
                                          expected_reads, store_lines)
        assert others == old_other, (name, 'store or payload query changed')
        assert sum(x['transform'] == 'relative_store_encode_null_mask'
                   for x in others) == store_count
        outputs.append(output)
    assert outputs[0] == outputs[1], (name, 'nondeterministic query')
    rows.append(dict(case=name,source_sha256=sha(source),read_lines=expected_reads,
                     store_query_rows=store_count))
    print('PASS', name, flush=True)
(a.out / 'result.json').write_text(json.dumps(dict(
    status='PASS', cases=rows, queries=9, compiler_sha256=sha(a.compiler),
    baseline_sha256=sha(a.baseline)), indent=2) + '\n')
