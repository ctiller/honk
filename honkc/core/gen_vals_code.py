# Writes core_vals_code.honk (beside this file): Val records to bytes and
# back. Run it after a field is added to Val, Prov, Roots or List (the
# generated val_listed then fails to compile until it is): list the field
# in F with its default (read from honkc/demand/core*.honk, the structs'
# fields are checked against F).
import os, re
HERE = os.path.dirname(os.path.abspath(__file__))
DEMAND = os.path.join(HERE, "..", "demand")
SRC = "".join(open(os.path.join(DEMAND, f)).read() for f in sorted(os.listdir(DEMAND)) if f.startswith("core") and f.endswith(".honk"))

def fields(st):
    # The fields of core's `struct st`, declared defaults or not; a piece of
    # its body that is not a field stops the generator.
    m = re.search(r"^struct " + st + r" \{(.*?)\}$", SRC, re.M) or \
        re.search(r"^struct " + st + r" \{\n(.*?)^\}", SRC, re.S | re.M)
    body = re.sub(r"//[^\n]*", "", m.group(1))
    pieces, depth, cur = [], 0, ""
    for c in body:
        if c in "{([<":
            depth += 1
        elif c in "})]>":
            depth -= 1
        if c == "," and depth == 0:
            pieces.append(cur)
            cur = ""
        else:
            cur += c
    pieces.append(cur)
    out = []
    for piece in pieces:
        piece = " ".join(piece.split())
        if not piece:
            continue
        f = re.match(r"^(?:(?:let|const|spec|pub|tracked)\s+)*(\w+)\s*:\s*([\w:]+)", piece)
        assert f, (st, piece)
        out.append((f.group(1), f.group(2)))
    return out

VAL, PROV, ROOTS, LIST = fields("Val"), fields("Prov"), fields("Roots"), fields("List")

def leaves(flds, pre):
    out = []
    for n, t in flds:
        sub = {"Prov": PROV, "Roots": ROOTS, "List": LIST}.get(t)
        out += leaves(sub, pre + n + ".") if sub else [(pre + n, t)]
    return out

F = [  # (path, kind, default)  kinds: i=i64 b=bool f=f64 k=ConstKind
 ("ty","i","-1"),("prov.writable","b","false"),("prov.roots.alts.first","i","0"),("prov.roots.alts.n","i","0"),
 ("lvalue","b","false"),("ival","i","0"),("ck","k","None"),("nonneg","b","false"),("strlit","b","false"),
 ("prov.reached","i","-1"),("prov.const_path","b","false"),("holder_views.first","i","0"),("holder_views.n","i","-1"),
 ("contents.alts.first","i","0"),("contents.alts.n","i","0"),("constfrom","i","-1"),("nonnegfrom","i","-1"),
 ("prov.roots.unknown","b","false"),("prov.byte_view","b","false"),("prov.fresh_view","b","false"),("prov.reusable","i","0"),
 ("uns","b","false"),("fval","f","0"),("fval32","f","0"),("has_fval32","b","false"),("emptyarr","b","false"),
 ("fresharray","b","false"),("emptybranches","b","false"),("isnull","b","false"),("unsized_param","i","-1"),
 ("unsized","b","false"),("litfloat","b","false"),("litint","b","false"),("litelems","b","false"),("litlo","i","0"),
 ("lithi","i","0"),("flexint","b","false"),("notconst","b","false"),("isvarint","b","false"),("pointee","b","false"),
 ("slot_prov","i","-1"),("hasslot","b","false"),("held_prov","i","-1"),("hasheld","b","false"),("storagebranches","b","false"),
 ("implicitcopy","i","-1"),("refcopies.first","i","0"),("refcopies.n","i","0"),("joinslice","b","false"),
 ("joinhasslice","b","false"),("join_id","i","-1"),("contents.unknown","b","false"),("holderset","b","false"),
 ("holderfrom","i","-1"),("fnv","i","-1"),
]
assert len(F) == len(set(p for p,_,_ in F)) and len(F) <= 64, len(F)
# Every leaf field of Val is in F, as its kind: one F misses is never stored.
KIND = {"i64": "i", "i32": "i", "bool": "b", "f64": "f", "ConstKind": "k"}
LEAVES = dict(leaves(VAL, ""))
assert set(LEAVES) == set(p for p, _, _ in F), (set(LEAVES) ^ set(p for p, _, _ in F))
for p, k, d in F:
    assert KIND[LEAVES[p]] == k, (p, LEAVES[p], k)
def nondef(p,k,d):
    if k=="i": return f"v.{p} != {d}"
    if k=="b": return f"v.{p}" if d=="false" else f"!v.{p}"
    if k=="f": return f"binary::bits_of_f64(v.{p}) != 0"
    if k=="k": return f"v.{p} != ConstKind.{d}"
