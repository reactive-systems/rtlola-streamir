use std::collections::HashMap;

use itertools::Itertools;

use crate::ir::memory::StreamMemory;

use super::{
    expressions::{Constant, ExprKind, Function, Operator},
    Expr, Guard, IfStmt, Stmt, StreamIr, StreamReference, Type,
};

impl StreamIr {
    fn display<'a, G>(&'a self, g: &'a G) -> StreamIrPrinter<'a, G> {
        StreamIrPrinter::new(g, self)
    }
}

#[derive(Debug, Clone, Copy)]
struct StreamIrPrinter<'a, G> {
    g: &'a G,
    ir: &'a StreamIr,
    whitespace_counter: usize,
}

impl<'a, G> StreamIrPrinter<'a, G> {
    pub(crate) fn new(g: &'a G, ir: &'a StreamIr) -> Self {
        Self {
            g,
            ir,
            whitespace_counter: 0,
        }
    }

    fn display<GP>(&self, g: &'a GP) -> StreamIrPrinter<'a, GP> {
        StreamIrPrinter {
            g: g,
            ir: self.ir,
            whitespace_counter: self.whitespace_counter,
        }
    }

    fn indent<GP>(&self, g: &'a GP) -> StreamIrPrinter<'a, GP> {
        StreamIrPrinter {
            g: g,
            ir: self.ir,
            whitespace_counter: self.whitespace_counter + 1,
        }
    }

    fn whitespace(&self) -> String {
        (0..self.whitespace_counter * 4)
            .into_iter()
            .map(|_| " ")
            .collect::<String>()
    }
}

impl<'a, G: std::fmt::Display> std::fmt::Display for StreamIrPrinter<'a, G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.g.fmt(f)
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
            Stmt::Shift(sr) => write!(f, "{ws}shift {}", self.ir.name(*sr)),
            Stmt::Input(sr) => write!(f, "{ws}input {}", self.ir.name(*sr)),
            Stmt::Spawn { sr, with } => {
                write!(f, "{ws}spawn {}", self.ir.name(*sr))?;
                if let Some(with) = with {
                    write!(f, " with {}", self.display(with))?;
                }
                Ok(())
            }
            Stmt::Eval { sr, with } => write!(
                f,
                "{ws}eval {} with {}",
                self.ir.name(*sr),
                self.display(with)
            ),
            Stmt::Close(sr) => write!(f, "{ws}close {}", self.ir.name(*sr),),
            Stmt::If(if_stmt) => write!(f, "{}", self.display(if_stmt)),
            Stmt::Iterate { sr, stmt } => {
                writeln!(
                    f,
                    "{ws}({}) <- iterate {}",
                    self.ir
                        .stream_memory(*sr)
                        .parameters()
                        .expect("iterate only possible to parameterized stream")
                        .iter()
                        .map(|p| &p.name)
                        .join(","),
                    self.ir.name(*sr)
                )?;
                self.indent(stmt.as_ref()).fmt(f)
            }
            Stmt::Assign {
                parameter_expr,
                sr,
                stmt,
            } => {
                writeln!(
                    f,
                    "{ws}({}) <- assign {}",
                    self.ir
                        .stream_memory(*sr)
                        .parameters()
                        .expect("iterate only possible to parameterized stream")
                        .iter()
                        .map(|p| &p.name)
                        .join(","),
                    self.display(parameter_expr)
                )?;
                self.indent(stmt.as_ref()).fmt(f)
            }
        }
    }
}

impl<'a> std::fmt::Display for StreamIrPrinter<'a, IfStmt> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ws = self.whitespace();
        writeln!(f, "{ws}if {} then", self.display(self.g.guard()))?;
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

impl<'a, G> StreamIrPrinter<'a, G> {
    fn print_optional_parameters(&self, parameters: &[Expr]) -> String {
        if parameters.is_empty() {
            return "".into();
        } else {
            let ps = parameters
                .iter()
                .map(|p| self.display(p).to_string())
                .join(", ");
            format!("({ps})")
        }
    }
}

