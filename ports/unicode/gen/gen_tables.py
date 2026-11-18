#!/usr/bin/env python3
# Generates ports/unicode/tables.bin from the Unicode Character Database,
# deriving every property the way utf8proc 2.10.0's data/data_generator.jl
# does, so the Honk port matches libutf8proc table for table.
#
# Usage: python3 -I ports/unicode/gen/gen_tables.py <ucd-dir> <out tables.bin>
# `python3 -I ports/oracles.py ucd` fetches the pinned UCD into build/oracles/ucd-16.0.0.
# <ucd-dir> holds these 16.0.0 files, from https://www.unicode.org/Public/16.0.0/ucd/
# (GraphemeBreakProperty.txt under auxiliary/, emoji-data.txt under emoji/):
#   UnicodeData.txt DerivedCoreProperties.txt CompositionExclusions.txt
#   CaseFolding.txt EastAsianWidth.txt GraphemeBreakProperty.txt emoji-data.txt
#
# Layout (all integers little-endian):
#   text header: '#' lines naming the UCD version and each input's SHA-256, then NUL,
#     zero-padded to a multiple of 8 bytes;
#   u32[10]: magic 'UCDT', format 1, block shift, stage1 count, stage2 count,
#     property count, property record size, sequence count, composition pair count, 0;
#   u16 stage1[0x110000 >> shift]: page number of each block;
#   u16 stage2[]: property index of each code point, page * block + low bits;
#   property records (24 bytes each; record 0 is unassigned code points):
#     u8 category, combining class, bidi class, decomposition type, flags
#        (1 bidi_mirrored, 2 comp_exclusion, 4 ignorable, 8 control_boundary,
#         16 ambiguous_width, 32 comb_issecond), charwidth, boundclass, indic conjunct break;
#     u16 decomposition offset, u8 length; u16 casefold offset, u8 length;
#     u16 upper, lower, title offsets (0xffff = none, length 1);
#     u16 composition index (0xffff = none), u8 composition count, u8 0;
#   u32 sequences[]: code points the offsets index;
#   u32 pairs[2 * n]: (second, composed) for each first character's pairs, seconds ascending.

import hashlib
import os
import re
import struct
import sys

UCD_VERSION = "16.0.0"
SHIFT = 7  # 128-code-point blocks, the smallest table; tables.honk assumes it
INPUTS = ["UnicodeData.txt", "DerivedCoreProperties.txt", "CompositionExclusions.txt",
          "CaseFolding.txt", "EastAsianWidth.txt", "GraphemeBreakProperty.txt", "emoji-data.txt"]

CATEGORIES = ["Cn", "Lu", "Ll", "Lt", "Lm", "Lo", "Mn", "Mc", "Me", "Nd", "Nl", "No", "Pc", "Pd",
              "Ps", "Pe", "Pi", "Pf", "Po", "Sm", "Sc", "Sk", "So", "Zs", "Zl", "Zp", "Cc", "Cf",
              "Cs", "Co"]
BIDI = ["", "L", "LRE", "LRO", "R", "AL", "RLE", "RLO", "PDF", "EN", "ES", "ET", "AN", "CS",
        "NSM", "BN", "B", "S", "WS", "ON", "LRI", "RLI", "FSI", "PDI"]
DECOMP = ["", "FONT", "NOBREAK", "INITIAL", "MEDIAL", "FINAL", "ISOLATED", "CIRCLE", "SUPER",
          "SUB", "VERTICAL", "WIDE", "NARROW", "SMALL", "SQUARE", "FRACTION", "COMPAT"]
BOUND = ["START", "OTHER", "CR", "LF", "CONTROL", "EXTEND", "L", "V", "T", "LV", "LVT",
         "REGIONAL_INDICATOR", "SPACINGMARK", "PREPEND", "ZWJ", "E_BASE", "E_MODIFIER",
         "GLUE_AFTER_ZWJ", "E_BASE_GAZ", "EXTENDED_PICTOGRAPHIC", "E_ZWG"]
ICB = {"NONE": 0, "LINKER": 1, "CONSONANT": 2, "EXTEND": 3}

RANGE_RE = re.compile(r"^([0-9A-F]+)(\.\.([0-9A-F]+))? +; +([^#]+)")


