use std::{fs::File, time::Duration};

use bit_set::BitSet;
use closuregen::{statements::CompiledStmt, Closuregen, EvaluationContext, InstanceCollection};
use memory::Memory;
use schedule::{DeadlineEvent, Schedule};
use std::io::Write;
use streamir_lib::{
    formatter::statements::StmtFormatter,
    ir::StreamIr,
    optimize, optimize_all,
    rewrite_rules::{
        EvaluateGuards, FastGuards, RemoveIfs, RemoveShift, RemoveSkip, SimplifyGuard,
    },
};
use value::Value;
use verdict::{TotalIncremental, Verdict, VerdictFactory};

mod closuregen;
pub mod csv;
mod memory;
mod schedule;
#[cfg(test)]
mod tests;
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
    closing_unparam_local: BitSet,
    closing_param_local: BitSet,
    instances: Vec<InstanceCollection>,
    schedule: Schedule,
    verdict_factory: VerdictFactory,
}

impl Monitor {
    pub fn build(ir: StreamIr, optimized: bool) -> Self {
        let schedule = Schedule::new(&ir);
        let verdict_factory = VerdictFactory::new(&ir);
        let num_inputs = ir.num_inputs();
        let num_outputs = ir.num_outputs();

        let event_based = optimize(
            ir.clone(),
            vec![
                Box::new(EvaluateGuards::only_event_based()),
                Box::new(SimplifyGuard),
                Box::new(RemoveIfs),
                Box::new(RemoveSkip),
            ],
        )
        .unwrap();
        let event_based = if optimized {
            optimize_all(event_based).unwrap()
        } else {
            // To be able to compare to the old interpreter, we always want fast guards
            optimize(event_based, vec![Box::new(FastGuards)]).unwrap()
        };

        let StreamIr {
            stmt,
            sr2memory,
            wref2window,
            lref2lfreq,
            ..
        } = event_based;

        let event_clouregen = Closuregen::<Inputs>::new(
            sr2memory,
            wref2window,
            lref2lfreq,
            schedule.static_schedule.clone(),
        );
        let event_prog = event_clouregen.stmt(stmt);

        let time_based = optimize(
            ir,
            vec![
                Box::new(EvaluateGuards::only_time_based()),
                Box::new(SimplifyGuard),
                Box::new(RemoveIfs),
                Box::new(RemoveSkip),
            ],
        )
        .unwrap();
        let time_based = if optimized {
            optimize_all(time_based).unwrap()
        } else {
            // To be able to compare to the old interpreter, we always want fast guards
            optimize(time_based, vec![Box::new(FastGuards)]).unwrap()
        };

        let StreamIr {
            stmt,
            sr2memory: timed_sr2memory,
            ..
        } = time_based;
        // The optimizations should not change the memory differently for timed- and event-based parts
        assert_eq!(event_clouregen.sr2memory, timed_sr2memory);
        // So we just reuse the old StreamIR information
        let timed_closuregen = event_clouregen.with_event::<DeadlineEvent>();
        let timed_prog = timed_closuregen.stmt(stmt);
        let memory = timed_closuregen.memory();

        let fresh_inputs = BitSet::with_capacity(num_inputs);
        let fresh_outputs = BitSet::with_capacity(num_outputs);
        let spawned_streams = BitSet::with_capacity(num_outputs);
        let closing_streams = BitSet::with_capacity(num_outputs);
        let closing_unparam_local = BitSet::with_capacity(num_outputs);
        let closing_param_local = BitSet::with_capacity(num_outputs);
        let instances = (0..num_outputs)
            .map(|_| InstanceCollection::new())
            .collect();

        Self {
            memory,
            event_prog,
            timed_prog,
            fresh_inputs,
            fresh_outputs,
            spawned_streams,
            closing_streams,
            closing_unparam_local,
            closing_param_local,
            instances,
            schedule,
            verdict_factory,
        }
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
            &mut self.closing_param_local,
            &mut self.closing_unparam_local,
            &mut self.instances,
            &mut self.schedule,
        );
        for (i, input) in ev.0.iter().enumerate() {
            if input.is_some() {
                ctx.fresh_inputs.insert(i);
            }
        }
        self.event_prog.execute(&ev, &mut ctx);
        let event_verdict = TotalIncremental::create(&mut ctx, &self.verdict_factory);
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
                &mut self.closing_param_local,
                &mut self.closing_unparam_local,
                &mut self.instances,
                &mut self.schedule,
            );
            self.timed_prog.execute(&deadline, &mut ctx);
            verdicts.push((
                deadline.ts,
                TotalIncremental::create(&mut ctx, &self.verdict_factory),
            ));
            ctx.clear();
        }
        verdicts
    }

    pub fn finish(&mut self, ts: Time) -> Vec<(Time, TotalIncremental)> {
        self.accept_time::<true>(ts)
    }
}
