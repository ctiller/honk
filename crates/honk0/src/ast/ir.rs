use super::types::*;
use crate::diag::Line;

pub const RU_SLOTS: i32 = 1;
pub const RU_SLICES: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RootAlt {
    pub root: Option<VarDefId>,
    pub exact: bool,
    pub from: Option<VarDefId>,
    pub slotread: bool,
    pub classread: bool,
    pub projected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompareMode {
    #[default]
    All,
    Cycle,
    GlobalReach,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Roots {
    pub alts: Vec<RootAlt>,
    pub unknown: bool,
}

impl Roots {
    pub fn same(&self, o: &Roots, how: CompareMode) -> bool {
        if self.alts.len() != o.alts.len()
            || (how != CompareMode::GlobalReach && self.unknown != o.unknown)
        {
            return false;
        }
        let key = |mut a: RootAlt| {
            if how == CompareMode::Cycle {
                a.from = None;
            }
            if how == CompareMode::GlobalReach {
                a.slotread = false;
                a.classread = false;
                a.projected = false;
            }
            a
        };
        for a in &self.alts {
            let ka = key(*a);
            if !o.alts.iter().any(|b| ka == key(*b)) {
                return false;
            }
        }
        true
    }

    pub fn none(&self) -> bool {
        self.alts.is_empty()
    }

    pub fn only_static(&self) -> bool {
        self.alts.iter().all(|a| a.root.is_none() && a.exact)
    }

    pub fn unknown(&self) -> bool {
        self.alts.is_empty() && self.unknown
    }

    pub fn clear(&mut self) {
        self.alts.clear();
        self.unknown = false;
    }

    pub fn set_unknown(&mut self) {
        self.alts.clear();
        self.unknown = true;
    }

    pub fn set(
        &mut self,
        r: Option<VarDefId>,
        exact: bool,
        from: Option<VarDefId>,
        slotread: bool,
    ) {
        self.alts.clear();
        self.unknown = false;
        self.alts.push(RootAlt {
            root: r,
            exact,
            from,
            slotread,
            classread: false,
            projected: false,
        });
    }

    pub fn take_alts(&mut self, o: &Roots) {
        self.alts = o.alts.clone();
        self.unknown = o.unknown;
    }

    pub fn add_alt(&mut self, a: RootAlt) -> bool {
        for b in &mut self.alts {
            if b.root != a.root {
                continue;
            }
            let before = *b;
            b.exact = b.exact && a.exact;
            b.slotread = b.slotread && a.slotread;
            b.classread = b.classread && a.classread;
            b.projected = b.projected && a.projected;
            if b.from != a.from {
                b.from = None;
            }
            return *b != before;
        }
        self.alts.push(a);
        true
    }

    pub fn add_roots(&mut self, o: &Roots) -> bool {
        let mut changed = !self.unknown && o.unknown;
        self.unknown = self.unknown || o.unknown;
        for a in &o.alts {
            changed = self.add_alt(*a) || changed;
        }
        changed
    }

    pub fn weaken(&mut self) {
        for a in &mut self.alts {
            a.exact = false;
            a.classread = false;
            a.projected = false;
        }
    }

    pub fn clear_reads(&mut self) {
        for a in &mut self.alts {
            a.slotread = false;
            a.classread = false;
        }
    }

    pub fn exact(&self) -> bool {
        self.alts.len() == 1 && self.alts[0].exact
    }

    pub fn root(&self, vardefs: &[VarDef]) -> Option<VarDefId> {
        let mut r: Option<VarDefId> = None;
        for (i, a) in self.alts.iter().enumerate() {
            let alt_r = a.root;
            let depth_alt = alt_r.map_or(0, |id| vardefs[id].depth);
            let depth_r = r.map_or(0, |id| vardefs[id].depth);
            if i == 0 || depth_alt > depth_r || (alt_r.is_some() && r.is_none()) {
                r = alt_r;
            }
        }
        r
    }

    pub fn from(&self, vardefs: &[VarDef]) -> Option<VarDefId> {
        let mut f: Option<VarDefId> = None;
        for a in &self.alts {
            if a.from.is_some() {
                let depth_a = a.root.map_or(0, |id| vardefs[id].depth);
                let depth_f = f.map_or(0, |id| vardefs[id].depth);
                if f.is_none() || depth_a > depth_f {
                    f = a.from;
                }
            }
        }
        f
    }

    pub fn all_slot_read(&self) -> bool {
        !self.alts.is_empty() && self.alts.iter().all(|a| a.slotread)
    }

    pub fn has(&self, r: VarDefId) -> bool {
        self.alts.iter().any(|a| a.root == Some(r))
    }

    pub fn any<F: Fn(&RootAlt) -> bool>(&self, f: F) -> bool {
        self.alts.iter().any(f)
    }

    pub fn all<F: Fn(&RootAlt) -> bool>(&self, f: F) -> bool {
        self.alts.iter().all(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prov {
    pub roots: Roots,
    pub writable: bool,
    pub byte_view: bool,
    pub fresh_view: bool,
    pub reusable: i32,
    pub reached: Option<TypeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConstKind {
    #[default]
    None,
    Int,
    Flt,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FnValBind {
    pub fv: Option<NodeId>,
    pub named: Option<FnId>,
    pub env: Option<FnSpecId>,
    pub set: Vec<FnId>,
}

#[derive(Debug, Clone, Default)]
pub struct Val {
    pub prov: Prov,
    pub ty: Option<TypeId>,
    pub ck: ConstKind,
    pub ival: i64,
    pub uns: bool,
    pub fval: f64,
    pub strlit: bool,
    pub emptyarr: bool,
    pub isnull: bool,
    pub unsized_param: Option<VarDefId>,
    pub r#unsized: bool,
    pub litfloat: bool,
    pub litint: bool,
    pub litelems: bool,
    pub litlo: i64,
    pub lithi: i64,
    pub flexint: bool,
    pub notconst: bool,
    pub lvalue: bool,
    pub isvarint: bool,
    pub pointee: bool,
    pub slot: Prov,
    pub hasslot: bool,
    pub held: Prov,
    pub hasheld: bool,
    pub storagebranches: bool,
    pub implicitcopy: Option<NodeId>,
    pub refcopies: Vec<NodeId>,
    pub joinslice: bool,
    pub joinhasslice: bool,
    pub joinat: Option<NodeId>,
    pub joina: Option<TypeId>,
    pub joinb: Option<TypeId>,
    pub nonneg: bool,
    pub nonnegfrom: Option<VarDefId>,
    pub constfrom: Option<VarDefId>,
    pub contents: Roots,
    pub holderset: bool,
    pub holderfrom: Option<VarDefId>,
    pub fnv: Option<FnValBind>,
}

#[derive(Debug, Clone, Default)]
pub struct VarDef {
    pub name: String,
    pub ty: Option<TypeId>,
    pub line: Line,
    pub is_var: bool,
    pub copy_bind: bool,
    pub is_global: bool,
    pub global_index: usize,
    pub is_param: bool,
    pub components: Vec<VarDefId>,
    pub component_owner: Option<VarDefId>,
    pub component_field: i32,
    pub component_base: Option<TypeId>,
    pub result_temp: bool,
    pub is_temp: bool,
    pub reusable: i32,
    pub nonneg: bool,
    pub nonneg_from: Option<VarDefId>,
    pub const_lit: bool,
    pub const_uns: bool,
    pub const_val: i64,
    pub const_not: bool,
    pub const_flt: bool,
    pub const_fval: f64,
    pub const_from: Option<VarDefId>,
    pub mark_of: Option<NodeId>,
    pub owner_spec: Option<FnSpecId>,
    pub depth: i32,
    pub class_from: Option<VarDefId>,
    pub pool_class: bool,
    pub class_pool: Option<VarDefId>,
    pub grow_shrink: bool,
    pub gs_via: bool,
    pub gs_elems: Vec<TypeId>,
    pub class_reach: Vec<TypeId>,
    pub one_array: Vec<TypeId>,
    pub held_slice: Option<VarDefId>,
    pub held_holder: Option<VarDefId>,
    pub ref_prov: Prov,
    pub ref_root_known: bool,
    pub contents: Roots,
    pub content_byte_view: bool,
    pub r#unsized: bool,
    pub unsized_origin: Option<VarDefId>,
    pub assigned: bool,
    pub maybe_assigned: bool,
    pub narrowed: Option<TypeId>,
    pub captured: bool,
    pub nonneg_use: Option<NodeId>,
    pub mark_use: Option<NodeId>,
    pub const_use: Option<NodeId>,
    pub const_what: String,
    pub ref_write: Option<NodeId>,
    pub extent_use: Option<NodeId>,
    pub extent_what: String,
    pub extent_cap: bool,
    pub slot_ref: bool,
}

impl VarDef {
    pub fn new(name: String, line: Line) -> Self {
        Self {
            name,
            line,
            component_field: -1,
            ref_prov: Prov {
                writable: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RootArg {
    pub cls: i32,
    pub owner_param: i32,
    pub owner_field: i32,
    pub writable: bool,
    pub reusable: i32,
    pub grow_shrink: bool,
    pub gs_via: bool,
    pub gs_elems: Vec<TypeId>,
    pub one_array: Vec<TypeId>,
    pub slot_read: bool,
    pub unknown: bool,
    pub byte_view: bool,
    pub exact: bool,
    pub held_exact: bool,
    pub concrete: bool,
    pub via: Vec<(FnSpecId, usize)>,
    pub pool: Option<VarDefId>,
    pub depth: i32,
    pub depth_key: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ShrinkBalance {
    #[default]
    Balanced,
    Unbalanced,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundShrink<K> {
    pub key: K,
    pub ty: Option<TypeId>,
    pub balance: ShrinkBalance,
}

#[derive(Debug, Clone)]
pub struct StoreEvent {
    pub container: Option<VarDefId>,
    pub root: Option<VarDefId>,
    pub src: Option<VarDefId>,
    pub exact: bool,
    pub pointee: Option<TypeId>,
    pub byte_view: bool,
    pub at: Line,
    pub reached: Option<TypeId>,
    pub bound: bool,
    pub slot: bool,
    pub slice_ref: bool,
    pub class_read: bool,
}

#[derive(Debug, Clone)]
pub struct LiveShrink {
    pub shrunk: Option<VarDefId>,
    pub shrunk_exact: bool,
    pub bound: Option<TypeId>,
    pub live: Option<VarDefId>,
    pub live_exact: bool,
    pub live_projected: bool,
    pub pointee: Option<TypeId>,
    pub byte_view: bool,
    pub grow_only: bool,
    pub name: String,
    pub contents: bool,
    pub in_place: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RetRoot {
    pub alts: Roots,
    pub writable: bool,
    pub byte_view: bool,
    pub fresh_view: bool,
    pub set: bool,
}

#[derive(Debug, Clone)]
pub struct LitAdapt {
    pub param: usize,
    pub ty: Option<TypeId>,
    pub at: Line,
}

#[derive(Debug, Clone)]
pub struct LitFlow {
    pub param: usize,
    pub to: FnSpecId,
    pub to_param: usize,
}

#[derive(Debug, Clone)]
pub struct EnvRead {
    pub var: VarDefId,
    pub assigned: bool,
    pub maybe_assigned: bool,
    pub ref_root_known: bool,
    pub ref_prov: Prov,
    pub contents: Roots,
    pub content_byte_view: bool,
    pub slot_ref: bool,
}

#[derive(Debug, Clone)]
pub struct OuterExit {
    pub target: FnSpecId,
    pub assigned: Vec<VarDefId>,
    pub maybe_assigned: Vec<VarDefId>,
}

#[derive(Debug, Clone)]
pub struct RelativeStore {
    pub source: Roots,
    pub destination: Roots,
    pub result: i32,
}

#[derive(Debug, Clone)]
pub struct ShrinkOrder {
    pub param: i32,
    pub external: Option<VarDefId>,
    pub bound: Option<TypeId>,
    pub before: usize,
    pub kills: Vec<(usize, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct FnRecord {
    pub relative_stores: Vec<RelativeStore>,
    pub may_return: bool,
    pub ret_roots: Vec<RetRoot>,
    pub rebound_optionals: Vec<VarDefId>,
    pub shrink_externals: Vec<(VarDefId, ShrinkBalance)>,
    pub shrink_params: Vec<(i32, ShrinkBalance)>,
    pub shrink_external_bounds: Vec<BoundShrink<VarDefId>>,
    pub shrink_param_bounds: Vec<BoundShrink<i32>>,
    pub live_shrinks: Vec<LiveShrink>,
    pub grow_externals: Vec<(VarDefId, Vec<TypeId>)>,
    pub grow_params: Vec<(i32, Vec<TypeId>)>,
    pub class_events: Vec<StoreEvent>,
    pub shrink_orders: Vec<ShrinkOrder>,
    pub event_start: usize,
    pub event_end: usize,
}

#[derive(Debug, Clone, Default)]
pub struct FnSpec {
    pub id: usize,
    pub sf: FnId,
    pub lex_parent: Option<FnSpecId>,
    pub is_fun_val: bool,
    pub arg_types: Vec<TypeId>,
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
    pub exemplar: Option<FnId>,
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

#[derive(Debug, Clone)]
pub struct ExpansionArg {
    pub name: String,
    pub ty: Option<TypeId>,
    pub node: Option<NodeId>,
}

#[derive(Debug, Clone, Default)]
pub struct ExpansionClone {
    pub args: Vec<ExpansionArg>,
}
