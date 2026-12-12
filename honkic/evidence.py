"""Checks honkic's Lean of machine/x64 against the recorded hardware runs.

  evidence.py <out.lean> <package file.honk>... -- <evidence file.honk>...

Each evidence file (machine/x64/evidence/) holds cases: code bytes, a
starting snapshot, the snapshot observed on hardware, and the tape that
makes `x64m::run` give it. honkc checks them against the Honk. This writes
Lean that runs the translated `run` on each case and compares, so that the
translation is checked against the same observations: evaluating the Lean
prints the failing cases, and their count.
"""
import re
import sys

from honkic import translate
from parse import HonkError

CASE = re.compile(r"verified\(proven\) proof (\w+)\(\)\s*exists t: u64\[\], x64m::run\((\w+)\[\.\.\], (\w+), t, (\d+)\) == (\w+)"
                  r"\s*by \{\s*use\s*\[([^\]]*)\];\s*\};", re.S)


def main(argv):
    if "--" not in argv or len(argv) < 5:
        sys.exit(__doc__)
    cut = argv.index("--")
    extra, cases = [], []
    for path in argv[cut + 1:]:
        src = open(path, encoding="utf-8").read()
        # (every file numbers its cases from 0: each name takes its file's)
        stem = re.sub(r"\W", "_", path.rsplit("/", 1)[-1].rsplit(".", 1)[0])
        src = re.sub(r"\b(CODE|INIT|OBS|case)_(\d+)", lambda m: f"{stem}_{m.group(1)}_{m.group(2)}", src)
        found = CASE.findall(src)
        if src.count("proof ") != len(found):
            sys.exit(f"evidence.py: {path}: {src.count('proof ')} proofs, {len(found)} read as cases")
        cases += found
        # (what follows the cases is a program that prints them: not library code)
        extra.append((path, CASE.sub("", src).split("\nprogram ")[0]))
    try:
        text = translate(argv[2:cut], extra)
    except HonkError as e:
        sys.exit(f"honkic: {e}")
    ns = re.search(r"^namespace (\w+)", text, re.M).group(1)
    lines = [f"namespace {ns}", "", "def evidence : List (String × Bool) := ["]
    for name, code, init, fuel, obs, tape in cases:
        t = ", ".join(f"(Honk.U.lit 64 {int(x, 0)})" for x in tape.replace(" ", "").split(",") if x)
        lines.append(f'  ("{name}", match run {code}.toArray {init} #[{t}] (Honk.I.lit 64 {fuel}) with'
                     f" | .ok o => decide (o = {obs}) | .error _ => false),")
    lines[-1] = lines[-1].rstrip(",")
    lines += ["]", "", f"end {ns}", "",
              f'#eval IO.println s!"evidence: {{({ns}.evidence.filter (·.2)).length}} of {{{ns}.evidence.length}} cases agree"',
              f'#eval IO.println s!"evidence failing: {{({ns}.evidence.filter (!·.2)).map (·.1)}}"']
    with open(argv[1], "w", encoding="utf-8") as out:
        out.write(text + "\n" + "\n".join(lines) + "\n")


if __name__ == "__main__":
    main(sys.argv)
