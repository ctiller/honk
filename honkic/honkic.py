"""honkic: Honk library source to Lean 4 (targets §5.1).

  honkic.py <out.lean> [--root <name>]... [--namespace <name>] <file.honk>...

The files are read as one package. With `--root`, only what the named
declarations need is written, and a declaration honkic cannot read is an
error only if one of them needs it; without, every declaration is written. Each function becomes a
Lean definition in `Honk.M` (honkic/Honk.lean): a parameter passed by
writable reference is passed as a value and returned after the function's
own results; statements become a `do` block; a `while` becomes a `for` over
`Honk.whileTurns` that ends in `Abort.fuel` if they run out, and a function
that calls itself a recursion on `Honk.callDepth`. honkic
and the Lean it writes are trusted (targets §5.4); honkic/gate.sh checks
them against Honk's own runs.
"""
import sys

from exprs import Exprs, constant
from htypes import INTS, is_int, lean_name, lean_type, literal, widen
from parse import HonkError, parse


class Globals:
    def __init__(self):
        self.enums, self.fields, self.consts, self.fns = {}, {}, {}, {}
        self.payloads = {}   # enum -> variant -> [(field, type)]
        self.recursive = set()   # functions that call themselves
        self.const_val, self.path_of, self.calls = {}, {}, {}
        self.decls, self.skipped, self.state = {}, {}, {}   # by name: what is written, unreadable, under way
        self.types_out, self.texts, self.fn_order = [], {}, []

    def need(self, name):
        """Has `name`'s declaration written, once, after what it names: types and constants in the
        order first needed, functions callees first."""
        if name in self.state:
            if self.state[name] == "doing":
                kind = self.decls[name][0][0][0]
                what = "recursion" if kind == "fn" else f"a {kind} that names itself"
                raise HonkError(f"{self.decls[name][0][1]}: honkic does not translate {what} ({name})")
            return
        if name not in self.decls:
            if name in self.skipped:
                raise HonkError(f"{self.skipped[name]} (needed: {name})")
            return
        if len(self.decls[name]) > 1:
            places = ", ".join(w for _, w in self.decls[name])
            raise HonkError(f"honkic does not translate overloads or like-named declarations ({name}: {places})")
        d, where = self.decls[name][0]
        self.state[name] = "doing"
        declare(self, d, where)
        self.state[name] = "done"

    def resolve(self, t, where):
        k = t[0]
        if k == "name":
            if t[1] in INTS:
                return INTS[t[1]]
            if t[1] == "bool":
                return ("Bool",)
            self.need(t[1])
            if t[1] in self.enums:
                return ("Enum", t[1])
            if t[1] in self.fields:
                return ("Struct", t[1])
            raise HonkError(f"{where}: honkic does not know the type {t[1]}")
        if k == "vec":
            return ("Vec", self.resolve(t[1], where))
        if k == "arr":
            return ("Arr", self.resolve(t[1], where), self.static(t[2], where))
        if k == "ref":
            return self.resolve(t[1], where)
        raise HonkError(f"{where}: honkic does not translate the type {t}")

    def static(self, e, where):
        """An array size: an integer known here."""
        if e[0] == "num":
            return e[1]
        if e[0] == "var":
            self.need(e[1])
            if e[1] in self.const_val:
                return self.const_val[e[1]]
        raise HonkError(f"{where}: an array size honkic cannot evaluate")


