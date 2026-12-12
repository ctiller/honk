"""Honk source (the library subset honkic takes) to a tree.

The subset is what `machine/x64` is written in (machine/README.md): plain
enums, structs, constants, and functions whose state is threaded by
reference; no capabilities, generics, handlers or nested functions. What is
outside it is an error naming the place, never skipped.

A node is a tuple whose first item is its kind.
"""
import re

KEYWORDS = {"namespace", "import", "let", "var", "fn", "enum", "struct", "root", "if", "else", "while", "for", "in",
            "return", "break", "continue", "match", "as", "true", "false", "const", "from"}
TOKEN = re.compile(r"""
    (?P<ws>\s+|//[^\n]*)
  | (?P<num>0x[0-9a-fA-F_]+|0b[01_]+|[0-9][0-9_]*)
  | (?P<char>'(?:\\.|[^'\\])')
  | (?P<str>"(?:\\.|[^"\\])*")
  | (?P<id>[A-Za-z_][A-Za-z0-9_]*)
  | (?P<op>\.\.|::|->|=>|<<=|>>=|\+\+|--|&&|\|\||==|!=|<=|>=|<<|>>|\+=|-=|\*=|/=|%=|&=|\|=|\^=|[-+*/%&|^~!<>=.,;:(){}\[\]?])
""", re.X)


class HonkError(Exception):
    pass


def lex(src, path):
    out, pos, line = [], 0, 1
    while pos < len(src):
        m = TOKEN.match(src, pos)
        if not m:
            raise HonkError(f"{path}:{line}: honkic does not read {src[pos:pos + 20]!r}")
        kind = m.lastgroup
        text = m.group(kind)
        if kind != "ws":
            out.append((kind, text, line))
        line += text.count("\n")
        pos = m.end()
    out.append(("eof", "", line))
    return out


