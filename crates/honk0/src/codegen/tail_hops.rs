//! `become` into another function with matching result channels
//! (language §7.12): a trampoline, so a chain of them runs in constant
//! native stack whatever the C compiler does with tail calls. (A `become`
//! into the function itself is a loop already, `optimize::tre`.)
//!
//! The functions such `become`s connect form a group sharing
//! `gs_tcK { which; union of each member's C arguments }`. Each member
//! `f` is emitted as `f_tc(params, gs_tcK *gs_tc)`, and `f` itself is a
//! wrapper calling it and then `gs_tcK_run` while a hop is pending. A hop
//! evaluates the callee's arguments into `gs_tc`, sets `which`, and leaves
//! the frame as `return` does (its `defer`s and data-stack regions first),
//! with dummy results the wrapper discards; the next member then runs from
//! the wrapper on the same data-stack base, with no Check::stack. Results
//! the C return value does not carry go to the members' common
//! destinations (`gs_rI`, `gs_dstI`, `gs_rlI`), which the wrapper passes to
//! each in turn: a hop is made only where the call is given the frame's own
//! destinations, and elsewhere the call stays a call. A member has no
//! elements-only (`_er`) variant, whose callers would bypass the wrapper.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::ast::*;
use crate::clone::walk::children;
use crate::parser::capability::EXIT_BECOME;

use super::state::*;

#[derive(Default)]
pub struct TailHops {
    /// The calls emitted as hops.
    pub hops: HashSet<NodeId>,
    /// Each member's group and its `which` (from 1).
    pub member: HashMap<FnSpecId, (usize, usize)>,
    pub groups: Vec<TcGroup>,
}

pub struct TcGroup {
    pub name: String,
    pub ret: String,
    /// Members in `which` order, each with its C parameters (name,
    /// declaration) under the `p0`, `fv0`, ... spelling.
    pub members: Vec<(FnSpecId, Vec<(String, String)>)>,
    /// The result pointers among them, the same in every member.
    pub dsts: Vec<(String, String)>,
    /// The members some hop enters.
    pub targets: HashSet<FnSpecId>,
}

/// The parameters of a C signature, as (name, declaration).
pub fn split_params(params: &str) -> Vec<(String, String)> {
    if params == "void" {
        return Vec::new();
    }
    params
        .split(", ")
        .map(|p| {
            let end = p.trim_end();
            let at = end
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .map_or(0, |i| i + 1);
            (end[at..].to_string(), p.to_string())
        })
        .collect()
}

/// A result destination: `gs_rI`, `gs_dstI` or `gs_rlI`.
fn is_dst(name: &str) -> bool {
    let num = |i: &str| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit());
    ["gs_r", "gs_dst", "gs_rl"]
        .iter()
        .any(|p| name.strip_prefix(p).is_some_and(num))
}

fn find(uf: &mut HashMap<FnSpecId, FnSpecId>, s: FnSpecId) -> FnSpecId {
    let p = *uf.entry(s).or_insert(s);
    if p == s {
        return s;
    }
    let r = find(uf, p);
    uf.insert(s, r);
    r
}

