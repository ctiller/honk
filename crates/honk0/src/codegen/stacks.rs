use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::ast::*;
use crate::diag::Line;

use super::state::*;

pub fn fmt_size(mut bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let mut u = 0;
    while u < 4 && bytes != 0 && bytes.is_multiple_of(1024) {
        bytes /= 1024;
        u += 1;
    }
    format!("{bytes} {}", UNITS[u])
}

impl<'a> CodeGen<'a> {
    pub fn bound_stacks(&mut self) {
        struct Tarjan {
            index: HashMap<Option<FnSpecId>, i32>,
            low: HashMap<Option<FnSpecId>, i32>,
            stack: Vec<Option<FnSpecId>>,
            onstack: HashSet<Option<FnSpecId>>,
            next: i32,
        }
        let mut tj = Tarjan {
            index: HashMap::new(),
            low: HashMap::new(),
            stack: Vec::new(),
            onstack: HashSet::new(),
            next: 0,
        };

        fn visit(cg: &mut CodeGen<'_>, v: Option<FnSpecId>, tj: &mut Tarjan) {
            let cur_idx = tj.next;
            tj.next += 1;
            tj.index.insert(v, cur_idx);
            tj.low.insert(v, cur_idx);
            tj.stack.push(v);
            tj.onstack.insert(v);
            if let Some(calls) = cg.stackcalls.get(&v).cloned() {
                for c in calls {
                    let w = c.callee;
                    if !tj.index.contains_key(&w) {
                        visit(cg, w, tj);
                        let lw = tj.low[&w];
                        let lv = tj.low.get_mut(&v).unwrap();
                        *lv = (*lv).min(lw);
                    } else if tj.onstack.contains(&w) {
                        let iw = tj.index[&w];
                        let lv = tj.low.get_mut(&v).unwrap();
                        *lv = (*lv).min(iw);
                    }
                }
            }
            if tj.low[&v] != tj.index[&v] {
                return;
            }
            let mut scc = Vec::new();
            while let Some(w) = tj.stack.pop() {
                tj.onstack.remove(&w);
                scc.push(w);
                if w == v {
                    break;
                }
            }
            let members: HashSet<Option<FnSpecId>> = scc.iter().copied().collect();
            let mut need: i64 = 0;
            for &m in &scc {
                need = need.max(cg.stackown.get(&m).copied().unwrap_or(0) as i64);
                let Some(calls) = cg.stackcalls.get(&m).cloned() else {
                    continue;
                };
                for c in calls {
                    if members.contains(&c.callee) {
                        if c.offset != 0 {
                            let m_name = m.map_or_else(
                                || "<init>".to_string(),
                                |sp| cg.ast.functions[cg.ast.fnspecs[sp].sf].name.clone(),
                            );
                            let c_name = c.callee.map_or_else(
                                || "<init>".to_string(),
                                |sp| cg.ast.functions[cg.ast.fnspecs[sp].sf].name.clone(),
                            );
                            cg.fail(
                                c.line,
                                format!(
                                    "internal: {m_name} holds {} data stack(s) across its call into the recursive cycle through {c_name} (§7.8)",
                                    c.offset
                                ),
                            );
                        }
                        continue;
                    }
                    let callee_need = cg.stackneed.get(&c.callee).copied().unwrap_or(0);
                    need = need.max(c.offset as i64 + callee_need);
                }
            }
            for m in scc {
                cg.stackneed.insert(m, need);
            }
        }

        let live = self.livespecs.clone();
        for sp in live {
            if !tj.index.contains_key(&Some(sp)) {
                visit(self, Some(sp), &mut tj);
            }
        }
        if !tj.index.contains_key(&None) {
            visit(self, None, &mut tj);
        }
    }

    pub fn program_stacks(&self, roots: &[FnSpecId]) -> i64 {
        let mut n = self.stackneed.get(&None).copied().unwrap_or(0);
        for &r in roots {
            n = n.max(self.stackneed.get(&Some(r)).copied().unwrap_or(0));
        }
        n
    }

