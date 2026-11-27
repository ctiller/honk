#!/usr/bin/env python3
"""Run checked conditional-reduction IR and native controls; retain every failure.

The interpreter observes handler memory after a trap. Native objects are emitted
from the same live pre/post IR with both Ra and Spill; a C signal harness checks
the actual trap-site table and reads the marker through an emitted IR getter.
No facts or proof claims are imported from this runner.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--honkc', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--expect', choices=['baseline', 'candidate'], required=True)
    a = ap.parse_args()
    root = Path(__file__).resolve().parents[4]
    compiler = a.honkc.resolve()
    out = a.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    env = {k: v for k, v in os.environ.items()
           if not k.startswith('HONKC_') and k != 'HONK_STDLIB'}
    steps = []
    dump = lambda p, x: p.write_text(json.dumps(x, indent=2) + '\n')

    def run(name, command):
        command = list(map(str, command))
        dump(out / (name + '.command.json'), command)
        result = subprocess.run(command, cwd=root, env=env,
                                capture_output=True, text=True, timeout=180)
        (out / (name + '.stdout.log')).write_text(result.stdout)
        (out / (name + '.stderr.log')).write_text(result.stderr)
        steps.append(dict(name=name, status=result.returncode))
        dump(out / 'steps.json', steps)
        assert result.returncode == 0, name + ' failed; outputs retained'
        return result.stdout

    fixture = Path(__file__).with_name('stored_handler.clif')
    helper = root / 'honkc/be/opt/conditional_reduction_test.honk'
    dump(out / 'inputs.json', dict(compiler=str(compiler), compiler_sha256=digest(compiler),
         runner_sha256=digest(__file__), helper_sha256=digest(helper),
         fixture_sha256=digest(fixture), expected=a.expect))
    native_count = 0
    interpreter_count = 0
    forgery_count = 0
    negative_count = 0
    records = []
    for facts in ['none', 'facts']:
        prefix = out / facts
        log = run(facts + '-component', [compiler, 'run', helper, '--',
                  fixture, prefix, a.expect, facts])
        outcomes = re.findall(r'^OUTCOME row=(\d+) code=(\d+) value=(-?\d+) marker=(\d+) vector_visits=(\d+)$', log, re.M)
        assert len(outcomes) == 16, ('outcomes', facts, outcomes)
        assert [int(x[0]) for x in outcomes] == list(range(8)) * 2
        interpreter_count += 16
        plans = re.findall(r'^PLAN facts=(true|false) vectorized=(\d+) invalid=(\d+) valid=(\d+) witness=(\d+)$', log, re.M)
        expected = '1' if a.expect == 'candidate' else '0'
        assert plans == [('true' if facts == 'facts' else 'false', expected, '0', '0', '8' if expected == '1' else '0')]
        first, after = outcomes[:8], outcomes[8:]
        assert [x[1:4] for x in first] == [x[1:4] for x in after], (facts, 'semantic difference')
        assert all(int(x[4]) == 0 for x in first)
        assert [int(x[4]) for x in after] == ([4, 2, 0, 0, 0, 0, 0, 0] if expected == '1' else [0] * 8)
        forgeries = re.findall(r'^FORGERY mode=(\d+) facts=(true|false) applied=true valid=0 rejected=(\d+) edge_rejected=true$', log, re.M)
        negatives = re.findall(r'^NEGATIVE mode=(\d+) facts=(true|false) applied=true declined=true$', log, re.M)
        assert [int(x[0]) for x in forgeries] == (list(range(12)) if expected == '1' else [])
        assert all(int(x[2]) > 0 for x in forgeries)
        assert [int(x[0]) for x in negatives] == (list(range(5)) if expected == '1' else [])
        forgery_count += len(forgeries)
        negative_count += len(negatives)
        assert f'16 interpreter outcomes, {12 if expected == "1" else 0} checker forgeries, {5 if expected == "1" else 0} eligibility negatives, 0 failed' in log
        for phase in ['before', 'after']:
            ir = Path(str(prefix) + '.' + phase + '.clif')
            text = ir.read_text()
            # An actual emitted vector region, not just a nonempty witness.
            assert ('load.i32x4' in text) == (expected == '1' and phase == 'after'), (facts, phase)
            for alloc in ['ra', 'spill']:
                stem = f'{facts}.{phase}-{alloc}'
                obj = out / (stem + '.o')
                traps = out / (stem + '.traps')
                table = []
                for line in traps.read_text().splitlines():
                    name, offset, code = line.split()
                    assert name in ['sum', 'marker_address'] and int(offset) >= 0 and 0 < int(code) <= 255
                    table.append('{%s_code + %d, %d}' % (name, int(offset), int(code)))
                assert table, stem + ' has no actual trap sites'
                harness = HARNESS.replace('TRAP_TABLE', ',\n'.join(table))
                cp = out / (stem + '.c')
                cp.write_text(harness)
                asm = run(stem + '-objdump', ['objdump', '-dr', '-Mintel', obj])
                assert '<cr_sum>:' in asm
                for opt in ['O0', 'O2']:
                    exe = out / (stem + '-' + opt)
                    run(stem + '-' + opt + '-cc', ['cc', '-std=c99', '-pedantic', '-Wall', '-Wextra', '-Werror',
                        '-' + opt, cp, obj, '-o', exe])
                    observed = run(stem + '-' + opt, [exe])
                    assert '8 native outcomes, 0 failed' in observed
                    rows = re.findall(r'^NATIVE row=(\d+) code=(\d+) value=(\d+) marker=(\d+)$', observed, re.M)
                    assert [int(x[0]) for x in rows] == list(range(8))
                    native_count += 8
                records.append(dict(facts=facts, phase=phase, allocator=alloc,
                    ir_sha256=digest(ir), object_sha256=digest(obj), trap_table_sha256=digest(traps),
                    harness_sha256=digest(cp)))
    assert interpreter_count == 32 and native_count == 128
    assert forgery_count == (24 if a.expect == 'candidate' else 0)
    assert negative_count == (10 if a.expect == 'candidate' else 0)
    result = dict(status='PASS', expected=a.expect, interpreter_outcomes=interpreter_count,
                  native_outcomes=native_count, checker_forgeries=forgery_count,
                  eligibility_negatives=negative_count, records=records)
    dump(out / 'result.json', result)
    print(json.dumps(result), flush=True)


HARNESS = r'''#define _GNU_SOURCE
#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
#include <signal.h>
#include <setjmp.h>
#include <ucontext.h>
extern uint64_t cr_sum(uint64_t, uint64_t, uint64_t);
extern uint64_t cr_marker_address(void);
extern const unsigned char sum_code[] __asm__("cr_sum");
extern const unsigned char marker_address_code[] __asm__("cr_marker_address");
struct Trap { const unsigned char *pc; int code; };
static const struct Trap traps[] = {TRAP_TABLE};
static sigjmp_buf landing;
static volatile sig_atomic_t trap_code;
static void caught(int signal_number, siginfo_t *info, void *context) {
    (void)signal_number;
    (void)info;
    const ucontext_t *uc = context;
    uintptr_t pc = (uintptr_t)uc->uc_mcontext.gregs[REG_RIP];
    trap_code = 999;
    for (unsigned i = 0; i < sizeof(traps) / sizeof(traps[0]); ++i) {
        if ((uintptr_t)traps[i].pc == pc) trap_code = traps[i].code;
    }
    siglongjmp(landing, 1);
}
struct Row { uint64_t n, p, initial, value, marker; int code; };
static const struct Row rows[] = {
    {16, 3, 0, 704711416, 0, 0},
    {9, 0, 0, 1070406884, 0, 0},
    {3, 0, 0, (uint64_t)INT64_C(-626627309), 0, 0},
    {16, UINT64_C(4294967296), 5, UINT64_C(9294646013), 0, 0},
    {16, 0, UINT64_C(4611686018427387904), UINT64_C(4611686019132099320), 0, 0},
    {16, 1, UINT64_C(9223372036854775802), 0, 93, 253},
    {16, 0, UINT64_C(9223372036854775808), 0, 93, 253},
    {0, 0, UINT64_C(9223372036854775807), UINT64_C(9223372036854775807), 0, 0}
};
int main(void) {
    struct sigaction sa = {0};
    sa.sa_sigaction = caught;
    sa.sa_flags = SA_SIGINFO;
    sigemptyset(&sa.sa_mask);
    if (sigaction(SIGILL, &sa, NULL) != 0) return 2;
    volatile uint64_t *marker = (volatile uint64_t *)(uintptr_t)cr_marker_address();
    volatile unsigned failed = 0;
    for (volatile unsigned i = 0; i < sizeof(rows) / sizeof(rows[0]); ++i) {
        const struct Row *row = &rows[i];
        volatile uint64_t value = 0;
        *marker = 0;
        trap_code = 0;
        if (sigsetjmp(landing, 1) == 0) value = cr_sum(row->n, row->p, row->initial);
        printf("NATIVE row=%u code=%d value=%" PRIu64 " marker=%" PRIu64 "\n", i, trap_code, value, *marker);
        if (trap_code != row->code || (!trap_code && value != row->value) || *marker != row->marker) ++failed;
    }
    printf("8 native outcomes, %u failed\n", failed);
    return failed ? 1 : 0;
}
'''

if __name__ == '__main__':
    main()
