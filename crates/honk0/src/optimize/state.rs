use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::diag::Line;

#[derive(Debug, Clone, Copy, Default)]
pub struct VarFacts {
    pub writes: i32,
    pub addrof: i32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct InlineInfo {
    pub node_count: i32,
    pub nest: i32,
    pub no_inline: bool,
    pub c_inlinable: bool,
    pub nested_calls: bool,
}

#[derive(Debug, Clone, Default)]
pub struct BaseCaseState {
    pub base_spec: Option<FnSpecId>,
    pub base_cond: Option<NodeId>,
    pub base_expr: Option<NodeId>,
    pub base_not: bool,
    pub guarded: bool,
    pub base_stmts: Vec<NodeId>,
}

pub struct Optimizer<'a> {
    pub ast: &'a mut Ast,
    pub nc: i32,
    pub ncu: i32,
    pub can_inline: bool,
    pub cur_spec: Option<FnSpecId>,
    pub inlined: i32,
    pub folded: i32,
    pub propagated: i32,
    pub tail_loops: i32,
    pub base_cases: i32,
    pub reassociated: i32,
    pub facts: HashMap<VarDefId, VarFacts>,
    pub consts: HashMap<VarDefId, NodeId>,
    pub postorder: Vec<FnSpecId>,
    pub inline_info: HashMap<FnSpecId, InlineInfo>,
    pub depth: i32,
    pub loop_depth: i32,
    pub cold_depth: i32,
    pub branch_depth: i32,
    pub defer_once: bool,
    pub deferred: Vec<FnSpecId>,
    pub base_case: BaseCaseState,
    pub carried_vars: HashMap<NodeId, HashSet<VarDefId>>,
    pub loop_nodes: Vec<NodeId>,
    pub viewed: Option<NodeId>,
}

impl<'a> Optimizer<'a> {
    pub const LOOP_NCU: i32 = 4;
    pub const ONCE_MAX: i32 = 200;
    pub const MAX_NEST: i32 = 64;
}

pub struct Inliner {
    pub src: FnSpecId,
    pub dst: Option<FnSpecId>,
    pub vmap: HashMap<VarDefId, VarDefId>,
    pub subst: HashMap<VarDefId, NodeId>,
    pub keep_captured: bool,
    pub outer: HashMap<VarDefId, VarDefId>,
    pub nested_copies: Vec<(NodeId, NodeId)>,
    pub cp_depth: i32,
    pub at_site: bool,
    pub site: Line,
}

impl Inliner {
    pub fn new(src: FnSpecId, dst: Option<FnSpecId>) -> Self {
        Self {
            src,
            dst,
            vmap: HashMap::new(),
            subst: HashMap::new(),
            keep_captured: false,
            outer: HashMap::new(),
            nested_copies: Vec::new(),
            cp_depth: 0,
            at_site: false,
            site: Line::default(),
        }
    }
}
