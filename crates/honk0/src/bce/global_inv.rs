//! The invariants of what functions share (globals, and the variables a
//! function declares for its nested functions): an integer kept `>= 0` by
//! every write is assumed so at once, and dropped when one write fails it.

use crate::ast::*;
use crate::bce::state::*;

impl Bce<'_> {
    pub fn check_global_tree(&mut self, n: NodeId) -> bool {
        self.cands.clear();
        self.ge0.clear();
        self.seed_globals = true;
        self.mode = Mode::Record;
        self.flow = Flow::default();
        self.walk(n);
        self.mode = Mode::Judge;
        self.seed_globals = false;
        let mut dropped = false;
        for (&v, c) in &self.cands {
            if let Some(ok) = self.gge0.get_mut(&v) {
                dropped |= *ok && !c.ge0;
                *ok &= c.ge0;
            }
        }
        dropped
    }

    pub fn touches_global(&self, sp: FnSpecId) -> bool {
        self.effects.get(&sp).is_some_and(|ef| {
            self.gge0
                .iter()
                .any(|(&v, &ok)| ok && ef.int_vars.contains(&v))
        })
    }

    pub fn validate_global_invariants(&mut self) {
        // Globals, and the variables a function declares for its nested
        // functions to share (captured), are tracked alike.
        let shared = (0..self.ast.nodes.len()).filter(|&n| {
            self.ast.nodes[n].defs.first().is_some_and(|&d| {
                let vd = &self.ast.vardefs[d];
                vd.captured && !vd.is_global && !vd.is_param
            })
        });
        for g in self.ast.globals.iter().copied().chain(shared) {
            if let (NodeKind::VarDecl { inits, .. }, [d]) =
                (&self.ast.nodes[g].kind, self.ast.nodes[g].defs.as_slice())
                && let [init] = inits.as_slice()
                && Self::int_base_var(self.ast, Some(*d))
            {
                let pos = matches!(
                    &self.ast.nodes[*init].kind,
                    NodeKind::IntLit { val, is_uns: false, .. } if *val >= 0
                );
                self.gge0.insert(*d, pos);
            }
        }
        if self.gge0.is_empty() {
            return;
        }
        let mut shared_owners = std::collections::HashSet::new();
        for sp in 0..self.ast.fnspecs.len() {
            if self.ast.fnspecs[sp].live && self.ast.fnspecs[sp].body.is_some() {
                self.setup_spec(sp);
                self.gaddr.extend(&self.addrof);
                if self.own_vars.iter().any(|v| self.gge0.contains_key(v)) {
                    shared_owners.insert(sp);
                }
            }
        }
        self.setup_root_trees();
        self.gaddr.extend(&self.addrof);
        for (&v, ok) in &mut self.gge0 {
            *ok &= !self.gaddr.contains(&v);
        }
        let mut dropped = true;
        while dropped && self.gge0.values().any(|&ok| ok) {
            dropped = false;
            self.setup_root_trees();
            for n in self.root_trees() {
                dropped |= self.check_global_tree(n);
            }
            for sp in 0..self.ast.fnspecs.len() {
                if self.ast.fnspecs[sp].live
                    && let Some(b) = self.ast.fnspecs[sp].body
                    && (self.touches_global(sp) || shared_owners.contains(&sp))
                {
                    // A function writing a shared variable it declares
                    // (nested functions inlined into it) is not a callee
                    // that summaries mention.
                    self.setup_spec(sp);
                    dropped |= self.check_global_tree(b);
                }
            }
        }
        self.ge0.clear();
        self.cands.clear();
    }

    pub fn callee_sccs(&self, order: &[FnSpecId]) -> Vec<Vec<FnSpecId>> {
        let n = self.ast.fnspecs.len();
        struct Tarjan<'a> {
            callees: &'a std::collections::BTreeMap<FnSpecId, Vec<FnSpecId>>,
            idx_of: Vec<usize>,
            low_of: Vec<usize>,
            on_stack: Vec<bool>,
            stack: Vec<FnSpecId>,
            timer: usize,
            sccs: Vec<Vec<FnSpecId>>,
        }
        impl<'a> Tarjan<'a> {
            fn dfs(&mut self, sp: FnSpecId) {
                self.timer += 1;
                self.idx_of[sp] = self.timer;
                self.low_of[sp] = self.timer;
                self.stack.push(sp);
                self.on_stack[sp] = true;
                for &c in self.callees.get(&sp).into_iter().flatten() {
                    if self.idx_of[c] == 0 {
                        self.dfs(c);
                        self.low_of[sp] = self.low_of[sp].min(self.low_of[c]);
                    } else if self.on_stack[c] {
                        self.low_of[sp] = self.low_of[sp].min(self.idx_of[c]);
                    }
                }
                if self.low_of[sp] == self.idx_of[sp] {
                    let mut comp = Vec::new();
                    while let Some(w) = self.stack.pop() {
                        self.on_stack[w] = false;
                        comp.push(w);
                        if w == sp {
                            break;
                        }
                    }
                    self.sccs.push(comp);
                }
            }
        }
        let mut tj = Tarjan {
            callees: &self.callees,
            idx_of: vec![0; n],
            low_of: vec![0; n],
            on_stack: vec![false; n],
            stack: Vec::new(),
            timer: 0,
            sccs: Vec::new(),
        };
        for &sp in order {
            if tj.idx_of[sp] == 0 {
                tj.dfs(sp);
            }
        }
        tj.sccs
    }
}
