//! Contains the representation returned by the monitor after evaluating one evaluation cycle.
//! Contains the newly computed stream values and triggers.

use std::collections::{HashMap, HashSet};

#[cfg(test)]
use rtlola_io_plugins::outputs::Verdicts;
use rtlola_io_plugins::outputs::{Change, Incremental, Total, TotalIncremental, TriggerMessages};
use rtlola_io_plugins::rtlola_frontend::mir::TriggerReference;
#[cfg(test)]
use rtlola_io_plugins::time::RelativeFloat;
use rtlola_io_plugins::value::Value;
use rtlola_streamir::ir::{OutputReference, StreamIr};

use crate::closuregen::{EvaluationContext, InstanceCollection};

#[derive(Debug, Clone)]
pub(crate) struct VerdictFactory {
    num_inputs: usize,
    num_unparameterized_outputs: usize,
    num_parameterized_outputs: usize,
    static_outputs: HashSet<usize>,
    dynamic_outputs: HashSet<usize>,
    triggers: HashMap<OutputReference, TriggerReference>,
}

impl VerdictFactory {
    pub(crate) fn new(ir: &StreamIr) -> Self {
        Self {
            num_inputs: ir.num_inputs(),
            num_unparameterized_outputs: ir.static_outputs().count() + ir.dynamic_outputs().count(),
            num_parameterized_outputs: ir.parameterized_outputs().count(),
            static_outputs: ir
                .static_outputs()
                .map(|sr| sr.unparameterized_idx())
                .collect(),
            dynamic_outputs: ir
                .dynamic_outputs()
                .map(|sr| sr.unparameterized_idx())
                .collect(),
            triggers: ir.triggers.clone(),
        }
    }
}

#[allow(missing_debug_implementations)]
/// Struct to describe a verdict of the monitor
pub struct RawVerdict<'a> {
    /// A reference to the [EvaluationContext] containing the current state of the memory
    pub(crate) ctx: &'a EvaluationContext<'a>,
    pub(crate) factory: &'a VerdictFactory,
}

impl<'a> RawVerdict<'a> {
    fn fresh_inputs(&self) -> Vec<(usize, Value)> {
        self.ctx
            .fresh_inputs
            .iter()
            .map(|i| (i, self.ctx.memory.get_input_value(i, 0)))
            .collect()
    }

