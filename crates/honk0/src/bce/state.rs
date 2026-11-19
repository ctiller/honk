use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::ast::*;
use crate::diag::Line;

#[derive(Debug, Clone)]
pub struct Span {
    pub sf: FnId,
    pub file: usize,
    /// First and last (line, column) covered.
    pub lo: (usize, usize),
    pub hi: (usize, usize),
    /// A block literal `sf` calls, judged on its own body (proofs §4.1).
    pub block: bool,
}

impl Span {
    pub fn contains(&self, l: crate::diag::Line) -> bool {
        let at = (l.line, l.col);
        self.file == l.file_idx && at >= self.lo && at <= self.hi
    }

    /// Lines, then columns, covered: the innermost of nested spans is the
    /// smallest.
    pub fn size(&self) -> (usize, usize) {
        let lines = self.hi.0 - self.lo.0;
        let cols = if lines == 0 {
            self.hi.1.saturating_sub(self.lo.1)
        } else {
            usize::MAX
        };
        (lines, cols)
    }
}

#[derive(Debug, Clone)]
pub struct KeptCheck {
    pub line: Line,
    pub why: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(u8)]
pub enum BaseKind {
    #[default]
    Zero = 0,
    Var = 1,
    Len = 2,
    Tmp = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Base {
    pub kind: BaseKind,
    pub id: i32,
    pub g: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fact {
    pub l: Base,
    pub r: Base,
    pub c: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Term {
    pub ok: bool,
    pub b: Base,
    pub off: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lin {
    pub tmp: i32,
    pub x: Term,
    pub m: i64,
    pub quot: bool,
    pub exact: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Gen {
    pub id: i32,
    pub g: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Gens {
    pub gens: Vec<Gen>,
}

impl Gens {
    pub fn at(&self, id: i32) -> usize {
        self.gens.partition_point(|g| g.id < id)
    }

    pub fn get(&self, id: i32) -> i32 {
        let i = self.at(id);
        if i < self.gens.len() && self.gens[i].id == id {
            self.gens[i].g
        } else {
            0
        }
    }

    pub fn set(&mut self, id: i32, g: i32) {
        let i = self.at(id);
        if i < self.gens.len() && self.gens[i].id == id {
            self.gens[i].g = g;
        } else {
            self.gens.insert(i, Gen { id, g });
        }
    }

    pub fn max(a: &Gens, b: &Gens) -> Gens {
        let mut r = Gens::default();
        let (mut i, mut j) = (0, 0);
        while i < a.gens.len() || j < b.gens.len() {
            let ai = if i < a.gens.len() {
                a.gens[i].id
            } else {
                i32::MAX
            };
            let bj = if j < b.gens.len() {
                b.gens[j].id
            } else {
                i32::MAX
            };
            if ai < bj {
                r.gens.push(a.gens[i]);
                i += 1;
            } else if bj < ai {
                r.gens.push(b.gens[j]);
                j += 1;
            } else {
                r.gens.push(Gen {
                    id: ai,
                    g: a.gens[i].g.max(b.gens[j].g),
                });
                i += 1;
                j += 1;
            }
        }
        r
    }
}

#[derive(Debug, Clone, Default)]
pub struct Flow {
    pub facts: Vec<Fact>,
    pub vgen: Gens,
    pub pgen: Gens,
    pub lins: Vec<Lin>,
    pub le_stated: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum UltKind {
    Owned,
    Static,
    #[default]
    Opaque,
}

#[derive(Debug, Clone, Default)]
pub struct Place {
    pub root_v: Option<VarDefId>,
    pub path: Vec<i32>,
    pub ult_v: Option<VarDefId>,
    pub ult_kind: UltKind,
    pub ref_crossed: bool,
    pub reads_ref: bool,
    pub len_mut: bool,
    pub slice: bool,
    pub in_elem: bool,
    pub cap: i64,
    pub arr: Option<TypeId>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WKinds {
    pub inc: bool,
    pub dec: bool,
    pub setw: bool,
}

#[derive(Debug, Clone)]
pub struct Cand {
    pub ge0: bool,
    pub wrap_free: bool,
    pub set_dec: bool,
    pub set_inc: bool,
    pub le: Vec<(i32, i64)>,
    pub decl_seen: bool,
}

impl Default for Cand {
    fn default() -> Self {
        Self {
            ge0: true,
            wrap_free: true,
            set_dec: true,
            set_inc: true,
            le: Vec::new(),
            decl_seen: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Effects {
    pub params: BTreeSet<i32>,
    pub int_params: BTreeSet<i32>,
    pub vars: BTreeSet<VarDefId>,
    pub int_vars: BTreeSet<VarDefId>,
    pub opaque: bool,
    pub int_opaque: bool,
}

impl Effects {
    pub fn merge(&mut self, o: &Effects) {
        self.params.extend(&o.params);
        self.int_params.extend(&o.int_params);
        self.vars.extend(&o.vars);
        self.int_vars.extend(&o.int_vars);
        self.opaque = self.opaque || o.opaque;
        self.int_opaque = self.int_opaque || o.int_opaque;
    }
}

#[derive(Debug, Clone, Default)]
pub struct Iface {
    pub bases: Vec<(bool, i32)>,
}

#[derive(Debug, Clone)]
pub struct Sites {
    pub seen: i32,
    pub viable: bool,
    pub c: Vec<i64>,
}

impl Default for Sites {
    fn default() -> Self {
        Self {
            seen: 0,
            viable: true,
            c: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Ival {
    pub ok: bool,
    pub lo: i64,
    pub hi: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    Kills,
    Record,
    #[default]
    Judge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TargetKind {
    Own,
    Var,
    Class,
    #[default]
    Opaque,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Target {
    pub kind: TargetKind,
    pub v: Option<VarDefId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChainKind {
    Ok,
    Index,
    #[default]
    Fail,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Chain {
    pub kind: ChainKind,
    pub root: Option<VarDefId>,
    pub any_cross: bool,
    pub root_only_cross: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Phi {
    pub p: Base,
    pub ta: Term,
    pub tb: Term,
}

pub struct Bce<'a> {
    pub ast: &'a mut Ast,
    pub idx_elided: i32,
    pub idx_total: i32,
    pub sl_elided: i32,
    pub sl_total: i32,
    pub line_out: BTreeMap<(usize, usize), (i32, i32)>,
    pub checkfree_spans: Vec<Span>,
    pub checkfree_fails: Vec<KeptCheck>,
    pub flow: Flow,
    pub next_gen: i32,
    pub var_id: HashMap<VarDefId, i32>,
    pub var_of: Vec<VarDefId>,
    pub next_tmp: i32,
    pub tmp_ival: HashMap<i32, (i64, i64)>,
    pub places: Vec<Place>,
    pub place_ids: BTreeMap<(VarDefId, Vec<i32>), i32>,
    pub addrof: BTreeSet<VarDefId>,
    pub int_vars: BTreeSet<VarDefId>,
    pub wdecl: BTreeSet<VarDefId>,
    pub wbad: BTreeSet<VarDefId>,
    pub wkinds: BTreeMap<VarDefId, WKinds>,
    pub rel_pids: BTreeMap<VarDefId, BTreeSet<i32>>,
    pub cands: BTreeMap<VarDefId, Cand>,
    pub gge0: BTreeMap<VarDefId, bool>,
    pub gaddr: BTreeSet<VarDefId>,
    pub ge0: BTreeSet<VarDefId>,
    pub seed_globals: bool,
    pub le_len: BTreeMap<VarDefId, Vec<(i32, i64)>>,
    pub rebound: BTreeSet<i32>,
    pub mono: BTreeMap<VarDefId, i32>,
    pub effects: BTreeMap<FnSpecId, Effects>,
    pub eff_sum: Option<Effects>,
    pub own_vars: BTreeSet<VarDefId>,
    pub class_params: BTreeMap<VarDefId, Vec<i32>>,
    pub own_classes: BTreeSet<VarDefId>,
    /// For each inlined call, the class roots of the callee's reference
    /// parameters and the variables its body declares: what the callee was
    /// handed cannot be one of those.
    /// Where an inlined call's reference parameter, never reassigned, points
    /// as a write target: where its argument does.
    pub alias_ult: BTreeMap<VarDefId, (UltKind, Option<VarDefId>)>,
    pub inl_locals: Vec<(Vec<VarDefId>, BTreeSet<VarDefId>)>,
    pub callees: BTreeMap<FnSpecId, Vec<FnSpecId>>,
    pub nsites: BTreeMap<FnSpecId, i32>,
    pub opaque_sites: BTreeSet<FnSpecId>,
    pub callees_first: Vec<FnSpecId>,
    pub ifaces: BTreeMap<FnSpecId, Iface>,
    pub sites: BTreeMap<FnSpecId, Sites>,
    pub index_arrays: BTreeSet<VarDefId>,
    /// A borrowed pool's global identity, which index types name, and the
    /// storage its `with` region binds it to (effects §3.7).
    pub pool_storage: BTreeMap<VarDefId, NodeId>,
    pub ix_pid: BTreeMap<VarDefId, i32>,
    pub tmp_len: BTreeMap<i32, (i32, i32)>,
    pub effectful_terms: HashSet<NodeId>,
    pub derived: BTreeMap<NodeId, (Term, i32)>,
    pub mode: Mode,
    pub ksum: Option<BTreeSet<i32>>,
    pub shsum: Option<BTreeSet<i32>>,
    pub rbsum: Option<BTreeSet<i32>>,
    pub vksum: Option<BTreeSet<VarDefId>>,
    pub any_bump: bool,
    pub fresh_vars: Option<BTreeSet<VarDefId>>,
    pub loop_depth: i32,
    pub compound_sums: BTreeMap<NodeId, NodeId>,
    pub probing: bool,
    pub probe_fail: bool,
}

impl<'a> Bce<'a> {
    pub const INF: i64 = i64::MAX;
    pub const LEN_MAX: i64 = 1i64 << 48;
    pub const OFF_CAP: i64 = 1i64 << 32;
    pub const CCAP: i64 = 1i64 << 60;
    pub const MAX_FACTS: usize = 200;

    pub fn new(ast: &'a mut Ast) -> Self {
        Self {
            ast,
            idx_elided: 0,
            idx_total: 0,
            sl_elided: 0,
            sl_total: 0,
            line_out: BTreeMap::new(),
            checkfree_spans: Vec::new(),
            checkfree_fails: Vec::new(),
            flow: Flow::default(),
            next_gen: 0,
            var_id: HashMap::new(),
            var_of: Vec::new(),
            next_tmp: 0,
            tmp_ival: HashMap::new(),
            places: Vec::new(),
            place_ids: BTreeMap::new(),
            addrof: BTreeSet::new(),
            int_vars: BTreeSet::new(),
            wdecl: BTreeSet::new(),
            wbad: BTreeSet::new(),
            wkinds: BTreeMap::new(),
            rel_pids: BTreeMap::new(),
            cands: BTreeMap::new(),
            gge0: BTreeMap::new(),
            gaddr: BTreeSet::new(),
            ge0: BTreeSet::new(),
            seed_globals: false,
            le_len: BTreeMap::new(),
            rebound: BTreeSet::new(),
            mono: BTreeMap::new(),
            effects: BTreeMap::new(),
            eff_sum: None,
            own_vars: BTreeSet::new(),
            class_params: BTreeMap::new(),
            own_classes: BTreeSet::new(),
            inl_locals: Vec::new(),
            alias_ult: BTreeMap::new(),
            callees: BTreeMap::new(),
            nsites: BTreeMap::new(),
            opaque_sites: BTreeSet::new(),
            callees_first: Vec::new(),
            ifaces: BTreeMap::new(),
            sites: BTreeMap::new(),
            index_arrays: BTreeSet::new(),
            pool_storage: BTreeMap::new(),
            ix_pid: BTreeMap::new(),
            tmp_len: BTreeMap::new(),
            effectful_terms: HashSet::new(),
            derived: BTreeMap::new(),
            mode: Mode::Judge,
            ksum: None,
            shsum: None,
            rbsum: None,
            vksum: None,
            any_bump: false,
            fresh_vars: None,
            loop_depth: 0,
            compound_sums: BTreeMap::new(),
            probing: false,
            probe_fail: false,
        }
    }
}
