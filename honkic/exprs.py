"""Expressions of the subset as Lean terms.

An expression becomes a pure Lean term; whatever of it may end in a Check,
or calls a function, is first bound to a name by lines written before the
statement that holds it (`let t ← …`), in Honk's evaluation order. The
right operand of `&&` and `||` and the blocks of an `if` are bound inside
the branch that evaluates them.
"""
from parse import HonkError
from htypes import INTS, is_int, lean_name, lean_type, literal, unify, widen, widens

ARITH = {"+": "add", "-": "sub", "*": "mul", "/": "div", "%": "rem", "&": "and", "|": "or", "^": "xor",
         "<<": "shl", ">>": "shr"}
CHECKED = {"U": {"div", "rem"}, "I": {"add", "sub", "mul", "div", "rem"}}
COMPARE = {"<": ("lt", False, False), "<=": ("le", False, False), ">": ("lt", True, False), ">=": ("le", True, False)}


def constant(e):
    """Whether e is an integer constant expression, which adapts to its context (language §6.3)."""
    k = e[0]
    return k == "num" or (k == "un" and e[1] in "-~" and constant(e[2])) or \
        (k == "bin" and e[1] in ARITH and constant(e[2]) and constant(e[3]))


class Exprs:
    """The expression half of a function's translation (translate.Fn mixes it in)."""

    def where(self):
        return f"{self.g.path_of.get(self.fname, '?')}: fn {self.fname}"

    def fresh(self, stem="t"):
        self.n += 1
        return f"{stem}_{self.n}"

    def bind(self, action, stem="t"):
        name = self.fresh(stem)
        self.emit(f"let {name} ← {action}")
        return name

    def resolve(self, t):
        return self.g.resolve(t, self.where())

    # ---- operators ----
    def binary(self, op, a, b, want):
        if op in ("&&", "||"):
            ca, ta = self.ex(a)
            self.need(ta, ("Bool",), a)
            saved, self.out = self.out, []
            self.depth += 1
            cb, tb = self.ex(b)
            self.depth -= 1
            inner, self.out = self.out, saved
            self.need(tb, ("Bool",), b)
            if not inner:
                return f"({ca} {op} {cb})", ("Bool",)
            t = self.fresh("sc")
            self.emit(f"let mut {t} := {ca}")
            self.emit(f"if {t if op == '&&' else '!' + t} then")
            self.out += inner
            self.emit(f"  {t} := {cb}")
            return t, ("Bool",)
        hint = want if op in ARITH and want and is_int(want) else None
        if constant(a) and not constant(b):
            cb, tb = self.ex(b, hint)
            ca, ta = self.ex(a, tb)
        else:
            ca, ta = self.ex(a, hint)
            cb, tb = self.ex(b, ta if is_int(ta) else None)
        if op in ("==", "!="):
            if is_int(ta) and is_int(tb):
                t = unify(ta, tb, self.where())
                ca, cb = widen(ca, ta, t, self.where()), widen(cb, tb, t, self.where())
            elif ta != tb:
                raise HonkError(f"{self.where()}: honkic cannot compare {ta} with {tb}")
            return f"({ca} {op} {cb})", ("Bool",)
        if not (is_int(ta) and is_int(tb)):
            raise HonkError(f"{self.where()}: honkic has no `{op}` on {ta} and {tb}")
        t = unify(ta, tb, self.where())
        ca, cb = widen(ca, ta, t, self.where()), widen(cb, tb, t, self.where())
        if op in COMPARE:
            f, swap, _ = COMPARE[op]
            x, y = (cb, ca) if swap else (ca, cb)
            return f"(Honk.{t[0]}.{f} {x} {y})", ("Bool",)
        f = ARITH[op]
        call = f"Honk.{t[0]}.{f} {ca} {cb}"
        if f in CHECKED[t[0]]:
            return self.bind(call), t
        return f"({call})", t

    def unary(self, op, a, want):
        if op == "!":
            c, t = self.ex(a)
            self.need(t, ("Bool",), a)
            return f"(!{c})", t
        if op == "-" and a[0] == "num":
            t = want if want and want[0] == "I" else ("I", 64)
            return literal(t, -a[1]), t
        c, t = self.ex(a, want)
        if not is_int(t):
            raise HonkError(f"{self.where()}: honkic has no `{op}` on {t}")
        if op == "~":
            return f"(Honk.{t[0]}.not {c})", t
        if t[0] == "U":
            raise HonkError(f"{self.where()}: unary minus on an unsigned value")
        return self.bind(f"Honk.I.neg {c}"), t

    def cast(self, e, target, wrap):
        dst = self.resolve(target)
        c, src = self.ex(e, dst if constant(e) else None)
        if src == dst:
            return c, dst
        if src == ("Bool",) and is_int(dst):
            return f"(if {c} then {literal(dst, 1)} else {literal(dst, 0)})", dst
        if not (is_int(src) and is_int(dst)):
            raise HonkError(f"{self.where()}: honkic has no cast from {src} to {dst}")
        if widens(src, dst):
            return widen(c, src, dst, self.where()), dst
        if wrap:
            return f"(Honk.{src[0]}.wrap{dst[0]} {dst[1]} {c})", dst
        return self.bind(f"Honk.{src[0]}.to{dst[0]} {dst[1]} {c}"), dst

    # ---- everything else ----
    def need(self, got, want, e):
        if got != want:
            raise HonkError(f"{self.where()}: honkic expected {want}, found {got} in {e[:2]}")

    def coerce(self, e, want):
        """e's term at type `want`, widened where the language widens."""
        c, t = self.ex(e, want)
        if t == want:
            return c
        if is_int(t) and is_int(want):
            return widen(c, t, want, self.where())
        raise HonkError(f"{self.where()}: honkic expected {want}, found {t} in {e[:2]}")

    def index_of(self, i):
        c, t = self.ex(i, ("I", 64))
        return widen(c, t, ("I", 64), self.where())

    def ex(self, e, want=None):
        k = e[0]
        if k == "num":
            t = want if want and is_int(want) else (("I", 64) if e[1] < 2 ** 63 else ("U", 64))
            return literal(t, e[1]), t
        if k == "bool":
            return ("true" if e[1] else "false"), ("Bool",)
        if k == "var":
            if e[1] in self.env:
                if self.env[e[1]][1][0] == "Payload":
                    raise HonkError(f"{self.where()}: honkic reads a payload's fields, not the payload ({e[1]})")
                return self.env[e[1]]
            self.g.need(e[1])
            if e[1] in self.g.consts:
                return lean_name(e[1]), self.g.consts[e[1]]
            raise HonkError(f"{self.where()}: honkic does not know the name {e[1]}")
        if k == "bin":
            return self.binary(e[1], e[2], e[3], want)
        if k == "un":
            return self.unary(e[1], e[2], want)
        if k == "cast":
            return self.cast(e[1], e[2], e[3])
        if k == "field":
            if e[1][0] == "var" and e[1][1] in self.env and self.env[e[1][1]][1][0] == "Payload":
                # a field of the payload a match arm named
                stem, (_, enum, variant) = self.env[e[1][1]]
                for f, t in self.g.payloads[enum][variant]:
                    if f == e[2]:
                        return f"{stem}_{lean_name(f)}", t
                raise HonkError(f"{self.where()}: honkic finds no field {e[2]} of {enum}.{variant}")
            if e[1][0] == "var" and e[1][1] not in self.env:
                self.g.need(e[1][1])
            if e[1][0] == "var" and e[1][1] in self.g.enums and e[1][1] not in self.env:
                return f"{e[1][1]}.{lean_name(e[2])}", ("Enum", e[1][1])
            c, t = self.ex(e[1])
            if e[2] == "len":
                if t[0] == "Vec":
                    return f"(Honk.lenA {c})", ("I", 64)
                if t[0] == "Arr":
                    return literal(("I", 64), t[2]), ("I", 64)
            if t[0] != "Struct" or e[2] not in self.g.fields[t[1]]:
                raise HonkError(f"{self.where()}: honkic finds no field {e[2]} of {t}")
            return f"{c}.{lean_name(e[2])}", self.g.fields[t[1]][e[2]]
        if k == "index":
            c, t = self.ex(e[1])
            i = self.index_of(e[2])
            if t[0] == "Arr":
                return self.bind(f"Honk.idxV {c} {i}"), t[1]
            if t[0] == "Vec":
                return self.bind(f"Honk.idxA {c} {i}"), t[1]
            raise HonkError(f"{self.where()}: honkic cannot index {t}")
        if k == "slice":
            c, t = self.ex(e[1])
            if t[0] == "Arr":
                c, t = f"{c}.toArray", ("Vec", t[1])
            if t[0] != "Vec":
                raise HonkError(f"{self.where()}: honkic cannot slice {t}")
            if e[2] is None and e[3] is None:
                return c, t
            lo = self.index_of(e[2]) if e[2] is not None else literal(("I", 64), 0)
            hi = self.index_of(e[3]) if e[3] is not None else f"(Honk.lenA {c})"
            return self.bind(f"Honk.sliceA {c} {lo} {hi}"), t
        if k == "call":
            return self.call(e[1], e[2])
        if k == "struct":
            self.g.need(e[1])
            if e[1] not in self.g.fields:
                raise HonkError(f"{self.where()}: honkic does not know the struct {e[1]}")
            parts = [f"{lean_name(f)} := {self.coerce(v, self.g.fields[e[1]][f])}" for f, v in e[2]]
            return "({ " + ", ".join(parts) + f" }} : {e[1]})", ("Struct", e[1])
        if k == "variant":
            self.g.need(e[1])
            if e[1] not in self.g.enums or e[2] not in self.g.payloads[e[1]]:
                raise HonkError(f"{self.where()}: honkic does not know the variant {e[1]}.{e[2]}")
            fields = self.g.payloads[e[1]][e[2]]
            given = dict(e[3])
            if sorted(given) != sorted(f for f, _ in fields):
                raise HonkError(f"{self.where()}: {e[1]}.{e[2]} takes {[f for f, _ in fields]}")
            parts = [self.coerce(given[f], t) for f, t in fields]
            return f"({e[1]}.{lean_name(e[2])} " + " ".join(parts) + ")", ("Enum", e[1])
        if k in ("list", "fill"):
            return self.array(e, want)
        if k == "ifx":
            return self.if_value(e, want)
        if k == "matchx":
            return self.match_value(e, want)
        raise HonkError(f"{self.where()}: honkic does not translate the expression {k}")

    def array(self, e, want):
        if want is None or want[0] not in ("Arr", "Vec"):
            raise HonkError(f"{self.where()}: an array literal whose type honkic cannot tell")
        elem = want[1]
        if e[0] == "fill":
            v = self.coerce(e[1], elem)
            if want[0] == "Arr":
                return f"(Vector.replicate {want[2]} {v})", want
            n = self.index_of(e[2])
            return f"(Array.replicate {n}.bv.toNat {v})", want
        items = ", ".join(self.coerce(x, elem) for x in e[1])
        if want[0] == "Arr":
            if len(e[1]) != want[2]:
                raise HonkError(f"{self.where()}: {len(e[1])} elements for an array of {want[2]}")
            return f"(#v[{items}] : {lean_type(want)})", want
        return f"(#[{items}] : {lean_type(want)})", want

    def call(self, name, args):
        if name == self.fname and name in self.g.fns:
            # a function that calls itself: the call spends one of the depths its Lean has (honkic.function)
            self.g.recursive.add(name)
        else:
            self.g.need(name)
        if name not in self.g.fns:
            raise HonkError(f"{self.where()}: honkic does not know the function {name}")
        params, rets = self.g.fns[name]
        if len(params) != len(args):
            raise HonkError(f"{self.where()}: {name} takes {len(params)} arguments")
        self.g.calls.setdefault(self.fname, set()).add(name)
        codes, back = [], []
        for (pname, pty, mode), a in zip(params, args):
            if mode == "ref":
                c, t = self.ex(a)
                if t != pty:
                    raise HonkError(f"{self.where()}: {name}'s {pname} is a reference to {pty}, given {t}")
                codes.append(c)
                back.append(a)
            else:
                codes.append(self.coerce(a, pty))
        results = [self.fresh("r") for _ in rets] + [self.fresh("p") for _ in back]
        callee = f"{lean_name(name)}_rec depth_1" if name == self.fname else lean_name(name)
        action = f"{callee} " + " ".join(codes) if codes else callee
        if not results:
            self.emit(f"let _ ← {action}")
        elif len(results) == 1:
            self.emit(f"let {results[0]} ← {action}")
        else:
            self.emit(f"let ({', '.join(results)}) ← {action}")
        for a, p in zip(back, results[len(rets):]):
            self.store(a, p)
        if not rets:
            return "()", ("Unit",)
        if len(rets) == 1:
            return results[0], rets[0]
        return "(" + ", ".join(results[:len(rets)]) + ")", ("Tuple", list(rets))

    def branch(self, stmts, tail, want):
        """A block that ends in a value, written into a fresh buffer: its lines, term and type."""
        saved, self.out = self.out, []
        self.depth += 1
        self.push()
        for st in stmts:
            self.stmt(st)
        c, t = self.ex(tail, want)
        self.pop()
        self.depth -= 1
        lines, self.out = self.out, saved
        return lines, c, t

    def if_value(self, e, want):
        cond, tc = self.ex(e[1])
        self.need(tc, ("Bool",), e[1])
        arms = []
        for blk in (e[2], e[3]):
            if blk[0] == "ifx":
                blk = ([], blk)
            arms.append(self.branch(blk[0], blk[1], want))
        return self.join(f"if {cond} then", "else", arms, want)

    def match_value(self, e, want):
        scrut, ts = self.ex(e[1])
        if ts[0] != "Enum":
            raise HonkError(f"{self.where()}: honkic matches on enums only, not {ts}")
        arms, heads = [], []
        for pats, (stmts, tail) in e[2]:
            self.push()
            heads.append(self.arm_head(ts[1], pats))
            arms.append(self.branch(stmts, tail, want))
            self.pop()
        return self.join(f"match {scrut} with", heads, arms, want)

    def arm_head(self, enum, pats):
        """The Lean pattern of an arm; a payload's name is declared, its fields as Lean names."""
        out = []
        for v, binder in pats:
            if v == "_":
                out.append("_")
                continue
            if v not in self.g.enums[enum]:
                raise HonkError(f"{self.where()}: {enum} has no variant {v}")
            fields = self.g.payloads[enum].get(v, [])
            if binder is not None and len(pats) > 1:
                raise HonkError(f"{self.where()}: honkic does not translate a payload named in a pattern of several")
            if binder is not None and binder != "_":
                stem = self.fresh(binder)
                self.env[binder] = (stem, ("Payload", enum, v))
                out.append(f".{lean_name(v)} " + " ".join(f"{stem}_{lean_name(f)}" for f, _ in fields))
            else:
                out.append(f".{lean_name(v)}" + " _" * len(fields))
        return "| " + " | ".join(out) + " =>"

    def join(self, first, rest, arms, want):
        """The value of several branches: a variable each branch sets."""
        ty = arms[0][2]
        for _, _, t in arms[1:]:
            ty = unify(ty, t, self.where()) if is_int(ty) and is_int(t) else ty
        if want is not None and is_int(want) and is_int(ty) and widens(ty, want):
            ty = want
        if all(not lines for lines, _, _ in arms):
            # no branch computes what may end in a Check: the value is a term, not a step
            terms = [widen(c, t, ty, self.where()) if is_int(t) else c for _, c, t in arms]
            if isinstance(rest, str):
                return f"({first} {terms[0]} {rest} {terms[1]})", ty
            return "(" + first + " " + " ".join(f"{h} {c}" for h, c in zip(rest, terms)) + ")", ty
        v = self.fresh("v")
        self.emit(f"let mut {v} : {lean_type(ty)} := default")
        heads = [first, rest] if isinstance(rest, str) else rest
        if not isinstance(rest, str):
            self.emit(first)
        for head, (lines, c, t) in zip(heads, arms):
            self.emit(head)
            self.out += lines
            c = widen(c, t, ty, self.where()) if is_int(t) else c
            self.emit(f"  {v} := {c}")
        return v, ty
