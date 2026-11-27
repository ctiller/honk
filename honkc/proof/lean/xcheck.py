#!/usr/bin/env python3
"""Proof obligations through honkc, Lean and honki (README.md here).

For each `_ok` proof case named (and its `_reject` twins):
  1. `honkc obligations <case> -o <case>.lean` exports every obligation's
     VCs (honkc/proof/proof_lean.honk); a twin is exported under --admit.
  2. honki runs the case (`honki run`, the twin's witness, and calls of
     each function with scalar parameters on sampled arguments), writing
     its obligation trace (--obs-out, honki/run/obtrace.honk).
  3. One Lean file per export holds it and the checks below; `lean --json`
     checks it:
     * the export: each held VC's theorem;
     * agreement: for each traced recording, the VC's predicate P on the
       recorded leaf values decides as honki recorded it (held or false);
     * coverage: for each traced recording of a held obligation, some VC
       of it at that instance has a context Lean cannot refute on those
       values (a state honki reached that no VC covers fails).
Run it capped, from the repository root:
  build/cap.sh 8G timeout 3600 python3 honkc/proof/lean/xcheck.py [cases...]
Cases default to honkc/proof/lean/cases.txt. Exit status 0 when every
check passes and every gap is listed in honkc/proof/lean/gaps.txt.
"""
import argparse, concurrent.futures as cf, glob, json, os, random, re, subprocess, sys

ROOT = os.getcwd()
HERE = os.path.dirname(os.path.abspath(__file__))
SCALARS = {"i8": (-2**7, 2**7 - 1), "i16": (-2**15, 2**15 - 1), "i32": (-2**31, 2**31 - 1),
           "i64": (-2**63, 2**63 - 1), "u8": (0, 2**8 - 1), "u16": (0, 2**16 - 1),
           "u32": (0, 2**32 - 1), "u64": (0, 2**64 - 1)}


def run(cmd, timeout=120):
    try:
        p = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=timeout)
        return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired:
        return 124, "", "timeout"


def frontmatter(path):
    text = open(path, encoding="utf-8").read()
    m = re.match(r"---\n(.*?)\n---\n", text, re.S)
    fm = {}
    if m:
        for line in m.group(1).splitlines():
            k, _, v = line.partition(":")
            fm[k.strip()] = v.strip().strip('"')
    return fm, text


def twins(case):
    """The reject cases of the proof phase whose counterpart is case."""
    rel = os.path.relpath(case, ROOT)
    out = []
    d = os.path.dirname(case)
    for f in sorted(os.listdir(d)):
        p = os.path.join(d, f)
        if f.endswith(".honk") and p != case:
            fm, _ = frontmatter(p)
            if fm.get("expect") == "reject" and fm.get("counterpart") == rel and fm.get("phase") == "proof":
                out.append(p)
    return out


def scalar_fns(text):
    """Functions whose parameters are all scalars: name -> [type]."""
    fns = {}
    for m in re.finditer(r"\bfn\s+(\w+)\s*\(([^)]*)\)", text):
        params = [p.strip() for p in m.group(2).split(",") if p.strip()]
        tys = []
        for p in params:
            _, _, ty = p.partition(":")
            ty = ty.strip().split()[0] if ty.strip() else ""
            if ty not in SCALARS and ty != "bool":
                tys = None
                break
            tys.append(ty)
        if tys is not None:
            fns[m.group(1)] = tys
    return fns


def sample(ty, rng):
    if ty == "bool":
        return rng.choice(["true", "false"])
    lo, hi = SCALARS[ty]
    r = rng.random()
    if r < 0.6:
        v = rng.randint(max(lo, -3), min(hi, 12))
    elif r < 0.85:
        v = rng.randint(max(lo, -200), min(hi, 200))
    else:
        v = rng.choice([lo, hi, 0, 1, max(lo, -1), min(hi, 2**31 - 1), min(hi, 100), min(hi, 101)])
    return str(v)


def parse_trace(path):
    rows = []
    if not os.path.exists(path):
        return rows
    for line in open(path, encoding="utf-8"):
        f = line.rstrip("\n").split("\t")
        if len(f) < 5 or f[0] != "ob":
            continue
        leaves = {}
        for kv in f[5:]:
            k, _, v = kv.partition("=")
            leaves[k] = v
        # `?`: the expression has a block with statements, whose leaves the
        # line does not name (honki/run/obtrace.honk).
        partial = leaves.pop("?", None) is not None
        rows.append({"kind": f[1], "pos": f[2], "inst": f[3], "h": f[4], "leaves": leaves, "partial": partial})
    return rows


