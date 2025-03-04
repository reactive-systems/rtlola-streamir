use std::collections::HashMap;

use itertools::Itertools;

use super::{expressions::ExprKind, Expr, Guard, IfStmt, Stmt, StreamReference, Type};

#[derive(Debug, Clone, Copy)]
struct StreamIrPrinter<'a, G> {
    g: &'a G,
    sr2name: &'a HashMap<StreamReference, String>,
    whitespace_counter: usize,
}

impl<'a, G> StreamIrPrinter<'a, G> {
    pub(crate) fn new(g: &'a G, sr2name: &'a HashMap<StreamReference, String>) -> Self {
        Self {
            g,
            sr2name,
            whitespace_counter: 0,
        }
    }

    fn display<GP>(&self, g: &'a GP) -> StreamIrPrinter<'a, GP> {
        StreamIrPrinter {
            g: g,
            sr2name: self.sr2name,
            whitespace_counter: self.whitespace_counter,
        }
    }

    fn indent<GP>(&self, g: &'a GP) -> StreamIrPrinter<'a, GP> {
        StreamIrPrinter {
            g: g,
            sr2name: self.sr2name,
            whitespace_counter: self.whitespace_counter + 1,
        }
    }

    fn whitespace(&self) -> String {
        (0..self.whitespace_counter)
            .into_iter()
            .map(|_| " ")
            .collect::<String>()
    }
}

impl<'a> std::fmt::Display for StreamIrPrinter<'a, Stmt> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ws = self.whitespace();

        match self.g {
            Stmt::Skip => write!(f, "{ws}skip"),
            Stmt::Seq(stmts) => stmts
                .iter()
                .map(|stmt| writeln!(f, "{};", self.display(stmt)))
                .collect(),
            Stmt::Parallel(stmts) => write!(
                f,
                "{}",
                stmts
                    .iter()
                    .map(|stmt| format!("{}", self.display(stmt)))
                    .join(" ||\n")
            ),
            Stmt::Shift(sr) => write!(f, "{ws}shift {}", self.sr2name[sr]),
            Stmt::Input(sr) => write!(f, "{ws}input {}", self.sr2name[sr]),
            Stmt::Spawn { sr, with } => {
                write!(f, "{ws}spawn {}", self.sr2name[sr])?;
                if let Some(with) = with {
                    write!(f, " with {}", self.display(with))?;
                }
                Ok(())
            }
            Stmt::Eval { sr, with } => write!(
                f,
                "{ws}eval {} with {}",
                self.sr2name[sr],
                self.display(with)
            ),
            Stmt::Close(sr) => write!(f, "{ws}close {}", self.sr2name[sr],),
            Stmt::If(if_stmt) => write!(f, "{}", self.display(if_stmt)),
            Stmt::Iterate { sr, stmt } => {
                writeln!(f, "{ws}iterate {}", self.sr2name[sr])?;
                self.indent(stmt.as_ref()).fmt(f)
            }
            Stmt::Assign {
                parameter_expr,
                stmt,
            } => {
                writeln!(f, "{ws}assign {}", self.display(parameter_expr))?;
                self.indent(stmt.as_ref()).fmt(f)
            }
        }
    }
}

impl<'a> std::fmt::Display for StreamIrPrinter<'a, IfStmt> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ws = self.whitespace();
        writeln!(f, "{ws}it {} then", self.display(self.g.guard()))?;
        writeln!(f, "{}", self.indent(self.g.cons()))?;
        if let Some(alt) = self.g.alt() {
            writeln!(f, "{ws}else")?;
            self.indent(alt).fmt(f)?;
        }
        Ok(())
    }
}

impl<'a> std::fmt::Display for StreamIrPrinter<'a, Expr> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.display(&self.g.kind).fmt(f)
    }
}

impl<'a> std::fmt::Display for StreamIrPrinter<'a, ExprKind> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.g {
            _ => todo!(),
        }
    }
}

impl<'a> std::fmt::Display for StreamIrPrinter<'a, Guard> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.g {
            Guard::Stream(sr) => write!(f, "@{}", self.sr2name[sr]),
            Guard::Alive(sr) => write!(f, "Alive({})", self.sr2name[sr]),
            Guard::Dynamic(expr) => write!(f, "( {} )", self.display(expr)),
            Guard::GlobalFreq(dur) => write!(f, "@Global({}s)", dur.as_secs_f64()),
            Guard::LocalFreq { dur, sr } => {
                write!(f, "@Local({}s, {})", dur.as_secs_f64(), self.sr2name[sr])
            }
            Guard::And { lhs, rhs } => {
                write!(
                    f,
                    "( {} ∧ {} )",
                    self.display(lhs.as_ref()),
                    self.display(rhs.as_ref())
                )
            }
            Guard::Or { lhs, rhs } => {
                write!(
                    f,
                    "( {} ∨ {} )",
                    self.display(lhs.as_ref()),
                    self.display(rhs.as_ref())
                )
            }
            Guard::Constant => write!(f, "true"),
        }
    }
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Type::Int(i) => write!(f, "Int{i}"),
            Type::UInt(i) => write!(f, "UInt{i}"),
            Type::Bool => write!(f, "Bool"),
            Type::String => write!(f, "String"),
            Type::Float32 => write!(f, "Float32"),
            Type::Float64 => write!(f, "Float64"),
            Type::Option(inner) => write!(f, "{inner}?"),
            Type::Tuple(items) => write!(f, "({})", items.iter().map(|i| i.to_string()).join(", ")),
        }
    }
}