    fn fresh_outputs(&self) -> Vec<(OutputReference, Vec<Change>)> {
        let static_outputs = self
            .factory
            .static_outputs
            .iter()
            .flat_map(|idx| {
                self.ctx.fresh_outputs.contains(*idx).then(|| {
                    (
                        OutputReference::Unparameterized(*idx),
                        self.ctx.memory.get_output_value(*idx, 0),
                    )
                })
            })
            .map(|(sr, value)| (sr, vec![Change::Value(None, value)]));
        let dynamic_outputs = self.factory.dynamic_outputs.iter().flat_map(|idx| {
            let res = vec![
                self.ctx
                    .spawned_streams
                    .contains(*idx)
                    .then(|| Change::Spawn(Vec::new())),
                self.ctx
                    .fresh_outputs
                    .contains(*idx)
                    .then(|| Change::Value(None, self.ctx.memory.get_output_value(*idx, 0))),
                self.ctx
                    .closing_streams
                    .contains(*idx)
                    .then(|| Change::Close(Vec::new())),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
            (!res.is_empty()).then(|| (OutputReference::Unparameterized(*idx), res))
        });
        let parametized_stream = (0..self.factory.num_parameterized_outputs)
            .into_iter()
            .flat_map(|idx| {
                let InstanceCollection {
                    spawned,
                    eval,
                    closed,
                } = &self.ctx.instances[idx];
                let changes = spawned
                    .as_ref()
                    .map(|i| Change::Spawn(i.to_vec()))
                    .into_iter()
                    .chain(eval.iter().map(|i| {
                        Change::Value(
                            Some(i.to_vec()),
                            self.ctx.memory.get_output_instance_value(idx, i, 0),
                        )
                    }))
                    .chain(closed.iter().map(|i| Change::Close(i.to_vec())))
                    .collect::<Vec<_>>();
                (!changes.is_empty()).then(|| (OutputReference::Parameterized(idx), changes))
            });

        static_outputs
            .chain(dynamic_outputs)
            .chain(parametized_stream)
            .collect()
    }

    fn violated_trigger(&self) -> Vec<TriggerReference> {
        self.factory
            .triggers
            .iter()
            .filter_map(|(oref, tref)| {
                match oref {
                    OutputReference::Unparameterized(u) => self.ctx.fresh_outputs.contains(*u),
                    OutputReference::Parameterized(u) => !self.ctx.instances[*u].eval.is_empty(),
                }
                .then(|| *tref)
            })
            .collect()
    }

    fn violated_trigger_messages(
        &self,
    ) -> Vec<(
        OutputReference,
        rtlola_io_plugins::outputs::Parameters,
        String,
    )> {
        self.factory
            .triggers
            .iter()
            .filter_map(|(oref, _tref)| match oref {
                OutputReference::Unparameterized(o) => self
                    .ctx
                    .fresh_outputs
                    .contains(*o)
                    .then(|| self.ctx.memory.get_output_value(*o, 0))
                    .map(|v| {
                        vec![(
                            *oref,
                            self.factory.dynamic_outputs.contains(o).then(|| Vec::new()),
                            v,
                        )]
                    }),
                OutputReference::Parameterized(o) => {
                    let values = self.ctx.instances[*o]
                        .eval
                        .iter()
                        .map(|p| {
                            (
                                *oref,
                                Some((**p).clone()),
                                self.ctx.memory.get_output_instance_value(*o, p, 0),
                            )
                        })
                        .collect::<Vec<_>>();
                    (!values.is_empty()).then(|| values)
                }
            })
            .flatten()
            .map(|(o, p, v)| (o, p, v.try_into().unwrap()))
            .collect()
    }

    fn inputs(&self) -> Vec<Option<Value>> {
        (0..self.factory.num_inputs)
            .into_iter()
            .map(|i| self.ctx.memory.get_input_value(i, 0).try_into().unwrap())
            .collect()
    }

    fn unparameterized_outputs(&self) -> Vec<Option<Value>> {
        (0..self.factory.num_unparameterized_outputs)
            .into_iter()
            .map(|o| self.ctx.memory.get_output_value(o, 0).try_into().unwrap())
            .collect()
    }

    fn parameterized_outputs(&self) -> Vec<Vec<rtlola_io_plugins::outputs::Instance>> {
        (0..self.factory.num_parameterized_outputs)
            .into_iter()
            .map(|o| {
                self.ctx
                    .memory
                    .instances(o)
                    .map(|i| {
                        (
                            Some((**i).clone()),
                            self.ctx
                                .memory
                                .get_output_instance_value(o, i, 0)
                                .try_into()
                                .unwrap(),
                        )
                    })
                    .collect()
            })
            .collect()
    }
}

impl rtlola_io_plugins::outputs::RawVerdict for RawVerdict<'_> {}

impl<'a> From<RawVerdict<'a>> for TotalIncremental {
    fn from(value: RawVerdict) -> Self {
        TotalIncremental {
            inputs: value.fresh_inputs(),
            outputs: value.fresh_outputs(),
            trigger: value.violated_trigger(),
        }
    }
}

impl<'a> From<RawVerdict<'a>> for Incremental {
    fn from(value: RawVerdict) -> Self {
        Incremental(value.fresh_outputs())
    }
}

impl<'a> From<RawVerdict<'a>> for Total {
    fn from(value: RawVerdict<'a>) -> Self {
        Total {
            inputs: value.inputs(),
            unparameterized_outputs: value.unparameterized_outputs(),
            parameterized_outputs: value.parameterized_outputs(),
        }
    }
}

impl<'a> From<RawVerdict<'a>> for TriggerMessages {
    fn from(value: RawVerdict<'a>) -> Self {
        value.violated_trigger_messages()
    }
}

#[cfg(test)]
fn only_value(verdict: TotalIncremental) -> Option<TotalIncremental> {
    let TotalIncremental {
        inputs,
        outputs,
        trigger,
    } = verdict;
    let res = TotalIncremental {
        inputs,
        outputs: outputs
            .into_iter()
            .flat_map(|(oref, v)| {
                let v = v
                    .into_iter()
                    .filter(|v| matches!(v, Change::Value(_, _)))
                    .collect::<Vec<_>>();
                if v.is_empty() {
                    None
                } else {
                    Some((oref, v))
                }
            })
            .collect(),
        trigger,
    };
    if res.inputs.is_empty() && res.outputs.is_empty() {
        None
    } else {
        Some(res)
    }
}

#[cfg(test)]
pub(crate) fn verdicts_only_values(
    verdicts: Verdicts<TotalIncremental, RelativeFloat>,
) -> Verdicts<TotalIncremental, RelativeFloat> {
    let Verdicts { timed, ts, event } = verdicts;
    Verdicts {
        timed: timed
            .into_iter()
            .flat_map(|(ts, v)| only_value(v).map(|v| (ts, v)))
            .collect(),
        ts,
        event: only_value(event).unwrap_or_else(|| TotalIncremental {
            inputs: Vec::new(),
            outputs: Vec::new(),
            trigger: Vec::new(),
        }),
    }
}
