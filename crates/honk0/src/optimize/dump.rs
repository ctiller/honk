use std::fmt::Write;

use crate::optimize::state::*;

impl<'a> Optimizer<'a> {
    pub fn dump_specs(&self, s: &mut String) {
        for sp in self.ast.fnspecs.iter() {
            if !sp.live {
                continue;
            }
            let info = self.inline_info.get(&sp.id).copied().unwrap_or_default();
            let no_in = if info.no_inline { ", noinline" } else { "" };
            let _ = writeln!(
                s,
                "// spec {}: uses {}, nodes {}, nest {}{}",
                sp.id, sp.uses, info.node_count, info.nest, no_in
            );
            let qname = &self.ast.functions[sp.sf].qname;
            let _ = write!(s, "fn {}(", qname);
            for (i, &p) in sp.params.iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
                }
                let pname = &self.ast.vardefs[p].name;
                let _ = write!(s, "{}: ", pname);
                if let Some(ty) = self.ast.vardefs[p].ty {
                    crate::dump::dump_type(self.ast, ty, s, 0);
                }
            }
            s.push_str(") ");
            if let Some(body) = sp.body {
                crate::dump::dump_node(self.ast, body, s, 0, false);
            } else {
                s.push(';');
            }
            s.push_str("\n\n");
        }
    }
}
