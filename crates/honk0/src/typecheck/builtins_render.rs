use super::state::*;
use crate::ast::*;
use crate::builtins::builtin_by_kind;
use crate::token::{ArrayKind, IntStorage};
use std::collections::HashSet;

pub struct RenderCtx<'a> {
    pub c: NodeId,
    pub what: &'static str,
    pub shown: &'static str,
    pub at: NodeId,
    pub out: &'a Val,
}

pub fn embedded_file_path(from: &str, lit: &str) -> String {
    let absolute = (!lit.is_empty() && (lit.starts_with('/') || lit.starts_with('\\')))
        || (lit.len() > 1 && lit.as_bytes()[1] == b':');
    if absolute {
        return lit.to_string();
    }
    if let Some(pos) = from.rfind(['/', '\\']) {
        format!("{}{lit}", &from[..=pos])
    } else {
        lit.to_string()
    }
}

impl<'a> TypeCheck<'a> {
    pub fn check_byte_out(&mut self, c: NodeId, out: NodeId, form: &str) {
        let ov = self.check_v(out, None);
        self.ast.nodes[out].expr_type = ov.ty;
        let mut ot = ov.ty.unwrap();
        if self.ast.types[ot].is_plain_ref()
            && let TypeKind::Ref { sub, .. } = self.ast.types[ot].kind
        {
            ot = sub;
        }
        let ok = match self.ast.types[ot].kind {
            TypeKind::Array { akind, sub, .. } => {
                self.is_u8(sub)
                    && matches!(
                        akind,
                        ArrayKind::Grow | ArrayKind::GrowShrink | ArrayKind::Limited
                    )
            }
            _ => false,
        };
        if !ok {
            let ts = self.type_str(ov.ty.unwrap());
            self.error(
                c,
                format!("{form} appends to a growable u8 array, not {ts}"),
            );
        }
        if !ov.writable {
            self.error(c, "cannot append through a non-writable value (let, or non-writable provenance, §9.5)");
        }
        let b_kind = self.ast.nodes[c]
            .call_info
            .as_ref()
            .map_or(0, |ci| ci.builtin);
        let def = builtin_by_kind(b_kind);
        let grows_str = format!("{} {}", def.grows, self.expr_str(out));
        self.note_grow(c, &ov, &grows_str, Some(ot));
    }

