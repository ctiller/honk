use std::collections::HashMap;

use super::ir::*;
use super::types::*;
use crate::diag::Line;

#[derive(Debug, Clone)]
pub struct GenericParam {
    pub name: String,
    pub bound: Option<TypeId>,
    /// `<T = ()>` (language §7.1).
    pub default: Option<TypeId>,
    /// `<{F}>`: a function-value parameter (language §7.6).
    pub braced: bool,
    /// An enclosing function's parameter a block-local declaration takes
    /// on (language §3.2): a use of the declaration supplies it implicitly.
    pub captured: bool,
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
pub struct Field {
    pub name: String,
    pub ty: Option<TypeId>,
    pub default_val: Option<NodeId>,
    pub is_const: bool,
    pub is_spec: bool,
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
    pub is_open: bool,
    pub generics: Vec<GenericParam>,
    pub fields: Vec<Field>,
    pub invariants: Vec<NodeId>,
    pub discharge_req: Option<NodeId>,
    pub broken: bool,
    pub unknown: bool,
    pub insts: Vec<StructInstId>,
    pub line: Line,
    /// Where its name is written.
    pub name_at: Line,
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
    pub invariants: Vec<NodeId>,
    pub broken: bool,
    pub insts: Vec<EnumInstId>,
    pub line: Line,
    pub end: Line,
    pub doc: String,
}

impl SEnum {
    pub fn find_variant(&self, vname: &str) -> Option<usize> {
        self.variants.iter().position(|v| v.name == vname)
    }

    pub fn variant_index(&self, vname: &str) -> Option<usize> {
        self.find_variant(vname)
    }
}

#[derive(Debug, Clone)]
pub struct SAlias {
    pub name: String,
    pub ns: String,
    pub qname: String,
    /// Plain type generics (`type B<T> = Box<T>;`), substituted at each use
    /// while resolving, or an instance's (`type Id<G: Pool> = u32 in G.nodes;`),
    /// which honk0 specializes away before typechecking.
    pub generics: Vec<GenericParam>,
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
pub struct EffectMember {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub params: Vec<Param>,
    pub rets: Vec<TypeId>,
    pub contracts: Vec<Contract>,
    pub line: Line,
    /// An `effect` member (a control body handles it), not a `fn` one.
    pub is_effect: bool,
    /// `excl` (Some(empty)) or `excl(p, ...)` (effects §3.7).
    pub excl: Option<Vec<String>>,
    /// The default body (effects §3.6).
    pub default: Option<NodeId>,
    /// Declared `verified(abortfree)`: every handler's body for it is
    /// checkfree, and a call of it is a checkfree callee (proofs §4.1).
    pub checkfree: bool,
    /// An `ensures` constant-evaluates to `false`: a call of it does not
    /// resume (language §7.3). Kept when proofs are erased.
    pub never_resumes: bool,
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
    pub is_effect: bool,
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
    pub is_default: bool,
    pub broken: bool,
    pub line: Line,
    pub end: Line,
    /// Where the handler's name and its capability's are written.
    pub name_at: Line,
    pub effect_at: Line,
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
    pub is_rec: bool,
    /// The typecheck read `is_rec` as false for this function (§7.8): if
    /// it is found recursive later, what it decided must be checked again.
    pub nonrec_read: std::cell::Cell<bool>,
    pub is_thread: bool,
    pub is_spec: bool,
    pub is_property: bool,
    pub is_proof: bool,
    pub is_demand: bool,
    pub is_by_only: bool,
    pub checkfree: bool,
    pub reads_all_tops: bool,
    pub takes_loc: bool,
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
    pub by_block: Option<NodeId>,
    pub broken: bool,
    pub broken_sig: bool,
    /// The function whose body this handler specialization checks.
    pub handled_original: Option<FnId>,
    pub specs: Vec<FnSpecId>,
    pub line: Line,
    /// Where its name is written.
    pub name_at: Line,
    pub end: Line,
    pub doc: String,
}

impl SFunction {
    pub fn is_generic(&self) -> bool {
        !self.generics.is_empty() || self.params.iter().any(|p| p.ty.is_none())
    }
}

#[derive(Debug, Clone)]
pub struct Import {
    pub path: String,
    pub relative: bool,
    pub source: String,
    pub line: Line,
    pub end: Line,
}

#[derive(Debug, Clone, Default)]
pub struct Package {
    pub name: String,
    pub root: String,
    pub stdlib: bool,
    pub cache_key: String,
    pub builtin: i32,
    pub sidecar: String,
    pub has_sidecar: bool,
    pub c_sources: Vec<String>,
    pub c_includes: Vec<String>,
    pub c_headers: Vec<String>,
    pub c_defines: Vec<String>,
    pub c_flags_cc: Vec<String>,
    pub c_flags_msvc: Vec<String>,
    pub c_libs: Vec<String>,
    pub cmake_target: String,
    pub cmake_options: Vec<String>,
    pub exclude: Vec<String>,
    pub output: String,
    pub required: Vec<usize>,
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
    /// Each top-level name's kind of declaration and its file (§11.1).
    pub decl_kinds: HashMap<String, (&'static str, usize)>,
}

impl NamespaceTable {
    pub fn type_name_exists(&self, name: &str) -> bool {
        self.struct_map.contains_key(name)
            || self.enum_map.contains_key(name)
            || self.alias_map.contains_key(name)
    }
}

pub fn last_real_field(fields: &[Field]) -> Option<usize> {
    fields.iter().rposition(|f| !f.is_pad)
}

pub fn empty_layout(fields: &[Field]) -> bool {
    fields.iter().all(|f| f.is_pad && f.pad_size <= 0)
}

#[derive(Debug, Clone, Default)]
pub struct FnSpec {
    pub id: usize,
    pub sf: FnId,
    pub lex_parent: Option<FnSpecId>,
    pub is_fun_val: bool,
    pub arg_types: Vec<TypeId>,
    pub arg_rights: Vec<u8>,
    pub roots: Vec<RootArg>,
    pub views: Vec<RootArg>,
    pub narrowed_env: Vec<VarDefId>,
    pub env_reads: Vec<EnvRead>,
    pub env_exits: Vec<EnvRead>,
    pub outer_exits: Vec<OuterExit>,
    pub lit_params: Vec<usize>,
    pub lit_adapts: Vec<LitAdapt>,
    pub lit_flows: Vec<LitFlow>,
    pub fn_vals: Vec<(String, FnValBind)>,
    pub bindings: Vec<(String, TypeId)>,
    pub body: Option<NodeId>,
    pub params: Vec<VarDefId>,
    pub rets: Vec<TypeId>,
    pub rets_known: bool,
    pub in_progress: bool,
    pub failed: bool,
    pub in_cycle: bool,
    pub cycle_link: Option<FnSpecId>,
    pub cycle_members: Vec<FnSpecId>,
    pub record: FnRecord,
    pub prev: Option<Box<FnRecord>>,
    pub rounds: i32,
    pub stale: bool,
    pub class_roots: Vec<VarDefId>,
    pub joined_at: Line,
    pub needs: Vec<FnSpecId>,
    pub has_defer: bool,
    pub need_edges: Vec<(NodeId, Vec<(FnId, FnSpecId)>)>,
    pub stores_out: bool,
    pub rel_named_result: bool,
    pub uses: i32,
    pub live: bool,
    pub out_of_line: bool,
    pub c_inline: bool,
}

impl FnSpec {
    pub fn new(id: usize, sf: FnId) -> Self {
        Self {
            id,
            sf,
            ..Default::default()
        }
    }
}

pub const FVENV_BIT: usize = 1 << (usize::BITS - 1);

#[derive(Debug, Clone, Default)]
pub struct FnSpecVec {
    pub specs: Vec<FnSpec>,
    pub fvenvs: Vec<FnSpec>,
}

impl FnSpecVec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn truncate(&mut self, len: usize) {
        self.specs.truncate(len);
    }

