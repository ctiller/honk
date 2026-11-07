pub mod decls;
pub mod ir;
pub mod nodes;
pub mod programs;
pub mod surface;
pub mod types;

pub use decls::*;
pub use ir::*;
pub use nodes::*;
pub use types::*;

use std::collections::HashMap;

use crate::diag::{Diagnostic, Line};

#[derive(Debug, Clone, Copy)]
pub struct DeclMark {
    pub types_len: usize,
    pub nodes_len: usize,
    pub functions_len: usize,
    pub structs_len: usize,
    pub enums_len: usize,
    pub aliases_len: usize,
    pub effects_len: usize,
    pub handlers_len: usize,
    pub topdecls_len: usize,
    pub globals_len: usize,
    pub vardefs_len: usize,
    pub structinsts_len: usize,
    pub enuminsts_len: usize,
    pub fnspecs_len: usize,
}

#[derive(Debug, Clone)]
pub struct Ast {
    pub surface: surface::Surface,
    pub types: Vec<TypeExpr>,
    pub nodes: Vec<Node>,
    pub functions: Vec<SFunction>,
    pub structs: Vec<SStruct>,
    pub enums: Vec<SEnum>,
    pub aliases: Vec<SAlias>,
    pub effects: Vec<SEffect>,
    pub handlers: Vec<SHandler>,
    pub topdecls: Vec<NodeId>,
    pub globals: Vec<NodeId>,
    pub namespaces: HashMap<String, NamespaceTable>,
    pub sources: Vec<(String, String)>,
    pub file_pkg: Vec<usize>,
    pub packages: Vec<Package>,
    pub diagnostics: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
    pub int_types: [TypeId; 9],
    pub flt_types: [TypeId; 2],
    pub bool_type: TypeId,
    pub void_type: TypeId,
    pub next_detail_id: usize,
    pub vardefs: Vec<VarDef>,
    pub structinsts: Vec<StructInst>,
    pub enuminsts: Vec<EnumInst>,
    pub fnspecs: FnSpecVec,
    pub exemplarspecs: Vec<FnSpec>,
    pub embedded_files: HashMap<String, Vec<u8>>,
    pub imports: Vec<(Line, Line, String)>,
    pub exemplars: bool,
    pub prelude_file: Option<usize>,
}

impl Default for Ast {
    fn default() -> Self {
        Self::new()
    }
}

impl Ast {
    pub fn new() -> Self {
        let mut ast = Self {
            surface: Default::default(),
            types: Vec::new(),
            nodes: Vec::new(),
            functions: Vec::new(),
            structs: Vec::new(),
            enums: Vec::new(),
            aliases: Vec::new(),
            effects: Vec::new(),
            handlers: Vec::new(),
            topdecls: Vec::new(),
            globals: Vec::new(),
            namespaces: HashMap::new(),
            sources: Vec::new(),
            file_pkg: Vec::new(),
            packages: Vec::new(),
            diagnostics: Vec::new(),
            warnings: Vec::new(),
            int_types: [0; 9],
            flt_types: [0; 2],
            bool_type: 0,
            void_type: 0,
            next_detail_id: 0,
            vardefs: Vec::new(),
            structinsts: Vec::new(),
            enuminsts: Vec::new(),
            fnspecs: FnSpecVec::new(),
            exemplarspecs: Vec::new(),
            embedded_files: HashMap::new(),
            imports: Vec::new(),
            exemplars: false,
            prelude_file: None,
        };

        let storages = [
            IntStorage::I8,
            IntStorage::I16,
            IntStorage::I32,
            IntStorage::I64,
            IntStorage::U8,
            IntStorage::U16,
            IntStorage::U32,
            IntStorage::U64,
            IntStorage::Varint,
        ];
        for (i, s) in storages.into_iter().enumerate() {
            ast.int_types[i] = ast.new_type(TypeKind::PrimInt(s), Line::default());
        }

        ast.flt_types[0] = ast.new_type(TypeKind::PrimFloat { is_f32: true }, Line::default());
        ast.flt_types[1] = ast.new_type(TypeKind::PrimFloat { is_f32: false }, Line::default());
        ast.bool_type = ast.new_type(TypeKind::PrimBool, Line::default());
        ast.void_type = ast.new_type(TypeKind::Void, Line::default());

        ast
    }