    pub fn main_roots(&self) -> Vec<FnSpecId> {
        let mut roots = Vec::new();
        if let Some(mainsf) = self.ast.main_function() {
            let specs = &self.ast.functions[mainsf].specs;
            if !specs.is_empty() && self.sinfo.contains_key(&specs[0]) {
                roots.push(specs[0]);
            }
        }
        for sf in &self.ast.functions {
            if sf.is_export && sf.specs.len() == 1 && self.sinfo.contains_key(&sf.specs[0]) {
                roots.push(sf.specs[0]);
            }
        }
        roots
    }

    pub fn worker_entries(&self) -> Vec<(String, FnSpecId)> {
        let mut workers: Vec<(String, FnSpecId)> = self
            .thunks
            .keys()
            .map(|&sp| {
                (
                    self.ast.functions[self.ast.fnspecs[sp].sf].qname.clone(),
                    sp,
                )
            })
            .collect();
        workers.sort();
        workers
    }

    pub fn check_stack_limit(&self, what: &str, stacks: i64, ln: Line) {
        if self.maxstacks > 0 && stacks > self.maxstacks {
            self.fail(
                ln,
                format!(
                    "{what} needs {stacks} data stacks at once, more than GS_MAX_STACKS ({}) allows; `honk0 --stacks` shows each function's share",
                    self.maxstacks
                ),
            );
        }
    }

    pub fn stack_report_str(&self, cfg: &StackConfig) -> String {
        let mut out = String::new();
        let per = cfg.reserve + cfg.gap;
        let total = if per != 0 { cfg.budget / per } else { 0 };
        let _ = writeln!(
            out,
            "data stacks: {} reserved per stack, {} guard gap, {} budget: {} regions, GS_MAX_STACKS {}",
            fmt_size(cfg.reserve),
            fmt_size(cfg.gap),
            fmt_size(cfg.budget),
            total,
            cfg.maxstacks
        );
        let mut describe = |what: &str, stacks: i64, regions: i32, extra: &str| -> i64 {
            let sum = stacks + regions as i64;
            let _ = writeln!(
                out,
                "{what}: {stacks} data stacks + {regions} {extra} = {sum} regions"
            );
            sum
        };
        let main_roots = self.main_roots();
        let mainregions = describe(
            "main program",
            self.program_stacks(&main_roots),
            self.globalregions,
            "global stacks",
        );
        let workers = self.worker_entries();
        let mut workerregions: i64 = 0;
        for (name, sp) in &workers {
            let r = describe(
                &format!("worker `{name}`"),
                self.program_stacks(&[*sp]),
                self.thunkregions.get(sp).copied().unwrap_or(0),
                "argument and global stacks",
            );
            workerregions = workerregions.max(r);
        }
        if workers.is_empty() {
            let _ = writeln!(out, "thread cap: none, no workers");
        } else if workerregions == 0 {
            let _ = writeln!(out, "thread cap: none, no worker holds a region");
        } else {
            let spare = (total.min(i64::MAX as u64) as i64) - mainregions;
            let cap = if spare > workerregions {
                spare / workerregions
            } else {
                1
            };
            let _ = writeln!(
                out,
                "thread cap: {cap} workers (({total} - {mainregions}) / {workerregions}), what hardware_threads() reports at most"
            );
        }
        let mut fns: Vec<(String, FnSpecId)> = self
            .livespecs
            .iter()
            .copied()
            .filter(|&sp| self.stackneed.get(&Some(sp)).copied().unwrap_or(0) != 0)
            .map(|sp| {
                (
                    self.ast.functions[self.ast.fnspecs[sp].sf].qname.clone(),
                    sp,
                )
            })
            .collect();
        fns.sort_by(|a, b| {
            let na = self.stackneed.get(&Some(a.1)).copied().unwrap_or(0);
            let nb = self.stackneed.get(&Some(b.1)).copied().unwrap_or(0);
            nb.cmp(&na).then_with(|| a.0.cmp(&b.0))
        });
        for (name, sp) in fns {
            let own = self.stackown.get(&Some(sp)).copied().unwrap_or(0);
            let need = self.stackneed.get(&Some(sp)).copied().unwrap_or(0);
            let _ = writeln!(out, "fn {name}: {own} own, {need} with callees");
        }
        let init_need = self.stackneed.get(&None).copied().unwrap_or(0);
        if init_need != 0 {
            let init_own = self.stackown.get(&None).copied().unwrap_or(0);
            let _ = writeln!(
                out,
                "global initializers: {init_own} own, {init_need} with callees"
            );
        }
        out
    }
}
