use std::hash::Hash;

use itertools::Itertools;

use crate::ir::{expressions::Expr, Guard, Stmt, StreamReference};

mod code;
mod guards;

trait CodeFormatter: Sized {
    type RequirementKey: Hash + Ord + Eq;

    fn format_skip(&self) -> String {
        "".into()
    }

    fn format_seq(&self, inner: &[Stmt]) -> String {
        inner.iter().map(|stmt| self.format(stmt)).join("\n")
    }

    fn format_parallel(&self, inner: &[Stmt]) -> String;

    fn format_shift(&self, sr: StreamReference) -> String;

    fn format_input(&self, sr: StreamReference) -> String;

    fn format_spawn(&self, sr: StreamReference, with: Option<&Expr>) -> String;

    fn format_eval(&self, sr: StreamReference, with: &Expr) -> String;

    fn format_close(&self, sr: StreamReference) -> String;

    fn format_if(
        &self,
        condition: &Guard,
        consequence: &Stmt,
        alternative: Option<&Stmt>,
    ) -> String;

    fn format_iterate(&self, sr: StreamReference, inner: &Stmt) -> String;

    fn format_assign(&self, sr: StreamReference, parameter_expr: &Expr, inner: &Stmt) -> String;

    fn format(&self, o: &impl AsCode<Self>) -> String {
        o.as_code(self)
    }
}

trait AsCode<F: CodeFormatter + Sized>
where
    Self: Sized,
{
    fn as_code(&self, formatter: &F) -> String;
}

impl<F: CodeFormatter> AsCode<F> for Stmt {
    fn as_code(&self, formatter: &F) -> String {
        match self {
            Stmt::Skip => formatter.format_skip(),
            Stmt::Seq(stmts) => formatter.format_seq(stmts),
            Stmt::Parallel(stmts) => formatter.format_parallel(stmts),
            Stmt::Shift(sr) => formatter.format_shift(*sr),
            Stmt::Input(sr) => formatter.format_input(*sr),
            Stmt::Spawn { sr, with } => formatter.format_spawn(*sr, with.as_ref()),
            Stmt::Eval { sr, with } => formatter.format_eval(*sr, with),
            Stmt::Close(sr) => formatter.format_close(*sr),
            Stmt::If(if_stmt) => {
                formatter.format_if(if_stmt.guard(), if_stmt.cons(), if_stmt.alt())
            }
            Stmt::Iterate { sr, stmt } => formatter.format_iterate(*sr, stmt),
            Stmt::Assign {
                parameter_expr,
                sr,
                stmt,
            } => formatter.format_assign(*sr, parameter_expr, stmt),
        }
    }
}
