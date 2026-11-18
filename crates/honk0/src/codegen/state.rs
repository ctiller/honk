use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::ast::*;
use crate::diag::Line;
use crate::token::{IntStorage, TType};

pub const NATIVE_VALUE_LIMIT: i64 = 4096;
pub const FLUSHMARK: &str = "@@gsflush@@";
pub const RELOADMARK: &str = "@@gsreload@@";
pub const LOOPMARK: &str = "@@gsloop@@";
pub const TOPMARK: &str = "@@gstop";
pub const BLOCKREGION: &str = "{";
pub const SUMBLOCK: i32 = 8;
pub const MAXTRIPBOUND: i64 = 8;
pub const MAXTRIPBODY: i32 = 48;
pub const MAXSTATICELEMS: i64 = 256;

pub const SC_PLAIN: i32 = 0;
pub const SC_FN: i32 = 1;
pub const SC_LOOP: i32 = 2;
pub const SC_BLOCK: i32 = 3;
pub const SC_IB: i32 = 4;
pub const SC_STMT: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DstKind {
    #[default]
    Discard,
    LValue,
    Stack,
    Branch,
}

#[derive(Debug, Clone)]
pub struct Dst {
    pub k: DstKind,
    pub s: String,
    pub t: Option<TypeId>,
    pub lenlv: String,
    pub when: bool,
    pub exitscope: i32,
}

impl Default for Dst {
    fn default() -> Self {
        Self {
            k: DstKind::Discard,
            s: String::new(),
            t: None,
            lenlv: String::new(),
            when: false,
            exitscope: -1,
        }
    }
}

impl Dst {
    pub fn discard() -> Self {
        Self::default()
    }

    pub fn lvalue(s: impl Into<String>, t: Option<TypeId>) -> Self {
        Self {
            k: DstKind::LValue,
            s: s.into(),
            t,
            ..Default::default()
        }
    }

