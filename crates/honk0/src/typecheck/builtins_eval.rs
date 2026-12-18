use super::state::*;
use crate::ast::*;
use crate::builtins::*;
use crate::token::{ArrayKind, IntStorage};

impl<'a> TypeCheck<'a> {
    pub(crate) fn push_builtin_ret(&mut self, c: NodeId, t: TypeId) {
        self.ast.nodes[c]
            .call_info
            .get_or_insert_with(Box::default)
            .ret_types
            .push(t);
    }

    pub fn check_builtin(
        &mut self,
        c: NodeId,
        d: &'static BuiltinDef,
        args: &mut [NodeId],
        precv: Option<&mut Val>,
    ) -> Val {
        use super::calls_spec_env::FailKind;
        if self.catch.frames == 0 {
            return self.check_builtin_kind(c, d, args, precv);
        }
        // `abort` performs Abort::abort and a failed contract
        // Check::contract (§12, §9.3): neither continues.
        // (a with Check's dispatch ends in an `abort` of the caught
        // message for a kind no member takes, which is never run, catch.rs)
        let fallback = args.len() == 1
            && matches!(&self.ast.nodes[args[0]].kind,
                NodeKind::Ident { name, .. } if name.starts_with("__caught_"));
        match d.kind {
            BuiltinKind::Abort if !fallback => self.note_fail(FailKind::Abort),
            BuiltinKind::ContractFail => self.note_fail(FailKind::Check),
            _ => {}
        }
        let recv_ty = precv.as_ref().and_then(|v| v.ty);
        let v = self.check_builtin_kind(c, d, args, precv);
        let k = match d.kind {
            // (a shrink checks its count; growth a limited array's
            // capacity, and what it stores, §3.3, §9.3)
            BuiltinKind::Push | BuiltinKind::Append => {
                let t = recv_ty.or_else(|| args.first().and_then(|&a| self.ast.nodes[a].expr_type));
                let mut t = t;
                while let Some(tt) = t
                    && let TypeKind::Ref { sub, .. } = self.ast.types[tt].kind
                {
                    t = Some(sub);
                }
                match t.map(|t| self.ast.types[t].kind.clone()) {
                    Some(TypeKind::Array { akind, sub, .. })
                        if akind != ArrayKind::Limited && !self.store_checks(sub) =>
                    {
                        None
                    }
                    _ => Some(FailKind::Check),
                }
            }
            BuiltinKind::Pop
            | BuiltinKind::PopN
            | BuiltinKind::Resize
            | BuiltinKind::MoveFrom
            | BuiltinKind::RangeIndex
            | BuiltinKind::CheckLength => Some(FailKind::Check),
            // (`qlimit` of zero and `thread_wait` on an unknown worker
            // abort, §9.3, §11.2)
            BuiltinKind::ThreadWait | BuiltinKind::QLimit => Some(FailKind::Abort),
            _ => None,
        };
        if let Some(k) = k {
            self.note_fail(k);
        }
        v
    }