    pub fn mark(&self) -> DeclMark {
        DeclMark {
            types_len: self.types.len(),
            nodes_len: self.nodes.len(),
            functions_len: self.functions.len(),
            structs_len: self.structs.len(),
            enums_len: self.enums.len(),
            aliases_len: self.aliases.len(),
            effects_len: self.effects.len(),
            handlers_len: self.handlers.len(),
            topdecls_len: self.topdecls.len(),
            globals_len: self.globals.len(),
            vardefs_len: self.vardefs.len(),
            structinsts_len: self.structinsts.len(),
            enuminsts_len: self.enuminsts.len(),
            fnspecs_len: self.fnspecs.len(),
        }
    }

    pub fn drop_since(&mut self, m: DeclMark) {
        self.types.truncate(m.types_len);
        for t in &mut self.types {
            if t.twin.is_some_and(|tw| tw >= m.types_len) {
                t.twin = None;
            }
        }
        self.nodes.truncate(m.nodes_len);
        self.surface.drop_since(m.nodes_len);
        self.functions.truncate(m.functions_len);
        self.structs.truncate(m.structs_len);
        self.enums.truncate(m.enums_len);
        self.aliases.truncate(m.aliases_len);
        self.effects.truncate(m.effects_len);
        self.handlers.truncate(m.handlers_len);
        self.topdecls.truncate(m.topdecls_len);
        self.globals.truncate(m.globals_len);
        self.vardefs.truncate(m.vardefs_len);
        self.structinsts.truncate(m.structinsts_len);
        self.enuminsts.truncate(m.enuminsts_len);
        self.fnspecs.truncate(m.fnspecs_len);
    }

    pub fn alloc_detail_id(&mut self) -> usize {
        let id = self.next_detail_id;
        self.next_detail_id += 1;
        id
    }

    pub fn new_type(&mut self, kind: TypeKind, line: Line) -> TypeId {
        let id = self.types.len();
        let detail_id = self.alloc_detail_id();
        self.types.push(TypeExpr {
            kind,
            cq: false,
            excl: false,
            alias_use: false,
            tracked: false,
            ix: None,
            effects: Vec::new(),
            line,
            detail_id,
            twin: None,
        });
        id
    }

