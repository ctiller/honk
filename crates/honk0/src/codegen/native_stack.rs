//! The native call stack (language §9.3, §10.4, §11.3): the Check::stack a
//! call into a recursive cycle performs, and the stack a program with
//! `stack(n)` runs on.

use crate::ast::*;
use crate::token::TType;

use super::state::*;

/// A program's `stack(n)` budget when it is a constant expression of
/// integers.
fn budget_value(ast: &Ast, n: NodeId) -> Option<i64> {
    budget_value_depth(ast, n, 0)
}

fn budget_value_depth(ast: &Ast, n: NodeId, depth: usize) -> Option<i64> {
    if depth > 32 {
        return None;
    }
    if let Some(s) = ast.nodes[n].const_size
        && s >= 0
    {
        return Some(s);
    }
    match &ast.nodes[n].kind {
        NodeKind::IntLit { val, .. } => Some(*val),
        NodeKind::Ident { name, ns } => {
            if let Some(d) = ast.nodes[n].vdef {
                let vd = &ast.vardefs[d];
                if !vd.is_var && vd.const_int {
                    return Some(vd.const_val);
                }
            }
            let g = ast.lookup_global(name, ns)?;
            if let NodeKind::VarDecl { is_var, inits, .. } = &ast.nodes[g].kind
                && !*is_var
                && inits.len() == 1
            {
                if let Some(&dd) = ast.nodes[g].defs.first()
                    && ast.vardefs[dd].const_int
                {
                    return Some(ast.vardefs[dd].const_val);
                }
                return budget_value_depth(ast, inits[0], depth + 1);
            }
            None
        }
        NodeKind::Unary { op, expr } => {
            let a = budget_value_depth(ast, *expr, depth + 1)?;
            match op {
                TType::Minus => a.checked_neg(),
                TType::Plus => Some(a),
                TType::BitNot => Some(!a),
                _ => None,
            }
        }
        NodeKind::Binary { op, lhs, rhs } => {
            let (a, b) = (
                budget_value_depth(ast, *lhs, depth + 1)?,
                budget_value_depth(ast, *rhs, depth + 1)?,
            );
            match op {
                TType::Plus => a.checked_add(b),
                TType::Minus => a.checked_sub(b),
                TType::Mul => a.checked_mul(b),
                TType::Div => a.checked_div(b),
                TType::Shl => u32::try_from(b).ok().and_then(|s| a.checked_shl(s)),
                TType::BitOr => Some(a | b),
                TType::BitAnd => Some(a & b),
                _ => None,
            }
        }
        _ => None,
    }
}

impl CodeGen<'_> {
    /// Whether a call from the function being emitted to `callee` re-enters
    /// the recursive cycle both belong to.
    pub fn enters_own_cycle(&self, callee: FnSpecId) -> bool {
        let Some(cur) = self.curspec else {
            return false;
        };
        let head = |mut s: FnSpecId| {
            while let Some(link) = self.ast.fnspecs[s].cycle_link {
                s = link;
            }
            s
        };
        self.ast.fnspecs[cur].in_cycle
            && self.ast.fnspecs[callee].in_cycle
            && head(callee) == head(cur)
    }

    /// Check::stack before a call that re-enters its own cycle (§9.3).
    pub fn cycle_stack_check(&mut self, callee: FnSpecId) {
        if self.enters_own_cycle(callee) {
            self.l("gs_stack_check();");
        }
    }

    /// The end of gs_program_init: the globals' initializers run on a stack
    /// of their own budget, never the program's (language §11.1).
    pub fn program_init_tail() -> String {
        let budget = crate::global_eval::init_stack();
        format!(
            "    gs_register_syms(GS_FN_SYMS_PTR, GS_FN_SYMS_CNT);\n    gs_on_stack({budget}, gs_init_globals, NULL);\n    gs_program_initialized = 1;\n}}\n\n"
        )
    }

    /// The native-stack budget of the program `sp` is (`stack(n)`, or the
    /// target's 8 MiB default on programs other than `main`, language §11.3).
    pub fn program_budget(&self, sp: FnSpecId) -> Option<i64> {
        let sf = self.ast.fnspecs[sp].sf;
        match *self.ast.surface.programs.get(&sf)? {
            Some(node) => budget_value(self.ast, node),
            None if !(self.ast.functions[sf].name == "main"
                && self.ast.functions[sf].ns.is_empty()) =>
            {
                Some(8 * 1024 * 1024)
            }
            None => None,
        }
    }

    /// The C function `name`, a program with a budget, as a wrapper running
    /// `name_stk` (its body, `ret name_stk(params)`) on a stack of its own.
    pub fn budget_wrapper(&self, name: &str, ret: &str, params: &str, budget: i64) -> String {
        let args: Vec<(String, String)> = if params == "void" {
            Vec::new()
        } else {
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
        };
        let mut fields: String = args
            .iter()
            .map(|(_, decl)| format!("    {decl};\n"))
            .collect();
        let void = ret == "void";
        if !void {
            fields.push_str(&format!("    {ret} gs_ret;\n"));
        } else if args.is_empty() {
            fields.push_str("    char gs_none;\n");
        }
        let names: Vec<String> = args.iter().map(|(n, _)| format!("f->{n}")).collect();
        let call = format!("{name}_stk({})", names.join(", "));
        let run = if void {
            format!("{call};")
        } else {
            format!("f->gs_ret = {call};")
        };
        let sets: String = args
            .iter()
            .map(|(n, _)| format!("    gs_f.{n} = {n};\n"))
            .collect();
        let back = if void {
            ""
        } else {
            "    return gs_f.gs_ret;\n"
        };
        format!(
            "typedef struct {{\n{fields}}} {name}_frame;\n\nstatic void {name}_thunk(void *gs_v) {{\n    {name}_frame *f = ({name}_frame *)gs_v;\n    (void)f;\n    {run}\n}}\n\nstatic {ret} {name}({params}) {{\n    {name}_frame gs_f;\n    memset(&gs_f, 0, sizeof gs_f);\n{sets}    gs_on_stack({budget}, {name}_thunk, &gs_f);\n{back}}}\n\n"
        )
    }
}
