mod expressions;

use std::{collections::HashMap, convert, iter};

use expressions::convert_stream_expression;
use itertools::Itertools;
use rtlola_frontend::mir::{self, FixedTy};

use super::{
    expressions::{Expr, ExprKind},
    memory::{Memory, Parameter, StreamBuffer, StreamMemory},
    Guard, IfStmt, Stmt, StreamIr, StreamReference, Type, WindowReference,
};

impl TryFrom<rtlola_frontend::RtLolaMir> for StreamIr {
    type Error = LoweringError;

    fn try_from(value: rtlola_frontend::RtLolaMir) -> Result<Self, Self::Error> {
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
        let (sr2memory, stmts): (HashMap<StreamReference, Memory>, Vec<_>) = outputs
            .into_iter()
            .map(|o| {
                let sr = o.reference.into();
                let (mem, stmts) = StreamIr::lower_output(o)?;
                Ok(((sr, mem), stmts))
            })
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .unzip();

        let stmts = stmts
            .into_iter()
            .flatten()
            .sorted_by_key(|(layer, _stmt)| *layer);
        let layers = Stmt::seq(
            iter::once(layer_0).chain(stmts.chunk_by(|(layer, _stmt)| *layer).into_iter().map(
                |(_layer, stmts)| Stmt::parallel(stmts.into_iter().map(|(_layer, stmt)| stmt)),
            )),
        );

        Ok(StreamIr {
            stmt: layers,
            sr2memory,
            wref2window: todo!(),
        })
    }
}