class Fn(Exprs):
    def __init__(self, g, name):
        self.g, self.fname = g, name
        self.out, self.depth, self.n = [], 1, 0
        self.env, self.scopes = {}, []
        self.refs, self.rets = [], []
        self.loops = []   # for each enclosing loop: the name of a while's done flag, or None

    def emit(self, line):
        self.out.append("  " * self.depth + line)

    def push(self):
        self.scopes.append(dict(self.env))

    def pop(self):
        self.env = self.scopes.pop()

    def declare(self, name, ty):
        self.n += 1
        lean = lean_name(name) if not any(v[0] == lean_name(name) for v in self.env.values()) else f"{name}_{self.n}"
        self.env[name] = (lean, ty)
        return lean

    def type_of(self, e):
        """e's type, with nothing written."""
        saved, self.out = self.out, []
        _, t = self.ex(e)
        self.out = saved
        return t

    # ---- places ----
    def store(self, target, value):
        """Writes the term `value` to the place `target` names."""
        k = target[0]
        if k == "var":
            if target[1] not in self.env:
                raise HonkError(f"{self.where()}: honkic cannot assign to {target[1]}")
            self.emit(f"{self.env[target[1]][0]} := {value}")
        elif k == "field":
            c, t = self.ex(target[1])
            self.store(target[1], f"{{ {c} with {lean_name(target[2])} := {value} }}")
        elif k == "index":
            c, t = self.ex(target[1])
            i = self.index_of(target[2])
            f = "setV" if t[0] == "Arr" else "setA"
            self.store(target[1], self.bind(f"Honk.{f} {c} {i} {value}"))
        else:
            raise HonkError(f"{self.where()}: honkic cannot assign to a {k}")

    # ---- statements ----
    def block(self, stmts):
        self.depth += 1
        self.push()
        mark = len(self.out)
        for st in stmts:
            self.stmt(st)
        if len(self.out) == mark:
            self.emit("pure ()")
        self.pop()
        self.depth -= 1

    def ret_line(self, values):
        parts = values + [self.env[r][0] for r in self.refs]
        if not parts:
            return "return ()"
        return "return " + (parts[0] if len(parts) == 1 else "(" + ", ".join(parts) + ")")

    def stmt(self, st):
        k = st[0]
        if k == "let":
            self.let(st)
        elif k == "assign":
            _, target, op, rhs, _ = st
            if op:
                c, t = self.ex(("bin", op, target, rhs))
                tt = self.type_of(target)
                self.store(target, widen(c, t, tt, self.where()) if is_int(t) else c)
            else:
                self.store(target, self.coerce(rhs, self.type_of(target)))
        elif k == "assign_all":
            c, t = self.ex(st[2])
            if t[0] != "Tuple" or len(t[1]) != len(st[1]):
                raise HonkError(f"{self.where()}: {len(st[1])} names for {t}")
            names = c[1:-1].split(", ")
            for target, name, ty in zip(st[1], names, t[1]):
                tt = self.type_of(target)
                self.store(target, widen(name, ty, tt, self.where()) if is_int(ty) else name)
        elif k == "expr":
            e = st[1]
            if e[0] == "method" and e[2] == "push":
                c, t = self.ex(e[1])
                if t[0] != "Vec":
                    raise HonkError(f"{self.where()}: push on {t}")
                self.store(e[1], f"({c}.push {self.coerce(e[3][0], t[1])})")
            elif e[0] in ("call", "matchx", "ifx"):
                self.ex(e)
            else:
                raise HonkError(f"{self.where()}: honkic does not translate this statement ({e[0]})")
        elif k == "if":
            c, t = self.ex(st[1])
            self.need(t, ("Bool",), st[1])
            if self.choose(c, st[2], st[3]):
                return
            self.emit(f"if {c} then")
            self.block(st[2])
            if st[3]:
                self.emit("else")
                self.block(st[3])
        elif k == "while":
            done = self.fresh("done")
            self.emit(f"let mut {done} := false")
            self.emit("for _ in Honk.whileTurns do")
            self.depth += 1
            c, t = self.ex(st[1])
            self.need(t, ("Bool",), st[1])
            self.emit(f"if !{c} then")
            self.emit(f"  {done} := true")
            self.emit("  break")
            self.depth -= 1
            self.loops.append(done)
            self.block(st[2])
            self.loops.pop()
            self.emit(f"if !{done} then")
            self.emit("  throw Honk.Abort.fuel")
        elif k == "for":
            _, v, rng, body, _ = st
            self.push()
            if rng[0] == "range":
                lo, hi = self.index_of(rng[1]), self.index_of(rng[2])
                name = self.declare(v, ("I", 64))
                self.emit(f"for {name} in Honk.irange {lo} {hi} do")
            else:
                c, t = self.ex(rng[1])
                if t[0] == "Arr":
                    c = f"{c}.toArray"
                elif t[0] != "Vec":
                    raise HonkError(f"{self.where()}: for over {t}")
                name = self.declare(v, t[1])
                self.emit(f"for {name} in {c} do")
            self.loops.append(None)
            self.block(body)
            self.loops.pop()
            self.pop()
        elif k == "assert":
            # with `runtime_check()` a false assertion performs Check::contract; otherwise it is ghost
            if st[2]:
                c, t = self.ex(st[1])
                self.need(t, ("Bool",), st[1])
                self.emit(f"if !{c} then")
                self.emit("  throw Honk.Abort.contract")
        elif k == "return":
            if len(st[1]) == 1 and not self.rets:
                # a block's last expression in a function without results: evaluated, its value dropped
                self.ex(st[1][0])
                self.emit(self.ret_line([]))
                return
            if len(st[1]) == 1 and len(self.rets) > 1:
                # `return f(...)`: the call's several results, each converted (language §7.1)
                c, t = self.ex(st[1][0])
                if t[0] != "Tuple" or len(t[1]) != len(self.rets):
                    raise HonkError(f"{self.where()}: returns {t}, declares {len(self.rets)} values")
                parts = [widen(x, xt, rt, self.where()) if is_int(xt) else x
                         for x, xt, rt in zip(c[1:-1].split(", "), t[1], self.rets)]
                self.emit(self.ret_line(parts))
                return
            if len(st[1]) != len(self.rets):
                raise HonkError(f"{self.where()}: returns {len(st[1])} values, declares {len(self.rets)}")
            self.emit(self.ret_line([self.coerce(v, t) for v, t in zip(st[1], self.rets)]))
        elif k == "break":
            if self.loops[-1]:
                self.emit(f"{self.loops[-1]} := true")
            self.emit("break")
        elif k == "continue":
            self.emit("continue")
        elif k == "match":
            c, t = self.ex(st[1])
            if t[0] != "Enum":
                raise HonkError(f"{self.where()}: honkic matches on enums only, not {t}")
            self.emit(f"match {c} with")
            for pats, body in st[2]:
                self.push()
                self.emit(self.arm_head(t[1], pats))
                self.block(body)
                self.pop()
        else:
            raise HonkError(f"{self.where()}: honkic does not translate the statement {k}")

    def choose(self, c, then, other):
        """An `if` whose blocks each only set one local, to a value that ends in no Check, is that
        local taking one value or the other: a term, not a branch of the computation. Whether it was."""
        if len(then) != 1 or len(other) > 1:
            return False
        values = []
        for st in then + other:
            if st[0] != "assign" or st[1][0] != "var" or st[1][1] not in self.env or st[1][1] != then[0][1][1]:
                return False
            saved, self.out = self.out, []
            target, op, rhs = st[1], st[2], st[3]
            tt = self.env[target[1]][1]
            if op:
                v, t = self.ex(("bin", op, target, rhs))
                v = widen(v, t, tt, self.where()) if is_int(t) else v
            else:
                v = self.coerce(rhs, tt)
            lines, self.out = self.out, saved
            if lines:
                return False
            values.append(v)
        name = self.env[then[0][1][1]][0]
        self.emit(f"{name} := if {c} then {values[0]} else {values[1] if other else name}")
        return True

    def let(self, st):
        _, names, ty, init, _, _ = st
        want = self.resolve(ty) if ty else None
        if len(names) > 1:
            c, t = self.ex(init)
            if t[0] != "Tuple" or len(t[1]) != len(names):
                raise HonkError(f"{self.where()}: {len(names)} names for {t}")
            for name, part, pt in zip(names, c[1:-1].split(", "), t[1]):
                if name != "_":
                    self.emit(f"let mut {self.declare(name, pt)} := {part}")
            return
        if init is None:
            c, t = "default", want
        elif want is not None:
            c, t = self.coerce(init, want), want
        else:
            c, t = self.ex(init)
        if names[0] == "_":
            return
        self.emit(f"let mut {self.declare(names[0], t)} : {lean_type(t)} := {c}")


