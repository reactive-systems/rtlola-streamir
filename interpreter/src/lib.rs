use std::time::Duration;

use bit_set::BitSet;
use closuregen::{statements::CompiledStmt, EvaluationContext, InstanceCollection};
use memory::Memory;
use schedule::{DeadlineEvent, Schedule};
use streamir_lib::ir::StreamIr;
use value::Value;
use verdict::{TotalIncremental, Verdict};

mod closuregen;
mod memory;
mod schedule;
mod value;
mod verdict;

type Time = Duration;

#[derive(Debug, Clone)]
pub struct Inputs(Vec<Option<Value>>);

pub struct Monitor {
    memory: Memory,
    event_prog: CompiledStmt<Inputs>,
    timed_prog: CompiledStmt<DeadlineEvent>,
    fresh_inputs: BitSet,
    fresh_outputs: BitSet,
    spawned_streams: BitSet,
    closing_streams: BitSet,
    instances: Vec<InstanceCollection>,
    schedule: Schedule,
}

impl Monitor {
    pub fn build(_ir: StreamIr) -> Self {
        todo!()
    }

    pub fn accept_event(&mut self, ev: Inputs, ts: Time) -> Verdict {
        let timed_verdicts = self.accept_time::<false>(ts);
        let mut ctx = EvaluationContext::new(
            ts,
            &mut self.memory,
            &mut self.fresh_inputs,
            &mut self.fresh_outputs,
            &mut self.spawned_streams,
            &mut self.closing_streams,
            &mut self.instances,
            &mut self.schedule,
        );
        for (i, input) in ev.0.iter().enumerate() {
            if input.is_some() {
                ctx.fresh_inputs.insert(i);
            }
        }
        self.event_prog.execute(&ev, &mut ctx);
        let event_verdict = TotalIncremental::create(&mut ctx);
        let verdict = Verdict {
            timed: timed_verdicts,
            ts,
            event: event_verdict,
        };
        ctx.clear();
        verdict
    }

    pub fn accept_time<const INCLUSIVE: bool>(
        &mut self,
        ts: Time,
    ) -> Vec<(Time, TotalIncremental)> {
        let mut verdicts = Vec::new();

        while let Some(deadline) = self.schedule.next::<INCLUSIVE>(ts) {
            let mut ctx = EvaluationContext::new(
                deadline.ts,
                &mut self.memory,
                &mut self.fresh_inputs,
                &mut self.fresh_outputs,
                &mut self.spawned_streams,
                &mut self.closing_streams,
                &mut self.instances,
                &mut self.schedule,
            );
            self.timed_prog.execute(&deadline, &mut ctx);
            verdicts.push((deadline.ts, TotalIncremental::create(&mut ctx)));
            ctx.clear();
        }
        verdicts
    }

    pub fn finish(&mut self, ts: Time) -> Vec<(Time, TotalIncremental)> {
        self.accept_time::<true>(ts)
    }
}
