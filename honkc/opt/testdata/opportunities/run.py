#!/usr/bin/env python3
"""Compile-only optimization-query regression tests; no source-tree writes."""
import argparse, hashlib, json, os, subprocess, tempfile
from pathlib import Path
p = argparse.ArgumentParser()
p.add_argument('--compiler', '--honkc', dest='compiler', type=Path, required=True)
p.add_argument('--root', '--repo-root', dest='root', type=Path)
p.add_argument('--out', type=Path)
p.add_argument('--timeout', type=float, default=180)
a = p.parse_args()
a.compiler = a.compiler.resolve()
if a.timeout <= 0: p.error('--timeout must be positive')
if a.root is None:
    a.root = next((q for q in Path(__file__).resolve().parents
                   if (q / 'honkc/core/core.honk').is_file()), None)
    if a.root is None and (Path.cwd() / 'honkc/core/core.honk').is_file():
        a.root = Path.cwd()
    if a.root is None: p.error('cannot infer repository; pass --repo-root')
a.root = a.root.resolve()
if not (a.root / 'honkc/core/core.honk').is_file(): p.error('invalid --repo-root')
if not a.compiler.is_file(): p.error('compiler does not exist')
if a.out is None:
    a.out = Path(tempfile.mkdtemp(prefix='honk-opt-query-'))
else:
    a.out = a.out.resolve()
    a.out.mkdir(exist_ok=False, parents=True)
print('results:', a.out, flush=True)
here = Path(__file__).resolve().parent
rows = []
env = {k: v for k, v in os.environ.items() if not k.startswith('HONKC_')}
env['HONK_STDLIB'] = str(a.root / 'stdlib')
# Root file identity must survive JSON escaping, not just be valid JSON syntax.
escaped = a.out / 'quoted"back\\slash.honk'
escaped.write_bytes((here / 'fixtures/standalone.honk').read_bytes())
# CLI preflight opens literal input; loader intentionally normalizes backslash.
# Supply identical normalized target and assert that documented source identity.
normalized_escaped = Path(str(escaped).replace('\\', '/'))
normalized_escaped.parent.mkdir(parents=True, exist_ok=True)
normalized_escaped.write_bytes(escaped.read_bytes())
cases = {n: here / 'fixtures' / (n + '.honk') for n in
         ['standalone', 'loop', 'globals_deferred', 'invalid', 'no_rows',
          'effect_unsupported', 'truncation']}
cases['escaped_path'] = escaped
expectations = json.loads((here / 'expectations.json').read_text())
assert set(cases) == set(expectations['cases']), 'expectation cases drifted'