    pub fn new_node(&mut self, kind: NodeKind, line: Line) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(Node::new(kind, line));
        id
    }

    pub fn finish(&mut self, id: NodeId, end: Line) -> NodeId {
        self.nodes[id].end = end;
        id
    }

    pub fn const_of(&mut self, tid: TypeId) -> TypeId {
        if self.types[tid].cq {
            return tid;
        }
        if let Some(tw) = self.types[tid].twin {
            return tw;
        }
        let mut copy = self.types[tid].clone();
        copy.cq = true;
        copy.twin = Some(tid);
        let id = self.types.len();
        self.types[tid].twin = Some(id);
        self.types.push(copy);
        id
    }

    pub fn plain_of(&mut self, tid: TypeId) -> TypeId {
        if !self.types[tid].cq
            || matches!(
                self.types[tid].kind,
                TypeKind::Ref { .. } | TypeKind::Slice { .. }
            )
        {
            return tid;
        }
        if let Some(tw) = self.types[tid].twin {
            return tw;
        }
        let mut copy = self.types[tid].clone();
        copy.cq = false;
        copy.twin = Some(tid);
        let id = self.types.len();
        self.types[tid].twin = Some(id);
        self.types.push(copy);
        id
    }

    pub fn set_type_array_size(&mut self, tid: TypeId, v: i64) {
        let twin = self.types[tid].twin;
        if let TypeKind::Array { size, .. } = &mut self.types[tid].kind {
            *size = v;
        }
        if let Some(tw) = twin
            && let TypeKind::Array { size, .. } = &mut self.types[tw].kind
        {
            *size = v;
        }
    }

    pub fn set_type_array_sub(&mut self, tid: TypeId, elem: TypeId) {
        let twin = self.types[tid].twin;
        if let TypeKind::Array { sub, .. } = &mut self.types[tid].kind {
            *sub = elem;
        }
        if let Some(tw) = twin
            && let TypeKind::Array { sub, .. } = &mut self.types[tw].kind
        {
            *sub = elem;
        }
    }

    pub fn set_type_struct_inst(&mut self, tid: TypeId, inst_id: StructInstId) {
        let twin = self.types[tid].twin;
        if let TypeKind::Struct { inst, .. } = &mut self.types[tid].kind {
            *inst = Some(inst_id);
        }
        if let Some(tw) = twin
            && let TypeKind::Struct { inst, .. } = &mut self.types[tw].kind
        {
            *inst = Some(inst_id);
        }
    }

    pub fn set_type_enum_inst(&mut self, tid: TypeId, inst_id: EnumInstId) {
        let twin = self.types[tid].twin;
        if let TypeKind::Enum { inst, .. } = &mut self.types[tid].kind {
            *inst = Some(inst_id);
        }
        if let Some(tw) = twin
            && let TypeKind::Enum { inst, .. } = &mut self.types[tw].kind
        {
            *inst = Some(inst_id);
        }
    }

    pub fn no_index(&self, tid: TypeId) -> TypeId {
        if let TypeKind::PrimInt(s) = self.types[tid].kind
            && self.types[tid].ix.is_some()
        {
            self.int_types[s as usize]
        } else {
            tid
        }
    }

    pub fn index_type_of(
        &mut self,
        s: IntStorage,
        arr: VarDefId,
        upto: bool,
        line: Line,
    ) -> TypeId {
        let detail_id = self.alloc_detail_id();
        let id = self.types.len();
        self.types.push(TypeExpr {
            kind: TypeKind::PrimInt(s),
            cq: false,
            excl: false,
            alias_use: false,
            tracked: false,
            ix: Some(TypeIndex {
                name: self.vardefs[arr].name.clone(),
                ns: String::new(),
                arr: Some(arr),
                upto,
                at: line,
            }),
            effects: Vec::new(),
            line,
            detail_id,
            twin: None,
        });
        id
    }

    pub fn slice_of(&mut self, sub: TypeId, line: Line) -> TypeId {
        self.new_type(TypeKind::Slice { sub }, line)
    }

    pub fn ref_to(&mut self, sub: TypeId, line: Line, optional: bool) -> TypeId {
        self.new_type(
            TypeKind::Ref {
                sub,
                optional,
                len_storage: None,
                pool_name: String::new(),
                pool_ns: String::new(),
                pool: None,
            },
            line,
        )
    }

    pub fn array_of(&mut self, sub: TypeId, akind: ArrayKind, line: Line, size: i64) -> TypeId {
        let detail_id = self.alloc_detail_id();
        let id = self.types.len();
        self.types.push(TypeExpr {
            kind: TypeKind::Array {
                akind,
                sub,
                size_expr: None,
                len_storage: None,
                size,
            },
            cq: false,
            excl: false,
            alias_use: false,
            tracked: false,
            ix: None,
            effects: Vec::new(),
            line,
            detail_id,
            twin: None,
        });
        id
    }

    pub fn struct_of(&mut self, st: StructId, args: Vec<TypeId>, line: Line) -> TypeId {
        let detail_id = self.alloc_detail_id();
        let id = self.types.len();
        self.types.push(TypeExpr {
            kind: TypeKind::Struct {
                st,
                args,
                inst: None,
            },
            cq: false,
            excl: false,
            alias_use: false,
            tracked: false,
            ix: None,
            effects: Vec::new(),
            line,
            detail_id,
            twin: None,
        });
        id
    }

    pub fn enum_of(&mut self, en: EnumId, args: Vec<TypeId>, varmode: bool, line: Line) -> TypeId {
        let detail_id = self.alloc_detail_id();
        let id = self.types.len();
        self.types.push(TypeExpr {
            kind: TypeKind::Enum {
                en,
                args,
                varmode,
                inst: None,
            },
            cq: false,
            excl: false,
            alias_use: false,
            tracked: false,
            ix: None,
            effects: Vec::new(),
            line,
            detail_id,
            twin: None,
        });
        id
    }

    pub fn variant_of(&mut self, adt: TypeId, name: String, line: Line) -> TypeId {
        self.new_type(
            TypeKind::Variant {
                adt,
                name,
                variant: None,
            },
            line,
        )
    }

    pub fn variant_type_of(&mut self, enum_type: TypeId, v: usize, line: Line) -> TypeId {
        let (en, args, varmode) = match &self.types[enum_type].kind {
            TypeKind::Enum {
                en, args, varmode, ..
            } => (*en, args.clone(), *varmode),
            _ => unreachable!("not an enum type"),
        };
        let base = if varmode {
            self.enum_of(en, args, false, line)
        } else {
            enum_type
        };
        let vname = self.enums[en].variants[v].name.clone();
        let detail_id = self.alloc_detail_id();
        let id = self.types.len();
        self.types.push(TypeExpr {
            kind: TypeKind::Variant {
                adt: base,
                name: vname,
                variant: Some(v),
            },
            cq: false,
            excl: false,
            alias_use: false,
            tracked: false,
            ix: None,
            effects: Vec::new(),
            line,
            detail_id,
            twin: None,
        });
        id
    }

    pub fn nominal_ns(&self, mut tid: TypeId) -> &str {
        loop {
            match &self.types[tid].kind {
                TypeKind::Struct { st, .. } => return &self.structs[*st].ns,
                TypeKind::Enum { en, .. } => return &self.enums[*en].ns,
                TypeKind::Variant { adt, .. } => tid = *adt,
                _ => return "",
            }
        }
    }

    pub fn lookup_type_ns<'a>(
        &'a self,
        name: &'a str,
        usens: &'a str,
    ) -> Option<(&'a NamespaceTable, &'a str)> {
        let (leaf, ns, qualified) = split_name(name, usens);
        let mut n = self.find_ns(ns);
        if (!n.is_some_and(|t| t.type_name_exists(leaf))) && !qualified && !ns.is_empty() {
            n = self.find_ns("");
        }
        n.map(|t| (t, leaf))
    }

    pub fn lookup_struct(&self, name: &str, usens: &str) -> Option<StructId> {
        let (table, leaf) = self.lookup_type_ns(name, usens)?;
        table.struct_map.get(leaf).copied()
    }

    pub fn lookup_enum(&self, name: &str, usens: &str) -> Option<EnumId> {
        let (table, leaf) = self.lookup_type_ns(name, usens)?;
        table.enum_map.get(leaf).copied()
    }

    pub fn lookup_alias(&self, name: &str, usens: &str) -> Option<AliasId> {
        let (table, leaf) = self.lookup_type_ns(name, usens)?;
        table.alias_map.get(leaf).copied()
    }

    pub fn lookup_global(&self, name: &str, usens: &str) -> Option<NodeId> {
        let (leaf, ns, qualified) = split_name(name, usens);
        if let Some(n) = self.find_ns(ns)
            && let Some(&g) = n.global_map.get(leaf)
        {
            return Some(g);
        }
        if qualified || ns.is_empty() {
            return None;
        }
        let n = self.find_ns("")?;
        n.global_map.get(leaf).copied()
    }

    pub fn lookup_functions(&self, name: &str, usens: &str) -> &[FnId] {
        let (leaf, ns, qualified) = split_name(name, usens);
        if let Some(n) = self.find_ns(ns)
            && let Some(fns) = n.function_map.get(leaf)
        {
            return fns;
        }
        if qualified || ns.is_empty() {
            return &[];
        }
        if let Some(n) = self.find_ns("")
            && let Some(fns) = n.function_map.get(leaf)
        {
            return fns;
        }
        &[]
    }

    pub fn lookup_methods(&self, name: &str, usens: &str, recv_type: TypeId) -> &[FnId] {
        let tns = self.nominal_ns(recv_type);
        if !tns.is_empty()
            && let Some(n) = self.find_ns(tns)
            && let Some(fns) = n.function_map.get(name)
        {
            return fns;
        }
        self.lookup_functions(name, usens)
    }

    pub fn main_function(&self) -> Option<FnId> {
        let n = self.find_ns("")?;
        let fns = n.function_map.get("main")?;
        if fns.len() == 1 { Some(fns[0]) } else { None }
    }

    pub fn declares_main(&self) -> bool {
        self.namespaces
            .values()
            .any(|n| n.function_map.contains_key("main"))
    }

    pub fn stdlib_file(&self, file_idx: usize) -> bool {
        if file_idx >= self.file_pkg.len() {
            return false;
        }
        let pkg = self.file_pkg[file_idx];
        pkg < self.packages.len() && self.packages[pkg].stdlib
    }

    pub fn new_var_def(&mut self, name: String, line: Line) -> VarDefId {
        let id = self.vardefs.len();
        self.vardefs.push(VarDef::new(name, line));
        id
    }

    pub fn new_struct_inst(&mut self, st: StructId, args: Vec<TypeId>) -> StructInstId {
        let id = self.structinsts.len();
        self.structinsts.push(StructInst::new(st, args));
        id
    }

    pub fn new_enum_inst(&mut self, en: EnumId, args: Vec<TypeId>, varmode: bool) -> EnumInstId {
        let id = self.enuminsts.len();
        self.enuminsts.push(EnumInst::new(en, args, varmode));
        id
    }

    pub fn new_fn_spec(&mut self, sf: FnId) -> FnSpecId {
        let id = self.fnspecs.len();
        self.fnspecs.push(FnSpec::new(id, sf));
        id
    }

    pub fn new_fun_val_env(&mut self, sf: FnId) -> FnSpecId {
        self.fnspecs.push_fvenv(FnSpec::new(0, sf))
    }

    pub fn prim_type_for_token(&mut self, tok: TType, _line: Line) -> TypeId {
        match tok {
            TType::TBool => self.bool_type,
            TType::TVarint => self.int_types[IntStorage::Varint as usize],
            TType::TI8 => self.int_types[IntStorage::I8 as usize],
            TType::TI16 => self.int_types[IntStorage::I16 as usize],
            TType::TI32 => self.int_types[IntStorage::I32 as usize],
            TType::TI64 => self.int_types[IntStorage::I64 as usize],
            TType::TU8 => self.int_types[IntStorage::U8 as usize],
            TType::TU16 => self.int_types[IntStorage::U16 as usize],
            TType::TU32 => self.int_types[IntStorage::U32 as usize],
            TType::TU64 => self.int_types[IntStorage::U64 as usize],
            TType::TF32 => self.flt_types[0],
            TType::TF64 => self.flt_types[1],
            _ => unreachable!("not a primitive type token"),
        }
    }

    pub fn qualified_name(ns: &str, name: &str) -> String {
        if ns.is_empty() {
            name.to_string()
        } else {
            format!("{ns}::{name}")
        }
    }

    pub fn ns_mut(&mut self, ns: &str) -> &mut NamespaceTable {
        self.namespaces.entry(ns.to_string()).or_default()
    }

    pub fn find_ns(&self, ns: &str) -> Option<&NamespaceTable> {
        self.namespaces.get(ns)
    }

    pub fn diagnostic_text(&self, d: &Diagnostic, with_source: bool) -> String {
        let known = d.file_idx < self.sources.len();
        let filename = if known {
            self.sources[d.file_idx].0.as_str()
        } else {
            ""
        };
        let src = if known && with_source {
            Some(self.sources[d.file_idx].1.as_str())
        } else {
            None
        };
        crate::diag::render_diagnostic(d, filename, src, false)
    }

    pub fn report(&mut self, mut d: Diagnostic) {
        d.warning = false;
        d.message = surface::display_names(&d.message, &self.surface.display);
        if d.text.is_empty() {
            d.text = self.diagnostic_text(&d, true);
        }
        self.diagnostics.push(d);
    }

    pub fn warn(&mut self, mut d: Diagnostic) {
        d.warning = true;
        d.text = self.diagnostic_text(&d, false);
        self.warnings.push(d);
    }

    pub fn tail_of(&self, b: NodeId) -> Option<NodeId> {
        match self.nodes[b].kind {
            NodeKind::Block { tail, .. } => tail,
            _ => None,
        }
    }

    pub fn for_each_root_tree(&self, mut f: impl FnMut(NodeId)) {
        for &g in &self.globals {
            if let NodeKind::VarDecl { inits, .. } = &self.nodes[g].kind {
                for &i in inits {
                    f(i);
                }
            }
        }
    }

    pub fn free_var_arg(&self, call: NodeId, v: VarDefId) -> VarDefId {
        if let Some(ci) = &self.nodes[call].call_info {
            for &(from, to) in &ci.fv_remap {
                if from == v {
                    return to;
                }
            }
        }
        v
    }

    pub fn first_arg(&self, call: NodeId) -> Option<NodeId> {
        let NodeKind::Call { callee, args, .. } = &self.nodes[call].kind else {
            return None;
        };
        if let NodeKind::Dot { obj, .. } = &self.nodes[*callee].kind {
            return Some(*obj);
        }
        args.first().copied()
    }

    pub fn arg_nodes(&self, call: NodeId) -> Vec<NodeId> {
        let mut an = Vec::new();
        let NodeKind::Call { callee, args, .. } = &self.nodes[call].kind else {
            return an;
        };
        if let NodeKind::Dot { obj, .. } = &self.nodes[*callee].kind {
            an.push(*obj);
        }
        an.extend(args);
        an
    }

    pub fn value_arg_nodes(&self, call: NodeId) -> Vec<NodeId> {
        let mut an = self.arg_nodes(call);
        while let Some(&last) = an.last() {
            if let Some(et) = self.nodes[last].expr_type
                && matches!(self.types[et].kind, TypeKind::Fn { .. })
            {
                an.pop();
            } else {
                break;
            }
        }
        an
    }

    pub fn set_arg_node(&mut self, call: NodeId, mut i: usize, n: NodeId) {
        let NodeKind::Call { callee, .. } = self.nodes[call].kind else {
            return;
        };
        if let NodeKind::Dot { obj, .. } = &mut self.nodes[callee].kind {
            if i == 0 {
                *obj = n;
                return;
            }
            i -= 1;
        }
        if let NodeKind::Call { args, .. } = &mut self.nodes[call].kind
            && i < args.len()
        {
            args[i] = n;
        }
    }

    pub fn set_arg_nodes(&mut self, call: NodeId, an: &[NodeId]) {
        for (i, &n) in an.iter().enumerate() {
            self.set_arg_node(call, i, n);
        }
    }
}