def parse_export(text):
    """The @ob and @vc records of an export, and each VC's binders."""
    obs, vcs, gaps = {}, {}, []
    lines = text.splitlines()
    for i, line in enumerate(lines):
        if line.startswith("-- @ob "):
            f = line[len("-- @ob "):].split("\t")
            obs[f[0]] = {"pos": f[1], "kind": f[2], "tier": f[3], "fn": f[4], "expr": f[5] if len(f) > 5 else ""}
        elif line.startswith("-- @gap "):
            f = line[len("-- @gap "):].split("\t")
            gaps.append((f[0], f[1]))
        elif line.startswith("-- @vc "):
            f = line[len("-- @vc "):].split("\t")
            name = f[0]
            v = {"name": name, "ob": f[1], "pos": f[2].rsplit(":", 2)[-2] + ":" + f[2].rsplit(":", 2)[-1],
                 "kind": f[3], "inst": f[4], "form": f[5], "held": f[6] == "held", "leaves": []}
            for kv in f[7:]:
                k, _, rest = kv.partition("=")
                lname, _, ty = rest.partition(":")
                v["leaves"].append((k, lname, ty))
            vcs[name] = v
        elif line.startswith("def ") and line.split()[1].endswith("_P") and line.split()[1][:-2] in vcs:
            vcs[line.split()[1][:-2]]["ptext"] = lines[i + 1].strip() if i + 1 < len(lines) else ""
        elif line.startswith("def ") and "_ctx " in line.split(":")[0] + " ":
            name = line.split()[1][:-len("_ctx")]
            if name in vcs:
                vcs[name]["ctx"] = re.findall(r"\((\w+) : (Int|Bool)\)", line.split(") : Prop")[0] + ")")
    return obs, vcs, gaps


def lean_val(v, ty):
    if ty == "Bool":
        return v
    return f"({v})" if v.startswith("-") else v


class Case:
    def __init__(self, path, out, args):
        self.path, self.out, self.args = path, out, args
        self.base = os.path.splitext(os.path.basename(path))[0]
        self.report = []   # (status, what)
        self.counts = {}

    def note(self, status, what):
        self.report.append((status, what))

    def count(self, k, n=1):
        self.counts[k] = self.counts.get(k, 0) + n


def honki_runs(case, path, fm, text, tag, args, rng):
    """Runs of path under honki with the trace on: its rows."""
    rows = []
    runs = [("run", [])]
    w = fm.get("witness")
    if w:
        m = re.match(r"(\w+)\((.*)\)$", w)
        if m:
            runs.append((m.group(1), [a.strip() for a in m.group(2).split(",") if a.strip()]))
    fns = scalar_fns(text)
    for name, tys in sorted(fns.items()):
        for k in range(args.fuzz if tys else 1):
            runs.append((name, [sample(t, rng) for t in tys]))
    seen = set()
    jobs = []
    for i, (fn, a) in enumerate(runs):
        key = (fn, tuple(a))
        if key in seen:
            continue
        seen.add(key)
        tp = os.path.join(case.out, f"{case.base}.{tag}.{i}.trace")
        cmd = ["timeout", "60", args.honki, "--fuel", str(args.fuel)]
        if fn == "run":
            cmd += ["run", "--obs-out", tp, path]
        else:
            cmd += ["call", "--obs-out", tp, path, fn] + a
        jobs.append((cmd, tp))
    with cf.ThreadPoolExecutor(args.jobs) as ex:
        for rc, tp in ex.map(lambda j: (run(j[0])[0], j[1]), jobs):
            rows.extend(parse_trace(tp))
            if os.path.exists(tp):
                os.remove(tp)
    return rows


