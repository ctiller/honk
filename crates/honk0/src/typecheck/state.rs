use std::collections::{BTreeSet, HashMap, HashSet};

/// Identifiers and callee names mentioned in a node's subtree (including nested `FnDecl` bodies),
/// stored as sorted deduplicated interned string IDs.
#[derive(Debug, Clone, Default)]
pub struct NodeMentions {
    pub idents: Vec<u32>,
    pub callees: Vec<u32>,
}

/// Per-block summary mapping each interned identifier and callee ID in a `Block`
/// node to the `(first_idx, last_idx)` child index in `0..=stmts.len()` (where
/// `stmts.len()` is `tail`), sorted by ID.
#[derive(Debug, Clone, Default)]
pub struct BlockMentions {
    pub idents: Vec<(u32, usize, usize)>,
    pub callees: Vec<(u32, usize, usize)>,
    pub next_exit: Vec<(usize, u8)>,
}

#[derive(Debug, Clone, Default)]
pub struct MentionCache {
    pub sym_to_id: HashMap<String, u32>,
    pub nodes: HashMap<NodeId, NodeMentions>,
    pub blocks: HashMap<NodeId, BlockMentions>,
    pub indexed_localfns: Vec<FnId>,
    pub callers_of: HashMap<u32, Vec<FnId>>,
    pub ident_fns: HashMap<u32, Vec<FnId>>,
    pub reach_by_name: HashMap<u32, Vec<u32>>,
    /// Per nested function, whether its block names it after its declaration.
    pub decl_named: HashMap<FnId, bool>,
    pub used_after_key: (usize, NodeId, Option<NodeId>, usize, usize, u64),
    pub used_after_cache: HashMap<VarDefId, bool>,
}

impl MentionCache {
    pub fn intern(&mut self, s: &str) -> u32 {
        if let Some(&id) = self.sym_to_id.get(s) {
            return id;
        }
        let id = self.sym_to_id.len() as u32;
        self.sym_to_id.insert(s.to_string(), id);
        id
    }
}

/// mentions_name summaries keyed by node.
pub type MentionMemo = MentionCache;

