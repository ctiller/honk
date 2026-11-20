use crate::diag::Line;
use crate::token::TType;

use super::decls::*;
use super::thin::{Thin, ThinString};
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
    /// The global constant whose value is the embedded file's path, when
    /// that is known only once initializers run.
    pub embedded_path: Option<VarDefId>,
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
        idx_at: Line,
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
    /// Explicit capability qualifier in `C<T>::member(...)`.
    pub cap_type: Option<TypeId>,
    /// Evaluating this checked expression cannot complete normally.
    pub no_value: bool,
    pub nf_temp: bool,
    pub origin: Option<NodeId>,
    pub expansion_trace: ThinString,
    pub expansion_binding: usize,
    pub expansion_error: ThinString,
    pub fixed_type: Option<TypeId>,
    pub vdef: Option<VarDefId>,
    pub fnref: Option<FnId>,
    pub synth: bool,
    pub lit_float: bool,
    pub flex_int: bool,
    /// Integer division/remainder whose checked divisor is constant zero.
    pub constant_zero_divisor: bool,
    /// A name bound at namespace scope, preserved when its syntax is cloned.
    pub global_scope: bool,
    /// A dimension checked in its lexical scope, retained through type clones.
    pub const_size: Option<i64>,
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
    pub right_kills: Thin<VarDefId>,
    pub breaks: Thin<NodeId>,
    pub hoist_refs: Thin<VarDefId>,
    pub hoist_fields: Thin<FieldPath>,
    pub lane_mods: Thin<NodeId>,
    pub defs: Thin<VarDefId>,
    pub field_indices: Thin<usize>,
    pub source_field_indices: Thin<usize>,
    pub bindings: Thin<usize>,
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
            cap_type: None,
            no_value: false,
            nf_temp: false,
            origin: None,
            expansion_trace: ThinString::new(),
            expansion_binding: 0,
            expansion_error: ThinString::new(),
            fixed_type: None,
            vdef: None,
            fnref: None,
            synth: false,
            lit_float: false,
            flex_int: false,
            constant_zero_divisor: false,
            global_scope: false,
            const_size: None,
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
            right_kills: Thin::new(),
            breaks: Thin::new(),
            hoist_refs: Thin::new(),
            hoist_fields: Thin::new(),
            lane_mods: Thin::new(),
            defs: Thin::new(),
            field_indices: Thin::new(),
            source_field_indices: Thin::new(),
            bindings: Thin::new(),
            call_info: None,
        }
    }

    pub fn is_field(&self) -> bool {
        matches!(self.kind, NodeKind::Dot { .. }) && self.variant.is_none() && self.member < 0
    }
}

unsafe extern "C" {
    fn strtof(nptr: *const std::ffi::c_char, endptr: *mut *mut std::ffi::c_char) -> f32;
}

/// A float literal of value `val` and source text `attr` (empty for one the
/// compiler made) at f32: rounded once from its text, not through f64
/// (language §6.3). A made literal's value is already the one it has.
pub fn flt_at_f32(val: f64, attr: &str) -> f64 {
    if let Some(rest) = attr.strip_prefix('-') {
        return -flt_at_f32(-val, rest);
    }
    let clean: String = attr.chars().filter(|&c| c != '_').collect();
    if clean.starts_with("0x") || clean.starts_with("0X") {
        if let Ok(cs) = std::ffi::CString::new(clean) {
            return unsafe { strtof(cs.as_ptr(), std::ptr::null_mut()) as f64 };
        }
    } else if let Ok(f) = clean.parse::<f32>() {
        return f as f64;
    }
    (val as f32) as f64
}