impl<'a> std::fmt::Display for StreamIrPrinter<'a, ExprKind> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.g {
            ExprKind::Constant(constant) => write!(f, "{constant}"),
            ExprKind::BinaryOperation(operator, expr, expr1) => {
                write!(
                    f,
                    "({} {operator} {})",
                    self.display(&**expr),
                    self.display(&**expr1)
                )
            }
            ExprKind::UnaryOperation(operator, expr) => {
                write!(f, "({operator} {})", self.display(&**expr))
            }
            ExprKind::Ite(expr, expr1, expr2) => write!(
                f,
                "if {} then {} else {}",
                self.display(&**expr),
                self.display(&**expr1),
                self.display(&**expr2)
            ),
            ExprKind::SyncStreamAccess { target, parameters } => write!(
                f,
                "{}{}",
                self.ir.name(*target),
                self.print_optional_parameters(parameters)
            ),
            ExprKind::OffsetStreamAccess {
                target,
                offset,
                default,
                parameters,
            } => write!(
                f,
                "{}{}.offset(by: {}, or: {})",
                self.ir.name(*target),
                self.print_optional_parameters(parameters),
                offset,
                self.display(&**default)
            ),
            ExprKind::HoldStreamAccess {
                target,
                default,
                parameters,
            } => write!(
                f,
                "{}{}.hold(or: {})",
                self.ir.name(*target),
                self.print_optional_parameters(parameters),
                self.display(&**default)
            ),
            ExprKind::IsFresh { target, parameters } => {
                write!(
                    f,
                    "{}{}.is_fresh()",
                    self.ir.name(*target),
                    self.print_optional_parameters(parameters)
                )
            }
            ExprKind::GetAccess {
                target,
                default,
                parameters,
            } => write!(
                f,
                "{}{}.get().defaults(to: {})",
                self.ir.name(*target),
                self.print_optional_parameters(parameters),
                self.display(&**default)
            ),
            ExprKind::WindowAccess {
                target,
                window,
                parameters,
                default: None,
            } => write!(
                f,
                "{}{}.aggregate(wref: {:?})",
                self.ir.name(*target),
                self.print_optional_parameters(parameters),
                window
            ),
            ExprKind::WindowAccess {
                target,
                window,
                parameters,
                default: Some(default),
            } => write!(
                f,
                "{}{}.aggregate(wref: {:?}).defaults(to: {})",
                self.ir.name(*target),
                self.print_optional_parameters(parameters),
                window,
                self.display(&**default)
            ),
            ExprKind::Cast(to, expr) => {
                write!(f, "cast<{},{}>({})", expr.ty, to, self.display(&**expr))
            }
            ExprKind::ParameterAccess(stream_reference, i) => {
                let parameters = self
                    .ir
                    .stream_memory(*stream_reference)
                    .parameters()
                    .expect("parameter access only possible to parameterized stream");
                write!(f, "{}", parameters[*i].name)
            }
            ExprKind::FunctionCall(function, exprs) => write!(
                f,
                "{}({})",
                function,
                exprs.iter().map(|exp| self.display(exp)).join(", ")
            ),
            ExprKind::Tuple(exprs) => write!(
                f,
                "({})",
                exprs.iter().map(|exp| self.display(exp)).join(", ")
            ),
            ExprKind::TupleAccess(expr, i) => write!(f, "{}.{}", self.display(&**expr), i),
            ExprKind::LambdaParameterAccess(window_reference, _) => todo!(),
        }
    }
}

impl<'a> std::fmt::Display for StreamIrPrinter<'a, Guard> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.g {
            Guard::Stream(sr) => write!(f, "@{}", self.ir.name(*sr)),
            Guard::Alive(sr) => write!(f, "Alive({})", self.ir.name(*sr)),
            Guard::Dynamic(expr) => write!(f, "( {} )", self.display(expr)),
            Guard::GlobalFreq(dur) => write!(f, "@Global({}s)", dur.as_secs_f64()),
            Guard::LocalFreq { dur, sr } => {
                write!(f, "@Local({}s, {})", dur.as_secs_f64(), self.ir.name(*sr))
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

impl std::fmt::Display for Constant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Constant::Str(s) => write!(f, "\"{s}\""),
            Constant::Bool(b) => write!(f, "{b}"),
            Constant::UInt(i, _) => write!(f, "{i}"),
            Constant::Int(i, _) => write!(f, "{i}"),
            Constant::Float32(n) | Constant::Float64(n) => write!(f, "{n}"),
            Constant::Tuple(constants) => {
                let inner = constants.iter().map(|c| c.to_string()).join(", ");
                write!(f, "({inner})")
            }
        }
    }
}

impl std::fmt::Display for Operator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Operator::Not => write!(f, "!"),
            Operator::Neg => write!(f, "-"),
            Operator::Add => write!(f, "+"),
            Operator::Sub => write!(f, "-"),
            Operator::Mul => write!(f, "*"),
            Operator::Div => write!(f, "/"),
            Operator::Rem => write!(f, "%"),
            Operator::Pow => write!(f, "**"),
            Operator::And => write!(f, "&&"),
            Operator::Or => write!(f, "||"),
            Operator::BitXor => write!(f, "^"),
            Operator::BitAnd => write!(f, "&"),
            Operator::BitOr => write!(f, "|"),
            Operator::BitNot => write!(f, "~"),
            Operator::Shl => write!(f, "<<"),
            Operator::Shr => write!(f, ">>"),
            Operator::Eq => write!(f, "=="),
            Operator::Lt => write!(f, "<"),
            Operator::Le => write!(f, "<="),
            Operator::Ne => write!(f, "!="),
            Operator::Ge => write!(f, ">="),
            Operator::Gt => write!(f, ">"),
        }
    }
}

impl std::fmt::Display for Function {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Function::Sqrt => write!(f, "sqrt"),
            Function::Abs => write!(f, "abs"),
            Function::Sin => write!(f, "sin"),
            Function::Arcsin => write!(f, "asin"),
            Function::Cos => write!(f, "cos"),
            Function::Arccos => write!(f, "acos"),
            Function::Tan => write!(f, "tan"),
            Function::Arctan => write!(f, "atan"),
            Function::Min => write!(f, "min"),
            Function::Max => write!(f, "max"),
        }
    }
}

#[cfg(test)]
mod tests {
    use rtlola_frontend::{parse, ParserConfig};

    use crate::ir::StreamIr;

    #[test]
    fn test() {
        let spec = "input a : UInt64
        output b(p)
            spawn with a eval when p == a with b(p).last(or: 0) + 1";
        let mir = parse(&ParserConfig::for_string(spec.into())).unwrap();
        let streamir: StreamIr = mir.try_into().unwrap();
        println!("{}", streamir.display(&streamir.stmt));
    }
}