    pub fn check_printable(
        &mut self,
        c: NodeId,
        what: &'static str,
        args: &mut [NodeId],
        i: usize,
        out: Option<&Val>,
    ) {
        let mut av = self.check_value(&mut args[i], None, false, false, false);
        let a = args[i];
        let shown = self.render_name(c, what);
        self.no_untyped_empty_array(&av, a, shown);
        let av_ty = av.ty.unwrap();
        if !av.lvalue && !av.pointee {
            self.no_rel_ref_temp_read(a, av_ty, av_ty);
        }
        if !av.lvalue && !av.pointee && av.none() && !self.ast.types[av_ty].is_ref_or_slice() {
            if self.holds_plain_ref(av_ty) {
                av.contents = self.contents_of(&av);
                av.holderset = true;
            }
            let tr = self.temp_root();
            av.set(Some(tr), true, None, false);
        }
        if matches!(self.ast.types[av_ty].kind, TypeKind::Slice { .. }) && !av.hasslot {
            let mut slot = Prov::default();
            let tr = self.temp_root();
            slot.roots.set(Some(tr), true, None, false);
            av.slot = slot;
            av.hasslot = true;
        }
        if av.isvarint {
            let mut tv = Val {
                ty: av.ty,
                ..Default::default()
            };
            let tr = self.temp_root();
            tv.set(Some(tr), true, None, false);
            av = tv;
        }
        let saved_renderarg = self.cur.renderarg;
        let saved_renderwhere = self.cur.renderwhere;
        let saved_rendering = self.cur.rendering;
        let saved_renderwalks = std::mem::take(&mut self.cur.renderwalks);
        self.cur.renderarg = Some(a);
        self.cur.renderwhere = None;
        self.cur.rendering = Some(shown);
        self.cur.renderwalks.clear();

        let buffer = self.temp_root();
        let u8_t = self.ast.int_types[IntStorage::U8 as usize];
        self.ast.vardefs[buffer].one_array.push(u8_t);
        let mut builder = Val::default();
        builder.set(Some(buffer), true, None, false);
        builder.writable = true;
        if let Some(out_v) = out
            && let Some(dt) = self.decayed_type(out_v)
            && self.class_of(dt) == SizeClass::Resizable
        {
            builder = out_v.clone();
        }
        let c_callee = match &self.ast.nodes[c].kind {
            NodeKind::Call { callee, .. } => *callee,
            _ => 0,
        };
        let c_line = self.ast.nodes[c].line;
        let context = self.ast.new_node(
            NodeKind::Call {
                callee: c_callee,
                tyargs: Vec::new(),
                args: Vec::new(),
                trailing: None,
            },
            c_line,
        );
        let mut seen = RenderSeen::default();
        let ctx = RenderCtx {
            c: context,
            what,
            shown,
            at: a,
            out: &builder,
        };
        self.check_renderable(&ctx, av_ty, &mut seen, av);
        for &t in &seen.recurring {
            let mut walked = Vec::new();
            if let Some(part) = self.overloaded_part(context, t, &mut walked) {
                let ts = self.type_str(t);
                let ps = self.type_str(part);
                self.error(a, format!("{shown} cannot render {ts}, which reaches itself through references, around the format overload for {ps}: give {ts} a format overload of its own (§3.7)"));
            }
        }
        self.cur.renderarg = saved_renderarg;
        self.cur.renderwhere = saved_renderwhere;
        self.cur.rendering = saved_rendering;
        self.cur.renderwalks = saved_renderwalks;

        let ctx_fmtspecs = self.ast.nodes[context]
            .call_info
            .as_ref()
            .map(|ci| ci.fmt_specs.clone())
            .unwrap_or_default();
        let ci = self.ast.nodes[c].call_info.get_or_insert_with(Box::default);
        ci.fmt_contexts.push(context);
        ci.fmt_specs.extend(ctx_fmtspecs);
    }