def translate(paths, extra=(), roots=(), namespace=None):
    """The package at `paths` as Lean text; `extra` is (path, source) pairs read after it.

    With `roots`, only what those names need is written; otherwise every declaration is.
    """
    g = Globals()
    mods = [(p, parse(open(p, encoding="utf-8").read(), p)) for p in paths]
    mods += [(p, parse(src, p)) for p, src in extra]
    names = []
    for path, mod in mods:
        for d in mod:
            if d[0] == "namespace":
                namespace = namespace or d[1]
            elif d[0] == "skipped":
                g.skipped.setdefault(d[1], f"{path}:{d[-1]}: {d[2]}")
            else:
                g.decls.setdefault(d[1], []).append((d, f"{path}:{d[-1]}"))
                names.append(d[1])
    if not roots:
        for name in g.skipped:
            if name not in g.decls:
                raise HonkError(g.skipped[name])
    for name in roots or names:
        if name not in g.decls and name not in g.skipped:
            raise HonkError(f"honkic finds no declaration named {name}")
        g.need(name)
    out = ["import Honk", "", f"namespace {namespace}", "", "set_option linter.unusedVariables false", ""] + g.types_out
    for name in g.fn_order:
        out += g.texts[name] + [""]
    out.append(f"end {namespace}")
    return "\n".join(out) + "\n"


