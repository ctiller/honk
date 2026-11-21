//! A large program's C split into a unit per source file and compiled in
//! parallel (honkc's driver/stage_split.honk, ported). Codegen marks each
//! source file's code with a `/* gs_unit <file> */` line when asked
//! (`CodeGen::unit_markers`); each unit is the program's prefix, the header
//! items its code reaches, runtime_ext.h, declarations of the functions it
//! calls, and its code:
//! * a function called from another unit loses `static`; a small inline one
//!   is instead copied into each unit calling it;
//! * a mutable static reached from several units is defined once, in the
//!   `<main>` unit, and declared extern in the others; so are the runtime's
//!   per-program statics (GS_PROGRAM_STATE).
//!
//! `split_c` is None when the text has a shape this does not expect; the
//! caller then compiles the program as one unit.

use std::collections::HashMap;

mod write;

const KIND_ITEM: u8 = 0;
const KIND_PP: u8 = 1;
const KIND_RAW: u8 = 2;
const FNDEF: u8 = 1;
const MUTABLE: u8 = 2;
const SMALL_INLINE: u8 = 4;
const INLINE_BYTES: usize = 1500;

pub(super) struct Item {
    start: usize,
    end: usize,
    kind: u8,
    unit: isize,
    name: isize,
    flags: u8,
    ref0: usize,
    refh: usize,
    ref1: usize,
    need: u64,
}

#[derive(Default)]
pub(super) struct Split<'a> {
    src: &'a [u8],
    ids: HashMap<&'a [u8], usize>,
    id_text: Vec<&'a [u8]>,
    id_hash: Vec<u64>,
    def_head: Vec<isize>,
    fn_item: Vec<isize>,
    seen: Vec<u64>,
    copied: Vec<u64>,
    last_user: Vec<isize>,
    users: Vec<u32>,
    shared: Vec<bool>,
    unit_ix: Vec<isize>,
    pair_item: Vec<usize>,
    pair_next: Vec<isize>,
    items: Vec<Item>,
    refs: Vec<usize>,
    unit_name: Vec<usize>,
    unit_items: Vec<usize>,
    unit_first: Vec<usize>,
    n_head: usize,
    n_before_rext: usize,
    rext0: usize,
    rext1: usize,
    stamp: u64,
    work: Vec<usize>,
}