class Parser:
    def __init__(self, src, path):
        self.t, self.i, self.path = lex(src, path), 0, path
        self.fn_tail = False   # the block being read is a function's body: its tail is its result
        self.no_struct = False   # in a condition: `Name {` begins the block, not a literal

    def peek(self, k=0):
        return self.t[self.i + k]

    def at(self, text):
        return self.peek()[1] == text and self.peek()[0] in ("op", "id")

    def fail(self, what):
        k, text, line = self.peek()
        raise HonkError(f"{self.path}:{line}: honkic does not read {what} (at {text!r})")

    def eat(self, text):
        if not self.at(text):
            self.fail(f"what stands where {text!r} should")
        self.i += 1

    def opt(self, text):
        if self.at(text):
            self.i += 1
            return True
        return False

    def ident(self):
        k, text, _ = self.peek()
        if k != "id" or text in KEYWORDS:
            self.fail("a name")
        self.i += 1
        return text

    # ---- types ----
    def type(self):
        const = self.opt("const")
        name = self.ident()
        while self.opt("::"):
            name = self.ident()   # (a package prefix: the name is the last word)
        t = ("name", name)
        while self.at("["):
            self.i += 1
            if self.opt("]"):
                t = ("vec", t)   # T[]: owned, sized by its initializer
            elif self.at(">") and self.peek(1)[1] == "..":
                self.i += 2
                self.opt("<")
                self.eat("]")
                t = ("vec", t)   # T[>..], T[>..<]: growable
            elif self.opt(":"):
                self.eat("]")
                t = ("vec", t)   # T[:]: a slice, read as its elements
            else:
                n = self.expr()
                self.eat("]")
                t = ("arr", t, n)
        if self.opt("&"):
            t = ("ref", t, const)
        return t

    # ---- declarations ----
    def module(self):
        """The declarations; one honkic cannot read is ("skipped", name, why, line), an error only if needed."""
        decls = []
        while self.peek()[0] != "eof":
            start = self.i
            try:
                decls += self.declaration()
            except HonkError as e:
                self.i = start
                decls.append(("skipped", self.skip_declaration(), str(e), self.t[start][2]))
        return decls

    def skip_declaration(self):
        """Past one top-level declaration: to its `;` or the `}` that closes its first block. Its name."""
        name, depth = None, 0
        words = []
        while self.peek()[0] != "eof":
            k, text, _ = self.peek()
            self.i += 1
            if k == "id" and depth == 0 and len(words) < 6:
                words.append(text)
            if text in "{([" and k == "op":
                depth += 1
            elif text in "})]" and k == "op":
                depth -= 1
                if depth == 0 and text == "}":
                    self.opt(";")
                    break
            elif text == ";" and depth == 0:
                break
        for i, w in enumerate(words):
            if w in ("fn", "struct", "enum", "let", "proof", "capability", "handler") and i + 1 < len(words):
                name = words[i + 1]
        return name or (words[0] if words else "?")

    def declaration(self):
        decls = []
        if True:
            line = self.peek()[2]
            if self.opt("namespace"):
                decls.append(("namespace", self.ident(), line))
                self.eat(";")
            elif self.opt("import"):
                while not self.opt(";"):
                    self.i += 1
            elif self.opt("let"):
                name = self.ident()
                self.eat(":")
                ty = self.type()
                self.eat("=")
                decls.append(("const", name, ty, self.expr(), line))
                self.eat(";")
            elif self.opt("enum"):
                name = self.ident()
                self.eat("{")
                vs, payloads = [], {}
                while not self.opt("}"):
                    v = self.ident()
                    vs.append(v)
                    if self.at("("):
                        self.fail("an enum variant with a positional payload")
                    if self.opt("{"):
                        # a variant's payload: named fields
                        fs = []
                        while not self.opt("}"):
                            f = self.ident()
                            self.eat(":")
                            fs.append((f, self.type()))
                            self.opt(",")
                        payloads[v] = fs
                    self.opt(",")
                decls.append(("enum", name, vs, payloads, line))
            elif self.at("struct") or self.at("root"):
                self.opt("root")
                self.eat("struct")
                name = self.ident()
                self.eat("{")
                fs = []
                while not self.opt("}"):
                    f = self.ident()
                    self.eat(":")
                    ty = self.type()
                    default = self.expr() if self.opt("=") else None
                    fs.append((f, ty, default))
                    self.opt(",")
                decls.append(("struct", name, fs, line))
            elif self.opt("fn"):
                decls.append(self.function(line))
            else:
                self.fail("this declaration")
        return decls

    def function(self, line):
        name = self.ident()
        self.eat("(")
        params = []
        while not self.opt(")"):
            mut = self.opt("var")
            p = self.ident()
            self.eat(":")
            params.append((p, self.type(), mut))
            self.opt(",")
        rets = []
        if self.opt("->"):
            rets.append(self.type())
            while self.opt(","):
                rets.append(self.type())
        if not self.at("{"):
            self.fail("a function's row, contract or missing body")
        self.fn_tail = True
        stmts, tail = self.block_any()
        self.fn_tail = False
        if tail is not None:
            stmts.append(("return", [tail], line))
        return ("fn", name, params, rets, stmts, line)

    # ---- statements ----
    def block_any(self):
        """`{ stmt* [expr] }`: the statements, and the tail expression or None."""
        self.eat("{")
        saved, self.no_struct = self.no_struct, False
        stmts, tail = [], None
        while not self.opt("}"):
            st = self.stmt()
            if st[0] == "tail":
                tail = st[1]
                self.eat("}")
                break
            stmts.append(st)
        self.no_struct = saved
        return stmts, tail

    def block(self):
        stmts, tail = self.block_any()
        if tail is not None:
            stmts.append(("return", [tail], self.peek()[2]) if self.fn_tail else self.fail("a block that ends in a value here"))
        return stmts

    def cond(self):
        saved, self.no_struct = self.no_struct, True
        e = self.expr()
        self.no_struct = saved
        return e

    def stmt(self):
        line = self.peek()[2]
        if self.at("let") or self.at("var"):
            mut = self.peek()[1] == "var"
            self.i += 1
            names = [self.ident()]
            while self.opt(","):
                names.append(self.ident())
            ty = self.type() if self.opt(":") else None
            init = self.expr() if self.opt("=") else None
            self.eat(";")
            return ("let", names, ty, init, mut, line)
        if self.opt("if"):
            st = self.if_rest(line)
            if st[0] == "ifx":
                if self.at("}"):
                    return ("tail", st)
                self.fail("an if with values that is not its block's last")
            return st
        if self.opt("while"):
            c = self.cond()
            return ("while", c, self.block(), line)
        if self.opt("for"):
            v = self.ident()
            self.eat("in")
            lo = self.cond_range()
            return ("for", v, lo, self.block(), line)
        if self.opt("return"):
            vals = []
            if not self.at(";"):
                vals.append(self.expr())
                while self.opt(","):
                    vals.append(self.expr())
            self.eat(";")
            return ("return", vals, line)
        if self.at("assert"):
            self.i += 1
            c = self.expr()
            self.eat(";")
            checked = False
            if self.opt("by"):
                # `by { runtime_check(); }`: checked where it runs (proofs §4.1); other evidence is a proof
                self.eat("{")
                depth, words = 1, []
                while depth:
                    k, text, _ = self.peek()
                    self.i += 1
                    depth += (text == "{") - (text == "}")
                    words.append(text)
                checked = "runtime_check" in words
            return ("assert", c, checked, line)
        if self.opt("break"):
            self.eat(";")
            return ("break", line)
        if self.opt("continue"):
            self.eat(";")
            return ("continue", line)
        if self.at("match"):
            e = self.primary()
            if self.at("}") and any(t is not None for _, (_, t) in e[2]):
                return ("tail", e)
            self.opt(";")
            return ("match", e[1], [(pats, stmts + ([("expr", t, line)] if t is not None else [])) for pats, (stmts, t) in e[2]], line)
        e = self.expr()
        if self.at(","):
            # `a, b = f(...);`: each name takes one of the call's results
            targets = [e]
            while self.opt(","):
                targets.append(self.expr())
            self.eat("=")
            rhs = self.expr()
            self.eat(";")
            return ("assign_all", targets, rhs, line)
        for op in ("=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>="):
            if self.opt(op):
                rhs = self.expr()
                self.eat(";")
                return ("assign", e, op[:-1], rhs, line)
        if self.opt("++") or self.opt("--"):
            op = "+" if self.t[self.i - 1][1] == "++" else "-"
            self.eat(";")
            return ("assign", e, op, ("num", 1), line)
        if self.at("}"):
            return ("tail", e)
        self.eat(";")
        return ("expr", e, line)

    def cond_range(self):
        saved, self.no_struct = self.no_struct, True
        lo = self.expr()
        r = ("range", lo, self.expr()) if self.opt("..") else ("each", lo)
        self.no_struct = saved
        return r

    def if_rest(self, line):
        """An `if` statement, or ("ifx", cond, (stmts, tail), (stmts, tail)) where its blocks end in values."""
        c = self.cond()
        fn_tail, self.fn_tail = self.fn_tail, False
        then, t1 = self.block_any()
        other, t2 = [], None
        if self.opt("else"):
            if self.opt("if"):
                nested = self.if_rest(self.peek()[2])
                if nested[0] == "ifx":
                    t2 = nested
                else:
                    other = [nested]
            else:
                other, t2 = self.block_any()
        self.fn_tail = fn_tail
        if t1 is not None or t2 is not None:
            if t1 is None or t2 is None:
                self.fail("an if one of whose blocks ends in a value and the other does not")
            return ("ifx", c, (then, t1), (other, t2))
        return ("if", c, then, other, line)

    # ---- expressions ----
    LEVELS = [["||"], ["&&"], ["==", "!=", "<", "<=", ">", ">="], ["|"], ["^"], ["&"], ["<<", ">>"], ["+", "-"],
              ["*", "/", "%"]]

    def expr(self, level=0):
        if level == len(self.LEVELS):
            return self.cast()
        e = self.expr(level + 1)
        while self.peek()[0] == "op" and self.peek()[1] in self.LEVELS[level]:
            op = self.peek()[1]
            self.i += 1
            e = ("bin", op, e, self.expr(level + 1))
        return e

    def cast(self):
        e = self.unary()
        while self.at("as"):
            self.i += 1
            wrap = self.opt("!")
            e = ("cast", e, self.type(), wrap)
        return e

    def unary(self):
        for op in ("!", "-", "~"):
            if self.opt(op):
                return ("un", op, self.unary())
        return self.postfix()

    def postfix(self):
        e = self.primary()
        while True:
            if self.opt("."):
                f = self.ident()
                if self.at("("):
                    e = ("method", e, f, self.args())
                elif self.at("{") and not self.no_struct and f[0].isupper() and e[0] == "var" and e[1][0].isupper():
                    # `Enum.Variant { field: value, ... }`
                    e = ("variant", e[1], f, self.fields())
                else:
                    e = ("field", e, f)
            elif self.opt("["):
                if self.opt(".."):
                    hi = None if self.at("]") else self.expr()
                    self.eat("]")
                    e = ("slice", e, None, hi)
                else:
                    i = self.expr()
                    if self.opt(".."):
                        hi = None if self.at("]") else self.expr()
                        self.eat("]")
                        e = ("slice", e, i, hi)
                    else:
                        self.eat("]")
                        e = ("index", e, i)
            else:
                return e

    def fields(self):
        """`{ field: value, ... }`."""
        self.eat("{")
        fs = []
        while not self.opt("}"):
            f = self.ident()
            self.eat(":")
            fs.append((f, self.expr()))
            self.opt(",")
        return fs

    def pattern(self):
        """A match arm's pattern: a variant's name, then a name for its payload where it has one."""
        v = self.ident()
        k, text, _ = self.peek()
        if k == "id" and text not in KEYWORDS:
            return (v, self.ident())
        return (v, None)

    def args(self):
        self.eat("(")
        out = []
        while not self.opt(")"):
            out.append(self.expr())
            self.opt(",")
        return out

    def primary(self):
        k, text, _ = self.peek()
        if k == "num":
            self.i += 1
            return ("num", int(text.replace("_", ""), 0))
        if k == "char":
            self.i += 1
            body = text[1:-1]
            return ("num", ord(body.encode().decode("unicode_escape")))
        if self.opt("true"):
            return ("bool", True)
        if self.opt("false"):
            return ("bool", False)
        if self.opt("("):
            e = self.expr()
            self.eat(")")
            return e
        if self.opt("["):
            if self.opt("]"):
                return ("list", [])
            first = self.expr()
            if self.opt(";"):
                n = self.expr()
                self.eat("]")
                return ("fill", first, n)
            items = [first]
            while self.opt(","):
                if self.at("]"):
                    break
                items.append(self.expr())
            self.eat("]")
            return ("list", items)
        if self.opt("if"):
            e = self.if_rest(self.peek()[2])
            if e[0] != "ifx":
                self.fail("an if without values where a value is wanted")
            return e
        if self.opt("match"):
            e = self.cond()
            self.eat("{")
            arms = []
            fn_tail, self.fn_tail = self.fn_tail, False
            while not self.opt("}"):
                pats = [self.pattern()]
                while self.opt("|") or self.opt(","):
                    pats.append(self.pattern())
                self.eat("=>")
                arms.append((pats, self.block_any() if self.at("{") else ([], self.expr())))
                self.opt(",")
            self.fn_tail = fn_tail
            return ("matchx", e, arms)
        if k == "id" and text not in KEYWORDS:
            name = self.ident()
            while self.opt("::"):
                name = self.ident()
            if self.at("(") :
                return ("call", name, self.args())
            if self.at("{") and not self.no_struct and name[0].isupper():
                return ("struct", name, self.fields())
            return ("var", name)
        self.fail("this expression")


def parse(src, path):
    return Parser(src, path).module()
