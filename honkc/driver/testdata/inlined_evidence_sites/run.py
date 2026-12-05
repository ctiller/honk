#!/usr/bin/env python3
"""Preserve source sites when planning evidence for an inlined net operation.

Run with --honkc <compiler> --stdlib <stdlib directory>. Only a temporary
stdlib copy is used; --list must identify the written cast without losing
inlined copies at the wait_readable declaration. No socket operation runs.
"""
import argparse
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


CALLER = """import os;
import net;
program main(args: const u8[:][:]) / { Sockets, Foreign } {
    let socket = Socket { handle: args.len as i32 };
    Sockets::wait_readable(socket, 1);
}
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True, type=Path)
    parser.add_argument("--stdlib", required=True, type=Path)
    args = parser.parse_args()
    compiler = args.honkc.resolve()
    with tempfile.TemporaryDirectory(prefix="inlined-evidence-sites-") as scratch:
        work = Path(scratch)
        stdlib = work / "stdlib"
        shutil.copytree(args.stdlib.resolve(), stdlib)
        module = stdlib / "net" / "linux.honk"
        source = module.read_text()
        operation = source.index("s.handle as u32")
        caller = work / "caller.honk"
        caller.write_text(CALLER)
        command = [str(compiler), "fix-evidence", "--stdlib", str(stdlib),
                   "--stdlib-sites", "--list", "--inline", "--show-unmapped",
                   str(caller)]
        result = subprocess.run(command, cwd=work, capture_output=True,
                                text=True, timeout=600)
        assert result.returncode == 0, (
            f"fix-evidence exited {result.returncode}\n{result.stdout}\n{result.stderr}"
        )
        records = [line for line in result.stdout.splitlines()
                   if line.startswith(str(module) + ":")]
        assert records, f"no net/linux records\n{result.stdout}\n{result.stderr}"
        pattern = re.compile(re.escape(str(module)) +
            r":\d+:\d+: (\w+) (\w+) (-?\d+) (-?\d+) -?\d+ -?\d+ \d+(?: (.*))?")
        inserts = 0
        for record in records:
            match = pattern.fullmatch(record)
            assert match, f"unrecognized plan record: {record}"
            kind, action, start, end, reason = match.groups()
            # Check every copy: an out-of-line insertion must not hide an
            # inlined check whose source location collapsed to the signature.
            assert reason not in ("statement", "unmapped"), (
                f"inlined net check lost its operation site: {record}\n"
                + "\n".join(records)
            )
            if kind == "convert" and action == "insert":
                if int(start) <= operation and int(end) >= operation + len("s.handle as u32"):
                    inserts += 1
        assert inserts, "no insertion covers the checked cast\n" + "\n".join(records)
        assert module.read_text() == source and caller.read_text() == CALLER, "--list changed source"
        print(f"inlined net evidence sites: {inserts} cast proposal(s), no lost sites")


if __name__ == "__main__":
    main()