    pub fn overloaded_part(
        &mut self,
        c: NodeId,
        t: TypeId,
        seen: &mut Vec<TypeId>,
    ) -> Option<TypeId> {
        if seen.iter().any(|&s| self.type_eq(s, t)) {
            return None;
        }
        seen.push(t);
        let fmt_specs = self.ast.nodes[c]
            .call_info
            .as_ref()
            .map(|ci| ci.fmt_specs.clone());
        if let Some(specs) = fmt_specs {
            for (ft, _) in specs {
                if self.type_eq(ft, t) {
                    return Some(t);
                }
            }
        }
        match self.ast.types[t].kind {
            TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
                self.overloaded_part(c, sub, seen)
            }
            TypeKind::Struct { .. } | TypeKind::Enum { .. } | TypeKind::Variant { .. } => {
                let mut part = None;
                let mut fts = Vec::new();
                self.each_field(t, |_tc, ft| {
                    fts.push(ft);
                });
                for ft in fts {
                    if part.is_none() {
                        part = self.overloaded_part(c, ft, seen);
                    }
                }
                part
            }
            _ => None,
        }
    }

    pub fn check_renderable(
        &mut self,
        ctx: &RenderCtx<'_>,
        mut t: TypeId,
        seen: &mut RenderSeen,
        mut value: Val,
    ) {
        for &s in &seen.path {
            if !self.type_eq(s, t) {
                continue;
            }
            while matches!(
                self.ast.types[t].kind,
                TypeKind::Ref { .. } | TypeKind::Slice { .. } | TypeKind::Array { .. }
            ) {
                t = match self.ast.types[t].kind {
                    TypeKind::Ref { sub, .. } => sub,
                    TypeKind::Slice { sub } => sub,
                    TypeKind::Array { sub, .. } => sub,
                    _ => unreachable!(),
                };
            }
            for &r in &seen.recurring {
                if self.type_eq(r, t) {
                    return;
                }
            }
            seen.recurring.push(t);
            return;
        }
        seen.path.push(t);
        value.ty = Some(t);
        value.writable &= !self.ast.types[t].cq;
        let arg_node = if seen.path.len() == 1 { ctx.at } else { 0 };
        if self
            .user_format(ctx.c, t, &value, ctx.out, arg_node)
            .is_some()
        {
            seen.path.pop();
            return;
        }
        if seen.path.len() == 1
            && matches!(
                self.ast.types[t].kind,
                TypeKind::Struct { .. }
                    | TypeKind::Enum { .. }
                    | TypeKind::Variant { .. }
                    | TypeKind::Array { .. }
            )
        {
            self.cur.renderwhere = Some(ctx.at);
        }
        let is_enum_vm = match self.ast.types[t].kind {
            TypeKind::Enum { varmode, .. } => varmode,
            _ => false,
        };
        let is_arr_nonfixed = match self.ast.types[t].kind {
            TypeKind::Array { .. } => self.class_of(t) != SizeClass::Fixed,
            _ => false,
        };
        let walk = is_enum_vm || is_arr_nonfixed;
        if walk {
            self.cur.renderwalks.push(value.clone());
        }

        let make_child =
            |tc: &mut Self, ft: TypeId, throughref: bool, component: i32, val: &Val| -> Val {
                let mut v = val.clone();
                if component >= 0 {
                    let proj = tc.project_roots(val, t, component);
                    v.prov.roots.take_alts(&proj);
                }
                v.hasslot = matches!(tc.ast.types[ft].kind, TypeKind::Slice { .. });
                if v.hasslot {
                    v.slot = v.prov.clone();
                }
                if throughref {
                    let mut contents = ReadBack::default();
                    let hascontents = tc.temp_contents(val, &mut contents);
                    let read_root = tc.read_back_root(
                        ft,
                        &v.prov.roots,
                        val.byte_view,
                        if hascontents { Some(&contents) } else { None },
                        false,
                        false,
                    );
                    v.prov.roots.take_alts(&read_root);
                    v.writable = tc.slot_load_writable(ft, val.writable, val.const_path);
                }
                v
            };

        match self.ast.types[t].kind {
            TypeKind::PrimInt(..) | TypeKind::PrimFloat { .. } | TypeKind::PrimBool => {}
            TypeKind::Array { sub, .. } => {
                let is_rs = self.ast.types[sub].is_ref_or_slice();
                let cv = make_child(self, sub, is_rs, -1, &value);
                self.check_renderable(ctx, sub, seen, cv);
            }
            TypeKind::Slice { sub } => {
                let is_rs = self.ast.types[sub].is_ref_or_slice();
                let cv = make_child(self, sub, is_rs, -1, &value);
                self.check_renderable(ctx, sub, seen, cv);
            }
            TypeKind::Ref { sub, .. } => {
                let cv = make_child(self, sub, false, -1, &value);
                self.check_renderable(ctx, sub, seen, cv);
            }
            TypeKind::Struct { .. } | TypeKind::Enum { .. } | TypeKind::Variant { .. } => {
                if self.class_of(t) == SizeClass::Root {
                    let si = self.get_struct_inst(t);
                    let ftypes = self.ast.structinsts[si].ftypes.clone();
                    for (i, &ft) in ftypes.iter().enumerate() {
                        if let Some(field_t) = ft {
                            let is_rs = self.ast.types[field_t].is_ref_or_slice();
                            let cv = make_child(self, field_t, is_rs, i as i32, &value);
                            self.check_renderable(ctx, field_t, seen, cv);
                        }
                    }
                } else {
                    if matches!(self.ast.types[t].kind, TypeKind::Enum { .. }) && !is_enum_vm {
                        value = self.temp_copy(&value);
                    }
                    let mut fts = Vec::new();
                    self.each_field(t, |_tc, ft| {
                        fts.push(ft);
                    });
                    for ft in fts {
                        let is_rs = self.ast.types[ft].is_ref_or_slice();
                        let cv = make_child(self, ft, is_rs, -1, &value);
                        self.check_renderable(ctx, ft, seen, cv);
                    }
                }
            }
            _ => {
                let ts = self.type_str(t);
                self.error(
                    ctx.at,
                    format!("{} cannot render a value of type {ts}", ctx.shown),
                );
            }
        }
        if walk {
            self.cur.renderwalks.pop();
        }
        seen.path.pop();
    }

    /// A variant type has no format hook of its own: its values render
    /// through its enum's, so declaring one is an error (§3.7).
    pub fn no_variant_format_hook(&mut self, sf: FnId) {
        let f = &self.ast.functions[sf];
        if f.name != "format" || f.params.len() != 2 || !f.generics.is_empty() {
            return;
        }
        let Some(pt) = f.params[1].ty else { return };
        let line = f.params[1].line;
        let mut t = self.subst(pt);
        if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind {
            t = sub;
        }
        if matches!(self.ast.types[t].kind, TypeKind::Variant { .. }) {
            let ts = self.type_str(t);
            self.error_line(line, format!("a format overload cannot take a variant type: {ts} has no hook of its own, and its values render through their enum's (§3.7)"));
        }
    }

    pub fn user_format(
        &mut self,
        c: NodeId,
        t: TypeId,
        value: &Val,
        out: &Val,
        arg: NodeId,
    ) -> Option<FnSpecId> {
        // A variant's value renders through its enum's hook (§3.7), the
        // value made a fixed-size enum's for it.
        if let TypeKind::Variant { adt, .. } = self.ast.types[t].kind
            && self.class_of(adt) == SizeClass::Fixed
        {
            let mut v = value.clone();
            v.ty = Some(adt);
            let sp = self.user_format(c, adt, &v, out, arg)?;
            let ci = self.ast.nodes[c].call_info.get_or_insert_with(Box::default);
            ci.fmt_specs.push((t, sp));
            return Some(sp);
        }
        let tns = self.ast.nominal_ns(t).to_string();
        if let Some(sp) = self.user_format_in(c, t, &tns, value, out, arg) {
            return Some(sp);
        }
        if !tns.is_empty() {
            self.user_format_in(c, t, "", value, out, arg)
        } else {
            None
        }
    }

    pub fn user_format_in(
        &mut self,
        c: NodeId,
        t: TypeId,
        ns: &str,
        value: &Val,
        out: &Val,
        arg: NodeId,
    ) -> Option<FnSpecId> {
        // Inside a with, the overloads bound to its handlers.
        let at = crate::clone::origin_of(self.ast, c);
        let owner = self
            .frames
            .last()
            .and_then(|f| f.spec)
            .map(|sp| self.ast.fnspecs[sp].sf);
        let copies = self
            .ast
            .surface
            .render_copies
            .get(&at)
            .cloned()
            .or_else(|| owner.and_then(|f| self.ast.surface.render_copies_in.get(&f).cloned()));

        let mut copy_env = None;
        let fns = match &copies {
            Some(f) if ns.is_empty() && !f.is_empty() => {
                let name = self.ast.functions[f[0]].name.clone();
                let found = self.lookup_local_fns(&name, &mut copy_env);
                if found.is_empty() { f.clone() } else { found }
            }
            _ => self.ast.find_ns(ns)?.function_map.get("format")?.clone(),
        };
        for sf in fns {
            let (p0_ty, p1_ty) = {
                let fn_data = &self.ast.functions[sf];
                if fn_data.params.len() != 2
                    || fn_data.params[0].ty.is_none()
                    || fn_data.params[1].ty.is_none()
                    || !fn_data.generics.is_empty()
                    || (fn_data.is_nested && copies.is_none())
                {
                    continue;
                }
                (fn_data.params[0].ty.unwrap(), fn_data.params[1].ty.unwrap())
            };
            let pt1 = self.subst(p1_ty);
            let p1 = if self.ast.types[pt1].is_plain_ref() {
                self.ast.types[pt1].ref_sub().unwrap()
            } else {
                pt1
            };
            if !self.type_eq(p1, t) {
                continue;
            }
            let pt0 = self.subst(p0_ty);
            if !self.ast.types[pt0].is_plain_ref() {
                continue;
            }
            let pt0_sub = self.ast.types[pt0].ref_sub().unwrap();
            let (is_grow_arr, elem_sub) = match self.ast.types[pt0_sub].kind {
                TypeKind::Array {
                    akind: ArrayKind::Grow,
                    sub,
                    ..
                } => (true, sub),
                _ => (false, 0),
            };
            if !is_grow_arr || !self.is_u8(elem_sub) {
                continue;
            }

            let mut argvals = vec![out.clone(), value.clone()];
            argvals[0].ty = Some(pt0);
            if self.ast.types[pt1].is_plain_ref()
                && matches!(self.ast.types[t].kind, TypeKind::Slice { .. })
            {
                self.slot_roots(&mut argvals[1]);
                self.note_held(&mut argvals[1], t);
            }
            argvals[1].ty = Some(pt1);
            if !self.ast.types[pt1].is_ref_or_slice() {
                argvals[1].writable = true;
            }
            let mut mi = MatchInfo {
                sf: Some(sf),
                env: copy_env,
                ..Default::default()
            };
            let mut why = String::new();
            if !self.try_match(sf, c, &mut argvals, &mut mi, &mut why, true) {
                continue;
            }
            if self.ast.functions[sf].is_extern
                && self.ast.types[pt1].is_ref_or_slice()
                && !self.ast.types[pt1].cq
                && !argvals[1].writable
            {
                self.error(
                    c,
                    "extern format hook needs a writable value or a const parameter",
                );
            }
            if arg != 0
                && arg < self.ast.nodes.len()
                && let NodeKind::Ident { .. } = &self.ast.nodes[arg].kind
                && let Some(vdef) = self.ast.nodes[arg].vdef
                && value.lvalue
                && self.ast.types[pt1].is_plain_ref()
                && !self.ast.types[pt1].cq
                && argvals[1].writable
            {
                self.note_writable_ref(vdef, arg);
            }
            if !self.ast.types[pt1].is_ref_or_slice() && self.class_of(pt1) != SizeClass::Fixed {
                let ts = self.type_str(t);
                self.error(if arg != 0 { arg } else { self.cur.renderarg.unwrap_or(c) }, format!("{ts} is not fixed-size and is not copied implicitly into the format overload taking it by value (§4.1): take it by reference"));
            }
            if !self.ast.types[pt1].is_ref_or_slice() && self.has_rel_ref_t(pt1, false) {
                let ts = self.type_str(t);
                self.error(if arg != 0 { arg } else { self.cur.renderarg.unwrap_or(c) }, format!("copying a value of type {ts}, which contains self-relative references, into the format overload taking it by value is not supported; take it by reference"));
            }
            let sp = self.get_or_create_spec(&mi, &mut argvals, c);
            self.apply_callee_shrinks(
                c,
                sp,
                &argvals,
                "format",
                &[None, if arg != 0 { Some(arg) } else { None }],
            );
            self.apply_callee_rebinds(sp);
            self.apply_callee_grows(c, sp, &argvals, "format");
            let sf_id = self.ast.fnspecs[sp].sf;
            self.checkfree_callee(c, sf_id);
            self.ast.nodes[c]
                .call_info
                .get_or_insert_with(Box::default)
                .fmt_specs
                .push((t, sp));
            return Some(sp);
        }
        None
    }

    pub fn const_str_lit(&mut self, n: NodeId) -> Option<NodeId> {
        if matches!(self.ast.nodes[n].kind, NodeKind::StrLit { .. }) {
            return Some(n);
        }
        let (mut cur_name, mut cur_ns) = match &self.ast.nodes[n].kind {
            NodeKind::Ident { name, ns } => (name.clone(), ns.clone()),
            _ => return None,
        };
        let vd = self.lookup_var(&cur_name, &cur_ns, None)?;
        if !self.ast.vardefs[vd].is_global {
            return None;
        }
        let mut visiting = HashSet::new();
        loop {
            let g = self.ast.lookup_global(&cur_name, &cur_ns)?;
            let (is_var, inits) = match &self.ast.nodes[g].kind {
                NodeKind::VarDecl { is_var, inits, .. } => (*is_var, inits.clone()),
                _ => return None,
            };
            if is_var || inits.len() != 1 || !visiting.insert(g) {
                return None;
            }
            if matches!(self.ast.nodes[inits[0]].kind, NodeKind::StrLit { .. }) {
                return Some(inits[0]);
            }
            match &self.ast.nodes[inits[0]].kind {
                NodeKind::Ident { name, ns } => {
                    cur_name = name.clone();
                    cur_ns = ns.clone();
                }
                _ => return None,
            }
        }
    }

    /// The global constant a path names when it is not a literal: its
    /// value is known only once initializers run (language §11.1, §12).
    fn embed_path_global(&mut self, n: NodeId) -> Option<VarDefId> {
        let NodeKind::Ident { name, ns } = self.ast.nodes[n].kind.clone() else {
            return None;
        };
        let vd = self.lookup_var(&name, &ns, None)?;
        let g = self.ast.lookup_global(&name, &ns)?;
        let constant = matches!(
            self.ast.nodes[g].kind,
            NodeKind::VarDecl { is_var: false, .. }
        );
        let ty = self.ast.vardefs[vd].ty?;
        let bytes = self.ast.types[ty]
            .slice_sub()
            .is_some_and(|sub| self.is_u8(sub));
        (self.ast.vardefs[vd].is_global && constant && bytes).then_some(vd)
    }

    /// The bytes of the file an embed_file call names, or, for a path a
    /// global constant computes, none yet and that global
    /// (crate::global_eval::resolve_embed_paths).
    pub fn embed_file(&mut self, c: NodeId, args: &mut [NodeId]) -> (Vec<u8>, Option<VarDefId>) {
        let callfile = if self.ast.nodes[c].line.file_idx < self.ast.sources.len() {
            self.ast.sources[self.ast.nodes[c].line.file_idx].0.clone()
        } else {
            String::new()
        };
        let lit_node = self.const_str_lit(args[0]);
        let Some(lit) = lit_node else {
            let Some(vd) = self.embed_path_global(args[0]) else {
                self.error(args[0], "embed_file's path must be a constant expression");
            };
            if !self.ast.embed_paths.contains(&vd) {
                self.ast.embed_paths.push(vd);
            }
            let line = self.ast.nodes[args[0]].line;
            args[0] = self.ast.new_node(
                NodeKind::StrLit {
                    val: Vec::new(),
                    multiline: false,
                },
                line,
            );
            self.ast.nodes[args[0]].expr_type = Some(self.cu8slice);
            return (Vec::new(), Some(vd));
        };
        let (lit_val, lit_multiline, lit_line) = match &self.ast.nodes[lit].kind {
            NodeKind::StrLit { val, multiline } => {
                (val.clone(), *multiline, self.ast.nodes[lit].line)
            }
            _ => unreachable!(),
        };
        if lit != args[0] {
            args[0] = self.ast.new_node(
                NodeKind::StrLit {
                    val: lit_val.clone(),
                    multiline: lit_multiline,
                },
                lit_line,
            );
        }
        self.ast.nodes[args[0]].expr_type = Some(self.cu8slice);
        let lit_str = String::from_utf8_lossy(&lit_val);
        let path = embedded_file_path(&callfile, &lit_str);
        match read_embedded(self.ast, &path) {
            Some(bytes) => (bytes, None),
            None => self.error(c, format!("embed_file: cannot open {path}")),
        }
    }
}

/// The bytes of the file at path, read once per program.
pub fn read_embedded(ast: &mut Ast, path: &str) -> Option<Vec<u8>> {
    let key = format!("file\n{path}");
    if let Some(bytes) = ast.embedded_files.get(&key) {
        return Some(bytes.clone());
    }
    let bytes = std::fs::read(path).ok()?;
    ast.embedded_files.insert(key, bytes.clone());
    Some(bytes)
}
