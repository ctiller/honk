"""Types of the subset and their Lean names (honkic/Honk.lean)."""
from parse import HonkError

INTS = {"u8": ("U", 8), "u16": ("U", 16), "u32": ("U", 32), "u64": ("U", 64),
        "i8": ("I", 8), "i16": ("I", 16), "i32": ("I", 32), "i64": ("I", 64)}
LEAN_WORDS = {"at", "from", "end", "do", "then", "else", "fun", "in", "let", "have", "show", "open", "section",
              "namespace", "def", "theorem", "match", "with", "if", "for", "where", "instance", "class", "structure",
              "inductive", "mut", "return", "try", "catch", "finally", "unless", "by", "using", "this", "default",
              "local", "private", "protected", "variable", "universe", "macro", "syntax", "notation", "deriving",
              "extends", "example", "axiom", "abbrev", "opaque", "partial", "unsafe", "import", "export", "prefix",
              "infix", "postfix", "true", "false", "Type", "Prop", "Sort", "calc", "suffices", "obtain", "set",
              "pure", "throw", "some", "none", "bind", "id", "not", "and", "or", "xor"}


def lean_name(name):
    return name + "_" if name in LEAN_WORDS else name


def is_int(t):
    return t[0] in ("U", "I")


def lean_type(t):
    k = t[0]
    if k in ("U", "I"):
        return f"(Honk.{k} {t[1]})"
    if k == "Bool":
        return "Bool"
    if k == "Unit":
        return "Unit"
    if k in ("Enum", "Struct"):
        return t[1]
    if k == "Vec":
        return f"(Array {lean_type(t[1])})"
    if k == "Arr":
        return f"(Vector {lean_type(t[1])} {t[2]})"
    if k == "Tuple":
        return "(" + " × ".join(lean_type(x) for x in t[1]) + ")"
    raise HonkError(f"honkic has no Lean type for {t}")


def widens(src, dst):
    """Whether src converts implicitly to dst (language §6.3)."""
    if src == dst:
        return True
    if not (is_int(src) and is_int(dst)):
        return False
    if src[0] == dst[0]:
        return src[1] < dst[1]
    return src[0] == "U" and dst[0] == "I" and src[1] < dst[1]


def widen(code, src, dst, where):
    if src == dst:
        return code
    if not widens(src, dst):
        raise HonkError(f"{where}: honkic finds no implicit conversion from {src} to {dst}")
    if src[0] == dst[0]:
        return f"(Honk.{src[0]}.widen {dst[1]} {code})"
    return f"(Honk.U.widenI {dst[1]} {code})"


def unify(a, b, where):
    if a == b:
        return a
    if widens(a, b):
        return b
    if widens(b, a):
        return a
    raise HonkError(f"{where}: honkic cannot unify {a} with {b}")


def literal(t, v):
    if t[0] == "U":
        return f"(Honk.U.lit {t[1]} {v})"
    return f"(Honk.I.lit {t[1]} ({v}))"
