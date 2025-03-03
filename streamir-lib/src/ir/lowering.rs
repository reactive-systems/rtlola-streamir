use std::iter;

use itertools::Itertools;

use super::{Expr, ExprKind, Guard, IfStmt, Stmt, StreamIr, StreamReference, Type};

impl TryFrom<rtlola_frontend::RtLolaMir> for StreamIr {
    type Error = LoweringError;

    fn try_from(value: rtlola_frontend::RtLolaMir) -> Result<Self, Self::Error> {
        let sr2name = value
            .all_streams()
            .map(|sr| (sr.into(), value.stream(sr).name().to_string()))
            .collect();
        let rtlola_frontend::RtLolaMir {
            inputs,
            outputs,
            time_driven: _,
            event_driven: _,
            discrete_windows,
            sliding_windows,
            instance_aggregations,
            triggers,
            global_tags: _,
        } = value;

        let layer_0 = Stmt::parallel(inputs.into_iter().map(|input| StreamIr::lower_input(input)));
        let mut outputs = outputs
            .into_iter()
            .map(|o| {
                let rtlola_frontend::mir::OutputStream {
                    name: _,
                    kind: _,
                    ty,
                    spawn,
                    eval,
                    close,
                    accesses: _,
                    accessed_by: _,
                    aggregated_by: _,
                    memory_bound,
                    layer,
                    reference,
                    params,
                    tags: _,
                } = o;
                let sr = reference.into();
                let spawn = StreamIr::lower_spawn(sr, spawn)?;
                let (shift, eval) = StreamIr::lower_eval(sr, eval)?;
                let close = StreamIr::lower_close(sr, close);
                Ok([
                    (layer.spawn_layer().into(), spawn),
                    (layer.shift_layer().into(), shift),
                    (layer.evaluation_layer().into(), eval),
                    (MyLayer::Close, close),
                ])
            })
            .flatten_ok()
            .collect::<Result<Vec<_>, _>>()?;
        outputs.sort_by_key(|(layer, _stmt)| *layer);
        let layers = Stmt::seq(
            iter::once(layer_0).chain(
                outputs
                    .into_iter()
                    .chunk_by(|(layer, _stmt)| *layer)
                    .into_iter()
                    .map(|(_layer, stmts)| {
                        Stmt::parallel(stmts.into_iter().map(|(_layer, stmt)| stmt))
                    }),
            ),
        );

        Ok(StreamIr {
            stmt: layers,
            sr2name,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MyLayer {
    Layer(rtlola_frontend::mir::Layer),
    Close,
}

impl From<rtlola_frontend::mir::Layer> for MyLayer {
    fn from(value: rtlola_frontend::mir::Layer) -> Self {
        MyLayer::Layer(value)
    }
}

impl StreamIr {
    fn lower_input(input: rtlola_frontend::mir::InputStream) -> Stmt {
        let sr = input.reference.into();
        Stmt::seq([Stmt::Shift(sr), Stmt::Input(sr)]).filter(super::Guard::Stream(sr))
    }

    fn lower_spawn(
        sr: StreamReference,
        spawn: rtlola_frontend::mir::Spawn,
    ) -> Result<Stmt, LoweringError> {
        let rtlola_frontend::mir::Spawn {
            expression,
            pacing,
            condition,
        } = spawn;
        let pacing: Guard = pacing.into();
        let guard: Guard = if let Some(condition) = condition {
            pacing.and(condition.into())
        } else {
            pacing
        };
        Ok(Stmt::Spawn {
            sr,
            with: expression.map(Expr::try_from).transpose()?,
        }
        .filter(guard))
    }

    fn lower_eval(
        sr: StreamReference,
        eval: rtlola_frontend::mir::Eval,
    ) -> Result<(Stmt, Stmt), LoweringError> {
        let rtlola_frontend::mir::Eval {
            clauses,
            eval_pacing: _,
        } = eval;
        let shift = |_expr: rtlola_frontend::mir::Expression| Ok(Stmt::Shift(sr));
        let eval = |expr: rtlola_frontend::mir::Expression| {
            Ok::<Stmt, LoweringError>(Stmt::Eval {
                sr,
                with: expr.try_into()?,
            })
        };
        let construct =
            |f: Box<dyn Fn(rtlola_frontend::mir::Expression) -> Result<Stmt, LoweringError>>| {
                let mut clauses = clauses.clone();
                let last = clauses
                    .pop()
                    .map(
                        |rtlola_frontend::mir::EvalClause {
                             condition,
                             expression,
                             pacing,
                         }| {
                            let pacing: Guard = pacing.into();
                            let guard: Guard = if let Some(condition) = condition {
                                pacing.and(condition.into())
                            } else {
                                pacing
                            };
                            Ok(f(expression)?.filter(guard))
                        },
                    )
                    .unwrap();
                clauses.into_iter().rfold(
                    last,
                    |alt,
                     rtlola_frontend::mir::EvalClause {
                         condition,
                         expression,
                         pacing,
                     }| {
                        let pacing: Guard = pacing.into();
                        let guard: Guard = if let Some(condition) = condition {
                            pacing.and(condition.into())
                        } else {
                            pacing
                        };
                        Ok(f(expression)?.filter_else(guard, alt?))
                    },
                )
            };
        Ok((construct(Box::new(shift))?, construct(Box::new(eval))?))
    }

    fn lower_close(sr: StreamReference, close: rtlola_frontend::mir::Close) -> Stmt {
        let rtlola_frontend::mir::Close {
            condition, pacing, ..
        } = close;
        let pacing: Guard = pacing.into();
        let guard: Guard = if let Some(condition) = condition {
            pacing.and(condition.into())
        } else {
            pacing
        };
        Stmt::Close(sr).filter(guard)
    }
}

impl Stmt {
    fn filter(self, guard: Guard) -> Self {
        Stmt::If(IfStmt {
            guard,
            cons: Box::new(self),
            alt: Box::new(Stmt::Skip),
        })
    }

    fn filter_else(self, guard: Guard, alt: Stmt) -> Self {
        Stmt::If(IfStmt {
            guard,
            cons: Box::new(self),
            alt: Box::new(alt),
        })
    }

    fn seq(iter: impl IntoIterator<Item = Stmt>) -> Self {
        Stmt::Seq(iter.into_iter().collect())
    }

    fn parallel(iter: impl IntoIterator<Item = Stmt>) -> Self {
        Stmt::Parallel(iter.into_iter().collect())
    }
}

impl Guard {
    fn and(self, rhs: Self) -> Self {
        Guard::And {
            lhs: Box::new(self),
            rhs: Box::new(rhs),
        }
    }
}

impl From<rtlola_frontend::mir::Expression> for Guard {
    fn from(value: rtlola_frontend::mir::Expression) -> Self {
        todo!()
    }
}

impl From<rtlola_frontend::mir::PacingType> for Guard {
    fn from(value: rtlola_frontend::mir::PacingType) -> Self {
        todo!()
    }
}

impl From<rtlola_frontend::mir::StreamReference> for StreamReference {
    fn from(value: rtlola_frontend::mir::StreamReference) -> Self {
        match value {
            rtlola_frontend::mir::StreamReference::In(sr) => StreamReference::In(sr),
            rtlola_frontend::mir::StreamReference::Out(sr) => StreamReference::Out(sr),
        }
    }
}

impl TryFrom<rtlola_frontend::mir::Expression> for Expr {
    type Error = LoweringError;

    fn try_from(value: rtlola_frontend::mir::Expression) -> Result<Self, Self::Error> {
        Ok(Self {
            ty: value.ty.into(),
            kind: value.kind.try_into()?,
        })
    }
}

impl From<rtlola_frontend::mir::Type> for Type {
    fn from(value: rtlola_frontend::mir::Type) -> Self {
        todo!()
    }
}

impl TryFrom<rtlola_frontend::mir::ExpressionKind> for ExprKind {
    type Error = LoweringError;

    fn try_from(value: rtlola_frontend::mir::ExpressionKind) -> Result<Self, Self::Error> {
        todo!()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum LoweringError {
    Default,
}

impl std::fmt::Display for LoweringError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl std::error::Error for LoweringError {}
