use std::collections::HashMap;

use crate::diag::{Diagnostic, Line};
pub use crate::token::{ArrayKind, IntStorage, TType};

pub type TypeId = usize;
pub type NodeId = usize;
pub type FnId = usize;
pub type StructId = usize;
pub type EnumId = usize;
pub type AliasId = usize;
pub type EffectId = usize;
pub type HandlerId = usize;

#[derive(Debug, Clone)]
pub struct EffectRef {
    pub name: String,
    pub ns: String,
    pub args: Vec<TypeId>,
    pub line: Line,
}

#[derive(Debug, Clone)]
pub enum TypeKind {
    Unresolved {
        name: String,
        ns: String,
        args: Vec<TypeId>,
        varmode: bool,
    },
    Generic {
        name: String,
        ns: String,
        args: Vec<TypeId>,
        varmode: bool,
    },
    PrimInt(IntStorage),
    PrimFloat {
        is_f32: bool,
    },
    PrimBool,
    Index {
        storage: IntStorage,
        upto: bool,
        name: String,
        ns: String,
    },
    Array {
        akind: ArrayKind,
        sub: TypeId,
        size_expr: Option<NodeId>,
        len_storage: Option<IntStorage>,
    },
    Slice {
        sub: TypeId,
    },
    Ref {
        sub: TypeId,
        optional: bool,
        len_storage: Option<IntStorage>,
        pool_name: String,
        pool_ns: String,
    },
    Variant {
        adt: TypeId,
        name: String,
    },
    Fn {
        has_sig: bool,
        args: Vec<TypeId>,
        rets: Vec<TypeId>,
    },
    Refined {
        base: TypeId,
        pred: NodeId,
    },
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeKind,
    pub cq: bool,
    pub tracked: bool,
    pub effects: Vec<EffectRef>,
    pub line: Line,
}

#[derive(Debug, Clone)]
pub struct GenericParam {
    pub name: String,
    pub bound: Option<TypeId>,
    pub line: Line,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: Option<TypeId>,
    pub default_val: Option<NodeId>,
    pub is_const: bool,
    pub is_pad: bool,
    pub pad_size: i64,
    pub line: Line,
    pub doc: String,
}

#[derive(Debug, Clone)]
pub struct SVariant {
    pub name: String,
    pub has_payload: bool,
    pub fields: Vec<Field>,
    pub discharge_req: Option<NodeId>,
    pub line: Line,
    pub doc: String,
}

#[derive(Debug, Clone)]
pub struct SStruct {
    pub name: String,
    pub ns: String,
    pub qname: String,
    pub is_root: bool,
    pub is_tracked: bool,
    pub generics: Vec<GenericParam>,
    pub fields: Vec<Field>,
    pub discharge_req: Option<NodeId>,
    pub broken: bool,
    pub line: Line,
    pub end: Line,
    pub doc: String,
}

#[derive(Debug, Clone)]
pub struct SEnum {
    pub name: String,
    pub ns: String,
    pub qname: String,
    pub is_tracked: bool,
    pub generics: Vec<GenericParam>,
    pub variants: Vec<SVariant>,
    pub broken: bool,
    pub line: Line,
    pub end: Line,
    pub doc: String,
}