out=[]
w=out.append
DEF = {p: d for p, k, d in F}

def lit(st, pre, ind, base=False):
    flds = {"Val": VAL, "Prov": PROV, "Roots": ROOTS, "List": LIST}[st]
    sp = "    " * (ind + 1)
    parts = []
    for n, t in flds:
        if t in ("Prov", "Roots", "List"):
            parts.append(f"{sp}{n}: {lit(t, pre + n + '.', ind + 1, base)},")
        elif base:
            d = DEF[pre + n]
            d = {"f": "0.0", "k": "ConstKind." + d}.get(dict((q, k) for q, k, _ in F)[pre + n], d)
            parts.append(f"{sp}{n}: {d},")
        else:
            parts.append(f"{sp}{n}: v.{pre}{n},")
    return f"{st} {{\n" + "\n".join(parts) + "\n" + "    " * ind + "}"
w("""// Val records as bytes (core_vals.honk): a varint mask of the fields that
// differ from val_base(), then each such field that is not a bool, in
// the mask's order: an i64 zigzagged, an f64's bits, a ConstKind's index;
// all varints. A bool field's mask bit is its value flipped from the
// default. Generated with the field list in one place: a field missing
// here would be lost, so every field of Val, Prov, Roots and List is
// listed (""" + str(len(F)) + """).
namespace core;
import binary;
import .core;
import demand.core;

fn vb_put(x: u64) {
    var u = x;
    while u >= 128 {
        Core::val_buf().push(((u & 127) | 128) as! u8);
        u >>= 7;
    }
    Core::val_buf().push(u as! u8);
}

fn vb_puti(x: i64) {
    let u = x as! u64;
    var sign: u64 = 0;
    if x < 0 {
        sign = 0xffffffffffffffff;
    }
    vb_put((u << 1) ^ sign);
}

fn vb_get(p: i64&) -> u64 {
    var x: u64 = 0;
    var s: u64 = 0;
    loop {
        let b = Core::val_bytes()[p] as u64;
        p = p + 1;
        x |= (b & 127) << s;
        if b < 128 {
            return x;
        }
        s += 7;
    }
}

fn vb_geti(p: i64&) -> i64 {
    let z = vb_get(p);
    let h = (z >> 1) as! i64;
    if (z & 1) != 0 {
        return ~h;
    }
    return h;
}

// v field by field: a field of Val, Prov, Roots or List without a
// declared default that this does not name fails to compile (and
// gen_vals_code.py refuses to write this file while its field list misses
// any field, defaulted or not).
fn val_listed(v: Val) -> Val {
    return """ + lit("Val", "", 1) + """;
}

// v's bytes, in Core::val_buf() (cleared first).
fn val_encode(v0: Val) {
    let v = val_listed(v0);
    Core::clear_val_buf();
    var m: u64 = 0;""")
for i,(p,k,d) in enumerate(F):
    w(f"    if {nondef(p,k,d)} {{\n        m |= {hex(1<<i)};\n    }}")
w("    vb_put(m);")
for i,(p,k,d) in enumerate(F):
    if k=="b": continue
    if k=="i": e=f"vb_puti(v.{p});"
    elif k=="f": e=f"vb_put(binary::bits_of_f64(v.{p}));"
    elif k=="k": e=f"vb_put(match v.{p} {{\n            None => 0,\n            Int => 1,\n            Flt => 2,\n        }});"
    w(f"    if (m & {hex(1<<i)}) != 0 {{\n        {e}\n    }}")
w("}\n\n// The Val every field of which is its default here, which is what a field\n// left out of the bytes reads as.\nfn val_base() -> Val {\n    return " + lit("Val", "", 1, True) + ";\n}")
w("\n// The Val whose bytes start at Core::val_bytes()[at].\nfn val_decode(at: i64) -> Val {\n    var p = at;\n    var v = val_base();\n    let m = vb_get(p);")
for i,(p,k,d) in enumerate(F):
    if k=="b": e=f"v.{p} = {'true' if d=='false' else 'false'};"
    elif k=="i" and LEAVES[p]=="i32": e=f"v.{p} = vb_geti(p) as i32 by runtime_check();"
    elif k=="i": e=f"v.{p} = vb_geti(p);"
    elif k=="f": e=f"v.{p} = binary::f64_of_bits(vb_get(p));"
    elif k=="k": e=f"let c = vb_get(p);\n        v.{p} = if c == 1 {{\n            ConstKind.Int\n        }} else if c == 2 {{\n            ConstKind.Flt\n        }} else {{\n            ConstKind.None\n        }};"
    w(f"    if (m & {hex(1<<i)}) != 0 {{\n        {e}\n    }}")
w("    return v;\n}")
open(os.path.join(HERE, "core_vals_code.honk"),"w").write("\n".join(out)+"\n")
print(len(F))