    pub fn push(&mut self, spec: FnSpec) {
        self.specs.push(spec);
    }

    pub fn push_fvenv(&mut self, mut spec: FnSpec) -> FnSpecId {
        let id = FVENV_BIT | self.fvenvs.len();
        spec.id = id;
        spec.is_fun_val = true;
        self.fvenvs.push(spec);
        id
    }

    pub fn iter(&self) -> std::slice::Iter<'_, FnSpec> {
        self.specs.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, FnSpec> {
        self.specs.iter_mut()
    }
}

impl std::ops::Index<usize> for FnSpecVec {
    type Output = FnSpec;
    fn index(&self, index: usize) -> &Self::Output {
        if index & FVENV_BIT != 0 {
            &self.fvenvs[index & !FVENV_BIT]
        } else {
            &self.specs[index]
        }
    }
}

impl std::ops::IndexMut<usize> for FnSpecVec {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        if index & FVENV_BIT != 0 {
            &mut self.fvenvs[index & !FVENV_BIT]
        } else {
            &mut self.specs[index]
        }
    }
}

pub fn split_name<'a>(name: &'a str, usens: &'a str) -> (&'a str, &'a str, bool) {
    if let Some(rest) = name.strip_prefix("::") {
        match rest.rfind("::") {
            Some(pos) => (&rest[pos + 2..], &rest[..pos], true),
            None => (rest, "", true),
        }
    } else if let Some(pos) = name.rfind("::") {
        (&name[pos + 2..], &name[..pos], true)
    } else {
        (name, usens, false)
    }
}
