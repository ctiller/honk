#!/usr/bin/env python3
"""Build and measure honkc against acceptance tests in an isolated run directory.

Build examples build_coverage and run_coverage_jit first. Pass their copied
executables with --builder and --jit-runner; --backend native needs only the
builder. --output must not exist. Each backend starts with an empty private
XDG cache; --warm adds a second run against that same cache. Exploratory CLI
probes belong in separate runs and must not be merged into acceptance totals.

Output retains generated C, its exact inventory, binary/tool/source identities,
commands, logs, raw profiles, per-lane JSON and combined JSON/HTML/TSV reports.
A failed acceptance lane or changed input makes the overall run incomplete.
Unemitted source sites remain unmeasured; no percentage implies soundness.
"""
import argparse
import hashlib
import html
import json
import os
from pathlib import Path
import shutil
import shlex
import signal
import subprocess
import sys
import time

sys.dont_write_bytecode = True
from source_coverage_report import report


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def tree_identity(root, names):
    identity = hashlib.sha256()
    count = 0
    for name in names:
        for path in sorted((root / name).rglob("*")):
            if path.is_file():
                relative = str(path.relative_to(root))
                identity.update(relative.encode() + b"\0" + bytes.fromhex(digest(path)))
                count += 1
    return {"sha256": identity.hexdigest(), "files": count}


def repository(root):
    def git(*args):
        result = subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True)
        return result.stdout.strip() if result.returncode == 0 else None
    return {"root": str(root), "revision": git("rev-parse", "HEAD"),
            "status": git("status", "--porcelain")}


def save(path, data):
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(data, indent=2) + "\n")
    temporary.replace(path)


def execute(command, directory, output, label, environment, timeout):
    started = time.monotonic()
    record = {"command": [str(x) for x in command], "cwd": str(directory),
              "stdout": label + ".stdout", "stderr": label + ".stderr"}
    with (output / record["stdout"]).open("wb") as stdout, (output / record["stderr"]).open("wb") as stderr:
        process = subprocess.Popen(command, cwd=directory, env=environment,
                                   stdout=stdout, stderr=stderr, start_new_session=True)
        try:
            record["exit"] = process.wait(timeout=timeout)
        except (subprocess.TimeoutExpired, KeyboardInterrupt) as error:
            os.killpg(process.pid, signal.SIGTERM)
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                process.wait()
            record["exit"] = process.returncode
            record["interrupted"] = type(error).__name__
    record["elapsed_seconds"] = round(time.monotonic() - started, 3)
    return record


def write_views(output, result):
    rows = ["file\tline\tcolumn\tkind\torigin\temitted\thits"]
    for site in result["records"]:
        values = [site[k] for k in ("file", "line", "column", "kind", "origin", "emitted", "hits")]
        rows.append("\t".join(str(v).replace("\t", "\\t").replace("\n", "\\n") for v in values))
    (output / "sites.tsv").write_text("\n".join(rows) + "\n")
    esc = html.escape
    origins = "".join(f"<tr><td>{esc(origin)}</td><td>{s['hit']}</td><td>{s['missed']}</td>"
                      f"<td>{s['unmeasured']}</td><td>{s['sites']}</td></tr>"
                      for origin, s in result["by_origin"].items())
    files = "".join(f"<tr><td>{esc(name)}</td><td>{s['hit']}</td><td>{s['missed']}</td>"
                    f"<td>{s['unmeasured']}</td></tr>" for name, s in
                    sorted(result["by_file"].items(), key=lambda item: (-item[1]["missed"], item[0])))
    (output / "index.html").write_text("""<!doctype html><meta charset="utf-8">
<title>Honk acceptance source coverage</title>
<style>body{max-width:1200px;margin:40px auto;font:16px system-ui;color:#183044}
table{border-collapse:collapse;width:100%;margin:24px 0}td,th{padding:9px;text-align:left;border-bottom:1px solid #ccd5dc}
code{background:#edf2f5;padding:3px}a{color:#146578}</style>
<h1>Acceptance source coverage</h1>
<p>Observed runtime sites, ghost sites, generated code and unknown origins are separate.
Unmeasured sites are not covered. Counts do not establish language or proof correctness.</p>
<p><a href="run.json">Run provenance and completion</a> · <a href="report.json">Full JSON</a> ·
<a href="sites.tsv">Every site</a></p>
<table><tr><th>Origin</th><th>Hit</th><th>Missed</th><th>Unmeasured</th><th>Inventory</th></tr>"""
        + origins + "</table><h2>Files ordered by missed sites</h2><table>"
        + "<tr><th>File (all origins)</th><th>Hit</th><th>Missed</th><th>Unmeasured</th></tr>"
        + files + "</table>")


