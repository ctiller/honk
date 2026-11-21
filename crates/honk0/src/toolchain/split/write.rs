//! A unit's text (split.rs): its prefix, the header items its code
//! reaches, the declarations of the functions it calls, and its code.

use super::{FNDEF, KIND_ITEM, MUTABLE, Split, find};

impl Split<'_> {
    pub(super) fn write(
        &mut self,
        u: usize,
        data_unit: bool,
        prefix_end: usize,
        rext: &[u8],
        out: &mut Vec<u8>,
    ) {
        let src = self.src;
        let mut fns = Vec::new();
        let mut copies = Vec::new();
        self.close(u, false, data_unit, &mut fns, &mut copies);
        out.extend_from_slice(if data_unit {
            b"#define GS_PROGRAM_STATE\n"
        } else {
            b"#define GS_PROGRAM_STATE extern\n"
        });
        out.extend_from_slice(&src[..prefix_end]);
        for k in 0..self.n_head {
            if k == self.n_before_rext {
                out.extend_from_slice(rext);
            }
            let it = &self.items[k];
            let t = &src[it.start..it.end];
            if it.kind != KIND_ITEM && it.name < 0 {
                out.extend_from_slice(t);
                out.push(b'\n');
                continue;
            }
            if it.need != self.stamp {
                continue;
            }
            if it.name >= 0 && self.fn_item[it.name as usize] >= 0 {
                continue;
            }
            if it.flags & MUTABLE != 0 && it.name >= 0 && self.shared[it.name as usize] {
                if data_unit {
                    out.extend_from_slice(&t[7..]);
                } else {
                    out.extend_from_slice(b"extern ");
                    match find(t, b" = ", 0) {
                        Some(eq) => {
                            out.extend_from_slice(&t[7..eq]);
                            out.push(b';');
                        }
                        None => out.extend_from_slice(&t[7..]),
                    }
                }
                out.push(b'\n');
                continue;
            }
            out.extend_from_slice(t);
            out.push(b'\n');
        }
        if self.n_head == self.n_before_rext {
            out.extend_from_slice(rext);
        }
        self.sort_by_hash(&mut fns);
        for &id in &fns {
            let f = self.fn_item[id] as usize;
            let line = &src[self.items[f].start..self.line_end(f)];
            let decl = &line[..line.len() - 2];
            if self.shared[id] && self.copied[id] != self.stamp {
                drop_words(decl, true, out);
            } else if let Some(rest) = decl.strip_prefix(b"static ") {
                out.extend_from_slice(b"static GS_UNUSED ");
                out.extend_from_slice(rest);
            } else {
                out.extend_from_slice(decl);
            }
            out.extend_from_slice(b";\n");
        }
        self.sort_by_hash(&mut copies);
        for &id in &copies {
            let f = self.fn_item[id] as usize;
            out.extend_from_slice(&src[self.items[f].start..self.items[f].end]);
            out.push(b'\n');
        }
        for x in self.unit_first[u]..self.unit_first[u + 1] {
            let k = self.unit_items[x];
            let (s, e, name) = (self.items[k].start, self.items[k].end, self.items[k].name);
            if self.items[k].flags & FNDEF != 0 && name >= 0 && self.shared[name as usize] {
                let fl = self.line_end(k);
                drop_words(&src[s..fl], true, out);
                out.extend_from_slice(&src[fl..e]);
            } else {
                out.extend_from_slice(&src[s..e]);
            }
            out.push(b'\n');
        }
    }
}

/// line without `static` (and `inline`, `GS_INLINE`) before its first `(`.
fn drop_words(line: &[u8], drop_inline: bool, out: &mut Vec<u8>) {
    let p = line.iter().position(|&c| c == b'(');
    let head_end = p.unwrap_or(line.len());
    let mut i = 0;
    while i < head_end {
        let mut j = i;
        while j < head_end && line[j] != b' ' {
            j += 1;
        }
        let w = &line[i..j];
        let dropped = w == b"static" || (drop_inline && (w == b"inline" || w == b"GS_INLINE"));
        if !dropped || j >= head_end {
            out.extend_from_slice(w);
            if j < head_end {
                out.push(b' ');
            }
        }
        i = j + 1;
    }
    if let Some(p) = p {
        out.extend_from_slice(&line[p..]);
    }
}