def read_lines(path):
    with open(path, encoding="utf-8") as f:
        return f.read().split("\n")


def hex_ranges(path):
    out = []
    for line in read_lines(path):
        m = RANGE_RE.match(line)
        if m:
            i = int(m[1], 16)
            j = int(m[3], 16) if m[3] else i
            out.append((range(i, j + 1), m[4].rstrip()))
    return out


def codepoints(ranges, desc):
    return {c for r, d in ranges if d == desc for c in r}


def main():
    ucd, out_path = sys.argv[1], sys.argv[2]
    p = lambda name: os.path.join(ucd, name)

    derived = hex_ranges(p("DerivedCoreProperties.txt"))
    ignorable = codepoints(derived, "Default_Ignorable_Code_Point")
    uppercase = codepoints(derived, "Uppercase")
    lowercase = codepoints(derived, "Lowercase")
    icb = {}
    for name in ("Linker", "Consonant", "Extend"):
        for c in codepoints(derived, "InCB; " + name):
            icb[c] = ICB[name.upper()]

    bound = {}
    for r, d in hex_ranges(p("GraphemeBreakProperty.txt")):
        for c in r:
            bound[c] = BOUND.index(d.upper())
    for r, d in hex_ranges(p("emoji-data.txt")):
        if d == "Extended_Pictographic":
            for c in r:
                bound[c] = BOUND.index("EXTENDED_PICTOGRAPHIC")
        elif d == "Emoji_Modifier":
            for c in r:
                bound[c] = BOUND.index("EXTEND")

    excl_text = open(p("CompositionExclusions.txt"), encoding="utf-8").read()

    def exclusions(pattern):
        section = re.search(pattern, excl_text, re.S).group(0)
        return {int(m[1], 16) for m in (re.match(r"^([0-9A-F]+) +#", l, re.I) for l in section.split("\n")) if m}

    excluded = exclusions(r"# \(1\) Script Specifics.*?# Total code points:") | \
        exclusions(r"# \(2\) Post Composition Version precomposed characters.*?# Total code points:")

    casefold = {}
    for line in read_lines(p("CaseFolding.txt")):
        m = re.match(r"^([0-9A-F]+); [CF]; ([0-9A-F ]+);", line, re.I)
        if m:
            casefold[int(m[1], 16)] = [int(x, 16) for x in m[2].split()]

    ea = {}
    for r, d in hex_ranges(p("EastAsianWidth.txt")):
        w = 2 if d in ("W", "F") else 1 if d in ("Na", "H") else -1 if d == "A" else None
        if w is not None:
            for c in r:
                ea[c] = w

    # UnicodeData.txt, with First/Last ranges expanded.
    chars = []
    pending = None
    for line in read_lines(p("UnicodeData.txt")):
        if not line:
            continue
        f = line.split(";")
        code = int(f[0], 16)
        dm = f[5]
        dtype = None
        if dm.startswith("<"):
            dtype, dm = dm[1:].split(">", 1)
        c = dict(code=code, name=f[1], cat=f[2], ccc=int(f[3]), bidi=f[4],
                 dtype=dtype.upper() if dtype is not None else None,
                 dmap=[int(x, 16) for x in dm.split()] or None, mirrored=f[9] == "Y")
        up, lo, ti = f[12], f[13], f[14]
        # utf8proc issue #130 (upper ß is ẞ) and #195 (a cased letter without a mapping maps to itself).
        c["upper"] = int(up, 16) if up else 0x1E9E if code == 0xDF else code if not lo and code in lowercase else None
        c["lower"] = int(lo, 16) if lo else code if not up and code in uppercase else None
        c["title"] = int(ti, 16) if ti else 0x1E9E if code == 0xDF else None
        if c["name"].endswith(", First>"):
            pending = c
            continue
        if pending is not None:
            assert c["name"].endswith(", Last>")
            for i in range(pending["code"], code + 1):
                chars.append(dict(pending, code=i))
            pending = None
        else:
            chars.append(c)
    by_code = {c["code"]: c for c in chars}

    def width(code, cat):
        w = 1
        if cat in ("Mn", "Mc", "Me", "Zl", "Zp", "Cc", "Cf", "Cs"):
            w = 0
        e = ea.get(code)
        if e is not None:
            w = 1 if e < 0 else e
        if cat == "Mn":
            w = 0
        if code == 0xAD:
            w = 1
        elif code in (0x2028, 0x2029):
            w = 0
        return w

    comb = {}
    issecond = set()
    for c in chars:
        dm = c["dmap"]
        if c["dtype"] is None and dm and len(dm) == 2 and by_code[dm[0]]["ccc"] == 0 and c["code"] not in excluded:
            comb.setdefault(dm[0], {})[dm[1]] = c["code"]
            issecond.add(dm[1])
    comb_index, pairs = {}, []
    for first in sorted(comb):
        comb_index[first] = len(pairs)
        for second in sorted(comb[first]):
            pairs.append((second, comb[first][second]))

    seqs, seq_at = [], {}

    def seq(cps):
        if cps is None:
            return 0xFFFF, 0
        key = tuple(cps)
        if key not in seq_at:
            seq_at[key] = len(seqs)
            seqs.extend(cps)
        assert seq_at[key] < 0xFFFF and len(cps) < 256
        return seq_at[key], len(cps)

    def single(cp):
        return seq(None if cp is None else [cp])[0]

    def record(c):
        code = c["code"]
        flags = (c["mirrored"] * 1 | (code in excluded) * 2 | (code in ignorable) * 4 |
                 (c["cat"] in ("Zl", "Zp", "Cc", "Cf") and code not in (0x200C, 0x200D)) * 8 |
                 (ea.get(code, 0) < 0) * 16 | (code in issecond) * 32)
        d_off, d_len = seq(c["dmap"])
        f_off, f_len = seq(casefold.get(code))
        ci = comb_index.get(code)
        n = len(comb[code]) if ci is not None else 0
        assert n < 32
        return struct.pack("<8BHBHBHHHHBB", CATEGORIES.index(c["cat"]), c["ccc"], BIDI.index(c["bidi"]),
                           DECOMP.index(c["dtype"]) if c["dtype"] else 0, flags, width(code, c["cat"]),
                           bound.get(code, 1), icb.get(code, 0), d_off, d_len, f_off, f_len,
                           single(c["upper"]), single(c["lower"]), single(c["title"]),
                           0xFFFF if ci is None else ci, n, 0)

    default = struct.pack("<8BHBHBHHHHBB", 0, 0, 0, 0, 0, 1, 1, 0, 0xFFFF, 0, 0xFFFF, 0,
                          0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF, 0, 0)
    records, rec_at = [default], {}
    index = [0] * 0x110000
    for c in chars:
        r = record(c)
        if r not in rec_at:
            rec_at[r] = len(records)
            records.append(r)
        index[c["code"]] = rec_at[r]
    assert len(records) < 0x10000

    size = 1 << SHIFT
    pages, page_at, stage1 = [], {}, []
    for b in range(0, 0x110000, size):
        page = tuple(index[b:b + size])
        if page not in page_at:
            page_at[page] = len(pages)
            pages.append(page)
        stage1.append(page_at[page])
    assert len(pages) < 0x10000
    stage2 = [x for pg in pages for x in pg]

    def u16s(xs):
        b = struct.pack("<%dH" % len(xs), *xs)
        return b + b"\0" * (-len(b) % 4)

    header = "# Unicode property tables for ports/unicode, generated by gen/gen_tables.py.\n"
    header += "# UCD %s (utf8proc 2.10.0 derivation). SHA-256 of inputs:\n" % UCD_VERSION
    for name in INPUTS:
        header += "# %s  %s\n" % (hashlib.sha256(open(p(name), "rb").read()).hexdigest(), name)
    text = header.encode() + b"\0"
    text += b"\0" * (-len(text) % 8)
    body = struct.pack("<4s9I", b"UCDT", 1, SHIFT, len(stage1), len(stage2), len(records), 24,
                       len(seqs), len(pairs), 0)
    body += u16s(stage1) + u16s(stage2) + b"".join(records)
    body += struct.pack("<%dI" % len(seqs), *seqs)
    body += struct.pack("<%dI" % (2 * len(pairs)), *[x for pr in pairs for x in pr])
    with open(out_path, "wb") as f:
        f.write(text + body)
    print("%d props, %d stage2, %d seqs, %d pairs, %d bytes" %
          (len(records), len(stage2), len(seqs), len(pairs), len(text) + len(body)))


main()