def declare(g, d, where):
    """Writes the declaration d, after whatever it names (Globals.need)."""
    out = []
    if d[0] == "enum":
        g.payloads[d[1]] = {v: [(f, g.resolve(t, where)) for f, t in fs] for v, fs in d[3].items()}
        g.enums[d[1]] = d[2]
        out.append(f"inductive {d[1]} where")
        for v in d[2]:
            fields = "".join(f" ({lean_name(f)} : {lean_type(t)})" for f, t in g.payloads[d[1]].get(v, []))
            out.append(f"  | {lean_name(v)}{fields}")
        out += ["  deriving DecidableEq, Repr, Inhabited", ""]
    elif d[0] == "struct":
        g.fields[d[1]] = {}
        g.path_of[d[1]] = where
        fields = {f: g.resolve(t, where) for f, t, _ in d[2]}
        out.append(f"structure {d[1]} where")
        for fname, _, default in d[2]:
            line = f"  {lean_name(fname)} : {lean_type(fields[fname])}"
            if default is not None:
                f = Fn(g, d[1])
                c = f.coerce(default, fields[fname])
                if f.out:
                    raise HonkError(f"{where}: a default whose value may end in a Check")
                line += f" := {c}"
            out.append(line)
        out += ["  deriving DecidableEq, Repr, Inhabited", ""]
        g.fields[d[1]] = fields
    elif d[0] == "const":
        ty = g.resolve(d[2], where)
        g.path_of[d[1]] = where
        f = Fn(g, d[1])
        c = f.coerce(d[3], ty)
        if f.out:
            raise HonkError(f"{where}: a constant whose value may end in a Check")
        g.consts[d[1]] = ty
        if d[3][0] == "num":
            g.const_val[d[1]] = d[3][1]
        out += [f"def {lean_name(d[1])} : {lean_type(ty)} := {c}", ""]
    elif d[0] == "fn":
        params = []
        for name, ty, mut in d[2]:
            mode = "ref" if ty[0] == "ref" and not ty[2] else ("var" if mut else "val")
            params.append((name, g.resolve(ty, where), mode))
        g.fns[d[1]] = (params, [g.resolve(t, where) for t in d[3]])
        g.path_of[d[1]] = where
        g.texts[d[1]] = function(g, d)
        g.fn_order.append(d[1])
    g.types_out += out


def function(g, d):
    _, name, params, rets, body, _ = d
    f = Fn(g, name)
    sig, rtypes = g.fns[name]
    f.rets = rtypes
    args = []
    for pname, pty, mode in sig:
        lean = f.declare(pname, pty)
        args.append(f"({lean} : {lean_type(pty)})")
        if mode == "ref":
            f.refs.append(pname)
        if mode != "val":
            f.emit(f"let mut {lean} := {lean}")
    result = rtypes + [f.env[r][1] for r in f.refs]
    rt = "Unit" if not result else lean_type(result[0]) if len(result) == 1 else lean_type(("Tuple", result))
    f.push()
    for st in body:
        f.stmt(st)
    if not body or body[-1][0] != "return":
        f.emit(f.ret_line([]) if not rtypes else "throw Honk.Abort.unreachable")
    f.pop()
    head = f"def {lean_name(name)} " + " ".join(args) + f" : Honk.M {rt} := do"
    if name not in g.recursive:
        return [head] + f.out
    # A function that calls itself is a recursion on the depth it has left, which Lean's kernel can
    # run; out of depth it is `Abort.fuel`, as a `while` out of turns is.
    names = " ".join(a[1:].split(" : ")[0] for a in args)
    return ([f"def {lean_name(name)}_rec (depth_ : Nat) " + " ".join(args) + f" : Honk.M {rt} :=",
             "  match depth_ with", "  | 0 => throw Honk.Abort.fuel", "  | depth_1 + 1 => do"]
            + ["  " + line for line in f.out]
            + ["", f"def {lean_name(name)} " + " ".join(args) + f" : Honk.M {rt} :=",
               f"  {lean_name(name)}_rec Honk.callDepth {names}"])


def main(argv):
    roots, namespace, paths = [], None, []
    rest = argv[2:]
    while rest:
        a = rest.pop(0)
        if a == "--root" and rest:
            roots.append(rest.pop(0))
        elif a == "--namespace" and rest:
            namespace = rest.pop(0)
        else:
            paths.append(a)
    if len(argv) < 3 or not paths:
        sys.exit(__doc__)
    try:
        text = translate(paths, roots=roots, namespace=namespace)
    except HonkError as e:
        sys.exit(f"honkic: {e}")
    with open(argv[1], "w", encoding="utf-8") as out:
        out.write(text)


if __name__ == "__main__":
    main(sys.argv)
