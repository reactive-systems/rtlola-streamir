//! Contains the representation returned by the monitor after evaluating one evaluation cycle.
//! Contains the newly computed stream values and triggers.

use std::collections::HashMap;

#[cfg(test)]
use rtlola_io_plugins::outputs::Verdicts;
use rtlola_io_plugins::outputs::{Change, TotalIncremental};
use rtlola_io_plugins::rtlola_frontend::mir::TriggerReference;
#[cfg(test)]
use rtlola_io_plugins::time::RelativeFloat;
use rtlola_streamir::ir::{OutputReference, StreamIr};

use crate::closuregen::{EvaluationContext, InstanceCollection};

#[derive(Debug, Clone)]
pub(crate) struct VerdictFactory {
    num_outputs: usize,
    static_outputs: HashMap<usize, OutputReference>,
    dynamic_outputs: HashMap<usize, OutputReference>,
    parameterized_outputs: HashMap<usize, OutputReference>,
    triggers: HashMap<OutputReference, TriggerReference>,
}

impl VerdictFactory {
    pub(crate) fn new(ir: &StreamIr) -> Self {
        Self {
            num_outputs: ir.num_outputs(),
            static_outputs: ir
                .static_outputs()
                .map(|sr| (sr.unparameterized_idx(), sr))
                .collect(),
            dynamic_outputs: ir
                .dynamic_outputs()
                .map(|sr| (sr.unparameterized_idx(), sr))
                .collect(),
            parameterized_outputs: ir
                .parameterized_outputs()
                .map(|sr| (sr.parameterized_idx(), sr))
                .collect(),
            triggers: ir.triggers.clone(),
        }
    }
}

pub(crate) struct RawVerdict<'a> {
    pub ctx: &'a EvaluationContext<'a>,
    pub factory: &'a VerdictFactory,
}

impl rtlola_io_plugins::outputs::RawVerdict for RawVerdict<'_> {}

impl<'a> From<RawVerdict<'a>> for TotalIncremental {
    fn from(RawVerdict { ctx: data, factory }: RawVerdict) -> Self {
        let inputs = data
            .fresh_inputs
            .iter()
            .map(|i| (i, data.memory.get_input_value(i, 0)))
            .collect();

        let mut outputs = Vec::with_capacity(factory.num_outputs);
        let mut trigger = Vec::new();

        for (&idx, &sr) in &factory.static_outputs {
            if data.fresh_outputs.contains(idx) {
                outputs.push((
                    sr,
                    vec![Change::Value(None, data.memory.get_output_value(idx, 0))],
                ));
                if let Some(idx) = factory.triggers.get(&sr) {
                    trigger.push(*idx);
                }
            }
        }

        for (&idx, &sr) in &factory.dynamic_outputs {
            let mut res = Vec::with_capacity(data.fresh_outputs.len());
            if data.fresh_outputs.contains(idx) {
                res.push(Change::Value(None, data.memory.get_output_value(idx, 0)));
                if let Some(idx) = factory.triggers.get(&sr) {
                    trigger.push(*idx);
                }
            }
            if data.spawned_streams.contains(idx) {
                res.push(Change::Spawn(Vec::new()));
            }
            if data.closing_streams.contains(idx) {
                res.push(Change::Close(Vec::new()));
            }
            if !res.is_empty() {
                outputs.push((sr, res))
            }
        }
        for (&idx, &sr) in &factory.parameterized_outputs {
            let InstanceCollection {
                spawned,
                eval,
                closed,
            } = &data.instances[idx];

            let mut res = Vec::with_capacity(eval.len() + 2);
            let mut evaluated = false;

            if let Some(spawned) = spawned {
                let spawned = (**spawned).clone();
                res.push(Change::Spawn(spawned))
            }
            for eval in eval {
                let v = data.memory.get_output_instance_value(idx, eval, 0);
                let instance = (**eval).clone();
                res.push(Change::Value(Some(instance), v));
                evaluated = true;
            }
            for close in closed {
                let close = (**close).clone();
                res.push(Change::Close(close));
            }
            if !res.is_empty() {
                outputs.push((sr, res))
            }
            if evaluated {
                if let Some(idx) = factory.triggers.get(&sr) {
                    trigger.push(*idx)
                }
            }
        }

        TotalIncremental {
            inputs,
            outputs,
            trigger,
        }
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