    pub fn stack(s: impl Into<String>, t: Option<TypeId>, lenlv: impl Into<String>) -> Self {
        Self {
            k: DstKind::Stack,
            s: s.into(),
            t,
            lenlv: lenlv.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RelFacts {
    pub nonnull: bool,
    pub apart: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LayoutKey {
    Struct(StructInstId),
    Variant(EnumInstId, usize),
}

#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub offs: Vec<i64>,
    pub size: i64,
}

#[derive(Debug, Clone)]
pub struct CgFieldRun {
    pub key: LayoutKey,
    pub fields: Vec<Field>,
    pub ftypes: Vec<Option<TypeId>>,
}

#[derive(Debug, Clone)]
pub struct SpecInfo {
    pub cname: String,
    pub freevars: Vec<VarDefId>,
    pub globals: BTreeSet<VarDefId>,
    pub needssp: bool,
    pub hasrf: bool,
    pub readsalltops: bool,
    pub located: bool,
    pub cret: i32,
}

impl Default for SpecInfo {
    fn default() -> Self {
        Self {
            cname: String::new(),
            freevars: Vec::new(),
            globals: BTreeSet::new(),
            needssp: false,
            hasrf: false,
            readsalltops: false,
            located: false,
            cret: -1,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StackCall {
    pub callee: Option<FnSpecId>,
    pub offset: i32,
    pub line: Line,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StackConfig {
    pub reserve: u64,
    pub gap: u64,
    pub budget: u64,
    pub maxstacks: i64,
}

#[derive(Debug, Clone)]
pub struct NrvoDest {
    pub stk: String,
    pub lenlv: String,
    pub ls: IntStorage,
    pub prefix: bool,
    pub inlined: bool,
    pub fo: bool,
    pub pref: String,
    pub hdr: String,
}

impl Default for NrvoDest {
    fn default() -> Self {
        Self {
            stk: String::new(),
            lenlv: String::new(),
            ls: IntStorage::U32,
            prefix: false,
            inlined: false,
            fo: false,
            pref: String::new(),
            hdr: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CScope {
    pub kind: i32,
    pub stkbase: i32,
    pub saves: Vec<(String, String)>,
    pub defers: Vec<(usize, NodeId)>,
    pub ibsf: Option<FnId>,
    pub brklbl: String,
    pub cntlbl: String,
    pub usedbrk: bool,
    pub usedcnt: bool,
    pub dst: Dst,
    pub open0: i32,
    pub topat: usize,
    pub topind: i32,
    pub top0: String,
    pub straight: bool,
}

impl CScope {
    pub fn reset_close(&mut self) {
        self.saves.clear();
        self.defers.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopRegion {
    pub stk: i32,
    pub r#loop: i32,
}

#[derive(Debug, Clone, Default)]
pub struct TopCachePlan {
    pub regions: Vec<TopRegion>,
    pub fnlocals: Vec<String>,
    pub fnlens: String,
}

impl TopCachePlan {
    pub fn is_region(&self, k: i32, id: i32) -> bool {
        self.regions.iter().any(|r| r.stk == k && r.r#loop == id)
    }
}

#[derive(Debug, Clone, Default)]
pub struct LenSlot {
    pub stk: i32,
    pub lenlv: String,
    pub root: String,
}

#[derive(Debug, Clone, Default)]
pub struct Loc {
    pub s: String,
    pub t: Option<TypeId>,
    pub val: bool,
    pub viaref: bool,
    pub stk: String,
    pub lenlv: String,
    pub lenroot: String,
    pub hdr: String,
    pub hbase: String,
    pub hlen: String,
    pub aliasof: Option<VarDefId>,
    pub aliaspath: Option<NodeId>,
    pub rootowner: Option<VarDefId>,
}

impl Loc {
    pub fn val(t: TypeId, s: impl Into<String>) -> Self {
        Self {
            s: s.into(),
            t: Some(t),
            val: true,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ArrView {
    pub elems: String,
    pub len: String,
    pub lenlv: String,
    pub elem: Option<TypeId>,
    pub typedelems: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SrcElems {
    pub elems: String,
    pub n: String,
}

#[derive(Debug, Clone)]
pub struct OpenedLoop {
    pub si: i32,
    pub loopid: i32,
    pub divisors: Vec<String>,
}

impl OpenedLoop {
    pub fn new(si: i32, loopid: i32, divisors: Vec<String>) -> Self {
        Self {
            si,
            loopid,
            divisors,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DivMagic {
    pub val: String,
    pub magic: String,
    pub more: String,
    pub narrow: bool,
    pub zeronone: bool,
}

impl DivMagic {
    pub fn new(val: String, magic: String, more: String, narrow: bool, zeronone: bool) -> Self {
        Self {
            val,
            magic,
            more,
            narrow,
            zeronone,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Division {
    pub op: TType,
    pub t: TypeId,
    pub divisor: NodeId,
    pub nonneg: bool,
}

impl Division {
    pub fn new(op: TType, t: TypeId, divisor: NodeId, nonneg: bool) -> Self {
        Self {
            op,
            t,
            divisor,
            nonneg,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RenderFnReq {
    pub t: Option<TypeId>,
    pub ln: Line,
    pub sig: String,
}

#[derive(Debug, Clone)]
pub struct RzDest {
    pub stk: String,
    pub lenlv: String,
    pub hdr: String,
    pub pref: String,
    pub elems: String,
    pub ls: IntStorage,
}

impl Default for RzDest {
    fn default() -> Self {
        Self {
            stk: String::new(),
            lenlv: String::new(),
            hdr: String::new(),
            pref: String::new(),
            elems: String::new(),
            ls: IntStorage::U32,
        }
    }
}

pub struct CodeGen<'a> {
    pub ast: &'a mut Ast,
    pub coverage: Option<super::coverage::SourceCoverage>,
    pub predefs: String,
    pub tdecls: String,
    pub pdata: String,
    pub data: String,
    pub gblock: String,
    pub protos: String,
    pub usedexterns: Vec<FnSpecId>,
    pub dlbinds: usize,
    pub code: String,
    pub exportprotos: String,
    pub usesthreads: bool,
    pub library: bool,
    pub norfcheck: bool,
    pub filerefs: BTreeMap<usize, String>,
    pub locrefs: BTreeMap<(usize, usize), String>,
    pub layouts: HashMap<LayoutKey, Layout>,
    pub used: HashSet<String>,
    // Locals from every emitted function: later globals must not hide them.
    pub localused: HashSet<String>,
    pub ixmangles: HashMap<VarDefId, i32>,
    pub mangleowners: HashMap<String, Vec<(TypeId, String)>>,
    pub mangles: HashSet<String>,
    pub ctypes: HashMap<String, String>,
    pub corebuiltins: bool,
    pub cdefined: HashSet<String>,
    pub slicects: HashSet<String>,
    pub tagenums: HashSet<EnumInstId>,
    pub tagprefix: HashMap<EnumInstId, String>,
    pub tagbases: HashSet<String>,
    pub varianttypes: HashMap<(EnumInstId, usize), TypeId>,
    pub sizefns: HashSet<String>,
    pub eqfns: HashSet<String>,
    pub verifyfns: HashSet<String>,
    pub vtmpn: i32,
    pub sinfo: HashMap<FnSpecId, SpecInfo>,
    pub livespecs: Vec<FnSpecId>,
    pub tc: super::tail_hops::TailHops,
    pub stackcalls: HashMap<Option<FnSpecId>, Vec<StackCall>>,
    pub stackown: HashMap<Option<FnSpecId>, i32>,
    pub stackneed: HashMap<Option<FnSpecId>, i64>,
    pub globalregions: i32,
    pub thunkregions: HashMap<FnSpecId, i32>,
    pub maxstacks: i64,
    /// What each data stack reserves (§10.4), 0 when unknown.
    pub reserve: u64,
    /// The statement being emitted.
    pub stmtline: Line,
    pub fromids: HashMap<FnSpecId, i32>,
    pub fromemitted: HashSet<FnSpecId>,
    pub paramcopies: String,
    pub curspec: Option<FnSpecId>,
    pub emiter: bool,
    pub ernames: HashMap<FnSpecId, String>,
    pub erqueue: Vec<FnSpecId>,
    pub body: String,
    pub ind: usize,
    pub tmpn: i32,
    pub stknext: i32,
    pub stkfrozen: HashSet<i32>,
    pub stkpending: Option<i32>,
    pub stkmax: i32,
    pub spexpr: String,
    pub fnused: HashSet<String>,
    pub fnnextsuffix: HashMap<String, i32>,
    pub vnames: HashMap<VarDefId, String>,
    pub vstk: HashMap<VarDefId, String>,
    pub fvptr: BTreeSet<VarDefId>,
    pub nrvo: HashMap<VarDefId, NrvoDest>,
    /// The bases of named results declared in loop bodies, whose scope's
    /// end gives the destination back except on a return (§7.3).
    pub nrvo_bases: std::collections::HashSet<String>,
    pub returning: bool,
    pub fdstsaves: Vec<String>,
    pub openat: HashMap<String, i32>,
    pub dsttop0: Vec<String>,
    pub cscopes: Vec<CScope>,
    pub toporder: Vec<String>,
    pub growth: Vec<TopRegion>,
    pub loopparent: Vec<i32>,
    pub loopstack: Vec<i32>,
    pub lenslots: Vec<LenSlot>,
    pub cachetops: bool,
    pub topown: bool,
    pub topglob: bool,
    pub topcap: bool,
    pub topdst: bool,
    pub reftops: bool,
    pub refstkexprs: BTreeSet<String>,
    pub capstkexprs: BTreeSet<String>,
    pub gstkexprs: BTreeSet<String>,
    pub markers: bool,
    pub loopcons: Vec<String>,
    pub gnames: HashMap<VarDefId, String>,
    pub gstks: HashMap<VarDefId, String>,
    /// A borrowed pool's global (effects §3.7): the `gs_rref` slot its
    /// region binds to the lent array.
    pub gpoolrefs: HashMap<VarDefId, String>,
    /// A synthetic deferred node and the C that puts a borrowed pool's slot
    /// back as it was before its region.
    pub poolrestores: HashMap<NodeId, String>,
    pub poolbases: Vec<(VarDefId, String)>,
    pub poolglobals: BTreeSet<VarDefId>,
    pub refalias: HashMap<VarDefId, VarDefId>,
    pub aliaspath: HashMap<VarDefId, NodeId>,
    pub aliasbound: BTreeSet<VarDefId>,
    pub capturedvars: BTreeSet<VarDefId>,
    pub knownrootparams: HashMap<VarDefId, VarDefId>,
    pub splitroots: BTreeSet<VarDefId>,
    pub views: HashMap<VarDefId, (String, String)>,
    pub fieldviews: BTreeMap<(VarDefId, Vec<usize>), (String, String)>,
    pub fillvalues: HashMap<NodeId, Loc>,
    pub locnow: bool,
    pub strdata: HashMap<Vec<u8>, String>,
    pub strval: HashMap<(String, Vec<u8>), String>,
    pub blobdata: BTreeMap<Vec<u8>, String>,
    pub relrootmax: i64,
    pub termjump: bool,
    /// Defer bodies already running: an exit out of one (a `return ... from`
    /// in a call it makes, inlined) must not run them again (§6.6).
    pub defers_done: Vec<NodeId>,
    pub divmagic: HashMap<String, DivMagic>,
    pub refdlocals: BTreeSet<VarDefId>,
    pub refdspec: Option<FnSpecId>,
    pub substs: HashMap<NodeId, String>,
    pub queues: HashMap<String, String>,
    pub growu8: Option<TypeId>,
    pub renderfns: HashMap<String, String>,
    pub renderqueue: Vec<RenderFnReq>,
    pub rendering: Vec<TypeId>,
    pub thunks: HashMap<FnSpecId, String>,
    pub gstatic: BTreeMap<VarDefId, NodeId>,
    pub gshared: BTreeSet<VarDefId>,
    pub head: String,
    pub result: String,
}

impl<'a> CodeGen<'a> {
    pub fn is_rel_ref(&self, t: TypeId) -> bool {
        matches!(
            self.ast.types[t].kind,
            TypeKind::Ref {
                len_storage: Some(_),
                ..
            }
        )
    }

    pub fn is_plain_ref(&self, t: TypeId) -> bool {
        matches!(
            self.ast.types[t].kind,
            TypeKind::Ref {
                len_storage: None,
                ..
            }
        )
    }

    pub fn un_plain_ref(&self, t: TypeId) -> TypeId {
        match self.ast.types[t].kind {
            TypeKind::Ref {
                sub,
                len_storage: None,
                ..
            } => sub,
            _ => t,
        }
    }

    pub fn is_optional(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::Ref { optional: true, .. })
    }

    pub fn is_varint_t(&self, t: TypeId) -> bool {
        matches!(
            self.ast.types[t].kind,
            TypeKind::PrimInt(IntStorage::Varint)
        )
    }

    pub fn is_u8(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::PrimInt(IntStorage::U8))
    }

    pub fn array_kind(&self, t: TypeId) -> ArrayKind {
        match self.ast.types[t].kind {
            TypeKind::Array { akind, .. } => akind,
            _ => unreachable!("not an array"),
        }
    }

    pub fn int_storage_of(&self, t: TypeId) -> IntStorage {
        match self.ast.types[t].kind {
            TypeKind::PrimInt(s) => s,
            _ => unreachable!("not PrimInt"),
        }
    }

    pub fn int_storage_name(&self, s: IntStorage) -> &'static str {
        int_storage_name(s)
    }

    pub fn int_range(&self, s: IntStorage) -> (i64, i64) {
        int_range(s)
    }
}