#[derive(Debug, Clone)]
pub struct SAlias {
    pub name: String,
    pub ns: String,
    pub qname: String,
    pub ty: TypeId,
    pub line: Line,
    pub end: Line,
    pub doc: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractKind {
    Requires,
    Ensures,
    Decreases,
    Invariant,
}

#[derive(Debug, Clone)]
pub struct Contract {
    pub kind: ContractKind,
    pub expr: NodeId,
    pub line: Line,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: Option<TypeId>,
    pub default_val: Option<NodeId>,
    pub is_var: bool,
    pub is_tracked: bool,
    pub line: Line,
}

#[derive(Debug, Clone)]
pub struct EffectMember {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub params: Vec<Param>,
    pub rets: Vec<TypeId>,
    pub contracts: Vec<Contract>,
    pub line: Line,
}

#[derive(Debug, Clone)]
pub struct SEffect {
    pub name: String,
    pub ns: String,
    pub qname: String,
    pub is_pub: bool,
    pub generics: Vec<GenericParam>,
    pub members: Vec<EffectMember>,
    pub broken: bool,
    pub line: Line,
    pub end: Line,
}

#[derive(Debug, Clone)]
pub struct HandlerMember {
    pub name: String,
    pub params: Vec<Param>,
    pub body: NodeId,
    pub line: Line,
}

#[derive(Debug, Clone)]
pub struct SHandler {
    pub name: String,
    pub ns: String,
    pub qname: String,
    pub is_pub: bool,
    pub generics: Vec<GenericParam>,
    pub params: Vec<Param>,
    pub effect_name: String,
    pub effect_args: Vec<TypeId>,
    pub members: Vec<HandlerMember>,
    pub broken: bool,
    pub line: Line,
    pub end: Line,
}

#[derive(Debug, Clone)]
pub struct SFunction {
    pub name: String,
    pub ns: String,
    pub qname: String,
    pub cname: String,
    pub dylib: String,
    pub is_pub: bool,
    pub is_nested: bool,
    pub is_extern: bool,
    pub is_export: bool,
    pub is_simd: bool,
    pub is_inline: bool,
    pub is_rec: bool,
    pub is_thread: bool,
    pub is_spec: bool,
    pub is_property: bool,
    pub is_proof: bool,
    pub checkfree: bool,
    pub verified_props: Vec<String>,
    pub outer: Option<FnId>,
    pub generics: Vec<GenericParam>,
    pub params: Vec<Param>,
    pub has_rets: bool,
    pub rets: Vec<TypeId>,
    pub has_effect_row: bool,
    pub effects: Vec<EffectRef>,
    pub contracts: Vec<Contract>,
    pub body: Option<NodeId>,
    pub broken: bool,
    pub broken_sig: bool,
    pub line: Line,
    pub end: Line,
    pub doc: String,
}

#[derive(Debug, Clone)]
pub struct Import {
    pub path: String,
    pub relative: bool,
    pub source: String,
    pub line: Line,
    pub end: Line,
}

#[derive(Debug, Clone)]
pub struct Package {
    pub name: String,
    pub root: String,
    pub stdlib: bool,
    pub cache_key: String,
    pub builtin: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpansionSource {
    Constants,
    Fields,
    Variants,
    Types,
}

#[derive(Debug, Clone)]
pub struct PatItem {
    pub lo: NodeId,
    pub hi: Option<NodeId>,
}

#[derive(Debug, Clone)]
pub struct Pattern {
    pub is_wildcard: bool,
    pub items: Vec<PatItem>,
    pub by_ref: bool,
    pub binder: String,
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pat: Option<Pattern>,
    pub body: Option<NodeId>,
    pub expansion: Option<NodeId>,
}

#[derive(Debug, Clone)]
pub struct FieldInit {
    pub name: String,
    pub val: NodeId,
}

#[derive(Debug, Clone)]
pub struct CalcStep {
    pub op: TType,
    pub lhs: Option<NodeId>,
    pub rhs: NodeId,
    pub by_block: Option<NodeId>,
    pub line: Line,
}

#[derive(Debug, Clone)]
pub enum NodeKind {
    IntLit {
        val: i64,
        attr: String,
        is_uns: bool,
    },
    FltLit {
        val: f64,
        attr: String,
    },
    StrLit {
        val: String,
        multiline: bool,
    },
    BoolLit(bool),
    NullLit,
    SelfRef,
    Ident {
        name: String,
        ns: String,
    },
    Unary {
        op: TType,
        expr: NodeId,
    },
    Binary {
        op: TType,
        lhs: NodeId,
        rhs: NodeId,
    },
    AsCast {
        expr: NodeId,
        ty: TypeId,
        unchecked: bool,
    },
    Dot {
        obj: NodeId,
        name: String,
        ns: String,
        incomplete: bool,
    },
    Index {
        obj: NodeId,
        idx: NodeId,
    },
    SliceExpr {
        obj: NodeId,
        lo: Option<NodeId>,
        hi: Option<NodeId>,
        lo_from_end: bool,
        hi_from_end: bool,
    },
    Call {
        callee: NodeId,
        tyargs: Vec<TypeId>,
        args: Vec<NodeId>,
        trailing: Option<NodeId>,
    },
    ArrayLit {
        elems: Vec<NodeId>,
        fill_val: Option<NodeId>,
        fill_count: Option<NodeId>,
        cap_expr: Option<NodeId>,
    },
    StructLit {
        ty: TypeId,
        inits: Vec<FieldInit>,
        default_all: bool,
    },
    FunVal {
        params: Vec<Param>,
        explicit_params: bool,
        body: NodeId,
    },
    Block {
        stmts: Vec<NodeId>,
        tail: Option<NodeId>,
        broken_at: i32,
    },
    EarlyBlock(NodeId),
    IfExpr {
        cond: NodeId,
        then_b: NodeId,
        else_b: Option<NodeId>,
    },
    While {
        cond: NodeId,
        body: NodeId,
    },
    LoopExpr {
        body: NodeId,
    },
    ForLoop {
        by_ref: bool,
        var: String,
        idx_var: String,
        var_type: Option<TypeId>,
        idx_type: Option<TypeId>,
        iter: NodeId,
        body: NodeId,
    },
    RangeExpr {
        lo: NodeId,
        hi: NodeId,
    },
    MatchExpr {
        scrutinee: NodeId,
        arms: Vec<MatchArm>,
    },
    ConstFor {
        names: Vec<String>,
        source: ExpansionSource,
        constants: Vec<NodeId>,
        types: Vec<TypeId>,
        inits: Vec<FieldInit>,
        arms: Vec<MatchArm>,
        arm_fragments: bool,
        body: Option<NodeId>,
    },
    Return {
        vals: Vec<NodeId>,
        from: String,
        ns: String,
    },
    Break(Option<NodeId>),
    Continue,
    Defer(NodeId),
    Assign {
        op: TType,
        lhs: NodeId,
        rhs: NodeId,
    },
    IncDec {
        op: TType,
        lhs: NodeId,
    },
    VarDecl {
        is_var: bool,
        is_const: bool,
        is_global: bool,
        is_pub: bool,
        by_ref: bool,
        results: bool,
        names: Vec<String>,
        ns: String,
        ty: Option<TypeId>,
        inits: Vec<NodeId>,
        doc: String,
    },
    StructDecl(StructId),
    EnumDecl(EnumId),
    AliasDecl(AliasId),
    FnDecl(FnId),
    EffectDecl(EffectId),
    HandlerDecl(HandlerId),
    WithExpr {
        handler_name: String,
        handler_args: Vec<NodeId>,
        inline_tyargs: Vec<TypeId>,
        inline_members: Vec<HandlerMember>,
        is_inline: bool,
        body: NodeId,
    },
    ProofBy {
        expr: NodeId,
        by_block: NodeId,
    },
    AssertStmt {
        expr: NodeId,
        by_block: Option<NodeId>,
    },
    ContractStmt(Contract),
    CalcStmt(Vec<CalcStep>),
    RevealStmt {
        is_hide: bool,
        name: String,
    },
}

#[derive(Debug, Clone)]
pub struct Node {
    pub kind: NodeKind,
    pub line: Line,
    pub end: Line,
}

#[derive(Debug, Default, Clone)]
pub struct NamespaceTable {
    pub struct_map: HashMap<String, StructId>,
    pub enum_map: HashMap<String, EnumId>,
    pub alias_map: HashMap<String, AliasId>,
    pub effect_map: HashMap<String, EffectId>,
    pub handler_map: HashMap<String, HandlerId>,
    pub function_map: HashMap<String, Vec<FnId>>,
    pub global_map: HashMap<String, NodeId>,
}

impl NamespaceTable {
    pub fn type_name_exists(&self, name: &str) -> bool {
        self.struct_map.contains_key(name)
            || self.enum_map.contains_key(name)
            || self.alias_map.contains_key(name)
    }
}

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
}

#[derive(Debug, Default)]
pub struct Ast {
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
}

impl Ast {
    pub fn new() -> Self {
        Self::default()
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
        }
    }