use crate::ast::*;
use crate::diag::{CompileError, DiagRelated, Diagnostic, Line};
use crate::type_queries::StableTypeGraph;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IterKind {
    #[default]
    Range,
    Count,
    Array,
    Slice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidPos {
    Local = 0,
    Global = 1,
    Param = 2,
    Ret = 3,
    Field = 4,
    Elem = 5,
    Pointee = 6,
}

impl From<ValidPos> for i32 {
    fn from(p: ValidPos) -> Self {
        p as i32
    }
}

#[derive(Debug, Clone, Default)]
pub struct ReadBack {
    pub roots: Roots,
    pub from: Option<VarDefId>,
}

#[derive(Debug, Clone, Default)]
pub struct LVal {
    pub prov: Prov,
    pub ty: Option<TypeId>,
    pub var: Option<VarDefId>,
    pub letbound: bool,
    pub letname: String,
    pub copyof: Option<VarDefId>,
    pub fromstorage: bool,
    pub throughref: bool,
    pub isslot: bool,
    pub fotail: bool,
    pub isvarint: bool,
    pub intemp: bool,
    pub contents: ReadBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OuterFn {
    pub sf: FnId,
    pub env: Option<FnSpecId>,
    pub scopeserial: i32,
    pub order: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalTypeName {
    pub node: NodeId,
    pub name: String,
    pub depth: i32,
}

#[derive(Debug, Clone, Default)]
pub struct DeclSite {
    pub vars: Vec<VarDefId>,
    pub fns: Vec<OuterFn>,
    pub local_types: Vec<LocalTypeName>,
    /// Positions in `fns`, ordered by function name and, within one name,
    /// by position: a site can list thousands of functions, so a sorted
    /// index takes far less room than a map of names to copies.
    pub by_name: Vec<u32>,
}

impl DeclSite {
    /// Indexes `fns` by name (`by_name`).
    pub fn index_names(&mut self, functions: &[SFunction]) {
        let fns = &self.fns;
        let mut idx: Vec<u32> = (0..fns.len() as u32).collect();
        idx.sort_by(|&a, &b| {
            functions[fns[a as usize].sf]
                .name
                .cmp(&functions[fns[b as usize].sf].name)
        });
        self.by_name = idx;
    }

    /// The functions `fns` lists named `name`, in their order there.
    pub fn named<'s>(
        &'s self,
        functions: &'s [SFunction],
        name: &'s str,
    ) -> impl Iterator<Item = OuterFn> + 's {
        let key = |i: &u32| functions[self.fns[*i as usize].sf].name.as_str();
        let lo = self.by_name.partition_point(|i| key(i) < name);
        let hi = lo + self.by_name[lo..].partition_point(|i| key(i) == name);
        self.by_name[lo..hi].iter().map(|&i| self.fns[i as usize])
    }
}

#[derive(Debug, Clone, Default)]
pub struct BodyExits {
    pub vars: Vec<VarDefId>,
    pub assigned: Vec<bool>,
    pub maybeassigned: Vec<bool>,
    pub maybeonentry: Vec<bool>,
    pub reached: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub sf: Option<FnId>,
    pub spec: Option<FnSpecId>,
    pub lexspec: Option<FnSpecId>,
    pub lexframe: isize,
    pub decl: Option<usize>,
    pub scopebase: usize,
    pub varbase: usize,
    pub callline: Line,
    pub expansiontrace: String,
    pub isfunval: bool,
    pub isdefault: bool,
    pub tailvalue: bool,
    pub defaultfn: Option<FnId>,
    pub defaultparam: isize,
    pub defaultsite: Option<usize>,
    pub defaultfield: Option<Field>,
    pub defaultlit: Option<NodeId>,
    pub defaultowner: Option<TypeId>,
    pub cyclecalls: i32,
    pub cyclecall: Line,
    pub bodyidx: usize,
    pub exits: Option<BodyExits>,
    pub argvals: Option<Vec<Val>>,
    pub call: Option<NodeId>,
}

impl Frame {
    pub fn new() -> Self {
        Self {
            lexframe: -1,
            defaultparam: -1,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScopeKind {
    #[default]
    Plain = 0,
    Fn = 1,
    Loop = 2,
    Block = 3,
    Expansion = 4,
    Defer = 5,
}

/// What the emptied-holder rules (§5.1) know of the stores being made.
#[derive(Debug, Clone, Default)]
pub struct HolderFlow {
    /// The holder path the assignment being checked stores into: its base
    /// and kill path.
    pub store_path: Option<(VarDefId, String)>,
    /// The store events of the branches no path reaches the one being
    /// checked from: [lo, hi) made in branch node n ("along all paths").
    pub branch_hidden: Vec<(usize, usize, NodeId)>,
    /// Where each function's class store events were made: the store
    /// events of (spec, class event) ("along all paths").
    pub class_hits: HashMap<(FnSpecId, usize), Vec<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Kill {
    pub container: Option<VarDefId>,
    pub base: Option<VarDefId>,
    pub path: String,
    pub at: usize,
    /// The path of the container stored into since `at`, if any (`*` for
    /// several or one not known), which a later emptying may cover.
    pub dirty: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VarFlow {
    pub assigned: bool,
    pub maybeassigned: bool,
    pub narrowed: Option<TypeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowEntry {
    pub index: usize,
    pub var: VarDefId,
    pub state: VarFlow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowState {
    pub locals: Vec<FlowEntry>,
    pub globals: Vec<(VarDefId, TypeId)>,
    pub reachable: bool,
    pub kills: Vec<Kill>,
}

impl Default for FlowState {
    fn default() -> Self {
        Self {
            locals: Vec::new(),
            globals: Vec::new(),
            reachable: true,
            kills: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Dest {
    pub roots: Roots,
    /// The value or store establishing this destination, including its fields.
    pub site: Option<NodeId>,
    pub result: Option<FnSpecId>,
    pub resultindex: usize,
    pub used: bool,
    pub track_used: bool,
    pub varbind: bool,
    pub reached: Option<TypeId>,
    pub unknown: bool,
    pub slot: bool,
    pub fill: bool,
}

impl Dest {
    pub fn from_roots(r: Roots, vb: bool, re: Option<TypeId>) -> Self {
        let unknown = r.none();
        Self {
            roots: r,
            varbind: vb,
            reached: re,
            unknown,
            ..Default::default()
        }
    }

    pub fn from_var(vd: VarDefId, vb: bool) -> Self {
        let mut roots = Roots::default();
        roots.set(Some(vd), true, None, false);
        Self {
            roots,
            varbind: vb,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Scope {
    pub kind: ScopeKind,
    pub serial: i32,
    pub varbase: usize,
    pub fnbase: usize,
    pub node: Option<NodeId>,
    pub breaktype: Option<TypeId>,
    pub breakvalue: Val,
    pub breakexpected: Option<TypeId>,
    pub breakdest: Dest,
    pub onargpath: bool,
    pub onjoinpath: bool,
    pub inreturn: bool,
    pub hasbreak: bool,
    pub valuelessbreak: bool,
    pub breakflow: FlowState,
    pub breakflows: bool,
    pub backedge: FlowState,
    pub backedges: bool,
    /// What the deferred statements declared in this scope assign when
    /// they run at its exit (§6.6): each local, and whether surely.
    pub defer_fx: Vec<(VarDefId, bool)>,
}

#[derive(Debug, Clone, Copy)]
pub struct BlockPos {
    pub block: NodeId,
    pub idx: usize,
    pub scopeidx: usize,
}

/// A call's discovered arguments (resolve_call), for the candidates,
/// per-candidate environments and receiver count in `key`, and whether code after them
/// was reachable.
#[derive(Debug, Clone)]
pub struct Discovered {
    pub key: (Vec<FnId>, Vec<Option<FnSpecId>>, usize),
    pub nodes: Vec<NodeId>,
    pub vals: Vec<Val>,
    pub reach: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct PathEntry {
    pub node: NodeId,
    pub idx: isize,
    pub pos: isize,
    pub discovering: bool,
    pub frame: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldKind {
    None,
    Value,
    View,
    Elems,
    Receiver,
    Location,
    Sequence,
}

#[derive(Debug, Clone)]
pub struct Held {
    pub node: NodeId,
    pub v: Val,
    pub location: bool,
    pub render: Option<&'static str>,
    pub elems: bool,
    pub loop_node: Option<NodeId>,
    pub reread: bool,
    pub inplace: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Warning {
    pub diag: Diagnostic,
    pub at: Option<NodeId>,
    pub cast: Option<NodeId>,
    pub redundant: bool,
    pub dependson: Option<NodeId>,
}

#[derive(Debug, Clone)]
pub struct ConstUse {
    pub at: NodeId,
    pub what: &'static str,
    pub named: Option<VarDefId>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LoopPass {
    pub scopeidx: usize,
    pub firstbase: usize,
    pub eventbase: usize,
    pub settled: bool,
    pub changed: bool,
    pub sawunbound: bool,
    pub deferred: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CycleRound {
    pub scopebase: usize,
    pub changed: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct NamedResultUse {
    pub spec: FnSpecId,
    pub at: NodeId,
    pub var: VarDefId,
}

#[derive(Debug, Clone)]
pub struct LaterPointee {
    pub t: TypeId,
    pub l: Line,
    pub chain: Vec<TypeId>,
}

#[derive(Debug, Clone, Default)]
pub struct CastAlt {
    pub cast: Option<NodeId>,
    pub operand: Val,
    pub raw: Val,
    pub alt: Val,
    pub pending: bool,
    pub settle: Option<TypeId>,
    pub reach: Option<TypeId>,
}

#[derive(Debug, Clone, Default)]
pub struct MatchInfo {
    pub sf: Option<FnId>,
    pub tier: i32,
    pub bindings: Vec<(String, TypeId)>,
    pub fnvals: Vec<(String, FnValBind)>,
    pub paramtypes: Vec<TypeId>,
    pub litparams: Vec<usize>,
    pub env: Option<FnSpecId>,
    pub nwritten: usize,
}

impl MatchInfo {
    pub const INTTOFLOAT: i32 = 3;
}

#[derive(Debug, Clone)]
pub struct LitCheck {
    pub spec: FnSpecId,
    pub param: usize,
    pub lit: Val,
    pub at: NodeId,
}

#[derive(Debug, Clone, Default)]
pub struct ThreadedClass {
    pub broken: bool,
    pub why: String,
    pub heirs: Vec<VarDefId>,
    pub bounded: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LitDeep {
    pub roots: Roots,
    pub byteview: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RenderSeen {
    pub path: Vec<TypeId>,
    pub recurring: Vec<TypeId>,
}

#[derive(Debug, Clone, Default)]
pub struct CallOrder {
    pub base: usize,
    pub origins: Option<Vec<isize>>,
    pub before: usize,
    pub classorigins: Option<Vec<isize>>,
    pub classbase: usize,
    /// The callee's class events before `before` that no path to the shrink
    /// makes.
    pub skip: Vec<usize>,
}

impl CallOrder {
    pub fn new() -> Self {
        Self {
            base: usize::MAX,
            ..Default::default()
        }
    }

    /// Whether the callee's class event `o` is not made on a path to the
    /// shrink before it.
    pub fn after(&self, o: usize) -> bool {
        o >= self.before || self.skip.contains(&o)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Replay {
    pub origin: isize,
    pub classorigins: Option<Vec<isize>>,
    pub classbase: usize,
}

impl Replay {
    pub fn new() -> Self {
        Self {
            origin: -1,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ClassUse {
    pub roots: Roots,
    pub src: Option<VarDefId>,
    pub byteview: bool,
}

#[derive(Debug, Clone)]
pub struct GlobalShrink {
    pub arr: VarDefId,
    pub bound: Option<TypeId>,
    pub at: Line,
    pub prefix: String,
    pub chain: Vec<DiagRelated>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ShrinkTarget {
    pub root: Option<VarDefId>,
    pub bound: bool,
    pub viaclass: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LiveView {
    pub p: Prov,
    pub pointee: Option<TypeId>,
    pub reached: bool,
    pub contents: bool,
    pub inplace: bool,
}

pub type TempHolds = Vec<(VarDefId, Roots)>;

#[derive(Debug, Clone)]
pub struct GrowEvent {
    pub at: NodeId,
    pub root: Option<VarDefId>,
    pub exact: bool,
    pub what: String,
    pub shrink: bool,
    pub excl_use: bool,
    pub arr: Option<TypeId>,
}

#[derive(Debug, Clone, Default)]
pub struct BodyState {
    pub nodepath: Vec<PathEntry>,
    pub renderarg: Option<NodeId>,
    pub renderwhere: Option<NodeId>,
    pub rendering: Option<&'static str>,
    pub renderwalks: Vec<Val>,
    pub looppasses: Vec<LoopPass>,
    pub pendingwarnings: Vec<Warning>,
    pub joinprobes: i32,
    pub growlog: Vec<GrowEvent>,
    pub kills: Vec<Kill>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alias {
    No,
    Yes,
    Defer,
}

#[derive(Debug, Clone)]
pub struct GrowConflict {
    pub at: NodeId,
    pub spec: Option<FnSpecId>,
    pub grown: VarDefId,
    pub built: VarDefId,
    pub msg: String,
}

#[derive(Debug, Clone)]
pub enum TcAbort {
    CompileError(CompileError),
    Abandoned,
}

pub const MAXCHAIN: usize = 20;
pub const MAXNESTEDSPECS: usize = 16;

pub struct SpecializationUses {
    pub rounds: i32,
    pub paths: Vec<(VarDefId, Option<NodeId>)>,
    pub callees: Vec<FnSpecId>,
}

pub struct TypeCheck<'a> {
    pub ast: &'a mut Ast,
    pub stabletypes: StableTypeGraph,
    /// array_elems_reached per struct instance (true) or type (false).
    pub arrayelements: HashMap<(bool, usize), Vec<TypeId>>,
    pub cancontain: HashMap<(TypeId, TypeId), bool>,
    pub reachesthrough: HashMap<(TypeId, TypeId), bool>,
    pub library: bool,
    pub nomain: bool,
    pub frames: Vec<Frame>,
    pub scopes: Vec<Scope>,
    pub blockpos: Vec<BlockPos>,
    pub expansionsize: usize,
    pub nodevals: HashMap<NodeId, Val>,
    pub vars: Vec<VarDefId>,
    pub localfns: Vec<(usize, FnId)>,
    /// Bumped whenever `localfns` changes; `mention_memo` holds for one value.
    pub localfns_version: std::cell::Cell<u64>,
    /// mentions_name answers by (node, name), for one `localfns_version`.
    pub mention_memo: std::cell::RefCell<MentionMemo>,
    /// Where the generic enum being instantiated is written, if known.
    pub inst_site: Option<Line>,
    /// While a whole assignment's shrink is judged: its right-hand side and
    /// left-hand side.
    pub rebuild_rhs: Option<(NodeId, NodeId)>,
    /// holds_plain_ref per (0 struct / 1 enum, instance).
    pub plain_ref_memo: std::collections::HashMap<(u8, usize), bool>,
    pub localfnsets: BTreeSet<Vec<FnId>>,
    pub scopeserial: i32,
    pub declsites: Vec<DeclSite>,
    /// The names of every function a `declsites` entry lists (it only grows).
    pub declsite_fn_names: std::collections::HashSet<String>,
    pub declsiteof: HashMap<(Option<FnSpecId>, FnId), usize>,
    pub reachable: bool,
    pub narrowedglobals: Vec<VarDefId>,
    pub inreturn: bool,
    /// The frame a `return` being checked leaves (§7.6: from a block
    /// literal, the function around it); it exits every frame from there.
    pub retframe: Option<usize>,
    pub curdst: Dest,
    pub callresultdsts: Vec<Dest>,
    pub callforwarding: bool,
    pub callresulttype: Option<TypeId>,
    /// Calls whose result type a generic's default chose (language §7.1),
    /// which a sibling branch of known type may still place.
    pub defaulted_calls: std::collections::HashSet<NodeId>,
    pub multidestnode: Option<NodeId>,
    pub multidests: Vec<Dest>,
    pub recordingrelative: bool,
    pub rootinit: Option<NodeId>,
    pub rootowner: Option<VarDefId>,
    pub constslot: bool,
    pub temproot: VarDefId,
    pub fntype: TypeId,
    pub u8slice: TypeId,
    pub cu8slice: TypeId,
    pub nulltype: TypeId,
    pub quiet: bool,
    pub warned: HashSet<(NodeId, String)>,
    pub extrabindings: Option<Vec<(String, TypeId)>>,
    pub bindonly: bool,
    pub ownexclude: Option<Vec<GenericParam>>,
    pub pendingpools: HashMap<TypeId, VarDefId>,
    pub typesbuilding: i32,
    pub typechain: Vec<TypeId>,
    pub laterpointees: Vec<LaterPointee>,
    pub pathslive: bool,
    pub shrunkclass: Option<VarDefId>,
    pub shrunkclasstype: Option<TypeId>,
    pub rebuilding: bool,
    pub shrink_by_path: bool,
    pub holder_flow: HolderFlow,
    pub cyclerounds: Vec<CycleRound>,
    pub retvalnode: Option<NodeId>,
    pub namedresultuses: Vec<NamedResultUse>,
    pub namedcomponents: HashMap<(VarDefId, String), VarDefId>,
    pub poolglobals: BTreeSet<VarDefId>,
    pub poolowners: BTreeSet<VarDefId>,
    pub argpath: Option<NodeId>,
    pub joinpath: Option<NodeId>,
    pub fitfail: String,
    pub unifytrial: bool,
    /// Checking a function no call reaches whose `return … from` names a
    /// function around none of it (§7.1, §7.9): no call path needs one.
    pub foreign_returns: bool,
    pub castalts: HashMap<NodeId, CastAlt>,
    pub casttyped: HashSet<NodeId>,
    pub builtinfallback: HashSet<NodeId>,
    pub castverdicts: Vec<Warning>,
    pub lastcallrets: Vec<Val>,
    /// The operand call of the `become` being checked, with the spec it ends.
    pub become_call: Option<(NodeId, FnSpecId)>,
    /// Every `become`'s operand call checked so far: a call into the
    /// caller's recursive cycle that releases its frame first (§7.8).
    pub become_ops: HashSet<NodeId>,
    pub litchecks: Vec<LitCheck>,
    pub litrecord: bool,
    pub contextualfloats: HashSet<NodeId>,
    /// The numeric destination of an all-literal region's call, its
    /// result type once its function is checked (§6.4).
    pub region_want: Option<TypeId>,
    /// The argument a call's recheck is checking (resolve_call).
    pub redo: Option<NodeId>,
    /// Each call's arguments as its last discovery found them.
    pub discovered: HashMap<NodeId, Discovered>,
    pub threadedclasses: HashMap<VarDefId, ThreadedClass>,
    /// Implicit `&`s made for destinations that only read.
    pub read_refs: std::collections::HashSet<NodeId>,
    pub deferbodies: i32,
    pub defermentions: HashMap<NodeId, Vec<VarDefId>>,
    pub callorder: CallOrder,
    pub replay: Replay,
    pub storeevents: Vec<StoreEvent>,
    pub stores_by_container: HashMap<VarDefId, Vec<usize>>,
    pub fitnode: Option<NodeId>,
    pub madestores: Vec<StoreEvent>,
    pub classuses: HashMap<VarDefId, Vec<ClassUse>>,
    pub globalshrinks: Vec<GlobalShrink>,
    pub cur: BodyState,
    pub outerbodies: Vec<BodyState>,
    pub growconflicts: Vec<GrowConflict>,
    // Captured variable and typed use path; None is a conservative pending use.
    pub namedoutside: HashMap<FnSpecId, Vec<(VarDefId, Option<NodeId>)>>,
    pub specuses: HashMap<FnSpecId, SpecializationUses>,
    pub nested_by_name: HashMap<String, Vec<(usize, usize, FnId)>>,
    pub itemerrors: HashSet<String>,
    pub failedglobals: HashSet<VarDefId>,
    /// Relative references to resizable pointees (§3.9), reported after
    /// the bodies when they found no error, so that `self` of such a type
    /// is reported where it is written.
    pub pointee_errors: Vec<(Line, String)>,
    /// The types of `var x;` declarations with neither a type nor a value,
    /// each made the type of the first value assigned (language §4.4).
    pub pending_locals: HashSet<TypeId>,
    /// The name each of a block's type declarations declares, kept once
    /// the check erases the declaration (§11.1).
    pub local_type_names: HashMap<NodeId, String>,
    pub dump_written: bool,
    pub catch: CatchState,
}

/// The catch regions (`with Abort` / `with Check`, effects §3.3) being
/// checked.
#[derive(Debug, Default)]
pub struct CatchState {
    /// How many catch regions' frames are on the frame stack.
    pub frames: usize,
    /// Per catch region, by its function's name: the locals it may have
    /// assigned where it may end, for its handler's start (§4.4).
    pub fail: HashMap<String, Vec<VarDefId>>,
}
