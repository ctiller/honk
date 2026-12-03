#!/usr/bin/env python3
"""Check that `honki test` skips out-of-scope cases and rejects unjudged baseline entries."""

import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

SPEC = 'spec: ["docs/design/language/02-lexical-structure.md#2.1"]'


def run_suite(binary: Path, root: Path, *flags: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(binary), "test", "--root", str(root), *flags],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("honki", type=Path)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args()
    binary = args.honki.resolve(strict=True)
    repo = args.root.resolve(strict=True)

    with tempfile.TemporaryDirectory(prefix="honk-suite-baseline-") as directory:
        root = Path(directory).resolve()
        (root / "tests/cases").mkdir(parents=True)
        (root / "tests/tools").mkdir(parents=True)
        (root / "tests/baseline").mkdir()
        shutil.copytree(repo / "stdlib", root / "stdlib")
        doc = Path("docs/design/language/02-lexical-structure.md")
        (root / doc).parent.mkdir(parents=True)
        shutil.copyfile(repo / doc, root / doc)

        # Judged cases:
        # 1) Plain ok case
        (root / "tests/cases/ok.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "ok\\n"\n---\n'
            'import os;\nprogram main(args: const u8[:][:]) / { Stdio, Foreign } { print("ok"); }\n',
            encoding="utf-8",
        )
        # 2) Self-exported extern fn ok case (in-scope: binds the program's own export fn)
        (root / "tests/cases/self_export.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "7\\n"\n---\n'
            'import os;\n'
            'export fn seven() -> i32 / { Foreign } { 7 }\n'
            'extern fn c_seven() -> i32 = "seven";\n'
            'program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{c_seven()}"); }\n',
            encoding="utf-8",
        )
        # 3) libm extern fn ok case (in-scope: honki implements libm symbols)
        (root / "tests/cases/libm_extern.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "5.0\\n"\n---\n'
            'import os;\n'
            'extern fn hypot(x: f64, y: f64) -> f64;\n'
            'program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{hypot(3.0, 4.0)}"); }\n',
            encoding="utf-8",
        )
        # 4) Shadowed thread builtin name (in-scope: program's own fn hides prelude qput)
        (root / "tests/cases/shadow_builtin.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "42\\n"\n---\n'
            'import os;\n'
            'fn qput(x: i64) -> i64 { return x + 1; }\n'
            'program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{qput(41)}"); }\n',
            encoding="utf-8",
        )
        # 5) Static typecheck rejection mentioning worker/extern (in-scope: reference checker judges it)
        (root / "tests/cases/worker_reject.honk").write_text(
            f'---\n{SPEC}\nexpect: "reject"\ncounterpart: "tests/cases/ok.honk"\n'
            'phase: "typecheck"\nline: 11\ncolumn: 39\nmessage: "cannot return values"\n---\n'
            'fn bad_worker() -> i64 { 1 }\n'
            'program main() / { Thread } { let _ = thread_spawn(bad_worker); }\n',
            encoding="utf-8",
        )

        # Unjudged / out-of-scope cases:
        (root / "tests/cases/helper.honk").write_text(
            f'---\n{SPEC}\nexpect: "helper"\n---\nfn h() -> i64 {{ 1 }}\n',
            encoding="utf-8",
        )
        (root / "tests/tools/tool_case.honk").write_text(
            f'---\n{SPEC}\nexpect: "tool"\ncommand: ["check", "{{case}}"]\n---\nfn t() {{}}\n',
            encoding="utf-8",
        )
        (root / "tests/cases/proof_no_witness.honk").write_text(
            f'---\n{SPEC}\nexpect: "reject"\ncounterpart: "tests/cases/ok.honk"\n'
            'phase: "proof"\nline: 8\ncolumn: 25\nmessage: "assert"\n---\n'
            'fn bad(p: const i64&) { assert p > 0; }\n',
            encoding="utf-8",
        )
        (root / "tests/cases/thread_case.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "done\\n"\n---\n'
            'import os;\n'
            'fn w() {}\n'
            'program main() / { Stdio, Foreign, Thread } { thread_wait(thread_spawn(w)); print("done"); }\n',
            encoding="utf-8",
        )
        (root / "tests/cases/queue_ufcs.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: ""\n---\n'
            'program main() / { Thread } { let _ = (1).qput(); }\n',
            encoding="utf-8",
        )
        (root / "tests/cases/std_threads.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: ""\n---\n'
            'program main() / { Thread } { let _ = std::hardware_threads() + ::std::hardware_threads(); }\n',
            encoding="utf-8",
        )
        (root / "tests/cases/own_extern.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: ""\n---\n'
            'extern fn custom_c_fn(x: i32) -> i32;\n'
            'program main() / { Foreign } { let _ = custom_c_fn(2); }\n',
            encoding="utf-8",
        )
        (root / "tests/cases/extern_block.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: ""\n---\n'
            'extern "no_such_lib" { fn nope() -> i32; }\n'
            'program main() / { Foreign } { let _ = nope(); }\n',
            encoding="utf-8",
        )
        (root / "tests/cases/extern_lib_same_sym.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "7\\n"\n---\n'
            'import os;\n'
            'export fn seven() -> i32 / { Foreign } { 7 }\n'
            'extern "no_such_lib_xyz" { fn c_seven() -> i32 = "seven"; }\n'
            'program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{c_seven()}"); }\n',
            encoding="utf-8",
        )

        # `extern "lib"` never resolves to the program's own `export fn` (§7.10):
        # `honki run` must exit 2 (outside scope), never 0.
        run_ext_lib = subprocess.run(
            [str(binary), "run", str(root / "tests/cases/extern_lib_same_sym.honk")],
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
        if run_ext_lib.returncode != 2:
            raise AssertionError(
                f"extern_lib_same_sym expected exit 2, got {run_ext_lib.returncode}:\n"
                f"{run_ext_lib.stdout}{run_ext_lib.stderr}"
            )

        # Clean baseline: 5 judged cases pass, all unjudged/out-of-scope cases skipped.
        (root / "tests/baseline/honki.txt").write_text("# clean\n\n## lag\n", encoding="utf-8")
        res = run_suite(binary, root)
        want = (
            "honki test: 5 passed, 0 known failures (0 not defined yet), "
            "0 unlisted failures, 0 listed but passing"
        )
        if res.returncode != 0 or res.stdout.strip() != want:
            raise AssertionError(f"clean run failed: exit {res.returncode}\n{res.stdout}{res.stderr}")

        # Shadowed builtin with a wrong oracle MUST fail (not be skipped).
        (root / "tests/cases/shadow_builtin.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "999\\n"\n---\n'
            'import os;\n'
            'fn qput(x: i64) -> i64 { return x + 1; }\n'
            'program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{qput(41)}"); }\n',
            encoding="utf-8",
        )
        res = run_suite(binary, root)
        if res.returncode == 0 or "FAIL: tests/cases/shadow_builtin.honk" not in res.stdout:
            raise AssertionError(f"wrong-oracle shadowed builtin did not fail:\n{res.stdout}")
        (root / "tests/cases/shadow_builtin.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "42\\n"\n---\n'
            'import os;\n'
            'fn qput(x: i64) -> i64 { return x + 1; }\n'
            'program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{qput(41)}"); }\n',
            encoding="utf-8",
        )

        # Static type error inside a thread ok case MUST fail (reference checker still judges it).
        (root / "tests/cases/bad_static_thread.honk").write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: ""\n---\n'
            'fn w() {}\n'
            'program main() / { Thread } { let bad: i64 = "not_an_int"; let _ = thread_spawn(w); }\n',
            encoding="utf-8",
        )
        res = run_suite(binary, root)
        if res.returncode == 0 or "FAIL: tests/cases/bad_static_thread.honk" not in res.stdout:
            raise AssertionError(f"static error in thread case did not fail:\n{res.stdout}")
        (root / "tests/cases/bad_static_thread.honk").unlink()

        # Global-initializer extern fn / Thread builtin calls are compile errors (§11.1), never skipped.
        for bad_name, bad_src in (
            (
                "bad_init_extern_ok.honk",
                'extern fn custom_c_fn(x: i32) -> i32;\nlet G = custom_c_fn(2);\nprogram main() / {} {}\n',
            ),
            (
                "bad_init_thread_ok.honk",
                'let G = hardware_threads();\nprogram main() / {} {}\n',
            ),
        ):
            bad_path = root / "tests/cases" / bad_name
            bad_path.write_text(
                f'---\n{SPEC}\nexpect: "ok"\nstdout: ""\n---\n{bad_src}',
                encoding="utf-8",
            )
            chk = subprocess.run([str(binary), "check", str(bad_path)], capture_output=True, text=True, check=False)
            if chk.returncode != 1:
                raise AssertionError(f"check {bad_name} expected exit 1, got {chk.returncode}: {chk.stderr}")
            res = run_suite(binary, root)
            if res.returncode == 0 or f"FAIL: tests/cases/{bad_name}" not in res.stdout:
                raise AssertionError(f"bad initializer case {bad_name} did not fail:\n{res.stdout}")
            bad_path.unlink()

        # Unimplemented stdlib extern fn (e.g. ffi::cstr) is NOT a program extern: honki test MUST fail it.
        stdlib_ext = root / "tests/cases/stdlib_unimpl_extern.honk"
        stdlib_ext.write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "WRONG\\n"\n---\n'
            'import ffi;\n'
            'program main() / { Foreign } { var out: u8[>..] = []; let _ = ffi::cstr(0, out); }\n',
            encoding="utf-8",
        )
        res = run_suite(binary, root)
        if res.returncode == 0 or "FAIL: tests/cases/stdlib_unimpl_extern.honk" not in res.stdout:
            raise AssertionError(f"unimplemented stdlib extern was skipped instead of failing:\n{res.stdout}")
        stdlib_ext.unlink()

        # Any baseline entry for a case honki does not judge must fail a full run.
        for stale in (
            "tests/cases/helper.honk",
            "tests/tools/tool_case.honk",
            "tests/cases/proof_no_witness.honk",
            "tests/cases/thread_case.honk",
            "tests/cases/queue_ufcs.honk",
            "tests/cases/std_threads.honk",
            "tests/cases/own_extern.honk",
            "tests/cases/extern_block.honk",
            "tests/cases/extern_lib_same_sym.honk",
            "tests/cases/missing.honk",
        ):
            (root / "tests/baseline/honki.txt").write_text(f"{stale}\n", encoding="utf-8")
            res = run_suite(binary, root)
            if res.returncode == 0 or stale not in res.stdout:
                raise AssertionError(
                    f"stale baseline entry {stale!r} did not fail:\n"
                    f"exit={res.returncode}\n{res.stdout}{res.stderr}"
                )

        # With --search, proof_no_witness IS judged, so listing it is a known failure.
        (root / "tests/baseline/honki.txt").write_text(
            "tests/cases/proof_no_witness.honk\n", encoding="utf-8"
        )
        res = run_suite(binary, root, "--search")
        if res.returncode != 0:
            raise AssertionError(f"--search run failed: exit {res.returncode}\n{res.stdout}{res.stderr}")

        # With --search, an out-of-scope witness-less proof rejection (e.g. calling
        # a program extern fn) must still be skipped (unjudged), not failed.
        ext_proof = root / "tests/cases/proof_outside_no_witness.honk"
        ext_proof.write_text(
            f'---\n{SPEC}\nexpect: "reject"\ncounterpart: "tests/cases/ok.honk"\n'
            'phase: "proof"\nline: 11\ncolumn: 5\nmessage: "assert"\n---\n'
            'extern fn custom_c() -> i64;\n'
            'fn bad() / { Foreign } {\n    assert custom_c() > 0;\n}\n',
            encoding="utf-8",
        )
        res = run_suite(binary, root, "--search")
        if res.returncode != 0:
            raise AssertionError(
                f"--search did not skip out-of-scope proof rejection: exit {res.returncode}\n{res.stdout}{res.stderr}"
            )
        (root / "tests/baseline/honki.txt").write_text(
            "tests/cases/proof_no_witness.honk\ntests/cases/proof_outside_no_witness.honk\n",
            encoding="utf-8",
        )
        res = run_suite(binary, root, "--search")
        if res.returncode == 0 or "tests/cases/proof_outside_no_witness.honk" not in res.stdout:
            raise AssertionError(
                f"baseline entry for unjudged out-of-scope --search case did not fail:\n{res.stdout}"
            )
        ext_proof.unlink()

        # Sharded runs (--shard K --shards N): clean baseline (with a real known
        # failure in one shard) passes every shard, and an unjudged or missing
        # baseline entry fails the shard that owns it.
        known_fail = root / "tests/cases/known_fail.honk"
        known_fail.write_text(
            f'---\n{SPEC}\nexpect: "ok"\nstdout: "wrong\\n"\n---\n'
            'import os;\nprogram main(args: const u8[:][:]) / { Stdio, Foreign } { print("actual"); }\n',
            encoding="utf-8",
        )
        (root / "tests/baseline/honki.txt").write_text(
            "tests/cases/known_fail.honk\n", encoding="utf-8"
        )
        for sh in ("0", "1"):
            res = run_suite(binary, root, "--shard", sh, "--shards", "2")
            if res.returncode != 0:
                raise AssertionError(
                    f"clean sharded run --shard {sh} --shards 2 failed:\n{res.stdout}{res.stderr}"
                )
        for stale in ("tests/cases/helper.honk", "tests/cases/missing.honk"):
            (root / "tests/baseline/honki.txt").write_text(
                f"tests/cases/known_fail.honk\n{stale}\n", encoding="utf-8"
            )
            r0 = run_suite(binary, root, "--shard", "0", "--shards", "2")
            r1 = run_suite(binary, root, "--shard", "1", "--shards", "2")
            if (r0.returncode == 0 and r1.returncode == 0) or (
                stale not in r0.stdout and stale not in r1.stdout
            ):
                raise AssertionError(
                    f"sharded run missed unjudged baseline entry {stale!r}:\n"
                    f"shard0={r0.returncode}: {r0.stdout}\nshard1={r1.returncode}: {r1.stdout}"
                )
        known_fail.unlink()
        print("PASS suite_baseline")


if __name__ == "__main__":
    main()
