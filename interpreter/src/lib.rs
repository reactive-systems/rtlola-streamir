use std::time::Duration;

use bit_set::BitSet;
use closuregen::{statements::CompiledStmt, Closuregen, EvaluationContext, InstanceCollection};
use memory::Memory;
use schedule::{DeadlineEvent, Schedule};
use streamir_lib::{
    formatter::statements::StmtFormatter, ir::StreamIr, optimize, optimize_all,
    rewrite_rules::EvaluateGuards,
};
use value::Value;
use verdict::{TotalIncremental, Verdict, VerdictFacotory};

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
    verdict_factory: VerdictFacotory,
}

impl Monitor {
    pub fn build(ir: StreamIr, optimized: bool) -> Self {
        let event_based = optimize(
            ir.clone(),
            vec![Box::new(EvaluateGuards::only_event_based())],
        )
        .unwrap();
        let event_based = if optimized {
            optimize_all(event_based).unwrap()
        } else {
            event_based
        };
        let StreamIr {
            stmt,
            sr2memory,
            wref2window,
            lref2lfreq,
            livetime_equivalences,
        } = event_based;
        let event_clouregen =
            Closuregen::<Inputs>::new(sr2memory, wref2window, lref2lfreq, todo!());
        let event_prog = event_clouregen.stmt(stmt);

        let time_based = optimize(ir, vec![Box::new(EvaluateGuards::only_time_based())]).unwrap();
        let time_based = if optimized {
            optimize_all(time_based).unwrap()
        } else {
            time_based
        };
        let StreamIr {
            stmt,
            sr2memory,
            wref2window,
            lref2lfreq,
            livetime_equivalences,
        } = time_based;
        let timed_closuregen =
            Closuregen::<DeadlineEvent>::new(sr2memory, wref2window, lref2lfreq, todo!());
        let timed_prog = timed_closuregen.stmt(stmt);

        Self {
            memory: todo!(),
            event_prog,
            timed_prog,
            fresh_inputs: todo!(),
            fresh_outputs: todo!(),
            spawned_streams: todo!(),
            closing_streams: todo!(),
            instances: todo!(),
            schedule: todo!(),
            verdict_factory: todo!(),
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