fn ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}
fn ident_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}
fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from > hay.len() || needle.len() > hay.len() - from {
        return None;
    }
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}
fn fnv(t: &[u8]) -> u64 {
    let mut h: u64 = 1469598103934665603;
    for &b in t {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    h
}

impl<'a> Split<'a> {
    fn intern(&mut self, s: usize, e: usize) -> usize {
        let t = &self.src[s..e];
        if let Some(&id) = self.ids.get(t) {
            return id;
        }
        let id = self.id_text.len();
        self.ids.insert(t, id);
        self.id_text.push(t);
        self.id_hash.push(fnv(t));
        self.def_head.push(-1);
        self.fn_item.push(-1);
        self.seen.push(0);
        self.copied.push(0);
        self.last_user.push(-1);
        self.users.push(0);
        self.shared.push(false);
        self.unit_ix.push(-1);
        id
    }

    /// The index after the literal or comment at i, or i if there is none.
    fn skip(&self, i: usize, e: usize) -> usize {
        let src = self.src;
        let c = src[i];
        if c == b'"' || c == b'\'' {
            let mut j = i + 1;
            while j < e && src[j] != c {
                if src[j] == b'\\' {
                    j += 1;
                }
                j += 1;
            }
            return if j < e { j + 1 } else { e };
        }
        if c == b'/' && i + 1 < e && src[i + 1] == b'*' {
            let mut j = i + 2;
            while j + 1 < e && !(src[j] == b'*' && src[j + 1] == b'/') {
                j += 1;
            }
            return if j + 1 < e { j + 2 } else { e };
        }
        if c == b'/' && i + 1 < e && src[i + 1] == b'/' {
            let mut j = i;
            while j < e && src[j] != b'\n' {
                j += 1;
            }
            return j;
        }
        i
    }

    fn scan_refs(&mut self, s: usize, e: usize) {
        let mut i = s;
        while i < e {
            let j = self.skip(i, e);
            if j != i {
                i = j;
                continue;
            }
            let c = self.src[i];
            if ident_byte(c) {
                let mut k = i + 1;
                while k < e && ident_byte(self.src[k]) {
                    k += 1;
                }
                if ident_start(c) {
                    let id = self.intern(i, k);
                    self.refs.push(id);
                }
                i = k;
            } else {
                i += 1;
            }
        }
    }

    fn last_ident(&mut self, s: usize, e: usize) -> isize {
        let mut found = -1;
        let mut i = s;
        while i < e {
            let j = self.skip(i, e);
            if j != i {
                i = j;
                continue;
            }
            if ident_start(self.src[i]) {
                let mut k = i + 1;
                while k < e && ident_byte(self.src[k]) {
                    k += 1;
                }
                let w = &self.src[i..k];
                if w != b"GS_ALIGN1" && w != b"GS_UNUSED" {
                    found = self.intern(i, k) as isize;
                }
                i = k;
            } else {
                i += 1;
            }
        }
        found
    }

    fn find_out(&self, s: usize, e: usize, c: u8) -> Option<usize> {
        let mut i = s;
        while i < e {
            let j = self.skip(i, e);
            if j != i {
                i = j;
                continue;
            }
            if self.src[i] == c {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn pair(&mut self, name: usize, k: usize) {
        self.pair_item.push(k);
        self.pair_next.push(self.def_head[name]);
        self.def_head[name] = self.pair_item.len() as isize - 1;
    }

    fn line_end(&self, k: usize) -> usize {
        let (s, e) = (self.items[k].start, self.items[k].end);
        self.src[s..e]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(e, |p| s + p)
    }

    fn name_item(&mut self, k: usize) {
        let (s, e) = (self.items[k].start, self.items[k].end);
        let t = &self.src[s..e];
        let fl = self.line_end(k);
        let header = self.items[k].unit < 0;
        if self.items[k].kind == KIND_PP {
            if t.starts_with(b"#define ") {
                let mut j = s + 8;
                while j < e && ident_byte(self.src[j]) {
                    j += 1;
                }
                if j > s + 8 {
                    let name = self.intern(s + 8, j);
                    self.items[k].name = name as isize;
                    if header {
                        self.pair(name, k);
                    }
                }
            }
            return;
        }
        if self.items[k].kind != KIND_ITEM {
            return;
        }
        if t.starts_with(b"enum {") {
            let mut i = s + 6;
            let mut want = true;
            while i < e {
                let j = self.skip(i, e);
                if j != i {
                    i = j;
                    continue;
                }
                let c = self.src[i];
                if c == b',' {
                    want = true;
                    i += 1;
                    continue;
                }
                if want && ident_start(c) {
                    let mut m = i + 1;
                    while m < e && ident_byte(self.src[m]) {
                        m += 1;
                    }
                    if header {
                        let id = self.intern(i, m);
                        self.pair(id, k);
                    }
                    want = false;
                    i = m;
                    continue;
                }
                i += 1;
            }
            return;
        }
        let mut name = -1;
        if t.starts_with(b"typedef ") {
            let mut from = s;
            let mut i = e - 1;
            while i > s {
                if self.src[i] == b'}' {
                    from = i + 1;
                    break;
                }
                i -= 1;
            }
            name = self.last_ident(from, e);
        } else if t.starts_with(b"struct ") || t.starts_with(b"union ") {
            let mut i = s;
            while self.src[i] != b' ' {
                i += 1;
            }
            i += 1;
            let mut j = i;
            while j < fl && ident_byte(self.src[j]) {
                j += 1;
            }
            if j > i {
                name = self.intern(i, j) as isize;
            }
        } else {
            let p = self.find_out(s, fl, b'(');
            let mut q = fl;
            for c in [b'=', b'[', b';'] {
                if let Some(x) = self.find_out(s, fl, c) {
                    q = q.min(x);
                }
            }
            let call = p.is_some_and(|p| p < q);
            name = self.last_ident(s, if call { p.unwrap() } else { q });
            let line = &self.src[s..fl];
            if call && line.ends_with(b") {") && self.src[e - 1] == b'}' {
                self.items[k].flags |= FNDEF;
                if (find(line, b" inline ", 0).is_some() || find(line, b"GS_INLINE ", 0).is_some())
                    && e - s <= INLINE_BYTES
                {
                    self.items[k].flags |= SMALL_INLINE;
                }
            }
            if !call && t.starts_with(b"static ") && !t.starts_with(b"static const ") {
                self.items[k].flags |= MUTABLE;
            }
        }
        self.items[k].name = name;
        if name >= 0 && header {
            self.pair(name as usize, k);
        }
    }

    fn add_item(&mut self, start: usize, end: usize, kind: u8, unit: isize) {
        self.items.push(Item {
            start,
            end,
            kind,
            unit,
            name: -1,
            flags: 0,
            ref0: 0,
            refh: 0,
            ref1: 0,
            need: 0,
        });
    }

    /// The items of src[a..b]: top-level lines and brace-balanced groups of
    /// lines; in the code, markers set the unit. False for an unexpected shape.
    fn items_of(&mut self, a: usize, b: usize, code: bool) -> bool {
        let src = self.src;
        let mut pos = a;
        let mut cur: Option<usize> = None;
        let mut depth: i64 = 0;
        let mut pp_depth = 0;
        let mut pp_start = 0;
        let mut else_at: Option<usize> = None;
        let mut unit: isize = -1;
        while pos < b {
            let e = src[pos..b]
                .iter()
                .position(|&c| c == b'\n')
                .map_or(b, |p| pos + p);
            let line = &src[pos..e];
            let start = pos;
            pos = e + 1;
            if cur.is_none() {
                if pp_depth > 0 {
                    if line.first() == Some(&b'#') {
                        let w = pp_word(line);
                        if w == b"#if" || w == b"#ifdef" || w == b"#ifndef" {
                            pp_depth += 1;
                        } else if w == b"#else" && pp_depth == 1 {
                            else_at = Some(pos);
                        } else if w == b"#endif" {
                            pp_depth -= 1;
                            if pp_depth == 0 {
                                let group = &src[pp_start..e];
                                let first = &group[..group
                                    .iter()
                                    .position(|&c| c == b'\n')
                                    .unwrap_or(group.len())];
                                if find(first, b"GS_STACK_TRACE", 0).is_some() {
                                    if let Some(ea) = else_at
                                        && ea < start
                                    {
                                        self.add_item(ea, start - 1, KIND_RAW, unit);
                                    }
                                } else {
                                    self.add_item(pp_start, e, KIND_RAW, unit);
                                }
                            }
                        }
                    }
                    continue;
                }
                if line.iter().all(|c| c.is_ascii_whitespace()) {
                    continue;
                }
                if line.starts_with(b"/* gs_unit ") && line.ends_with(b" */") {
                    if !code {
                        return false;
                    }
                    let name = self.intern(start + 11, e - 3);
                    if self.unit_ix[name] < 0 {
                        self.unit_ix[name] = self.unit_name.len() as isize;
                        self.unit_name.push(name);
                    }
                    unit = self.unit_ix[name];
                    continue;
                }
                if line.starts_with(b"/*")
                    && line.ends_with(b"*/")
                    && line.len() >= 4
                    && find(&line[2..line.len() - 2], b"*/", 0).is_none()
                {
                    continue;
                }
                if code && unit < 0 {
                    return false;
                }
                if line[0] == b'#' {
                    let w = pp_word(line);
                    if w == b"#if" || w == b"#ifdef" || w == b"#ifndef" {
                        pp_depth = 1;
                        pp_start = start;
                        else_at = None;
                        continue;
                    }
                    if line[line.len() - 1] == b'\\' {
                        return false;
                    }
                    self.add_item(start, e, KIND_PP, unit);
                    continue;
                }
                cur = Some(start);
            }
            let mut i = start;
            let mut last = b' ';
            while i < e {
                let j = self.skip(i, e);
                if j != i {
                    i = j;
                    continue;
                }
                let c = src[i];
                if c == b'{' {
                    depth += 1;
                } else if c == b'}' {
                    depth -= 1;
                }
                if c != b' ' && c != b'\t' && c != b'\r' {
                    last = c;
                }
                i += 1;
            }
            if depth < 0 {
                return false;
            }
            if depth == 0 && (last == b';' || last == b'}') {
                self.add_item(cur.unwrap(), e, KIND_ITEM, unit);
                cur = None;
            }
        }
        cur.is_none() && pp_depth == 0
    }

    fn reach(&mut self, id: usize) {
        if self.seen[id] != self.stamp {
            self.seen[id] = self.stamp;
            self.work.push(id);
        }
    }

    fn reach_refs(&mut self, k: usize) {
        for r in self.items[k].ref0..self.items[k].ref1 {
            self.reach(self.refs[r]);
        }
    }

    /// The closure of unit u under a new stamp (stage_split.honk's split_close).
    fn close(
        &mut self,
        u: usize,
        first: bool,
        data_unit: bool,
        fns: &mut Vec<usize>,
        copies: &mut Vec<usize>,
    ) {
        self.stamp += 1;
        self.work.clear();
        for x in self.unit_first[u]..self.unit_first[u + 1] {
            self.reach_refs(self.unit_items[x]);
        }
        for r in self.rext0..self.rext1 {
            self.reach(self.refs[r]);
        }
        if data_unit && !first {
            for k in 0..self.n_head {
                let name = self.items[k].name;
                if self.items[k].flags & MUTABLE != 0 && name >= 0 && self.shared[name as usize] {
                    self.reach(name as usize);
                }
            }
        }
        while let Some(id) = self.work.pop() {
            if first && self.last_user[id] != u as isize {
                self.last_user[id] = u as isize;
                self.users[id] += 1;
            }
            let f = self.fn_item[id];
            if f >= 0 {
                let f = f as usize;
                fns.push(id);
                for r in self.items[f].ref0..self.items[f].refh {
                    self.reach(self.refs[r]);
                }
                if self.items[f].unit != u as isize {
                    if self.items[f].flags & SMALL_INLINE != 0 {
                        self.copied[id] = self.stamp;
                        copies.push(id);
                        self.reach_refs(f);
                    } else if first {
                        self.shared[id] = true;
                    }
                }
                continue;
            }
            let mut p = self.def_head[id];
            while p >= 0 {
                let k = self.pair_item[p as usize];
                if self.items[k].need != self.stamp {
                    self.items[k].need = self.stamp;
                    self.reach_refs(k);
                }
                p = self.pair_next[p as usize];
            }
        }
    }

    fn sort_by_hash(&self, ids: &mut [usize]) {
        // A stable sort, as the bottom-up merge of stage_split.honk.
        ids.sort_by_key(|&id| self.id_hash[id]);
    }
}

fn pp_word(line: &[u8]) -> &[u8] {
    let mut j = 1;
    while j < line.len() && ident_byte(line[j]) {
        j += 1;
    }
    &line[..j]
}

/// src's units: their file names and texts. None if src cannot be split.
pub fn split_c(src: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let i_types = find(src, b"\n/* ---- types ---- */\n", 0)?;
    let i_data = find(src, b"\n/* ---- data ---- */\n", i_types)?;
    let i_rext = find(src, b"\n/* ==== runtime_ext.h ==== */\n", i_data + 1)?;
    let i_ext = find(src, b"\n/* ---- extern prototypes ---- */\n", i_rext + 1)?;
    let i_code = find(src, b"\n/* ---- code ---- */\n", i_ext + 1)?;
    let prefix = &src[..i_types + 1];
    if find(prefix, b"#define GS_STACK_TRACE", 0).is_some() {
        return None;
    }
    for v in [
        &b"static GS_TLS gs_stack *gs_stks;"[..],
        b"static GS_TLS int64_t gs_nstks;",
    ] {
        if find(prefix, v, 0).is_some() {
            return None;
        }
    }
    find(prefix, b"GS_PROGRAM_STATE GS_TLS gs_stack *gs_stks;", 0)?;
    let mut sp = Split {
        src,
        ..Default::default()
    };
    if !sp.items_of(i_types + 1, i_data + 1, false) || !sp.items_of(i_data + 1, i_rext + 1, false) {
        return None;
    }
    sp.n_before_rext = sp.items.len();
    if !sp.items_of(i_ext + 1, i_code + 1, false) {
        return None;
    }
    sp.n_head = sp.items.len();
    if !sp.items_of(i_code + 1, src.len(), true) {
        return None;
    }
    let n_units = sp.unit_name.len();
    let data_unit = (0..n_units).find(|&u| sp.id_text[sp.unit_name[u]] == b"<main>")?;
    if n_units < 2 {
        return None;
    }
    for k in 0..sp.items.len() {
        sp.items[k].ref0 = sp.refs.len();
        if sp.items[k].kind != KIND_PP || sp.items[k].unit >= 0 {
            let fl = sp.line_end(k);
            let (s, e) = (sp.items[k].start, sp.items[k].end);
            sp.scan_refs(s, fl);
            sp.items[k].refh = sp.refs.len();
            sp.scan_refs(fl, e);
        } else {
            let (s, e) = (sp.items[k].start, sp.items[k].end);
            let t = &src[s..e];
            let mut j = 8;
            if t.starts_with(b"#define ") {
                while j < t.len() && ident_byte(t[j]) {
                    j += 1;
                }
            } else {
                j = 0;
            }
            sp.scan_refs(s + j, e);
        }
        sp.items[k].ref1 = sp.refs.len();
        sp.name_item(k);
        if sp.items[k].flags & FNDEF != 0 && sp.items[k].unit >= 0 {
            let name = sp.items[k].name;
            if name < 0 || sp.fn_item[name as usize] >= 0 {
                return None;
            }
            sp.fn_item[name as usize] = k as isize;
        }
    }
    sp.rext0 = sp.refs.len();
    sp.scan_refs(i_rext + 1, i_ext + 1);
    sp.rext1 = sp.refs.len();
    let mut counts = vec![0usize; n_units + 1];
    for k in sp.n_head..sp.items.len() {
        counts[sp.items[k].unit as usize + 1] += 1;
    }
    for u in 0..n_units {
        counts[u + 1] += counts[u];
    }
    sp.unit_first = counts.clone();
    sp.unit_items = vec![0; sp.items.len() - sp.n_head];
    for k in sp.n_head..sp.items.len() {
        let u = sp.items[k].unit as usize;
        sp.unit_items[counts[u]] = k;
        counts[u] += 1;
    }
    for u in 0..n_units {
        let (mut fns, mut copies) = (Vec::new(), Vec::new());
        sp.close(u, true, false, &mut fns, &mut copies);
    }
    for k in 0..sp.n_head {
        let name = sp.items[k].name;
        if sp.items[k].flags & MUTABLE != 0 && name >= 0 {
            sp.shared[name as usize] = sp.users[name as usize] > 1;
        }
    }
    let rext = &src[i_rext + 1..i_ext + 1];
    let mut units = Vec::with_capacity(n_units);
    for u in 0..n_units {
        let mut text = Vec::new();
        sp.write(u, u == data_unit, prefix.len(), rext, &mut text);
        let id = sp.unit_name[u];
        let name = sp.id_text[id];
        let from = name.len().saturating_sub(40);
        let mut file: String = name[from..]
            .iter()
            .map(|&c| if ident_byte(c) { c as char } else { '_' })
            .collect();
        file.push_str(&format!("-{:08x}.c", sp.id_hash[id] & 0xffff_ffff));
        units.push((file, text));
    }
    Some(units)
}