def run(args):
    root = args.source_root.resolve(strict=True)
    suite = (args.suite_root or root).resolve(strict=True)
    builder = args.builder.resolve(strict=True)
    runner = args.jit_runner.resolve(strict=True) if args.jit_runner else None
    output = args.output.resolve()
    if args.backend != "native" and runner is None:
        raise ValueError("--jit-runner is required for the JIT backend")
    cc = shutil.which(args.cc)
    if cc is None:
        raise ValueError(f"C compiler not found: {args.cc}")
    output.mkdir(parents=True, exist_ok=False)
    environment = dict(os.environ)
    environment.pop("HONK_COVERAGE_DIR", None)
    environment["PWD"] = str(root)
    inputs = tree_identity(suite, ["tests", "docs/design", "stdlib"])
    state = {"completed": False, "workload": "acceptance only", "source": repository(root),
             "suite": repository(suite), "suite_inputs": inputs, "builder": str(builder),
             "builder_sha256": digest(builder), "backend": args.backend, "warm": args.warm,
             "commands": [], "lanes": [], "environment": {"cache": "private per backend",
             "PWD": str(root), "HONK_STDLIB": str(root / "stdlib")}}
    if runner:
        state.update(jit_runner=str(runner), jit_runner_sha256=digest(runner))
    save(output / "run.json", state)

    def invoke(command, label, env=environment):
        record = execute(command, root, output, label, env, args.timeout_seconds)
        state["commands"].append(record)
        save(output / "run.json", state)
        return record

    try:
        version = invoke([cc, "--version"], "cc-version")
        if version["exit"] != 0:
            raise ValueError("cannot identify C compiler")
        build = invoke([str(builder), "honkc/main.honk", str(output / "honkc.c"), "stdlib"], "build")
        if build["exit"] != 0:
            raise ValueError("instrumented build failed; see build.stderr")
        expected = digest(output / "honkc.coverage.json")
        state["manifest_sha256"] = expected
        native = output / "honkc"
        compile_result = invoke([cc, "-O1", "-std=c99", "-pedantic", "-Wall", "-Wextra", "-Werror",
                                 "-Wno-infinite-recursion", str(output / "honkc.c"),
                                 str(output / "honkc.runtime.c"), "-o", str(native),
                                 "-lm", "-pthread", "-ldl"], "cc")
        if compile_result["exit"] != 0:
            raise ValueError("strict C99 build failed; see cc.stderr")
        state["compiler_sha256"] = digest(native)
        launcher = output / "honkc-jit"
        if runner:
            invocation = " ".join(shlex.quote(str(p)) for p in (runner, output / "honkc.jit.c", launcher))
            launcher.write_text("#!/bin/sh\nexec " + invocation + ' "$@"\n')
            launcher.chmod(0o700)
            state["jit_launcher_sha256"] = digest(launcher)
        backends = ["native", "jit"] if args.backend == "both" else [args.backend]
        all_profiles = []
        for backend in backends:
            cache = output / (backend + "-cache")
            cache.mkdir()
            for temperature in (["cold", "warm"] if args.warm else ["cold"]):
                label = backend + "-" + temperature
                profiles = output / (label + "-profiles")
                profiles.mkdir()
                env = {**environment, "XDG_CACHE_HOME": str(cache), "HONK_COVERAGE_DIR": str(profiles),
                       "HONK_STDLIB": str(root / "stdlib")}
                command = [str(native)] if backend == "native" else [str(launcher)]
                command += ["test", "--root", str(suite)]
                record = invoke(command, label, env)
                paths = sorted(profiles.glob("honkcov-*"))
                lane = report(paths, args.prefix, root)
                if lane["manifest_sha256"] != expected:
                    raise ValueError(f"{label}: profile does not match the built inventory")
                lane["workload"] = {"kind": "acceptance", "backend": backend, "cache": temperature,
                                    "command": record["command"], "exit": record["exit"]}
                save(output / (label + ".json"), lane)
                state["lanes"].append({"label": label, "exit": record["exit"], "report": label + ".json",
                                       "profiles": len(paths)})
                all_profiles.extend(paths)
                save(output / "run.json", state)
        result = report(all_profiles, args.prefix, root)
        result["workload"] = {"kind": "acceptance", "lanes": state["lanes"]}
        save(output / "report.json", result)
        write_views(output, result)
        if inputs != tree_identity(suite, ["tests", "docs/design", "stdlib"]):
            raise ValueError("acceptance inputs changed during measurement")
        if digest(builder) != state["builder_sha256"] or (runner and digest(runner) != state["jit_runner_sha256"]):
            raise ValueError("coverage helper changed during measurement")
        state["completed"] = all(lane["exit"] == 0 for lane in state["lanes"])
        if not state["completed"]:
            state["error"] = "one or more acceptance lanes failed; reports retain partial evidence"
    except (ValueError, OSError, KeyError, TypeError) as error:
        state["error"] = str(error)
    save(output / "run.json", state)
    print(json.dumps({"output": str(output), "completed": state["completed"],
                      "error": state.get("error"), "lanes": state["lanes"]}, indent=2))
    return 0 if state["completed"] else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-root", type=Path, default=Path.cwd())
    parser.add_argument("--suite-root", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--builder", type=Path, required=True)
    parser.add_argument("--jit-runner", type=Path)
    parser.add_argument("--backend", choices=["native", "jit", "both"], default="both")
    parser.add_argument("--warm", action="store_true")
    parser.add_argument("--cc", default="cc")
    parser.add_argument("--prefix", default="honkc/")
    parser.add_argument("--timeout-seconds", type=float, default=1800)
    args = parser.parse_args()
    if args.timeout_seconds <= 0:
        parser.error("--timeout-seconds must be positive")
    try:
        raise SystemExit(run(args))
    except (ValueError, OSError) as error:
        parser.exit(1, f"coverage: {error}\n")


if __name__ == "__main__":
    main()