    pub fn drop_since(&mut self, m: DeclMark) {
        self.types.truncate(m.types_len);
        self.nodes.truncate(m.nodes_len);
        self.functions.truncate(m.functions_len);
        self.structs.truncate(m.structs_len);
        self.enums.truncate(m.enums_len);
        self.aliases.truncate(m.aliases_len);
        self.effects.truncate(m.effects_len);
        self.handlers.truncate(m.handlers_len);
        self.topdecls.truncate(m.topdecls_len);
        self.globals.truncate(m.globals_len);
    }

    pub fn new_type(&mut self, kind: TypeKind, line: Line) -> TypeId {
        let id = self.types.len();
        self.types.push(TypeExpr {
            kind,
            cq: false,
            tracked: false,
            effects: Vec::new(),
            line,
        });
        id
    }

    pub fn new_node(&mut self, kind: NodeKind, line: Line) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(Node {
            kind,
            line,
            end: line,
        });
        id
    }

    pub fn finish(&mut self, id: NodeId, end: Line) -> NodeId {
        self.nodes[id].end = end;
        id
    }

    pub fn const_of(&mut self, tid: TypeId) -> TypeId {
        let mut copy = self.types[tid].clone();
        copy.cq = true;
        let id = self.types.len();
        self.types.push(copy);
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
            },
            line,
        )
    }

    pub fn variant_of(&mut self, adt: TypeId, name: String, line: Line) -> TypeId {
        self.new_type(TypeKind::Variant { adt, name }, line)
    }

    pub fn prim_type_for_token(&mut self, tok: TType, line: Line) -> TypeId {
        let kind = match tok {
            TType::TBool => TypeKind::PrimBool,
            TType::TVarint => TypeKind::PrimInt(IntStorage::Varint),
            TType::TI8 => TypeKind::PrimInt(IntStorage::I8),
            TType::TI16 => TypeKind::PrimInt(IntStorage::I16),
            TType::TI32 => TypeKind::PrimInt(IntStorage::I32),
            TType::TI64 => TypeKind::PrimInt(IntStorage::I64),
            TType::TU8 => TypeKind::PrimInt(IntStorage::U8),
            TType::TU16 => TypeKind::PrimInt(IntStorage::U16),
            TType::TU32 => TypeKind::PrimInt(IntStorage::U32),
            TType::TU64 => TypeKind::PrimInt(IntStorage::U64),
            TType::TF32 => TypeKind::PrimFloat { is_f32: true },
            TType::TF64 => TypeKind::PrimFloat { is_f32: false },
            _ => unreachable!("not a primitive type token"),
        };
        self.new_type(kind, line)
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

    pub fn report(&mut self, d: Diagnostic) {
        self.diagnostics.push(d);
    }

    pub fn warn(&mut self, d: Diagnostic) {
        self.warnings.push(d);
    }
}