impl CodeGen<'_> {
    fn hop_same_results(&self, a: FnSpecId, b: FnSpecId) -> bool {
        let (ar, br) = (&self.ast.fnspecs[a].rets, &self.ast.fnspecs[b].rets);
        ar.len() == br.len() && ar.iter().zip(br).all(|(&a, &b)| self.t_eq(a, b))
    }

    /// Whether `sp` can take part in a hop: its parameters are fixed values
    /// or references, no result is a frame object, and no `return … from`
    /// passes through it.
    fn hop_capable(&self, sp: FnSpecId) -> bool {
        let (f, info) = (&self.ast.fnspecs[sp], &self.sinfo[&sp]);
        f.body.is_some()
            && !self.ast.functions[f.sf].is_extern
            && f.rets.iter().all(|&t| !self.is_frame_obj(t))
            && !info.hasrf
            && !self.fromids.contains_key(&sp)
            && self.program_budget(sp).is_none()
            && f.arg_types
                .iter()
                .all(|&t| !self.is_resz(t) && !self.is_bytes_t(t) && !self.is_large_fixed(t))
    }

    /// The callee of the `become` at `n`, with its call, if `n` is one
    /// leaving `sf`.
    fn become_call(&self, n: NodeId, sf: FnId) -> Option<(NodeId, FnSpecId)> {
        let marked = |r: NodeId, k: usize| {
            self.ast.nodes[r].target == Some(sf)
                && matches!(&self.ast.nodes[r].kind, NodeKind::Return { vals, ns, from }
                    if vals.len() == k && ns == EXIT_BECOME && from.is_empty())
        };
        let c = match &self.ast.nodes[n].kind {
            NodeKind::Return { vals, .. } if marked(n, 1) => vals[0],
            // (`become f(..)` of no result: the call, then a marked return.)
            NodeKind::Block {
                stmts, tail: None, ..
            } => match stmts[..] {
                [c, r] if marked(r, 0) => c,
                _ => return None,
            },
            _ => return None,
        };
        let info = self.ast.nodes[c].call_info.as_ref()?;
        if info.builtin >= 0 || info.fv_body.is_some() || !info.dispatch.is_empty() {
            return None;
        }
        info.spec.map(|g| (c, g))
    }

    fn collect_becomes(&self, n: NodeId, sf: FnId, out: &mut Vec<(NodeId, FnSpecId)>) {
        if let Some(hop) = self.become_call(n, sf) {
            out.push(hop);
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::FnDecl(_)) {
            return;
        }
        // (`children`, not into a function value's body.)
        children(self.ast, n, |ch| self.collect_becomes(ch, sf, out));
    }

    /// Finds the hops and their groups, and declares each group's type and
    /// functions.
    pub fn plan_tail_hops(&mut self) {
        let live: HashSet<FnSpecId> = self.livespecs.iter().copied().collect();
        let mut edges = Vec::new();
        for &sp in &self.livespecs {
            if !self.hop_capable(sp) {
                continue;
            }
            let (f, mut found) = (&self.ast.fnspecs[sp], Vec::new());
            self.collect_becomes(f.body.unwrap(), f.sf, &mut found);
            for (c, g) in found {
                let ok = live.contains(&g)
                    && self.hop_capable(g)
                    && self.hop_same_results(g, sp)
                    && (!self.sinfo[&g].needssp || self.sinfo[&sp].needssp);
                if ok {
                    edges.push((sp, c, g));
                }
            }
        }
        if edges.is_empty() {
            return;
        }
        let mut uf = HashMap::new();
        for &(f, _, g) in &edges {
            let (a, b) = (find(&mut uf, f), find(&mut uf, g));
            uf.insert(a, b);
        }
        let mut gid: HashMap<FnSpecId, usize> = HashMap::new();
        for &sp in &self.livespecs.clone() {
            if !uf.contains_key(&sp) {
                continue;
            }
            let root = find(&mut uf, sp);
            let k = *gid.entry(root).or_insert_with(|| self.tc.groups.len());
            if k == self.tc.groups.len() {
                let name = self.unique(format!("gs_tc{k}"));
                let ret = self.sig_ret(sp);
                let params = split_params(&self.sig_params(sp, false, false));
                let dsts = params.into_iter().filter(|(a, _)| is_dst(a)).collect();
                self.tc.groups.push(TcGroup {
                    name,
                    ret,
                    members: Vec::new(),
                    dsts,
                    targets: HashSet::new(),
                });
            }
            let params = split_params(&self.sig_params(sp, false, false));
            let grp = &mut self.tc.groups[k];
            grp.members.push((sp, params));
            self.tc.member.insert(sp, (k, grp.members.len()));
        }
        for (_, c, g) in edges {
            self.tc.hops.insert(c);
            let k = self.tc.member[&g].0;
            self.tc.groups[k].targets.insert(g);
        }
        for g in &self.tc.groups {
            let mut fields = String::new();
            for (i, (_, ps)) in g.members.iter().enumerate() {
                let mut m: String = (ps.iter().filter(|(a, _)| !is_dst(a)))
                    .map(|(_, d)| format!(" {d};"))
                    .collect();
                if m.is_empty() {
                    m = " char gs_none;".into();
                }
                let _ = writeln!(fields, "        struct {{{m} }} m{};", i + 1);
            }
            let (n, r, ps) = (&g.name, &g.ret, run_params(g));
            let _ = write!(
                self.protos,
                "typedef struct {{\n    int32_t which;\n    union {{\n{fields}    }} u;\n}} {n};\nstatic GS_UNUSED {r} {n}_run({ps});\n"
            );
        }
    }

    /// The C parameters of member `sp`'s body.
    pub fn hop_params(&self, sp: FnSpecId, params: &str) -> String {
        let g = &self.tc.groups[self.tc.member[&sp].0].name;
        if params == "void" {
            format!("{g} *gs_tc")
        } else {
            format!("{params}, {g} *gs_tc")
        }
    }

    /// The prototype of member `sp`'s body.
    pub fn hop_proto(&mut self, sp: FnSpecId, attrs: &str, ret: &str, params: &str) {
        let (cname, ps) = (&self.sinfo[&sp].cname, self.hop_params(sp, params));
        let _ = writeln!(
            self.protos,
            "static GS_UNUSED {attrs}{ret} {cname}_tc({ps});"
        );
    }

    /// Member `sp`'s wrapper, `cname`, running its body `cname_tc`.
    pub fn hop_wrapper(&self, sp: FnSpecId, attrs: &str) -> String {
        let (k, i) = self.tc.member[&sp];
        let g = &self.tc.groups[k];
        let (n, ret, cname) = (&g.name, &g.ret, &self.sinfo[&sp].cname);
        let ps = &g.members[i - 1].1;
        let decls: Vec<&str> = ps.iter().map(|(_, d)| d.as_str()).collect();
        let mut args: Vec<&str> = ps.iter().map(|(a, _)| a.as_str()).collect();
        args.push("&gs_tc");
        let (decls, args) = (decls.join(", "), args.join(", "));
        let decls = if decls.is_empty() {
            "void".into()
        } else {
            decls
        };
        let rargs: String = g.dsts.iter().map(|(a, _)| format!(", {a}")).collect();
        let run = if ret == "void" {
            format!("    {cname}_tc({args});\n    if (gs_tc.which) {n}_run(&gs_tc{rargs});\n")
        } else {
            format!(
                "    {ret} gs_r = {cname}_tc({args});\n    return gs_tc.which ? {n}_run(&gs_tc{rargs}) : gs_r;\n"
            )
        };
        format!(
            "static {attrs}{ret} {cname}({decls}) {{\n    {n} gs_tc;\n    gs_tc.which = 0;\n{run}}}\n\n"
        )
    }

    /// Each group's loop, running the members its hops enter.
    pub fn emit_hop_runs(&mut self) {
        for g in &self.tc.groups {
            let (n, ret) = (&g.name, &g.ret);
            let void = ret == "void";
            let mut cases = String::new();
            let targets: Vec<_> = (g.members.iter().enumerate())
                .filter(|(_, (sp, _))| g.targets.contains(sp))
                .collect();
            for (j, &(i, (sp, ps))) in targets.iter().enumerate() {
                let label = if j + 1 == targets.len() {
                    "default:".to_string()
                } else {
                    format!("case {}:", i + 1)
                };
                let mut args: Vec<String> = ps
                    .iter()
                    .map(|(a, _)| match is_dst(a) {
                        true => a.clone(),
                        false => format!("gs_tc->u.m{}.{a}", i + 1),
                    })
                    .collect();
                args.push("gs_tc".into());
                let call = format!("{}_tc({})", self.sinfo[sp].cname, args.join(", "));
                let set = if void {
                    String::new()
                } else {
                    "gs_r = ".into()
                };
                let _ = writeln!(
                    cases,
                    "        {label} gs_tc->which = 0; {set}{call}; break;"
                );
            }
            let (decl, back) = if void {
                (String::new(), String::new())
            } else {
                (
                    format!("    {ret} gs_r;\n"),
                    "    return gs_r;\n".to_string(),
                )
            };
            let ps = run_params(g);
            let _ = write!(
                self.code,
                "static {ret} {n}_run({ps}) {{\n{decl}    do {{\n        switch (gs_tc->which) {{\n{cases}        }}\n    }} while (gs_tc->which);\n{back}}}\n\n"
            );
        }
    }

    /// A hop to member `sp` with C arguments `args` (its parameters and
    /// free variables): stores them for the group's loop. The fixed results
    /// are dummies, which the frame passes on and the callee replaces.
    pub fn emit_hop(
        &mut self,
        sp: FnSpecId,
        mut args: Vec<String>,
        ln: crate::diag::Line,
    ) -> Vec<(usize, String)> {
        let ki = self.sinfo[&sp].clone();
        if ki.needssp {
            // (The frame's regions are gone by then: the callee starts at its base.)
            let next = std::mem::replace(&mut self.stknext, 0);
            self.note_stack_call(Some(sp), ln);
            self.stknext = next;
            args.push(self.spexpr.clone());
        }
        if ki.located {
            args.push(self.caller_loc(ln));
        }
        let i = self.tc.member[&sp].1;
        let names: Vec<String> = self.tc.groups[self.tc.member[&sp].0].members[i - 1]
            .1
            .iter()
            .filter(|(a, _)| !is_dst(a))
            .map(|(a, _)| a.clone())
            .collect();
        assert_eq!(names.len(), args.len(), "hop arguments");
        for (a, v) in names.iter().zip(&args) {
            self.l(format!("gs_tc->u.m{i}.{a} = {v};"));
        }
        self.l(format!("gs_tc->which = {i};"));
        let mut out = Vec::new();
        for (r, rt) in self.ast.fnspecs[sp].rets.clone().into_iter().enumerate() {
            if self.is_resz(rt) || self.is_bytes_t(rt) {
                continue;
            }
            let (d, ct) = (self.t(), self.ct(rt, true));
            self.l(format!("{ct} {d} = {{0}};"));
            out.push((r, d));
        }
        out
    }
}

/// The parameters of group `g`'s loop: its state and the results' pointers.
fn run_params(g: &TcGroup) -> String {
    let n = &g.name;
    let rest: String = g.dsts.iter().map(|(_, d)| format!(", {d}")).collect();
    format!("{n} *gs_tc{rest}")
}
