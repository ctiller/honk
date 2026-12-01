#!/usr/bin/env python3
"""Exercise actual x64 glue allocation with injected OS outcomes.

A valid plain reference uses a nonzero address (language3.8). Injected mmap0
must panic before guarding or returning. Nonzero allocation and MAP_FAILED
are populated controls. No real address-zero mapping is attempted.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

HOOKS = r"""
#define _GNU_SOURCE 1
#include <sys/mman.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int probe_mode;
static int maps;
static int guards;
static uintptr_t probe_base;

static void *injected_mmap(void *hint, size_t size, int prot, int flags,
                           int fd, off_t offset) {
    maps++;
    if (hint != NULL || size != 12288 || prot != (PROT_READ | PROT_WRITE) ||
        flags != (MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE) ||
        fd != -1 || offset != 0) exit(91);
    if (probe_mode == 2) return MAP_FAILED;
    return (void *)probe_base;
}

static int injected_mprotect(void *address, size_t size, int prot) {
    guards++;
    if ((uintptr_t)address != probe_base + 8192 || size != 4096 ||
        prot != PROT_NONE || maps != 1) exit(92);
    return 0;
}

static void injected_panic(const char *message) {
    printf("PANIC %s maps=%d guards=%d\n", message, maps, guards);
    exit(70);
}

"""
MAIN = r"""

int main(int argc, char **argv) {
    if (argc != 2) return 93;
    if (strcmp(argv[1], "zero") == 0) {
        probe_mode = 0;
        probe_base = 0;
    } else if (strcmp(argv[1], "nonzero") == 0) {
        probe_mode = 1;
        probe_base = 0x100000;
    } else if (strcmp(argv[1], "failed") == 0) {
        probe_mode = 2;
        probe_base = 0;
    } else {
        return 94;
    }
    void *result = gs_ir_dstack(12288, 12288, 4096);
    if ((uintptr_t)result != probe_base || maps != 1 || guards != 1) return 95;
    printf("RETURN %lu maps=%d guards=%d\n", (unsigned long)(uintptr_t)result,
           maps, guards);
    return 0;
}
"""


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--honkc', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--cc', default='cc')
    args = ap.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=False)
    compiler = args.honkc.resolve()
    root = Path(__file__).resolve().parents[4]
    emitter = root / 'honkc/driver/testdata/dstack_alloc/emit.honk'
    production = root / 'honkc/driver/stage_x64.honk'
    env = {k: v for k, v in os.environ.items()
           if not k.startswith('HONKC_') and k != 'HONK_STDLIB'}
    inputs = dict(compiler=str(compiler), compiler_sha256=digest(compiler),
                  emitter_sha256=digest(emitter), production_sha256=digest(production),
                  runner_sha256=digest(Path(__file__)))
    (args.out / 'inputs.json').write_text(json.dumps(inputs, indent=2) + '\n')
    rows = []

    def run(label, command):
        (args.out / (label + '.command.json')).write_text(json.dumps(list(map(str, command)), indent=2) + '\n')
        result = subprocess.run(list(map(str, command)), cwd=root, env=env,
                                capture_output=True, timeout=900)  # a hang guard: emit compiles honkc itself
        (args.out / (label + '.stdout.log')).write_bytes(result.stdout)
        (args.out / (label + '.stderr.log')).write_bytes(result.stderr)
        return result

    emitted = run('emit', [compiler, 'run', emitter])
    assert emitted.returncode == 0, 'actual glue emission failed'
    (args.out / 'glue.c').write_bytes(emitted.stdout)
    # The allocation helper and what it calls: the guard gap, the mapping.
    text = emitted.stdout.decode()
    helper = ''
    for pattern in [r'^static int64_t gs_ir_gap;$',
                    r'^static void \*gs_ir_map\([^\n]+\n.*?^}',
                    r'^void \*gs_ir_dstack\([^\n]+\n.*?^}']:
        matches = re.findall(pattern, text, re.M | re.S)
        assert len(matches) == 1, 'expected one actual emitted ' + pattern
        helper += matches[0] + '\n'
    (args.out / 'emitted-helper.c').write_text(helper)
    # One generated temporary translation unit. No repository C/include shards.
    unit = HOOKS + '\n#define mmap injected_mmap\n#define mprotect injected_mprotect\n#define gs_panic injected_panic\n' + helper + '\n#undef mmap\n#undef mprotect\n#undef gs_panic\n' + MAIN
    translation = args.out / 'fault-probe.c'
    translation.write_text(unit)
    try:
        for opt in ['O0', 'O2']:
            binary = args.out / ('probe-' + opt)
            built = run('cc-' + opt, [args.cc, '-std=c99', '-pedantic', '-Wall',
                         '-Wextra', '-Werror', '-' + opt, translation, '-o', binary])
            assert built.returncode == 0, 'strict C build failed: ' + opt
            for case, status, output in [
                ('nonzero', 0, b'RETURN 1048576 maps=1 guards=1\n'),
                ('failed', 70, b'PANIC out of memory for the data stacks maps=1 guards=0\n'),
                ('zero', 70, b'PANIC out of memory for the data stacks maps=1 guards=0\n'),
            ]:
                result = run(opt + '-' + case, [binary, case])
                row = dict(optimization=opt, case=case, status=result.returncode,
                           stdout=result.stdout.decode(), expected_status=status,
                           expected_stdout=output.decode(),
                           ok=result.returncode == status and result.stdout == output and result.stderr == b'')
                rows.append(row)
                (args.out / 'rows.json').write_text(json.dumps(rows, indent=2) + '\n')
                assert row['ok'], opt + '-' + case + ' allocation contract failed'
                print('PASS', opt, case, flush=True)
        result = dict(status='PASS', checks=len(rows), rows=rows, inputs=inputs,
                      emitted_sha256=digest(args.out / 'glue.c'),
                      helper_sha256=digest(args.out / 'emitted-helper.c'),
                      translation_sha256=digest(translation))
        (args.out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
        print('PASS 6 dstack allocation controls', flush=True)
    except AssertionError as error:
        (args.out / 'result.json').write_text(json.dumps(dict(status='FAIL', error=str(error), rows=rows, inputs=inputs), indent=2) + '\n')
        raise


if __name__ == '__main__':
    main()
