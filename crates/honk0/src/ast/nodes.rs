use crate::diag::Line;
use crate::token::TType;

use super::decls::*;
use super::types::*;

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
    pub variant_owner: Option<TypeId>,
}

impl PatItem {
    pub fn new(lo: NodeId, hi: Option<NodeId>) -> Self {
        Self {
            lo,
            hi,
            variant_owner: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Pattern {
    pub is_wildcard: bool,
    pub items: Vec<PatItem>,
    pub by_ref: bool,
    pub binder: String,
    pub at: Line,
    pub binder_at: Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ArmRange {
    pub lo: i64,
    pub hi: i64,
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pat: Option<Pattern>,
    pub body: Option<NodeId>,
    pub expansion: Option<NodeId>,
    pub generated: bool,
    pub variants: Vec<usize>,
    pub binder: Option<VarDefId>,
    pub ranges: Vec<ArmRange>,
}

impl MatchArm {
    pub fn new(pat: Option<Pattern>, body: Option<NodeId>) -> Self {
        Self {
            pat,
            body,
            expansion: None,
            generated: false,
            variants: Vec::new(),
            binder: None,
            ranges: Vec::new(),
        }
    }

    pub fn expansion(expansion: NodeId) -> Self {
        Self {
            pat: None,
            body: None,
            expansion: Some(expansion),
            generated: false,
            variants: Vec::new(),
            binder: None,
            ranges: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FieldInit {
    pub name: String,
    pub val: NodeId,
    pub from_default: bool,
    pub expansion_binding: usize,
    pub accessor_owner: Option<TypeId>,
    pub name_at: Option<Line>,
}

impl FieldInit {
    pub fn new(name: String, val: NodeId) -> Self {
        Self {
            name,
            val,
            from_default: false,
            expansion_binding: 0,
            accessor_owner: None,
            name_at: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CalcStep {
    pub op: TType,
    pub lhs: Option<NodeId>,
    pub rhs: NodeId,
    pub by_block: Option<NodeId>,
    pub line: Line,
}

pub type FieldPath = (VarDefId, Vec<usize>);

#[derive(Debug, Clone, Default)]
pub struct CallInfo {
    pub spec: Option<FnSpecId>,
    pub dispatch: Vec<FnSpecId>,
    pub dispatch_arg: i32,
    pub builtin: i32,
    pub fv_body: Option<NodeId>,
    pub default_init: Option<NodeId>,
    pub fv_params: Vec<VarDefId>,
    pub ret_types: Vec<TypeId>,
    pub fv_remap: Vec<(VarDefId, VarDefId)>,
    pub fmt_specs: Vec<(TypeId, FnSpecId)>,
    pub fmt_contexts: Vec<NodeId>,
    pub first_default: usize,
    pub n_defaults: usize,
    pub pool_check: bool,
    pub qtype: Option<TypeId>,
    pub embedded_blob: Option<Vec<u8>>,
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
        val: Vec<u8>,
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
        source_at: Line,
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
    InlineBlock {
        sf: FnId,
        spec: FnSpecId,
        body: NodeId,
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
    /// Lent `excl e` (language §9.6): where the keyword is.
    pub excl_at: Option<Line>,
    pub line: Line,
    pub end: Line,
    pub expr_type: Option<TypeId>,
    pub nf_temp: bool,
    pub origin: Option<NodeId>,
    pub expansion_trace: String,
    pub expansion_binding: usize,
    pub expansion_error: String,
    pub fixed_type: Option<TypeId>,
    pub vdef: Option<VarDefId>,
    pub fnref: Option<FnId>,
    pub synth: bool,
    pub lit_float: bool,
    pub flex_int: bool,
    pub nonneg: bool,
    pub nobc: bool,
    pub implicit: bool,
    pub flat: bool,
    pub pointee: bool,
    pub cmp_view: bool,
    pub countdown: bool,
    pub fixed_len: bool,
    pub len_bound: i64,
    pub len_exact: bool,
    pub strip_k: i32,
    pub sum_red: bool,
    pub spec_idx: i8,
    pub field_idx: i32,
    pub member: i32,
    pub iter_kind: i32,
    pub reusable: i32,
    pub inline_arg: bool,
    pub expansion_boundary: bool,
    pub to_type: Option<TypeId>,
    pub accessor_owner: Option<TypeId>,
    pub sinst: Option<StructInstId>,
    pub einst: Option<EnumInstId>,
    pub variant: Option<usize>,
    pub target: Option<FnId>,
    pub target_spec: Option<FnSpecId>,
    pub idx_def: Option<VarDefId>,
    pub right_kills: Vec<VarDefId>,
    pub breaks: Vec<NodeId>,
    pub hoist_refs: Vec<VarDefId>,
    pub hoist_fields: Vec<FieldPath>,
    pub lane_mods: Vec<NodeId>,
    pub defs: Vec<VarDefId>,
    pub field_indices: Vec<usize>,
    pub source_field_indices: Vec<usize>,
    pub bindings: Vec<usize>,
    pub call_info: Option<Box<CallInfo>>,
}

impl Node {
    pub fn new(kind: NodeKind, line: Line) -> Self {
        Self {
            excl_at: None,
            kind,
            line,
            end: line,
            expr_type: None,
            nf_temp: false,
            origin: None,
            expansion_trace: String::new(),
            expansion_binding: 0,
            expansion_error: String::new(),
            fixed_type: None,
            vdef: None,
            fnref: None,
            synth: false,
            lit_float: false,
            flex_int: false,
            nonneg: false,
            nobc: false,
            implicit: false,
            flat: false,
            pointee: false,
            cmp_view: false,
            countdown: false,
            fixed_len: false,
            len_bound: -1,
            len_exact: false,
            strip_k: 0,
            sum_red: false,
            spec_idx: 0,
            field_idx: -1,
            member: -1,
            iter_kind: 0,
            reusable: 0,
            inline_arg: false,
            expansion_boundary: false,
            to_type: None,
            accessor_owner: None,
            sinst: None,
            einst: None,
            variant: None,
            target: None,
            target_spec: None,
            idx_def: None,
            right_kills: Vec::new(),
            breaks: Vec::new(),
            hoist_refs: Vec::new(),
            hoist_fields: Vec::new(),
            lane_mods: Vec::new(),
            defs: Vec::new(),
            field_indices: Vec::new(),
            source_field_indices: Vec::new(),
            bindings: Vec::new(),
            call_info: None,
        }
    }

    pub fn is_field(&self) -> bool {
        matches!(self.kind, NodeKind::Dot { .. }) && self.variant.is_none() && self.member < 0
    }
}