def check_export(case, path, tag, admit, args, rng):
    fm, text = frontmatter(path)
    lean = os.path.join(case.out, f"{case.base}.{tag}.lean")
    cmd = ["timeout", "300", args.honkc, "obligations"] + (["--admit"] if admit else []) + [path, "-o", lean]
    rc, so, se = run(cmd, 300)
    if rc != 0 or not os.path.exists(lean):
        case.note("FAIL", f"{tag}: honkc obligations exited {rc}: {(so + se).strip()[:300]}")
        return
    export = open(lean, encoding="utf-8").read()
    obs, vcs, gaps = parse_export(export)
    for o, why in gaps:
        case.note("GAP", f"{tag}: {obs[o]['kind']} {obs[o]['pos']} {why}")
    # Each held VC has a certificate theorem (proof_cert_lean.honk) or a
    # `certificate:` gap; one with neither is a gap too.
    certs = set(re.findall(r"^theorem (ob\d+_\d+)_cert\b", export, re.M))
    cgaps = {why.split(":", 1)[0] for _, why in gaps if ": certificate: " in why}
    case.count("certs", len(certs))
    for v in vcs.values():
        if v["held"] and v["name"] not in certs and v["name"] not in cgaps:
            case.note("GAP", f"{tag}: {v['kind']} {v['pos']} {v['inst']}: no certificate")
    # Each held VC's theorem is proved from its certificate (HonkCert.tied,
    # or HonkCert.sound for a raw VC: proof_cert_tie.honk), or by omega with
    # a `source tie:` or `certificate:` gap saying why.
    tgaps = {why.split(":", 1)[0] for _, why in gaps if ": source tie: " in why or ": certificate: " in why}
    for m in re.finditer(r"^theorem (ob\d+_\d+)(?: [^\n]*)?\n(?:(?!theorem |def |-- )[^\n]*\n)*?[^\n]*:=( by)?\n", export, re.M):
        if m.group(2):
            case.count("omega theorems")
            if m.group(1) not in tgaps:
                case.note("FAIL", f"{tag}: {m.group(1)} is proved by omega, with no gap saying why")
        else:
            case.count("certified theorems")
    for v in vcs.values():
        case.count("vc")
        if v["form"] == "raw":
            case.note("GAP", f"{tag}: {v['kind']} {v['pos']} {v['inst']}: P not translated ({obs[v['ob']]['expr']})")
    rows, seen_rows = [], set()
    for r in honki_runs(case, path, fm, text, tag, args, rng):
        k = (r["pos"], r["kind"], r["inst"], r["h"], tuple(sorted(r["leaves"].items())))
        if k not in seen_rows:
            seen_rows.add(k)
            rows.append(r)
    case.count("honki rows", len(rows))
    per_vc = {}
    by_pos = {}
    for v in vcs.values():
        by_pos.setdefault((v["pos"], v["kind"], v["inst"]), []).append(v)
    ob_pos = {(o["pos"], o["kind"]): o for o in obs.values()}
    checks = []   # (line text, tag, info)
    agree_seen, cover_seen, other_seen = set(), set(), set()
    for r in rows:
        key = (r["pos"], r["kind"], r["inst"])
        ob = ob_pos.get((r["pos"], r["kind"]))
        cands = by_pos.get(key, [])
        if ob is None:
            if (r["pos"], r["kind"]) not in other_seen:
                other_seen.add((r["pos"], r["kind"]))
                case.note("GAP", f"{tag}: honki records {r['kind']} {r['pos']}, which the export does not list")
            continue
        if not cands and ob["tier"] != "proven":
            case.count("unproven rows")
            continue
        if not cands:
            # A FAIL where the obligation has VCs tied to the source but none
            # at this instance; a gap where it has only untied (raw) ones.
            typed = any(v["form"] != "raw" for v in vcs.values() if v["pos"] == r["pos"] and v["kind"] == r["kind"])
            if (key, "noinst") not in other_seen:
                other_seen.add((key, "noinst"))
                case.note("FAIL" if ob["tier"] == "proven" and typed else "GAP",
                          f"{tag}: honki records {r['kind']} {r['pos']} at instance {r['inst']}, the export has no VC there")
            continue
        if r["partial"]:
            case.count("partial rows")
            continue
        if r["h"] == "u":
            case.count("honki undefined")
            if (key, "u") not in other_seen:
                other_seen.add((key, "u"))
                case.note("GAP", f"{tag}: honki could not evaluate {r['kind']} {r['pos']} {r['inst']} at {r['leaves']}")
            continue
        held = all(c["held"] for c in cands) and ob["tier"] == "proven"
        if held and r["h"] == "f":
            case.note("FAIL", f"{tag}: honki finds proven {r['kind']} {r['pos']} {r['inst']} false at {r['leaves']}")
        # Agreement with honki of each distinct P there. Copies of one
        # source statement (a const for's) share its position: a recording
        # must agree with one of them.
        texts = {}
        for c in cands:
            if c["form"] not in ("pred", "nat", "step"):
                continue
            vals = [r["leaves"].get(k) for k, _, _ in c["leaves"]]
            if any(x is None for x in vals):
                if (c["name"], "missing") not in other_seen:
                    other_seen.add((c["name"], "missing"))
                    miss = [k for (k, _, _), x in zip(c["leaves"], vals) if x is None]
                    case.note("GAP", f"{tag}: honki's trace of {r['kind']} {r['pos']} lacks leaves {miss}")
                continue
            args_s = " ".join(lean_val(x, ty) for x, (_, _, ty) in zip(vals, c["leaves"]))
            texts.setdefault((c["ptext"], args_s), (c, args_s))
        group = []
        for (_, args_s), (c, _) in sorted(texts.items(), key=lambda kv: kv[1][0]["name"]):
            k = (c["name"], args_s)
            if k in agree_seen or per_vc.get((c["name"], r["h"]), 0) >= args.agree:
                continue
            agree_seen.add(k)
            per_vc[(c["name"], r["h"])] = per_vc.get((c["name"], r["h"]), 0) + 1
            neg = "" if r["h"] == "h" else "¬ "
            group.append((f"example : {neg}{c['name']}_P {args_s} := by unfold {c['name']}_P; decide", c["ob"]))
        agree_n = len(agree_seen)
        for g, ob_of in group:
            checks.append((g, "agree", ((agree_n, r["pos"]), ob_of, f"{r['kind']} {r['pos']} {r['inst']} {r['h']} {dict(r['leaves'])}")))
            case.count("agreement checks")
        # Coverage of the state by some VC's context.
        if not held:
            continue
        ck = (key, tuple(sorted(r["leaves"].items())))
        if ck in cover_seen or len([1 for x in cover_seen if x[0] == key]) >= args.cover:
            continue
        cover_seen.add(ck)
        group = []
        for c in cands:
            if "ctx" not in c:
                continue
            binders = c["ctx"]
            atoms = [(n, t) for n, t in binders if not re.fullmatch(r"l\d+", n)]
            leafv = {}
            ok = True
            for k2, lname, ty in c["leaves"]:
                x = r["leaves"].get(k2)
                if x is None:
                    ok = False
                leafv[lname] = x
            if not ok:
                continue
            app = " ".join([n for n, _ in atoms] + [lean_val(leafv[n], t) for n, t in binders if re.fullmatch(r"l\d+", n)])
            q = "∀ " + " ".join(f"({n} : {t})" for n, t in atoms) + ", " if atoms else ""
            intro = "intro " + " ".join(n for n, _ in atoms) + "; " if atoms else ""
            group.append(f"theorem xc{len(checks)}_{c['name']} : {q}¬ {c['name']}_ctx {app} := by "
                         f"{intro}simp only [{c['name']}_ctx, eq_self_iff_true, true_iff, Bool.false_eq_true, false_iff] <;> omega")
        if not group:
            if any(c["form"] != "raw" for c in cands):
                case.note("GAP", f"{tag}: no VC context to check {r['kind']} {r['pos']} {r['inst']} against")
            continue
        for g in group:
            checks.append((g, "cover", (len(cover_seen), f"{r['kind']} {r['pos']} {r['inst']} {dict(r['leaves'])}")))
        case.count("coverage checks")
    # One Lean file: the export, then the checks, each on its own line.
    body = export.rstrip("\n") + "\n\n-- xcheck.py\nset_option maxHeartbeats 400000\nset_option maxErrors 1000000\n"
    first = body.count("\n") + 1
    line_of = {}
    for i, (t, kind, info) in enumerate(checks):
        line_of[first + i] = (kind, info)
        body += t + "\n"
    chk = os.path.join(case.out, f"{case.base}.{tag}.check.lean")
    open(chk, "w", encoding="utf-8").write(body)
    rc, so, se = run(["timeout", "900", args.lean, "-DmaxErrors=1000000", "--json", chk], 900)
    msgs = []
    for line in so.splitlines():
        try:
            msgs.append(json.loads(line))
        except ValueError:
            pass
    if rc not in (0, 1) or (rc == 1 and not msgs):
        case.note("FAIL", f"{tag}: lean exited {rc}: {(so + se)[:300]}")
        return
    errs = {}
    for m in msgs:
        if m.get("severity") == "error":
            errs.setdefault(m["pos"]["line"], []).append(m["data"])
    for ln, ds in sorted(errs.items()):
        if ln < first:
            case.note("FAIL", f"{tag}: Lean rejects the export at line {ln}: {ds[0][:200]}")
    covered, agreed = {}, {}
    for ln, (kind, info) in line_of.items():
        ds = errs.get(ln, [])
        if kind == "agree":
            # A recording agrees when every P of some one obligation there does.
            gid, ob_of, what = info
            g = agreed.setdefault(gid, [what, {}, ""])
            g[1][ob_of] = g[1].get(ob_of, True) and not ds
            if ds:
                g[2] = ds[0][:160]
        elif kind == "cover":
            gid, what = info
            consistent = any("omega could not prove the goal" in d for d in ds)
            other = [d for d in ds if "omega could not prove the goal" not in d]
            if other:
                case.note("FAIL", f"{tag}: a coverage check did not run: {other[0][:160]}")
            covered.setdefault(gid, [what, False])
            covered[gid][1] = covered[gid][1] or consistent
    for gid, (what, per_ob, why) in agreed.items():
        if not any(per_ob.values()):
            case.note("FAIL", f"{tag}: P disagrees with honki: {what}: {why}")
    for gid, (what, ok) in covered.items():
        if not ok:
            case.note("FAIL", f"{tag}: no VC covers the state honki reached: {what}")
    case.count("theorems", len(re.findall(r"^theorem ob\d+_\d+ ", export, re.M)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cases", nargs="*")
    ap.add_argument("--honkc", default="build/honkc")
    ap.add_argument("--honki", default="build/honki")
    ap.add_argument("--lean", default="/srv/ci/elan/bin/lean")
    ap.add_argument("--out", default="build/xcheck")
    ap.add_argument("--fuzz", type=int, default=12, help="sampled calls per function")
    ap.add_argument("--cover", type=int, default=24, help="coverage checks per obligation instance")
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--agree", type=int, default=40, help="agreement checks per VC and verdict")
    ap.add_argument("--fuel", type=int, default=2000000, help="honki's fuel per run")
    ap.add_argument("--show", type=int, default=5, help="failures shown per case and kind")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--gaps", default=os.path.join(HERE, "gaps.txt"))
    ap.add_argument("--write-gaps", action="store_true", help="rewrite the gaps file with the gaps seen")
    args = ap.parse_args()
    names = args.cases or [l.split("#")[0].strip() for l in open(os.path.join(HERE, "cases.txt"))
                           if l.split("#")[0].strip()]
    cases = []
    for n in names:
        # A pattern names every `expect: "ok"` case it matches.
        if any(ch in n for ch in "*?["):
            cases += [os.path.relpath(p, ROOT) for p in sorted(glob.glob(os.path.join(ROOT, n)))
                      if frontmatter(p)[0].get("expect") == "ok"]
        else:
            cases.append(n)
    os.makedirs(args.out, exist_ok=True)
    known = set()
    if os.path.exists(args.gaps):
        known = {l.rstrip("\n") for l in open(args.gaps) if l.strip() and not l.startswith("#")}
    fails, new_gaps, seen_gaps = 0, 0, set()
    totals = {}
    for c in cases:
        path = os.path.join(ROOT, c)
        case = Case(path, args.out, args)
        rng = random.Random(f"{args.seed}:{c}")
        check_export(case, path, "ok", False, args, rng)
        for t in twins(path):
            check_export(case, t, os.path.splitext(os.path.basename(t))[0].replace(case.base[:-3], "", 1) or "rej",
                         True, args, rng)
        for k, n in case.counts.items():
            totals[k] = totals.get(k, 0) + n
        status = "ok"
        shown = {}
        for s, what in case.report:
            line = f"{c}: {what}"
            if s == "FAIL":
                fails += 1
                status = "FAIL"
                kind = re.sub(r"\{.*|:.*", "", what)
                shown[kind] = shown.get(kind, 0) + 1
                if shown[kind] <= args.show:
                    print(f"FAIL {line}"[:600])
            else:
                g = re.sub(r"\{.*\}|\[.*\]", "", line)
                seen_gaps.add(g)
                if g not in known:
                    new_gaps += 1
                    status = "FAIL" if status == "FAIL" else "gap"
                    print(f"GAP {line}")
        print(f"{status} {c} " + " ".join(f"{k.replace(' ', '_')}={n}" for k, n in sorted(case.counts.items())))
    if args.write_gaps:
        with open(args.gaps, "w") as f:
            f.write("# Gaps honkc/proof/lean/xcheck.py reports and accepts (README.md here); written by --write-gaps.\n")
            for g in sorted(seen_gaps):
                f.write(g + "\n")
        known = seen_gaps
        new_gaps = 0
    stale = sorted(known - seen_gaps)
    for g in stale:
        print(f"STALE gap (no longer seen): {g}")
    print("totals: " + " ".join(f"{k.replace(' ', '_')}={n}" for k, n in sorted(totals.items())))
    print(f"xcheck: {len(cases)} cases, {fails} failures, {new_gaps} unlisted gaps, {len(stale)} stale gaps")
    return 1 if fails or new_gaps or stale else 0


if __name__ == "__main__":
    sys.exit(main())
