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

    pub fn add(&mut self, o: &Roots) -> bool {
        self.add_roots(o)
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

    pub fn has(&self, r: Option<VarDefId>) -> bool {
        self.alts.iter().any(|a| a.root == r)
    }

    pub fn any<F: FnMut(&RootAlt) -> bool>(&self, f: F) -> bool {
        self.alts.iter().any(f)
    }

    pub fn all<F: FnMut(&RootAlt) -> bool>(&self, f: F) -> bool {
        self.alts.iter().all(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prov {
    pub roots: Roots,
    pub writable: bool,
    /// Read-only due to a const value/path; distinct from nonwritable holders
    /// such as by-value binders and temporaries, whose mutable slots stay usable.
    pub const_path: bool,
    pub byte_view: bool,
    pub fresh_view: bool,
    pub reusable: i32,
    pub reached: Option<TypeId>,
}

impl std::ops::Deref for Prov {
    type Target = Roots;
    fn deref(&self) -> &Self::Target {
        &self.roots
    }
}

impl std::ops::DerefMut for Prov {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.roots
    }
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
    /// A float literal's value at f32, rounded once from its text (language
    /// §6.3), which rounding `fval` may miss.
    pub fval32: Option<f64>,
    pub strlit: bool,
    pub emptyarr: bool,
    /// Every branch constructs an owned array from a literal or fixed-size value.
    pub fresharray: bool,
    /// An unresolved empty-array branch contributed to this provisional join.
    pub emptybranches: bool,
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

impl std::ops::Deref for Val {
    type Target = Prov;
    fn deref(&self) -> &Self::Target {
        &self.prov
    }
}

impl std::ops::DerefMut for Val {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.prov
    }
}

#[derive(Debug, Clone, Default)]
pub struct VarDef {
    pub name: String,
    pub decl: Option<NodeId>,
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
    pub tre_dummy: bool,
    pub is_temp: bool,
    pub reusable: i32,
    pub nonneg: bool,
    pub nonneg_from: Option<VarDefId>,
    pub const_lit: bool,
    /// Checked integer value of a let, including annotated storage types.
    pub const_int: bool,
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
    /// Sorted identities proved for this same exact root, never alternatives.
    /// Shared parameter classes intersect these facts.
    pub class_pools: Vec<VarDefId>,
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
    /// What that comparison relies on, as its error words it.
    pub nonneg_what: String,
    /// Where an assignment first rebound this variable into a grow-shrink
    /// array, when it pointed into none before (§5.2).
    pub gs_rebind_at: Option<crate::diag::Line>,
    pub mark_use: Option<NodeId>,
    /// The `resize` call that shrinks back to this recorded length.
    pub mark_call: Option<NodeId>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentPool {
    pub field: i32,
    pub pool: VarDefId,
}

#[derive(Debug, Clone)]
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
    /// Sorted identities proved for the same exact argument root, not a union
    /// of alternative roots. Included in specialization equality.
    pub pools: Vec<VarDefId>,
    pub component_pools: Vec<ComponentPool>,
    pub depth: i32,
    pub depth_key: i32,
}

impl PartialEq for RootArg {
    fn eq(&self, o: &Self) -> bool {
        self.cls == o.cls
            && self.owner_param == o.owner_param
            && self.owner_field == o.owner_field
            && self.writable == o.writable
            && self.reusable == o.reusable
            && self.grow_shrink == o.grow_shrink
            && self.gs_via == o.gs_via
            && self.slot_read == o.slot_read
            && self.byte_view == o.byte_view
            && self.pools == o.pools
            && self.component_pools == o.component_pools
            && self.held_exact == o.held_exact
            && self.unknown == o.unknown
    }
}

impl Eq for RootArg {}

impl Default for RootArg {
    fn default() -> Self {
        Self {
            cls: 0,
            owner_param: -1,
            owner_field: -1,
            writable: true,
            reusable: 0,
            grow_shrink: false,
            gs_via: false,
            gs_elems: Vec::new(),
            one_array: Vec::new(),
            slot_read: false,
            unknown: false,
            byte_view: false,
            exact: true,
            held_exact: false,
            concrete: false,
            via: Vec::new(),
            pools: Vec::new(),
            component_pools: Vec::new(),
            depth: 0,
            depth_key: 0,
        }
    }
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
    /// Live through a parameter the callee shrinks beside: the message names
    /// the parameter (effects §3.7).
    pub by_param: bool,
}

impl Default for LiveShrink {
    fn default() -> Self {
        Self {
            shrunk: None,
            shrunk_exact: true,
            bound: None,
            live: None,
            live_exact: true,
            live_projected: false,
            pointee: None,
            byte_view: false,
            grow_only: false,
            name: String::new(),
            contents: false,
            in_place: false,
            by_param: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RetRoot {
    pub alts: Roots,
    pub right: u8,
    pub writable: bool,
    pub byte_view: bool,
    pub fresh_view: bool,
    pub set: bool,
    /// Parameters returned as they are: a call's result is rooted where its
    /// arguments for them are, as a recursive call's may be elsewhere than
    /// the body's own binding of them (§7.8).
    pub params: Vec<usize>,
}

impl Default for RetRoot {
    fn default() -> Self {
        Self {
            alts: Roots::default(),
            right: 3,
            writable: true,
            byte_view: false,
            fresh_view: false,
            set: false,
            params: Vec::new(),
        }
    }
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
    /// The class events before `before` made on no path to the shrink
    /// (language §5.1 "along all paths").
    pub skip: Vec<usize>,
    pub kills: Vec<(usize, String)>,
}

#[derive(Debug, Clone)]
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
    pub grow_externals: Vec<(VarDefId, Vec<Option<TypeId>>)>,
    pub grow_params: Vec<(i32, Vec<Option<TypeId>>)>,
    pub class_events: Vec<StoreEvent>,
    pub shrink_orders: Vec<ShrinkOrder>,
    pub event_start: usize,
    pub event_end: usize,
}

impl Default for FnRecord {
    fn default() -> Self {
        Self {
            relative_stores: Vec::new(),
            may_return: true,
            ret_roots: Vec::new(),
            rebound_optionals: Vec::new(),
            shrink_externals: Vec::new(),
            shrink_params: Vec::new(),
            shrink_external_bounds: Vec::new(),
            shrink_param_bounds: Vec::new(),
            live_shrinks: Vec::new(),
            grow_externals: Vec::new(),
            grow_params: Vec::new(),
            class_events: Vec::new(),
            shrink_orders: Vec::new(),
            event_start: 0,
            event_end: 0,
        }
    }
}
