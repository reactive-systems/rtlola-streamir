mod expressions;
pub(crate) mod livetime_equivalences;

use livetime_equivalences::LivetimeEquivalences;
use std::{collections::HashMap, iter, time::Duration};
use thiserror::Error;
use uom::num_traits::Inv;
use uom::si::{
    rational64::{Frequency as UOM_Frequency, Time},
    time::nanosecond,
};

use expressions::convert_stream_expression;
use itertools::{Either, Itertools};
use rtlola_frontend::mir::{
    self, Expression, ExpressionKind, OutputReference, OutputStream, PacingType,
    ParameterizedOutputStream, Stream, UnparameterizedOutputStream,
};

#[cfg(feature = "predict")]
use crate::ir::windows::PredictionOperation;

use super::schedule::StaticSchedule;
use super::windows::{InstanceSelection, Window, WindowKind, WindowOperation};
use super::StreamAccessKind;
use super::{
    expressions::Expr,
    memory::{Memory, Parameter, StreamBuffer, StreamMemory},
    Guard, IfStmt, Stmt, StreamIr, StreamReference, WindowReference,
};
use super::{LocalFreq, LocalFreqRef, Offset, Origin};

impl TryFrom<rtlola_frontend::RtLolaMir> for StreamIr {
    type Error = LoweringError;

