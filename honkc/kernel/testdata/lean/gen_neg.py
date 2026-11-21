#!/usr/bin/env python3
"""Writes tamper.ndjson from pos.ndjson (honkc/kernel/README.md, tests).

Two kinds of negatives:
* the inductive declarations of KFix/Neg.lean (NonPos, Small, NonUniform):
  Lean's kernel rejects each (Neg.lean logs why), but Lean checks an
  inductive declaration even when told not to, so lean4export cannot write
  one; they are appended here as the same declarations (no recursors: the
  kernel must reject them before it gets there);
* tampered copies of accepted declarations whose data Lean's kernel never
  takes from outside (it generates recursors and the inductive flags
  itself): a recursor rule's right-hand side, an inductive's isRec flag, a
  constructor's field count, a recursor's K flag. Only the native kernel
  reads these, so it alone can be asked to reject them.
"""
import json
import sys


def main(src, dst):
    lines = open(src, encoding="utf-8").read().splitlines()
    objs = [json.loads(l) for l in lines]
    names = {0: ""}
    for o in objs:
        if "in" in o:
            if "str" in o:
                p = names[o["str"]["pre"]]
                names[o["in"]] = (p + "." if p else "") + o["str"]["str"]
            else:
                p = names[o["num"]["pre"]]
                names[o["in"]] = (p + "." if p else "") + str(o["num"]["i"])
    by_name = {v: k for k, v in names.items()}
    next_name = max(k for k in names) + 1
    next_expr = max(o["ie"] for o in objs if "ie" in o) + 1
    out = []

    def name(s):
        nonlocal next_name
        if s in by_name:
            return by_name[s]
        pre, _, last = s.rpartition(".")
        p = name(pre) if pre else 0
        i = next_name
        next_name += 1
        out.append({"in": i, "str": {"pre": p, "str": last}})
        by_name[s] = i
        return i

    def expr(o):
        nonlocal next_expr
        i = next_expr
        next_expr += 1
        o = dict(o)
        o["ie"] = i
        out.append(o)
        return i

    def const(s):
        return expr({"const": {"name": name(s), "us": []}})

    def pi(dom, body):
        return expr({"forallE": {"name": name("x"), "type": dom, "body": body, "binderInfo": "default"}})

    one = [o["il"] for o in objs if o.get("succ") == 0 and "il" in o]
    if one:
        type1 = expr({"sort": one[0]})
    else:
        lid = max([o["il"] for o in objs if "il" in o] + [0]) + 1
        out.append({"il": lid, "succ": 0})
        type1 = expr({"sort": lid})

    def inductive(tname, ty, nparams, ctors):
        return {"inductive": {
            "types": [{"name": name(tname), "levelParams": [], "type": ty, "numParams": nparams,
                       "numIndices": 0, "all": [name(tname)], "ctors": [name(c) for c, _, _ in ctors],
                       "numNested": 0, "isRec": False, "isUnsafe": False, "isReflexive": False}],
            "ctors": [{"name": name(c), "levelParams": [], "type": t, "induct": name(tname), "cidx": k,
                       "numParams": nparams, "numFields": nf, "isUnsafe": False}
                      for k, (c, t, nf) in enumerate(ctors)],
            "recs": []}}

    nat = const("Nat")
    # NonPos.mk : (NonPos -> Nat) -> NonPos
    np_ = const("KFix.Neg.NonPos")
    out.append(inductive("KFix.Neg.NonPos", type1, 0, [("KFix.Neg.NonPos.mk", pi(pi(np_, nat), np_), 1)]))
    # Small.mk : Type -> Small, Small : Type
    sm = const("KFix.Neg.Small")
    out.append(inductive("KFix.Neg.Small", type1, 0, [("KFix.Neg.Small.mk", pi(type1, sm), 1)]))
    # NonUniform (α : Type) : Type, mk : (α : Type) -> NonUniform Nat
    nu = const("KFix.Neg.NonUniform")
    nu_ty = pi(type1, type1)
    nu_mk = pi(type1, expr({"app": {"fn": nu, "arg": nat}}))
    out.append(inductive("KFix.Neg.NonUniform", nu_ty, 1, [("KFix.Neg.NonUniform.mk", nu_mk, 0)]))
    # Shadow.rec : Shadow, a constructor named as the recursor will be.
    sh = const("KFix.Neg.Shadow")
    out.append(inductive("KFix.Neg.Shadow", type1, 0, [("KFix.Neg.Shadow.rec", sh, 0), ("KFix.Neg.Shadow.mk", sh, 0)]))

    tampered = []
    for o in objs:
        q = o.get("quot")
        if q is not None and names[q["name"]] == "Quot.lift":
            # Quot.lift as a plain axiom: quotients are then not Lean's
            # package, and nothing may reduce by Quot.lift.
            o.clear()
            o["axiom"] = {"name": q["name"], "levelParams": q["levelParams"], "type": q["type"], "isUnsafe": False}
            tampered.append("Quot.lift")
            continue
        ind = o.get("inductive")
        if ind is None:
            continue
        tname = names[ind["types"][0]["name"]]
        if tname == "KFix.Vec":
            r = ind["recs"][0]["rules"]
            r[0]["rhs"], r[1]["rhs"] = r[1]["rhs"], r[0]["rhs"]
            tampered.append(tname)
        elif tname == "KFix.W":
            ind["types"][0]["isRec"] = not ind["types"][0]["isRec"]
            tampered.append(tname)
        elif tname == "KFix.P":
            ind["ctors"][0]["numFields"] += 1
            tampered.append(tname)
        elif tname == "KFix.PAnd":
            ind["recs"][0]["k"] = not ind["recs"][0]["k"]
            tampered.append(tname)
    if len(tampered) != 5:
        sys.exit(f"gen_neg: tampered only {tampered}")
    with open(dst, "w", encoding="utf-8") as f:
        for o in objs:
            f.write(json.dumps(o, ensure_ascii=False, separators=(",", ":")) + "\n")
        for o in out:
            f.write(json.dumps(o, ensure_ascii=False, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
