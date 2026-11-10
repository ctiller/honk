#!/usr/bin/env python3
"""Map gcov JSON to Honk declarations without dropping unmeasured source.

In a fresh output directory, compile emitted honkc C with --coverage and strict
C99 flags, run that binary's acceptance suite, then run `gcov -j -b -c *.gcno`.
Do not run bootstrap/self-check workloads on the measured binary. Child tool
invocations contribute to the same counters. Use a fresh directory per run.
Generate inventory.tsv from the SAME source tree with coverage_inventory.

Usage: coverage_report.py --source honkc.c --gcov honkc.gcov.json.gz
                         --inventory inventory.tsv --root /path/to/source

Output is JSON. C lines/branches measure emitted code, including compiler-created
checks; they are not Honk statement/branch coverage. Missing symbols can result
from inlining, erasure, or unreachable code. None count as covered source.
"""
import argparse
import ast
import csv
import gzip
import hashlib
import json
from pathlib import Path
import re


STRING = r'"(?:[^"\\]|\\.)*"'


def symbols(source):
    files = {
        name: ast.literal_eval(value)
        for name, value in re.findall(
            rf'\b(gs_file\d+)\[\]\s*=\s*({STRING})\s*;', source
        )
    }
    result = {}
    pattern = rf'\{{\s*\(gs_fn_ptr\)(\w+),\s*({STRING}),\s*(gs_file\d+),\s*(\d+)\s*\}}'
    for symbol, name, file_id, line in re.findall(pattern, source):
        result[symbol] = (files[file_id], int(line), ast.literal_eval(name))
    if not result:
        raise ValueError("no Honk function symbol table found in generated C")
    return result


def counts(lines):
    branches = [branch for line in lines for branch in line.get("branches", [])]
    return {
        "c_lines": len(lines),
        "c_lines_hit": sum(line["count"] > 0 for line in lines),
        "c_branches": len(branches),
        "c_branches_hit": sum(branch["count"] > 0 for branch in branches),
    }


def report(source, data, inventory, root):
    syms = symbols(source)
    functions = {}
    parsed_files = set()
    for row in csv.reader(inventory.splitlines(), delimiter="\t"):
        if row[0] == "file":
            parsed_files.add(row[1])
        elif row[0] == "function":
            _, file, line, column, name, kind = row
            if not file.startswith("honkc/"):
                continue
            key = (file, int(line), name)
            if key in functions:
                raise ValueError(f"ambiguous source declaration: {key}")
            functions[key] = {
                "file": file, "line": int(line), "column": int(column),
                "name": name, "kind": kind, "specializations": [],
            }
    c_functions = []
    unmapped = []
    generated_lines = []
    locations = {}
    for key in functions:
        locations.setdefault(key[:2], []).append(key)
    for file in data["files"]:
        by_function = {}
        for line in file["lines"]:
            by_function.setdefault(line.get("function_name"), []).append(line)
        for fn in file["functions"]:
            symbol = fn["name"]
            mapped = syms.get(symbol)
            detail = {
                "symbol": symbol, "calls": fn["execution_count"],
                **counts(by_function.get(symbol, [])),
            }
            if mapped is None:
                unmapped.append(detail)
                continue
            if not mapped[0].startswith("honkc/"):
                continue
            c_functions.append(detail)
            generated_lines.extend(by_function.get(symbol, []))
            key = mapped
            if key not in functions:
                # Effect lowering renames specializations (e.g. foo__with23).
                # Only use a source location when it identifies one declaration.
                candidates = locations.get(mapped[:2], [])
                key = candidates[0] if len(candidates) == 1 else None
                detail["mapping"] = "unique declaration location"
            else:
                detail["mapping"] = "name and declaration location"
            if key is None:
                unmapped.append({"source": mapped, **detail})
                continue
            functions[key]["specializations"].append(detail)
    records = list(functions.values())
    for record in records:
        measured = record["specializations"]
        record["measurement"] = (
            "unmeasured" if not measured else
            "hit" if any(s["calls"] > 0 or s["c_lines_hit"] > 0 for s in measured) else
            "missed"
        )
    records.sort(key=lambda r: (r["file"], r["line"], r["column"]))
    bodies = [r for r in records if r["kind"] in ("body", "handler")]
    on_disk = {str(p.relative_to(root)) for p in (root / "honkc").rglob("*.honk")}
    return {
        "scope": "acceptance execution of emitted C; Honk statement/branch coverage unavailable",
        "source_bodies": len(bodies),
        "source_bodies_hit": sum(r["measurement"] == "hit" for r in bodies),
        "source_bodies_missed": sum(r["measurement"] == "missed" for r in bodies),
        "source_bodies_unmeasured": sum(r["measurement"] == "unmeasured" for r in bodies),
        "source_files_not_parsed": sorted(on_disk - parsed_files),
        "emitted_honkc": {
            "functions": len(c_functions),
            "functions_hit": sum(f["calls"] > 0 or f["c_lines_hit"] > 0 for f in c_functions),
            **counts(generated_lines),
        },
        "functions": records,
        "unmapped_c_functions": unmapped,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("source", "gcov", "inventory", "root"):
        parser.add_argument(f"--{flag}", required=True, type=Path)
    args = parser.parse_args()
    with gzip.open(args.gcov, "rt") as stream:
        data = json.load(stream)
    result = report(args.source.read_text(), data, args.inventory.read_text(), args.root)
    result["inputs"] = {
        name: {"path": str(path.resolve()), "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
        for name, path in (("source", args.source), ("gcov", args.gcov), ("inventory", args.inventory))
    }
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