    fn try_from(value: rtlola_frontend::RtLolaMir) -> Result<Self, Self::Error> {
        let schedule = value
            .compute_schedule()
            .map_err(LoweringError::ComputeSchedule)?;
        let rtlola_frontend::RtLolaMir {
            inputs,
            parameterized_outputs,
            unparameterized_outputs,
            time_driven: _,
            event_driven: _,
            discrete_windows,
            sliding_windows,
            instance_aggregations,
            all_aggregations,
            #[cfg(feature = "predict")]
            predictions,
            triggers,
            global_tags,
        } = value;

        let outputs: Vec<_> = unparameterized_outputs
            .into_iter()
            .map(Either::Left)
            .chain(parameterized_outputs.into_iter().map(Either::Right))
            .collect();

        let (accesses, accessed_by) = inputs
            .iter()
            .map(|i| (i.as_stream_ref(), (vec![], &i.accessed_by)))
            .chain(
                outputs
                    .iter()
                    .map(|o| (o.as_stream_ref(), (o.accesses.clone(), &o.accessed_by))),
            )
            .map(|(sr, (accesses, accessed_by))| {
                (
                    (
                        sr,
                        accesses
                            .iter()
                            .map(|(sr, a)| {
                                (
                                    *sr,
                                    a.iter()
                                        .map(|(o, a)| {
                                            (Origin::from(*o), StreamAccessKind::from(*a))
                                        })
                                        .collect(),
                                )
                            })
                            .collect::<Vec<(StreamReference, Vec<(Origin, StreamAccessKind)>)>>(),
                    ),
                    (
                        sr,
                        accessed_by
                            .iter()
                            .map(|(sr, a)| {
                                (
                                    *sr,
                                    a.iter().map(|(o, a)| ((*o).into(), (*a).into())).collect(),
                                )
                            })
                            .collect::<Vec<(StreamReference, _)>>(),
                    ),
                )
            })
            .collect();
        let mut lref2lfreq: HashMap<LocalFreqRef, LocalFreq> = HashMap::new();

        let livetime_equivalences = LivetimeEquivalences::new(&outputs);
        let static_schedule = StaticSchedule::new(schedule);

        let stream_tags = inputs
            .iter()
            .map(|i| (i.as_stream_ref(), i.tags.clone()))
            .chain(outputs.iter().map(|o| (o.as_stream_ref(), o.tags.clone())))
            .collect();

        let (sr2memory_inputs, input_stmts): (HashMap<_, _>, Vec<_>) = inputs
            .into_iter()
            .map(|i| {
                let sr = i.as_stream_ref();
                let (mem, stmts) = StreamIr::lower_input(i);
                ((sr, mem), stmts)
            })
            .unzip();
        let layer_0 = Stmt::parallel(input_stmts);
        let (sr2memory_outputs, stmts): (HashMap<StreamReference, Memory>, Vec<_>) = outputs
            .into_iter()
            .map(|o| {
                let sr = o.as_stream_ref();
                let (mem, stmts) = StreamIr::lower_output(o.into_either(), &mut lref2lfreq)?;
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

        let sr2memory = sr2memory_inputs
            .into_iter()
            .chain(sr2memory_outputs)
            .collect();

        let wref2window = sliding_windows
            .into_iter()
            .map(|swin| {
                Ok((
                    swin.reference.into(),
                    StreamIr::lower_sliding_window(swin, &mut lref2lfreq)?,
                ))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .chain(
                discrete_windows
                    .into_iter()
                    .map(|dwin| {
                        Ok((
                            dwin.reference.into(),
                            StreamIr::lower_discrete_window(dwin, &mut lref2lfreq)?,
                        ))
                    })
                    .collect::<Vec<_>>(),
            )
            .chain(
                instance_aggregations
                    .into_iter()
                    .map(|iwin| {
                        Ok((
                            iwin.reference.into(),
                            StreamIr::lower_instance_aggregation(iwin, &mut lref2lfreq)?,
                        ))
                    })
                    .collect::<Vec<_>>(),
            )
            .chain(
                all_aggregations
                    .into_iter()
                    .map(|awin| {
                        Ok((
                            awin.reference.into(),
                            StreamIr::lower_all_aggregation(awin, &mut lref2lfreq)?,
                        ))
                    })
                    .collect::<Vec<_>>(),
            )
            .collect::<Result<_, _>>()?;

        #[cfg(feature = "predict")]
        let predictions = predictions
            .into_iter()
            .map(|predict| (predict.reference, StreamIr::lower_prediction(predict)))
            .collect();

        let triggers = triggers
            .into_iter()
            .map(|t| (t.output_reference, t.trigger_reference))
            .collect();

        Ok(StreamIr {
            stmt: layers,
            sr2memory,
            wref2window,
            lref2lfreq,
            livetime_equivalences,
            static_schedule,
            triggers,
            accesses,
            accessed_by,
            global_tags,
            stream_tags,
            #[cfg(feature = "predict")]
            predictions,
        })
    }
}

impl From<mir::MemorizationBound> for StreamBuffer {
    fn from(value: mir::MemorizationBound) -> Self {
        match value {
            mir::MemorizationBound::Unbounded => StreamBuffer::UnBounded,
            mir::MemorizationBound::Bounded(b) => StreamBuffer::Bounded(b as usize),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MyLayer {
    Layer(mir::Layer),
    Close,
}

impl From<mir::Layer> for MyLayer {
    fn from(value: mir::Layer) -> Self {
        MyLayer::Layer(value)
    }
}

impl From<mir::Parameter> for Parameter {
    fn from(value: mir::Parameter) -> Self {
        let mir::Parameter { name, ty, idx: _ } = value;
        Parameter { name, ty }
    }
}

impl StreamIr {
    fn lower_input(input: mir::InputStream) -> (Memory, Stmt) {
        let memory = Memory {
            buffer: StreamMemory::Static(input.memory_bound.into()),
            ty: input.ty.clone(),
            name: input.name.clone(),
        };
        let stmt = Stmt::seq([
            Stmt::Shift(input.as_stream_ref()),
            Stmt::Input(input.reference),
        ])
        .filter(Guard::Stream(input.as_stream_ref()));
        (memory, stmt)
    }

    fn lower_output(
        output: Either<UnparameterizedOutputStream, ParameterizedOutputStream>,
        lref2lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
    ) -> Result<(Memory, [(MyLayer, Stmt); 4]), LoweringError> {
        let has_spawn = output.is_spawned();
        let has_close = output.is_closed();
        let is_dynamic = has_spawn || has_close;

        let parameter = match &output {
            Either::Left(_) => Vec::new(),
            Either::Right(parameterized) => parameterized
                .params
                .iter()
                .map(|p| p.clone().into())
                .collect(),
        };

        let spawned_and_closed_windows = output
            .aggregates
            .iter()
            .filter_map(|(_target, origin, wref)| match origin {
                mir::Origin::Spawn => None,
                mir::Origin::Filter(_) | mir::Origin::Eval(_) | mir::Origin::Close => {
                    Some((*wref).into())
                }
            })
            .collect::<Vec<_>>();
        let (shift, eval, mut eval_freq) =
            StreamIr::lower_eval(output.as_stream_ref(), output.eval.clone(), lref2lfreq)?;
        let shift = shift.iterate(output.reference, &parameter, is_dynamic);
        let eval = eval.iterate(output.reference, &parameter, is_dynamic);
        let (close, close_freq) = StreamIr::lower_close(
            output.reference,
            output.close.clone(),
            lref2lfreq,
            eval_freq.clone(),
            spawned_and_closed_windows.clone(),
        )?;
        let close = if has_close {
            close.iterate(output.reference, &parameter, is_dynamic)
        } else {
            Stmt::Skip
        };
        eval_freq.extend(close_freq);
        let spawn = if has_spawn {
            StreamIr::lower_spawn(
                output.reference,
                output.spawn.clone(),
                lref2lfreq,
                eval_freq,
                spawned_and_closed_windows,
                match &output {
                    Either::Left(_) => None,
                    Either::Right(rhs) => Some(rhs.spawn_expr.clone()),
                },
            )?
        } else {
            Stmt::Skip
        };

        let buffer = match (parameter.is_empty(), is_dynamic) {
            (true, false) => StreamMemory::Static(output.memory_bound.into()),
            (true, true) => StreamMemory::Dynamic {
                buffer: output.memory_bound.into(),
                has_spawn,
                has_close,
            },
            (false, true) => StreamMemory::Instances {
                buffer: output.memory_bound.into(),
                parameter,
            },
            (false, false) => unreachable!("parameterized always has spawn"),
        };

        let mem = Memory {
            buffer,
            ty: output.ty.clone(),
            name: output.name.clone(),
        };
        Ok((
            mem,
            [
                (output.layer.spawn_layer().into(), spawn),
                (output.layer.shift_layer().into(), shift),
                (output.layer.evaluation_layer().into(), eval),
                (MyLayer::Close, close),
            ],
        ))
    }

    fn lower_spawn(
        sr: OutputReference,
        spawn: mir::Spawn,
        lref2lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
        local_freqs: Vec<LocalFreqRef>,
        windows: Vec<WindowReference>,
        spawn_expr: Option<Expression>,
    ) -> Result<Stmt, LoweringError> {
        let mir::Spawn { pacing, condition } = spawn;
        let (guard, lref) = Self::lower_guard(pacing, condition, sr.sr(), lref2lfreq)?;
        if lref.is_some() {
            Err(LoweringError::LocalFreq)
        } else {
            Ok(Stmt::Spawn {
                sr,
                with: spawn_expr
                    .map(|Expression { ty, kind }| match kind {
                        ExpressionKind::Tuple(inner) => inner
                            .into_iter()
                            .map(|expr| convert_stream_expression(expr, None))
                            .collect(),
                        other => Ok(vec![convert_stream_expression(
                            Expression { ty, kind: other },
                            None,
                        )?]),
                    })
                    .transpose()?,
                local_frequencies: local_freqs,
                windows,
            }
            .filter(guard))
        }
    }

    fn lower_eval(
        sr: StreamReference,
        eval: mir::Eval,
        lref2lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
    ) -> Result<(Stmt, Stmt, Vec<LocalFreqRef>), LoweringError> {
        let mir::Eval {
            clauses,
            eval_pacing: _,
        } = eval;
        let shift = |_expr: Expression, _idx: usize| Ok(Stmt::Shift(sr));
        let eval = |expr: Expression, idx: usize| {
            Ok::<Stmt, LoweringError>(Stmt::Eval {
                sr: sr.out_ix(),
                with: convert_stream_expression(expr, None)?,
                idx,
            })
        };
        let mut local_freqs = Vec::new();
        let clauses = clauses.into_iter().enumerate().collect::<Vec<_>>();
        let mut construct = |f: Box<dyn Fn(Expression, usize) -> Result<Stmt, LoweringError>>| {
            let mut clauses = clauses.clone();
            let last = clauses
                .pop()
                .map(
                    |(
                        idx,
                        mir::EvalClause {
                            condition,
                            expression,
                            pacing,
                        },
                    )| {
                        let (guard, lref) = Self::lower_guard(pacing, condition, sr, lref2lfreq)?;
                        local_freqs.extend(lref);
                        Ok(f(expression, idx)?.filter(guard))
                    },
                )
                .unwrap();
            clauses.into_iter().rfold(
                last,
                |alt,
                 (
                    idx,
                    mir::EvalClause {
                        condition,
                        expression,
                        pacing,
                    },
                )| {
                    let (guard, lref) = Self::lower_guard(pacing, condition, sr, lref2lfreq)?;
                    local_freqs.extend(lref);
                    Ok(f(expression, idx)?.filter_else(guard, alt?))
                },
            )
        };
        Ok((
            construct(Box::new(shift))?,
            construct(Box::new(eval))?,
            local_freqs,
        ))
    }

    fn lower_close(
        sr: OutputReference,
        close: mir::Close,
        lref2lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
        mut eval_local_freqs: Vec<LocalFreqRef>,
        windows: Vec<WindowReference>,
    ) -> Result<(Stmt, Option<LocalFreqRef>), LoweringError> {
        let mir::Close {
            condition, pacing, ..
        } = close;
        let (condition, lfreq) = condition
            .map(|g| Self::lower_guard(pacing, Some(g), sr.sr(), lref2lfreq))
            .unwrap_or_else(|| Ok((Guard::Constant(false), None)))?;
        eval_local_freqs.extend(lfreq);
        Ok((
            Stmt::Close {
                sr,
                local_frequencies: eval_local_freqs,
                windows,
            }
            .filter(condition),
            lfreq,
        ))
    }

    fn lower_guard(
        pacing: PacingType,
        condition: Option<Expression>,
        source: StreamReference,
        lref1lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
    ) -> Result<(Guard, Option<LocalFreqRef>), LoweringError> {
        let (pacing, lref) = Guard::from_pt(pacing, source, lref1lfreq);
        if let Some(condition) = condition {
            Ok((
                pacing.and(convert_stream_expression(condition, None)?.into()),
                lref,
            ))
        } else {
            Ok((pacing, lref))
        }
    }

    fn lower_sliding_window(
        sliding_window: mir::SlidingWindow,
        lref2lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
    ) -> Result<Window, LoweringError> {
        let mir::SlidingWindow {
            target,
            caller,
            duration,
            num_buckets,
            bucket_size,
            wait,
            op,
            reference,
            ty,
            origin,
            pacing,
        } = sliding_window;
        Ok(Window {
            wref: reference.into(),
            op: op.into(),
            target,
            caller,
            ty,
            kind: WindowKind::Sliding {
                duration,
                bucket_count: num_buckets.unwrap() as usize,
                wait,
                bucket_duration: bucket_size,
            },
            origin_pacing: Guard::from_pt(pacing, caller, lref2lfreq).0,
            origin: origin.into(),
        })
    }

    fn lower_discrete_window(
        discrete_window: mir::DiscreteWindow,
        lref2lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
    ) -> Result<Window, LoweringError> {
        let mir::DiscreteWindow {
            target,
            caller,
            duration,
            wait,
            op,
            reference,
            ty,
            origin,
            pacing,
        } = discrete_window;
        Ok(Window {
            wref: reference.into(),
            op: op.into(),
            target,
            caller,
            ty,
            kind: WindowKind::Discrete {
                num_values: duration,
                wait,
            },
            origin_pacing: Guard::from_pt(pacing, caller, lref2lfreq).0,
            origin: origin.into(),
        })
    }

    fn lower_instance_aggregation(
        instance_aggregation: mir::InstanceAggregation,
        lref2lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
    ) -> Result<Window, LoweringError> {
        let mir::InstanceAggregation {
            target,
            caller,
            selection,
            aggr,
            reference,
            ty,
            origin,
            pacing,
        } = instance_aggregation;
        Ok(Window {
            wref: reference.into(),
            op: aggr.into(),
            target,
            caller,
            ty,
            kind: WindowKind::Instances {
                selection: InstanceSelection::from_mir_selection(selection)?,
            },
            origin_pacing: Guard::from_pt(pacing, caller, lref2lfreq).0,
            origin: origin.into(),
        })
    }

    fn lower_all_aggregation(
        all_aggregation: mir::AllAggregation,
        lref2lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
    ) -> Result<Window, LoweringError> {
        let mir::AllAggregation {
            target,
            caller,
            aggr,
            reference,
            ty,
            origin,
            pacing,
        } = all_aggregation;
        Ok(Window {
            wref: reference.into(),
            op: aggr.into(),
            target,
            caller,
            ty,
            kind: WindowKind::All,
            origin_pacing: Guard::from_pt(pacing, caller, lref2lfreq).0,
            origin: origin.into(),
        })
    }

    #[cfg(feature = "predict")]
    fn lower_prediction(predict: mir::PredictionOperation) -> PredictionOperation {
        let mir::PredictionOperation {
            target,
            caller,
            reference,
            over,
            pred,
            future,
        } = predict;
        PredictionOperation {
            pref: reference,
            target,
            caller,
            over,
            pred,
            future,
        }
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

    pub(crate) fn seq(iter: impl IntoIterator<Item = Stmt>) -> Self {
        let stmts = iter.into_iter().collect::<Vec<_>>();
        match stmts.len() {
            0 => Stmt::Skip,
            1 => stmts.into_iter().next().unwrap(),
            2.. => Stmt::Seq(stmts),
        }
    }

    pub(crate) fn parallel(iter: impl IntoIterator<Item = Stmt>) -> Self {
        let stmts = iter.into_iter().collect::<Vec<_>>();
        match stmts.len() {
            0 => Stmt::Skip,
            1 => stmts.into_iter().next().unwrap(),
            2.. => Stmt::Parallel(stmts),
        }
    }

    fn iterate(self, sr: OutputReference, parameter: &[Parameter], is_dynamic: bool) -> Self {
        match (is_dynamic, parameter.is_empty()) {
            (false, true) => self,
            (true, true) => self.filter(Guard::Alive(sr.sr())),
            (true, false) => Stmt::Iterate {
                sr: vec![sr],
                stmt: Box::new(self),
            },
            (false, false) => unreachable!(),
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

impl From<Expr> for Guard {
    fn from(value: Expr) -> Self {
        Guard::Dynamic(value)
    }
}

impl Guard {
    fn from_pt(
        pt: PacingType,
        sr: StreamReference,
        lref2lfreq: &mut HashMap<LocalFreqRef, LocalFreq>,
    ) -> (Self, Option<LocalFreqRef>) {
        match pt {
            PacingType::GlobalPeriodic(freq) => {
                (Guard::GlobalFreq(frequency_to_duration(freq)), None)
            }
            PacingType::LocalPeriodic(freq) => {
                let new_ref = lref2lfreq.len();
                let freq = LocalFreq {
                    dur: frequency_to_duration(freq),
                    sr: sr.out_ix(),
                    reference: new_ref,
                };
                if let Some(r) = lref2lfreq
                    .iter()
                    .find_map(|(k, v)| (*v == freq).then_some(*k))
                {
                    (Guard::LocalFreq(r), Some(r))
                } else {
                    lref2lfreq.insert(new_ref, freq);
                    (Guard::LocalFreq(new_ref), Some(new_ref))
                }
            }
            PacingType::Event(activation_condition) => (Guard::from_ac(activation_condition), None),
            PacingType::Constant => (Guard::Constant(true), None),
        }
    }
}

fn frequency_to_duration(frequency: UOM_Frequency) -> Duration {
    let period =
        Time::new::<uom::si::time::second>(frequency.get::<uom::si::frequency::hertz>().inv());
    Duration::from_nanos(
        period
            .get::<nanosecond>()
            .to_integer()
            .try_into()
            .expect("Period [ns] too large for u64!"),
    )
}

impl Guard {
    fn from_ac(value: mir::ActivationCondition) -> Self {
        match value {
            mir::ActivationCondition::Conjunction(activation_conditions) => activation_conditions
                .into_iter()
                .map(Guard::from_ac)
                .reduce(|lhs, rhs| Guard::And {
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                })
                .unwrap(),
            mir::ActivationCondition::Disjunction(activation_conditions) => activation_conditions
                .into_iter()
                .map(Guard::from_ac)
                .reduce(|lhs, rhs| Guard::Or {
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                })
                .unwrap(),
            mir::ActivationCondition::Stream(stream_reference) => Guard::Stream(stream_reference),
            mir::ActivationCondition::True => Guard::Constant(true),
        }
    }
}

impl From<mir::WindowReference> for WindowReference {
    fn from(value: mir::WindowReference) -> Self {
        match value {
            mir::WindowReference::Sliding(i) => WindowReference::Sliding(i),
            mir::WindowReference::Discrete(i) => WindowReference::Discrete(i),
            mir::WindowReference::Instance(i) => WindowReference::Instance(i),
            mir::WindowReference::All(i) => WindowReference::All(i),
        }
    }
}

impl From<mir::WindowOperation> for WindowOperation {
    fn from(value: mir::WindowOperation) -> Self {
        match value {
            mir::WindowOperation::Count => WindowOperation::Count,
            mir::WindowOperation::Min => WindowOperation::Min,
            mir::WindowOperation::Max => WindowOperation::Max,
            mir::WindowOperation::Sum => WindowOperation::Sum,
            mir::WindowOperation::Product => WindowOperation::Product,
            mir::WindowOperation::Average => WindowOperation::Average,
            mir::WindowOperation::Integral => WindowOperation::Integral,
            mir::WindowOperation::Conjunction => WindowOperation::Conjunction,
            mir::WindowOperation::Disjunction => WindowOperation::Disjunction,
            mir::WindowOperation::Last => WindowOperation::Last,
            mir::WindowOperation::Variance => WindowOperation::Variance,
            mir::WindowOperation::Covariance => WindowOperation::Covariance,
            mir::WindowOperation::StandardDeviation => WindowOperation::StandardDeviation,
            mir::WindowOperation::NthPercentile(n) => WindowOperation::NthPercentile(n),
            mir::WindowOperation::ArgMin => WindowOperation::ArgMin,
            mir::WindowOperation::ArgMax => WindowOperation::ArgMax,
        }
    }
}

impl From<mir::InstanceOperation> for WindowOperation {
    fn from(value: mir::InstanceOperation) -> Self {
        match value {
            mir::InstanceOperation::Count => WindowOperation::Count,
            mir::InstanceOperation::Min => WindowOperation::Min,
            mir::InstanceOperation::Max => WindowOperation::Max,
            mir::InstanceOperation::Sum => WindowOperation::Sum,
            mir::InstanceOperation::Product => WindowOperation::Product,
            mir::InstanceOperation::Average => WindowOperation::Average,
            mir::InstanceOperation::Conjunction => WindowOperation::Conjunction,
            mir::InstanceOperation::Disjunction => WindowOperation::Disjunction,
            mir::InstanceOperation::Variance => WindowOperation::Variance,
            mir::InstanceOperation::Covariance => WindowOperation::Covariance,
            mir::InstanceOperation::StandardDeviation => WindowOperation::StandardDeviation,
            mir::InstanceOperation::NthPercentile(n) => WindowOperation::NthPercentile(n),
            mir::InstanceOperation::ArgMin => WindowOperation::ArgMin,
            mir::InstanceOperation::ArgMax => WindowOperation::ArgMax,
        }
    }
}

impl From<mir::StreamAccessKind> for StreamAccessKind {
    fn from(value: mir::StreamAccessKind) -> Self {
        match value {
            mir::StreamAccessKind::Sync => Self::Sync,
            mir::StreamAccessKind::DiscreteWindow(window_reference) => {
                Self::DiscreteWindow(window_reference.into())
            }
            mir::StreamAccessKind::SlidingWindow(window_reference) => {
                Self::SlidingWindow(window_reference.into())
            }
            mir::StreamAccessKind::InstanceAggregation(window_reference) => {
                Self::InstanceAggregation(window_reference.into())
            }
            mir::StreamAccessKind::Hold => Self::Hold,
            mir::StreamAccessKind::Offset(offset) => Self::Offset(offset.into()),
            mir::StreamAccessKind::Get => Self::Get,
            mir::StreamAccessKind::Fresh => Self::Fresh,
            mir::StreamAccessKind::AllAggregation(window_reference) => {
                Self::AllAggregation(window_reference.into())
            }
            #[cfg(feature = "predict")]
            mir::StreamAccessKind::Predict(predict) => Self::Predict(predict),
        }
    }
}

impl From<mir::Offset> for Offset {
    fn from(value: mir::Offset) -> Self {
        match value {
            mir::Offset::Future(o) => Self::Future(o),
            mir::Offset::Past(o) => Self::Past(o),
        }
    }
}

impl InstanceSelection {
    fn from_mir_selection(value: mir::InstanceSelection) -> Result<Self, LoweringError> {
        match value {
            mir::InstanceSelection::Fresh => Ok(InstanceSelection::Fresh),
            mir::InstanceSelection::All => Ok(InstanceSelection::All),
            mir::InstanceSelection::FilteredFresh { parameters, cond } => {
                Ok(InstanceSelection::FilteredFresh {
                    parameters: parameters.into_iter().map(|p| p.into()).collect(),
                    cond: convert_stream_expression(*cond, None)?,
                })
            }
            mir::InstanceSelection::FilteredAll { parameters, cond } => {
                Ok(InstanceSelection::FilteredAll {
                    parameters: parameters.into_iter().map(|p| p.into()).collect(),
                    cond: convert_stream_expression(*cond, None)?,
                })
            }
        }
    }
}

#[derive(Debug, Clone, Error)]
/// An error that can happen during the lowering of the RtLolaMIR into the StreamIR
pub enum LoweringError {
    #[error("specification contains optional expression that is not immediately followed by a default value")]
    /// The specification contains an optional expression that is not immediately followed by a default value
    DefaultRequired,
    #[error("specification contains a future access")]
    /// The specification contains a future access
    FutureAccess,
    #[error("specification contains the unsupported function {0}")]
    /// The specification contains an unsupported function
    UnsupportedFunction(String),
    #[error("Local frequency in an invalid position")]
    /// The specification contains a local frequency in an invalid position
    LocalFreq,
    #[error("Error computing static schedule: {0}")]
    /// An error happened when computing the static schedule from the RtLolaMir
    ComputeSchedule(String),
}