def inspect(name, source, result):
    errors = []
    def need(value, message):
        if not value: errors.append(message)
    if name == 'invalid':
        need(result.returncode == 1, 'invalid source must report frontend error, not crash/signal')
        return errors
    need(result.returncode == 0, 'query failed')
    try:
        records = [json.loads(line) for line in result.stdout.splitlines()]
        opportunities = [r for r in records if r.get('kind') == 'opportunity']
        summaries = [r for r in records if r.get('kind') == 'summary']
        need(len(records) == len(opportunities) + len(summaries), 'unexpected output record')
        need(len(summaries) == 1, 'missing/duplicate summary')
        if len(summaries) != 1: return errors
        summary = summaries[0]
        need(summary['opportunities'] == len(opportunities), 'summary count mismatch')
        need(summary['execution'] == 'none', 'execution scope missing')
        need(summary['full_compilation_validated'] is False, 'full-validation caveat missing')
        need(summary['global_initializers'] == 'not_evaluated', 'global deferral missing')
        need(summary['embed_resolution'] == 'deferred', 'embed deferral missing')
        need(summary['claims_evaluation'] == 'deferred', 'claim deferral missing')
        need(summary['stage'] == 'post_static_front_opt_bce_pre_evaluation', 'wrong analysis stage')
        ids = [tuple(r['id']) for r in opportunities]
        need(len(set(ids)) == len(ids), 'duplicate exact opportunity identity')
        for r in opportunities:
            need(r['id'] == [r['program']['sid'], r['region']['match'], r['region']['arm']], 'ID does not bind exact spec/region')
            need(r['identity_scope'] == 'this_frozen_query_only', 'ID scope missing')
            need(r['analysis_complete'] is False, 'unsupported requirements called complete')
            need(r['benefit'] == {'kind': 'unmeasured', 'measured_samples': 0}, 'fabricated measured benefit')
            need(r['ranking_basis'] == 'static_unprofiled_unsorted' and r['hotness'] == 'unknown', 'ranking caveat missing')
            need(all(o['status'] != 'refuted' for o in r['obligations']), 'conservative rejection called refutation')
            need(any(o['kind'] == 'source_lifetime_and_exact_binding' and o['status'] == 'unsupported_analysis' for o in r['obligations']), 'unmet source lifetime omitted')
        if name == 'no_rows':
            need(not opportunities and summary['truncated'] is False, 'empty program has opportunities or truncation')
        elif name == 'truncation':
            need(len(opportunities) == 256 and summary['limit'] == 256 and summary['truncated'] is True, '260 copied arms did not exercise exact256 output cap')
        else:
            need(bool(opportunities) and summary['truncated'] is False, 'missing positive opportunities/unexpected truncation')
            need(any(r['static_evidence']['source_field_reads'] >= 2 for r in opportunities), 'no repeated source field use')
        if name in ['standalone', 'escaped_path']:
            need(any(r['static_evidence']['loop_nesting'] == 0 for r in opportunities), 'standalone case lost')
        if name == 'loop':
            need(any(r['static_evidence']['loop_nesting'] > 0 for r in opportunities), 'loop evidence absent')
        if name == 'effect_unsupported':
            need(any(any(o['kind'] == 'scalar_arm_effect_audit' and o['status'] == 'unsupported_analysis' for o in r['obligations']) for r in opportunities), 'effectful arm incorrectly passed scalar whitelist')
        if name == 'escaped_path':
            need(any(r['source']['path'] == str(normalized_escaped) for r in opportunities), 'quoted path did not escape or normalized backslash path identity wrong')
    except (ValueError, KeyError, TypeError) as error:
        errors.append(f'JSON/schema failure: {error}')
    return errors


def save():
    (a.out / 'results.json').write_text(json.dumps(dict(package_version=1,
        compiler=str(a.compiler), compiler_sha256=hashlib.sha256(a.compiler.read_bytes()).hexdigest(),
        repo_root=str(a.root), timeout=a.timeout, rows=rows), indent=2) + '\n')


def decoded(value):
    return value.decode('utf-8', 'replace') if isinstance(value, bytes) else (value or '')


for name, source in cases.items():
    repeats = []
    for repeat in range(2):
        command = [str(a.compiler), 'opt-obligations', '--json', str(source)]
        timed_out = False
        try:
            result = subprocess.run(command, cwd=a.root, env=env, capture_output=True,
                                    text=True, timeout=a.timeout)
            errors = inspect(name, source, result)
            status, stdout, stderr = result.returncode, result.stdout, result.stderr
        except subprocess.TimeoutExpired as error:
            timed_out = True
            status, stdout, stderr = None, decoded(error.stdout), decoded(error.stderr)
            errors = ['query timeout']
        except OSError as error:
            status, stdout, stderr = None, '', str(error)
            errors = ['cannot execute compiler']
        row = dict(name=name, repeat=repeat, command=command, status=status,
                   stdout=stdout, stderr=stderr, timed_out=timed_out, errors=errors, ok=not errors,
                   source_sha256=hashlib.sha256(source.read_bytes()).hexdigest())
        rows.append(row); repeats.append(row)
        save()
        print(name, repeat, 'PASS' if row['ok'] else 'FAIL', errors, flush=True)
    same = all(r['ok'] for r in repeats) and repeats[0]['stdout'] == repeats[1]['stdout'] and repeats[0]['status'] == repeats[1]['status']
    rows.append(dict(name=name, deterministic=same, ok=same))
    save()
raise SystemExit(any(not r['ok'] for r in rows))
