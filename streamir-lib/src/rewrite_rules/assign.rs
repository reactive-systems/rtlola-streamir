use crate::ir::{
    expressions::{Expr, ExprKind, Operator},
    Guard, IfStmt, Stmt,
};

use super::{ChangeSet, RewriteError, RewriteRule};

struct IterateAssign {}

impl RewriteRule for IterateAssign {
    fn rewrite_stmt(&self, stmt: Stmt) -> Result<(Stmt, ChangeSet), RewriteError> {
        match stmt {
            Stmt::Iterate { sr, stmt } => match *stmt {
                Stmt::If(IfStmt { guard, cons, alt }) if matches!(*alt, Stmt::Skip) => {
                    match guard.split_unique_parameter(todo!()) {
                        Ok((assignment, remaining)) => Ok((
                            Stmt::Assign {
                                parameter_expr: assignment,
                                sr,
                                stmt: Box::new(Stmt::If(IfStmt {
                                    guard: remaining,
                                    cons,
                                    alt,
                                })),
                            },
                            ChangeSet::local_change(),
                        )),
                        Err(guard) => Ok((
                            Stmt::Iterate {
                                sr,
                                stmt: Box::new(Stmt::If(IfStmt { guard, cons, alt })),
                            },
                            ChangeSet::default(),
                        )),
                    }
                }
                other => Ok((
                    Stmt::Iterate {
                        sr,
                        stmt: Box::new(other),
                    },
                    ChangeSet::default(),
                )),
            },
            stmt => Ok((stmt, ChangeSet::default())),
        }
    }
}

impl Guard {
    fn split_unique_parameter(self, num_parameters: usize) -> Result<(Vec<Expr>, Guard), Guard> {
        match self.clone().split_unique_parameter_prime() {
            Ok((assignment, remaining)) => {
                let parameter_exprs = assignment
                    .into_iter()
                    .fold(Ok(vec![None; num_parameters]), |exprs, (idx, expr)| {
                        let mut exprs = exprs?;
                        if exprs[idx].is_none() {
                            exprs[idx] = Some(expr);
                            Ok(exprs)
                        } else {
                            Err(())
                        }
                    })
                    .and_then(|exprs| {
                        exprs
                            .into_iter()
                            .map(|i| i.ok_or(()))
                            .collect::<Result<Vec<_>, ()>>()
                    });
                match parameter_exprs {
                    Ok(exprs) => Ok((exprs, remaining)),
                    Err(()) => Err(self),
                }
            }
            Err(e) => Err(e),
        }
    }
    fn split_unique_parameter_prime(self) -> Result<(Vec<(usize, Expr)>, Guard), Guard> {
        match self {
            Guard::Constant(_)
            | Guard::Stream(_)
            | Guard::Alive(_)
            | Guard::GlobalFreq(_)
            | Guard::LocalFreq(_) => Err(self),
            Guard::Dynamic(Expr {
                kind: ExprKind::BinaryOperation(Operator::Eq, lhs, rhs),
                ty,
            }) => match (*lhs, *rhs) {
                (
                    Expr {
                        kind: ExprKind::ParameterAccess(_, idx),
                        ..
                    },
                    other,
                )
                | (
                    other,
                    Expr {
                        kind: ExprKind::ParameterAccess(_, idx),
                        ..
                    },
                ) => Ok((vec![(idx, other)], Guard::Constant(true))),
                (lhs, rhs) => Err(Guard::Dynamic(Expr {
                    kind: ExprKind::BinaryOperation(Operator::Eq, Box::new(lhs), Box::new(rhs)),
                    ty,
                })),
            },
            Guard::Dynamic(_) => Err(self),
            Guard::And { lhs, rhs } => {
                let lhs = lhs.split_unique_parameter_prime();
                let rhs = rhs.split_unique_parameter_prime();
                match (lhs, rhs) {
                    (Ok((mut l_assignment, lhs)), Ok((r_assignment, rhs))) => {
                        l_assignment.extend(r_assignment);
                        Ok((
                            l_assignment,
                            Guard::And {
                                lhs: Box::new(lhs),
                                rhs: Box::new(rhs),
                            },
                        ))
                    }
                    (Ok((assignment, remaining)), Err(other))
                    | (Err(other), Ok((assignment, remaining))) => Ok((
                        assignment,
                        Guard::And {
                            lhs: Box::new(remaining),
                            rhs: Box::new(other),
                        },
                    )),
                    (Err(lhs), Err(rhs)) => Err(Guard::And {
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    }),
                }
            }
            Guard::Or { lhs, rhs } => Err(Guard::Or { lhs, rhs }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::ir::{
        expressions::{Constant, Expr, ExprKind, Operator},
        Guard, OutputReference, StreamReference, Type,
    };

    #[test]
    fn test_split_unique_parameter() {
        let guard = Guard::And {
            lhs: Box::new(Guard::GlobalFreq(Duration::new(1, 0))),
            rhs: Box::new(Guard::Dynamic(Expr {
                kind: ExprKind::BinaryOperation(
                    Operator::Eq,
                    Box::new(Expr {
                        kind: ExprKind::ParameterAccess(
                            StreamReference::Out(OutputReference::Unparameterized(0)),
                            3,
                        ),
                        ty: Type::UInt(64),
                    }),
                    Box::new(Expr {
                        kind: ExprKind::Constant(Constant::UInt(5, 64)),
                        ty: Type::UInt(64),
                    }),
                ),
                ty: Type::Bool,
            })),
        };

        let Ok((assignment, remaining)) = guard.split_unique_parameter_prime() else {
            panic!()
        };

        let Guard::And { lhs, rhs } = remaining else {
            panic!()
        };
        assert!(matches!(*lhs, Guard::Constant(true)));
        assert!(matches!(*rhs, Guard::GlobalFreq(_)));

        assert_eq!(assignment.len(), 1);
        assert!(matches!(
            assignment[0],
            (
                3,
                Expr {
                    kind: ExprKind::Constant(_),
                    ..
                }
            )
        ));
    }
}
