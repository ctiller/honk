#!/usr/bin/env python3
"""Keep evidence failures from inventing an unhandled return during recovery."""
import argparse
from collections import Counter
from pathlib import Path
import subprocess
import tempfile

CASCADE = '''import exception;
fn risky() { exception::throw("oops"); }
program main() / {} {
    exception::try<u8[]>(risky) { e =>
        let text = f"{e}";
        assert text == "oops" by runtime_check();
    };
}
'''
CONTROL = '''import exception;
fn risky() { exception::throw("oops"); }
program main() / {} {
    exception::try<u8[]>(risky) { e =>
        let text = { f"{e}" } by runtime_check();
        assert text == "oops" by runtime_check();
    };
}
'''
UNCAUGHT = '''import exception;
fn risky() { exception::throw("oops"); }
program main() / {} { risky(); }
'''
RANGE_TEXT = ('unproven range check with no `by`: automation cannot show '
              '`f"{e}"` safe; prove it or write `by { runtime_check(); }` (proofs §4.1)')
RANGE_VALUE = ('unproven range check with no `by`: automation cannot show the code here '
               'safe; prove it or write `by { runtime_check(); }` around it (proofs §4.1)')
HANDLER = 'return from handler: no enclosing call of handler on this compile-time call path'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--honkc', required=True, type=Path)
    parser.add_argument('--stdlib', required=True, type=Path)
    args = parser.parse_args()
    compiler, stdlib = args.honkc.resolve(), args.stdlib.resolve()
    failures = 0
    for name, source in [('cascade-evidence', CASCADE), ('control-block', CONTROL),
                         ('uncaught', UNCAUGHT)]:
        for strict in [False, True]:
            expected = [(2, 14, HANDLER)] if name == 'uncaught' else []
            if name == 'cascade-evidence' and strict:
                expected = [(5, 20, RANGE_TEXT), (5, 23, RANGE_VALUE)]
            label = name + (' strict' if strict else ' ordinary')
            with tempfile.TemporaryDirectory(prefix='honk-error-recovery-') as directory:
                work = Path(directory)
                case = work / (name + '.honk')
                case.write_text(source)
                command = [str(compiler), 'check', '--stdlib', str(stdlib)]
                if strict:
                    command.append('--evidence-rule')
                command.append(str(case))
                wanted = Counter(f'{case}:{line}:{column}: error: {message}'
                                 for line, column, message in expected)
                try:
                    result = subprocess.run(command, cwd=work, input='', capture_output=True,
                                            text=True, timeout=600)
                    ok = (result.returncode == int(bool(expected)) and result.stdout == ''
                          and Counter(result.stderr.splitlines()) == wanted)
                    detail = f'exit {result.returncode}\n{result.stdout}{result.stderr}'
                except subprocess.TimeoutExpired:
                    ok, detail = False, 'check exceeded 600 seconds'
            failures += not ok
            print(('PASS ' if ok else 'FAIL ') + label, flush=True)
            if not ok:
                print(detail, flush=True)
    print(f'6 checks, {failures} failures')
    return int(failures != 0)


if __name__ == '__main__':
    raise SystemExit(main())