    fn check_builtin_kind(
        &mut self,
        c: NodeId,
        d: &'static BuiltinDef,
        args: &mut [NodeId],
        precv: Option<&mut Val>,
    ) -> Val {
        let c_line = self.ast.nodes[c].line;
        let (c_tyargs, c_trailing) = match &self.ast.nodes[c].kind {
            NodeKind::Call {
                tyargs, trailing, ..
            } => (tyargs.clone(), *trailing),
            _ => unreachable!(),
        };
        self.ast.nodes[c]
            .call_info
            .get_or_insert_with(Box::default)
            .builtin = d.kind as i32;
        if c_trailing.is_some() {
            self.error(c, format!("{} takes no function value", d.name));
        }
        if (d.flags & BF_TYARGS) == 0 && !c_tyargs.is_empty() {
            self.error(c, format!("{} takes no type arguments", d.name));
        }
        if args.len() < d.min_args || args.len() > d.max_args {
            let r = if d.min_args == d.max_args {
                String::new()
            } else {
                format!("-{}", d.max_args)
            };
            self.error(
                c,
                format!(
                    "{} takes {}{} argument(s), {} given",
                    d.name,
                    d.min_args,
                    r,
                    args.len()
                ),
            );
        }

        match d.kind {
            BuiltinKind::Print => {
                for i in 0..args.len() {
                    self.check_printable(c, d.name, args, i, None);
                }
                return self.void_val();
            }
            BuiltinKind::Str => {
                for i in 0..args.len() {
                    self.check_printable(c, d.name, args, i, None);
                }
                let t = self.grow_u8_array(c_line);
                self.push_builtin_ret(c, t);
                let mut v = Val {
                    ty: Some(t),
                    ..Default::default()
                };
                v.set(Some(self.temp_root()), false, None, false);
                return v;
            }
            BuiltinKind::Assert | BuiltinKind::Assume => {
                self.check_cond(args[0]);
                self.narrow_cond(args[0], true);
                return self.void_val();
            }
            BuiltinKind::Abort
            | BuiltinKind::ContractFail
            | BuiltinKind::Exit
            | BuiltinKind::NativeStackOverflowAbort => {
                if matches!(d.kind, BuiltinKind::Abort | BuiltinKind::ContractFail) {
                    self.check_arg(&mut args[0], Some(self.u8slice));
                } else if d.kind == BuiltinKind::Exit {
                    self.check_int_any(args[0]);
                }
                self.reachable = false;
                return self.void_val();
            }
            BuiltinKind::ThreadSpawn | BuiltinKind::ThreadSpawnContained => {
                let wid_info = match &self.ast.nodes[args[0]].kind {
                    NodeKind::Ident { name, ns } => Some((name.clone(), ns.clone())),
                    _ => None,
                };
                let mut workers = Vec::new();
                let (mut fvb_named, mut fvb_exists) = (None, false);
                if let Some((name, ns)) = &wid_info {
                    let wvd = self.lookup_var(name, ns, None);
                    let not_local = wvd.is_none_or(|v| self.ast.vardefs[v].is_global);
                    let mut tp = None;
                    let hidden = self.lookup_type_param(name, &mut tp).is_some()
                        || tp.is_some()
                        || !self.lookup_local_fns(name, &mut None).is_empty();
                    if not_local && !hidden {
                        for &sf in self.ast.lookup_functions(name, ns) {
                            if !self.ast.functions[sf].is_nested {
                                workers.push(sf);
                            }
                        }
                    }
                    let mut fvb = None;
                    if not_local
                        && self.lookup_type_param(name, &mut fvb).is_none()
                        && let Some(fb) = fvb
                    {
                        fvb_exists = true;
                        fvb_named = fb.named;
                        for &sf in fb.set.iter().chain(fb.named.iter()) {
                            if !self.ast.functions[sf].is_nested && !workers.contains(&sf) {
                                workers.push(sf);
                            }
                        }
                    }
                }
                if workers.len() > 1 {
                    let wid_name = wid_info.as_ref().map_or("", |w| w.0.as_str());
                    let mut which = String::new();
                    for &sf in &workers {
                        which.push_str(&format!(
                            "\n  candidate function {} at {}",
                            self.ast.functions[sf].name,
                            self.where_line(self.ast.functions[sf].line)
                        ));
                    }
                    self.error(c, format!("ambiguous {} of {wid_name}: more than one function has that name (§11.2){which}", d.name));
                }
                let wsf = workers.first().copied();
                if wsf.is_none() && fvb_exists {
                    let wid_name = wid_info.as_ref().map_or("", |w| w.0.as_str());
                    let b = fvb_named.map_or("a block".to_string(), |nm| {
                        format!("{}, which is not one", self.ast.functions[nm].name)
                    });
                    self.error(
                        c,
                        format!(
                            "{}'s first argument names a worker: {wid_name} is bound to {b}",
                            d.name
                        ),
                    );
                }
                let Some(wsf) = wsf else {
                    self.error(c, format!("{}'s first argument names a worker", d.name));
                };
                self.ast.nodes[args[0]].fnref = Some(wsf);
                self.ast.nodes[args[0]].expr_type = Some(self.fntype);
                let spec = self.ensure_thread_spec(wsf, c_line, self.ast.nodes[args[0]].line);
                let spec_arg_types = self.ast.fnspecs[spec].arg_types.clone();
                if args.len() != 1 + spec_arg_types.len() {
                    self.error(
                        c,
                        format!(
                            "{}({}, ...) takes {} worker argument(s)",
                            d.name,
                            self.ast.functions[wsf].name,
                            spec_arg_types.len()
                        ),
                    );
                }
                let saved_dst = std::mem::take(&mut self.curdst);
                // A worker's parameter types name no capability instance
                // (§11.2), so none holds an index type (§3.11).
                for (i, &at) in spec_arg_types.iter().enumerate() {
                    self.check_arg(&mut args[1 + i], Some(at));
                }
                self.curdst = saved_dst;
                self.ast.nodes[c]
                    .call_info
                    .get_or_insert_with(Box::default)
                    .spec = Some(spec);
                let i64_t = self.ast.int_types[IntStorage::I64 as usize];
                return Val {
                    ty: Some(i64_t),
                    ..Default::default()
                };
            }
            BuiltinKind::ThreadWait => {
                self.check_int_any(args[0]);
                if args.len() == 2 {
                    self.check_byte_out(c, args[1], "thread_wait(id, msg)");
                }
                return Val {
                    ty: Some(self.ast.bool_type),
                    ..Default::default()
                };
            }
            BuiltinKind::QPut => {
                // The element must be flat before its copy is judged: an
                // implicit copy of the argument is deferred past that check.
                let saved_argpath = self.argpath.replace(args[0]);
                let av = self.check_value(&mut args[0], None, false, true, false);
                self.argpath = saved_argpath;
                self.no_untyped_empty_array(&av, args[0], d.name);
                let av_ty = av.ty.unwrap();
                if matches!(
                    self.ast.types[av_ty].kind,
                    TypeKind::Void | TypeKind::Fn { .. }
                ) || !self.is_flat(av_ty)
                {
                    let ts = self.type_str(av_ty);
                    self.error(c, format!("queue elements must be flat (§11.2), not {ts}"));
                }
                if let Some(ic) = av.implicitcopy {
                    self.implicit_copy_error(ic);
                }
                for r in av.refcopies.clone() {
                    self.ref_copy_warning(r);
                }
                if self.holds_index_t(av_ty) {
                    self.thread_index_error(c, av_ty);
                }
                return Val {
                    ty: Some(self.ast.bool_type),
                    ..Default::default()
                };
            }
            BuiltinKind::QGet | BuiltinKind::QPoll | BuiltinKind::QLimit => {
                if c_tyargs.len() != 1 {
                    let u = if d.kind == BuiltinKind::QLimit {
                        "<T>(n)"
                    } else if args.is_empty() {
                        "<T>()"
                    } else {
                        "<T>(ms)"
                    };
                    self.error(
                        c,
                        format!("{}{u} needs exactly one explicit type argument", d.name),
                    );
                }
                let t = self.subst(c_tyargs[0]);
                self.validate_type(t, c_line, ValidPos::Local);
                if !self.is_flat(t) {
                    let ts = self.type_str(t);
                    self.error(c, format!("queue elements must be flat (§11.2), not {ts}"));
                }
                if self.holds_index_t(t) {
                    self.thread_index_error(c, t);
                }
                if !args.is_empty() {
                    self.check_arg(
                        &mut args[0],
                        Some(self.ast.int_types[IntStorage::I64 as usize]),
                    );
                }
                if d.kind == BuiltinKind::QLimit {
                    self.ast.nodes[c]
                        .call_info
                        .get_or_insert_with(Box::default)
                        .qtype = Some(t);
                    return self.void_val();
                }
                self.push_builtin_ret(c, t);
                let mut first = Val {
                    ty: Some(t),
                    ..Default::default()
                };
                let tr = self.temp_root();
                first.set(Some(tr), false, None, false);
                self.lastcallrets.clear();
                self.lastcallrets.push(first.clone());
                if d.kind == BuiltinKind::QPoll || !args.is_empty() {
                    self.push_builtin_ret(c, self.ast.bool_type);
                    self.lastcallrets.push(Val {
                        ty: Some(self.ast.bool_type),
                        ..Default::default()
                    });
                }
                return first;
            }
            BuiltinKind::EmbedFile => {
                let (blob, path) = self.embed_file(c, args);
                let ci = self.ast.nodes[c].call_info.get_or_insert_with(Box::default);
                ci.embedded_blob = Some(blob);
                ci.embedded_path = path;
                ci.ret_types.push(self.cu8slice);
                let mut v = Val {
                    ty: Some(self.cu8slice),
                    ..Default::default()
                };
                v.set(None, true, None, false);
                v.writable = false;
                return v;
            }
            BuiltinKind::Copy => {
                let av = self.check_v(args[0], None);
                self.ast.nodes[args[0]].expr_type = av.ty;
                let mut v = self.decay_ref(&av);
                let vt = v.ty.unwrap();
                if self.class_of(vt) == SizeClass::Root {
                    self.error(c, "root owners cannot be copied; bind a reference instead");
                }
                if matches!(self.ast.types[vt].kind, TypeKind::Slice { .. }) {
                    self.error(c, "copy takes a value or a reference, not a slice");
                }
                let in_temp = av
                    .root(&self.ast.vardefs)
                    .is_some_and(|id| self.ast.vardefs[id].is_temp);
                if (!av.lvalue || in_temp) && !self.ast.types[av.ty.unwrap()].is_plain_ref() {
                    self.error(c, "copy of a temporary: the value is fresh already");
                }
                self.no_rel_ref_copy(args[0], vt, 0, None, None);
                v.lvalue = false;
                if !v.holderset && self.holds_plain_ref(vt) {
                    v.contents = Self::bounds(&v.prov.roots);
                    v.holderfrom = self.holder_source(&v.prov.roots);
                    v.holderset = true;
                }
                let tr = self.temp_root();
                v.set(Some(tr), true, None, false);
                v.writable = false;
                self.push_builtin_ret(c, vt);
                return v;
            }
            BuiltinKind::FromBytes => {
                if c_tyargs.len() != 1 {
                    self.error(
                        c,
                        "from_bytes<T[>..]>(bytes) needs exactly one explicit type argument",
                    );
                }
                let t = self.subst(c_tyargs[0]);
                self.validate_type(t, c_line, ValidPos::Local);
                let ak = match self.ast.types[t].kind {
                    TypeKind::Array { akind, .. } => akind,
                    _ => ArrayKind::Fixed,
                };
                if !matches!(self.ast.types[t].kind, TypeKind::Array { .. })
                    || !matches!(ak, ArrayKind::Grow | ArrayKind::GrowShrink | ArrayKind::Var)
                {
                    let ts = self.type_str(t);
                    self.error(c, format!("from_bytes builds a resizable or variable array (T[>..], T[>..<], T[]), not {ts}"));
                }
                let el = match self.ast.types[t].kind {
                    TypeKind::Array { sub, .. } => sub,
                    _ => unreachable!(),
                };
                let mut why = String::new();
                if !self.verifiable_elem(el, el, &mut why) {
                    let ts = self.type_str(t);
                    self.error(c, format!("from_bytes<{ts}> has no verifier: {why}"));
                }
                if ak == ArrayKind::GrowShrink && self.holds_rel_ref(el) {
                    let ts = self.type_str(t);
                    self.error(c, format!("from_bytes<{ts}> cannot hold relative references: a shrink would free what they still name"));
                }
                self.check_arg(&mut args[0], Some(self.u8slice));
                self.push_builtin_ret(c, t);
                self.push_builtin_ret(c, self.ast.bool_type);
                let mut first = Val {
                    ty: Some(t),
                    ..Default::default()
                };
                let tr = self.temp_root();
                first.set(Some(tr), false, None, false);
                self.lastcallrets.clear();
                self.lastcallrets.push(first.clone());
                self.lastcallrets.push(Val {
                    ty: Some(self.ast.bool_type),
                    ..Default::default()
                });
                return first;
            }
            BuiltinKind::Default => {
                if c_tyargs.len() != 1 {
                    self.error(c, "default<T>() needs exactly one explicit type argument");
                }
                let t = self.subst(c_tyargs[0]);
                self.validate_type(t, c_line, ValidPos::Local);
                let vt = self.value_type(t);
                if self.class_of(vt) != SizeClass::Fixed {
                    let ts = self.type_str(t);
                    self.error(c, format!("default<T>() needs a fixed-size type, not {ts}"));
                }
                let mut why = String::new();
                if !self.has_default(t, &mut why) {
                    let ts = self.type_str(t);
                    self.error(c, format!("default<{ts}>() does not exist: {why}"));
                }
                self.push_builtin_ret(c, vt);
                let dinit = self.ast.nodes[c]
                    .call_info
                    .as_ref()
                    .and_then(|ci| ci.default_init)
                    .or_else(|| {
                        let new_init = match self.ast.types[t].kind {
                            TypeKind::Struct { .. }
                            | TypeKind::Enum { .. }
                            | TypeKind::Variant { .. } => {
                                let st = if matches!(self.ast.types[t].kind, TypeKind::Enum { .. })
                                {
                                    self.ast.variant_type_of(t, 0, c_line)
                                } else {
                                    t
                                };
                                let sl = self.ast.new_node(
                                    NodeKind::StructLit {
                                        ty: st,
                                        inits: Vec::new(),
                                        default_all: true,
                                    },
                                    c_line,
                                );
                                self.ast.nodes[sl].implicit = true;
                                Some(sl)
                            }
                            TypeKind::Array {
                                akind: ArrayKind::Fixed,
                                sub,
                                size,
                                ..
                            } if size > 0 => self.default_call(sub, c_line),
                            _ => None,
                        };
                        if let Some(init) = new_init {
                            self.ast.nodes[c]
                                .call_info
                                .get_or_insert_with(Box::default)
                                .default_init = Some(init);
                        }
                        new_init
                    });
                if let Some(mut init) = dinit {
                    let exp = match self.ast.types[t].kind {
                        TypeKind::Array { sub, .. } => sub,
                        _ => t,
                    };
                    let mut v = self.check_value(&mut init, Some(exp), false, false, false);
                    self.ast.nodes[c]
                        .call_info
                        .get_or_insert_with(Box::default)
                        .default_init = Some(init);
                    v.ty = Some(t);
                    if matches!(self.ast.types[t].kind, TypeKind::Array { .. }) {
                        v = self.temp_copy(&v);
                    }
                    return v;
                }
                let mut v = Val {
                    ty: Some(vt),
                    ..Default::default()
                };
                // An optional default is typed null, with no storage root.
                if !self.ast.types[vt].is_optional() {
                    v.set(None, true, None, false);
                }
                v.writable = true;
                if !self.ast.types[vt].is_ref_or_slice() {
                    v = self.temp_copy(&v);
                }
                return v;
            }
            _ => {}
        }

        self.check_builtin_member(c, d, args, precv)
    }
}