impl From<rtlola_frontend::mir::MemorizationBound> for StreamBuffer {
    fn from(value: rtlola_frontend::mir::MemorizationBound) -> Self {
        match value {
            mir::MemorizationBound::Unbounded => StreamBuffer::UnBounded,
            mir::MemorizationBound::Bounded(b) => StreamBuffer::Bounded(b as usize),
        }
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

impl From<rtlola_frontend::mir::Parameter> for Parameter {
    fn from(value: rtlola_frontend::mir::Parameter) -> Self {
        let rtlola_frontend::mir::Parameter { name, ty, idx: _ } = value;
        Parameter {
            name,
            ty: ty.into(),
        }
    }
}

impl StreamIr {
    fn lower_input(input: rtlola_frontend::mir::InputStream) -> Stmt {
        let sr = input.reference.into();
        Stmt::seq([Stmt::Shift(sr), Stmt::Input(sr)]).filter(super::Guard::Stream(sr))
    }

    fn lower_output(
        output: rtlola_frontend::mir::OutputStream,
    ) -> Result<(Memory, [(MyLayer, Stmt); 4]), LoweringError> {
        let rtlola_frontend::mir::OutputStream {
            name,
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
        } = output;
        let sr = reference.into();
        let parameter = params.into_iter().map(|p| p.into()).collect();
        let has_spawn = spawn.condition.is_some(); //???
        let has_close = close.condition.is_some(); //???
        let spawn = StreamIr::lower_spawn(sr, spawn)?;
        let (shift, eval) = StreamIr::lower_eval(sr, eval)?;
        let shift = shift.iterate(sr, &parameter);
        let eval = eval.iterate(sr, &parameter);
        let close = StreamIr::lower_close(sr, close)?.iterate(sr, &parameter);
        let mem = Memory {
            buffer: parameter
                .is_empty()
                .then(|| StreamMemory::Dynamic {
                    buffer: memory_bound.into(),
                    has_spawn,
                    has_close,
                })
                .unwrap_or_else(|| StreamMemory::Instances {
                    buffer: memory_bound.into(),
                    parameter,
                }),
            ty: ty.into(),
            name,
        };
        Ok((
            mem,
            [
                (layer.spawn_layer().into(), spawn),
                (layer.shift_layer().into(), shift),
                (layer.evaluation_layer().into(), eval),
                (MyLayer::Close, close),
            ],
        ))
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
            pacing.and(condition.try_into()?)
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
                                pacing.and(condition.try_into()?)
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
                            pacing.and(condition.try_into()?)
                        } else {
                            pacing
                        };
                        Ok(f(expression)?.filter_else(guard, alt?))
                    },
                )
            };
        Ok((construct(Box::new(shift))?, construct(Box::new(eval))?))
    }

    fn lower_close(
        sr: StreamReference,
        close: rtlola_frontend::mir::Close,
    ) -> Result<Stmt, LoweringError> {
        let rtlola_frontend::mir::Close {
            condition, pacing, ..
        } = close;
        let pacing: Guard = pacing.into();
        let guard: Guard = if let Some(condition) = condition {
            pacing.and(condition.try_into()?)
        } else {
            pacing
        };
        Ok(Stmt::Close(sr).filter(guard))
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

    fn iterate(self, sr: StreamReference, parameter: &Vec<Parameter>) -> Self {
        if parameter.is_empty() {
            self.filter(Guard::Alive(sr))
        } else {
            Stmt::Iterate {
                sr: sr,
                stmt: Box::new(self),
            }
        }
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

impl TryFrom<rtlola_frontend::mir::Expression> for Guard {
    type Error = LoweringError;
    fn try_from(value: rtlola_frontend::mir::Expression) -> Result<Self, LoweringError> {
        Ok(Guard::Dynamic(value.try_into()?))
    }
}

impl From<rtlola_frontend::mir::PacingType> for Guard {
    fn from(value: rtlola_frontend::mir::PacingType) -> Self {
        match value {
            mir::PacingType::GlobalPeriodic(quantity) => todo!(),
            mir::PacingType::LocalPeriodic(quantity) => todo!(),
            mir::PacingType::Event(activation_condition) => activation_condition.into(),
            mir::PacingType::Constant => Guard::Constant,
        }
    }
}

impl From<rtlola_frontend::mir::ActivationCondition> for Guard {
    fn from(value: rtlola_frontend::mir::ActivationCondition) -> Self {
        match value {
            mir::ActivationCondition::Conjunction(activation_conditions) => activation_conditions
                .into_iter()
                .map(Guard::from)
                .reduce(|lhs, rhs| Guard::And {
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                })
                .unwrap(),
            mir::ActivationCondition::Disjunction(activation_conditions) => activation_conditions
                .into_iter()
                .map(Guard::from)
                .reduce(|lhs, rhs| Guard::Or {
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                })
                .unwrap(),
            mir::ActivationCondition::Stream(stream_reference) => {
                Guard::Stream(stream_reference.into())
            }
            mir::ActivationCondition::True => Guard::Constant,
        }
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

impl From<rtlola_frontend::mir::WindowReference> for WindowReference {
    fn from(value: rtlola_frontend::mir::WindowReference) -> Self {
        match value {
            mir::WindowReference::Sliding(i) => WindowReference::Sliding(i),
            mir::WindowReference::Discrete(i) => WindowReference::Discrete(i),
            mir::WindowReference::Instance(i) => WindowReference::Instance(i),
        }
    }
}

impl TryFrom<rtlola_frontend::mir::Expression> for Expr {
    type Error = LoweringError;

    fn try_from(value: rtlola_frontend::mir::Expression) -> Result<Self, Self::Error> {
        convert_stream_expression(value, None)
    }
}

impl From<rtlola_frontend::mir::Type> for Type {
    fn from(value: rtlola_frontend::mir::Type) -> Self {
        match value {
            rtlola_frontend::mir::Type::Bool => Type::Bool,
            rtlola_frontend::mir::Type::Int(rtlola_frontend::mir::IntTy::Int8) => Type::Int(8),
            rtlola_frontend::mir::Type::Int(rtlola_frontend::mir::IntTy::Int16) => Type::Int(16),
            rtlola_frontend::mir::Type::Int(rtlola_frontend::mir::IntTy::Int32) => Type::Int(32),
            rtlola_frontend::mir::Type::Int(rtlola_frontend::mir::IntTy::Int64) => Type::Int(64),
            rtlola_frontend::mir::Type::UInt(rtlola_frontend::mir::UIntTy::UInt8) => Type::UInt(8),
            rtlola_frontend::mir::Type::UInt(rtlola_frontend::mir::UIntTy::UInt16) => {
                Type::UInt(16)
            }
            rtlola_frontend::mir::Type::UInt(rtlola_frontend::mir::UIntTy::UInt32) => {
                Type::UInt(32)
            }
            rtlola_frontend::mir::Type::UInt(rtlola_frontend::mir::UIntTy::UInt64) => {
                Type::UInt(64)
            }
            rtlola_frontend::mir::Type::Float(rtlola_frontend::mir::FloatTy::Float32) => {
                Type::Float32
            }
            rtlola_frontend::mir::Type::Float(rtlola_frontend::mir::FloatTy::Float64) => {
                Type::Float64
            }
            rtlola_frontend::mir::Type::String => Type::String,
            rtlola_frontend::mir::Type::Option(inner_ty) => {
                Type::Option(Box::new(Type::from(*inner_ty)))
            }
            rtlola_frontend::mir::Type::Tuple(inner_tys) => {
                Type::Tuple(inner_tys.into_iter().map(|ty| Type::from(ty)).collect())
            }
            mir::Type::Fixed(rtlola_frontend::mir::FixedTy::Fixed16_8) => todo!(),
            mir::Type::Fixed(rtlola_frontend::mir::FixedTy::Fixed32_16) => todo!(),
            mir::Type::Fixed(rtlola_frontend::mir::FixedTy::Fixed64_32) => todo!(),
            mir::Type::UFixed(rtlola_frontend::mir::FixedTy::Fixed16_8) => todo!(),
            mir::Type::UFixed(rtlola_frontend::mir::FixedTy::Fixed32_16) => todo!(),
            mir::Type::UFixed(rtlola_frontend::mir::FixedTy::Fixed64_32) => todo!(),
            mir::Type::Bytes => unimplemented!(),
            mir::Type::Function { .. } => unimplemented!(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum LoweringError {
    DefaultRequired,
    FutureAccess,
}

impl std::fmt::Display for LoweringError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl std::error::Error for LoweringError {}
