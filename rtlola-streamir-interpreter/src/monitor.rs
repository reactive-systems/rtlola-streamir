//! Module to define the api of the libary
use std::{collections::HashMap, marker::PhantomData, ops::Deref, time::Duration};

use bit_set::BitSet;
#[cfg(feature = "queries")]
use crossbeam::channel::Receiver;
use rtlola_io_plugins::{
    inputs::{EventFactory, EventFactoryError},
    outputs::{VerdictRepresentation, Verdicts},
    time::{OutputTimeRepresentation, TimeRepresentation},
    value::Value,
};
use rtlola_streamir::ir::StreamReference;

#[cfg(feature = "queries")]
use crate::queries::{QueryManager, QueryResult};
use crate::{
    closuregen::{statements::CompiledStmt, EvaluationContext, InstanceCollection},
    memory::Memory,
    schedule::{DeadlineEvent, Schedule},
    verdict::{RawVerdict, VerdictFactory},
};

pub(crate) type Time = Duration;

#[derive(Debug, Clone)]
/// Represents the input values of a single input event to the monitor.
///
/// Consists of a list of optional values, where None indicates that the input stream does not receive a new
/// value at that time.
/// The list is sorted according to the stream reference index.
pub(crate) struct Inputs(pub Vec<Option<Value>>);

impl From<Vec<Value>> for Inputs {
    fn from(value: Vec<Value>) -> Self {
        Inputs(
            value
                .into_iter()
                .map(|v| (v != Value::None).then_some(v))
                .collect(),
        )
    }
}

impl From<Inputs> for Vec<Value> {
    fn from(value: Inputs) -> Self {
        value
            .0
            .into_iter()
            .map(|v| v.unwrap_or(Value::None))
            .collect()
    }
}

impl From<Inputs> for Vec<Option<Value>> {
    fn from(value: Inputs) -> Self {
        value.0
    }
}

impl Deref for Inputs {
    type Target = Vec<Option<Value>>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Represents the main monitor struct holding the state of the monitor between evaluation cycles
pub struct Monitor<S, St, V, Vt> {
    /// Holds current and old values of streams and windows
    pub(crate) memory: Memory,
    /// The StreamIR statement evaluating the event-based fragment of the specification
    pub(crate) event_prog: CompiledStmt<Inputs>,
    /// The StreamIR statement evaluating the time-based fragment of the specification
    pub(crate) timed_prog: CompiledStmt<DeadlineEvent>,
    /// Marks inputs that received a new value during the current evaluation cycle
    pub(crate) fresh_inputs: BitSet,
    /// Marks (unparameterized) outputs which received a new value during the evaluation cycle
    pub(crate) fresh_outputs: BitSet,
    /// Marks (unparameterized) outputs which where spawned during the evaluation cycle
    pub(crate) spawned_streams: BitSet,
    /// Marks (unparameterized) outputs which where closed during the evaluation cycle
    pub(crate) closing_streams: BitSet,
    /// Marks (unparameterized) local-periodic outputs which where closed during the evaluation cycle
    pub(crate) closing_unparam_local: BitSet,
    /// Marks (parameterized) local-periodic outputs which where closed during the evaluation cycle
    pub(crate) closing_param_local: BitSet,
    /// Holds information about parameterized outputs (fresh, spawned, eval and close during current cycle)
    pub(crate) instances: Vec<InstanceCollection>,
    /// Holds the schedule for periodic stream evaluations
    pub(crate) schedule: Schedule,
    /// Constructs a verdict after each cycle
    pub(crate) verdict_factory: VerdictFactory,
    /// The source of the events
    pub(crate) source: S,
    /// The factory to convert the given time to the internal representation of the monitor
    pub(crate) source_time: St,
    /// The factory to convert the internal time to expected format
    pub(crate) verdict_time_factory: Vt,
    /// Maps the StreamReference to its Streamname
    pub(crate) sr2name: HashMap<StreamReference, String>,
    /// The representation of the output
    pub(crate) phantom: PhantomData<V>,

    /// Receives the results of the database queries
    #[cfg(feature = "queries")]
    pub(crate) query_queue: Option<Receiver<QueryResult>>,
    /// Manages the connection to the database
    #[cfg(feature = "queries")]
    pub(crate) interface: Option<QueryManager>,
    /// The time duration each cycle that is waited for query responses
    #[cfg(feature = "queries")]
    pub(crate) query_delay: Duration,
}

impl<S, St, V, Vt> std::fmt::Debug for Monitor<S, St, V, Vt> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Monitor")
            .field("memory", &self.memory)
            .finish()
    }
}

impl<S, St, V, Vt> Monitor<S, St, V, Vt>
where
    S: EventFactory,
    St: TimeRepresentation,
    V: VerdictRepresentation + for<'a> From<RawVerdict<'a>>,
    Vt: OutputTimeRepresentation + 'static,
{
    /// Update the monitor with a new event providing new values to input streams and returns the [Verdicts].
    ///
    /// The given `ts` is used to indicate the timestamp of the inputs.
    /// The function updates all periodic streams that are due since the last update up until (but not including) that timestamp.
    pub fn accept_event(
        &mut self,
        ev: S::Record,
        ts: St::InnerTime,
    ) -> Result<Verdicts<V, Vt>, EventFactoryError> {
        let ev: Inputs = self.source.get_event(ev)?.into();
        let ts = self.source_time.convert_from(ts);
        let timed_verdicts = self.eval_deadlines::<false>(ts);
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
        let event_verdict = V::create(RawVerdict {
            ctx: &ctx,
            factory: &self.verdict_factory,
        });
        let verdict = Verdicts {
            timed: timed_verdicts,
            ts: self.verdict_time_factory.convert_into(ts),
            event: event_verdict,
        };
        ctx.clear();
        Ok(verdict)
    }

    /// Updates all periodic streams that are due since the last update up until that timestamp and returns a list of [TotalIncremental] verdicts with
    /// the corresponding timestamps of evaluation.
    ///
    /// With `INCLUSIVE` being true, that timestamp is included, otherwise not.
    pub fn accept_time<const INCLUSIVE: bool>(
        &mut self,
        ts: St::InnerTime,
    ) -> Vec<(Vt::InnerTime, V)> {
        let ts = self.source_time.convert_from(ts);
        self.eval_deadlines::<INCLUSIVE>(ts)
    }

    /// Update all periodic streams that are due until the end time of the monitor.
    pub fn finish(&mut self, ts: St::InnerTime) -> Vec<(Vt::InnerTime, V)> {
        #[cfg(not(feature = "queries"))]
        return self.accept_time::<true>(ts);
        #[cfg(feature = "queries")]
        {
            let mut verdicts = self.accept_time::<true>(ts.clone());
            if let Some(manager) = self.interface.take() {
                manager.finish();
            }
            let ts = self.source_time.convert_from(ts);
            verdicts.extend(
                self.eval_queries::<true>(ts)
                    .into_iter()
                    .map(|v| (self.verdict_time_factory.convert_into(ts), v)),
            );
            verdicts
        }
    }
}

impl<S, St, V, Vt> Monitor<S, St, V, Vt>
where
    S: EventFactory,
    St: TimeRepresentation,
    V: VerdictRepresentation + for<'a> From<RawVerdict<'a>>,
    Vt: OutputTimeRepresentation + 'static,
{
    #[cfg(feature = "queries")]
    fn eval_queries<const WAIT: bool>(&mut self, ts: Time) -> Vec<V> {
        let Some(receiver) = self.query_queue.as_ref() else {
            return Vec::new();
        };

        let mut verdicts = Vec::new();
        while let Some(QueryResult::Result(i, value)) = if WAIT {
            receiver.recv().ok()
        } else {
            receiver.recv_timeout(self.query_delay).ok()
        } {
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

            ctx.fresh_inputs.insert(i);
            let mut inputs = vec![None; self.verdict_factory.num_inputs];
            inputs[i] = Some(value);
            self.event_prog.execute(&Inputs(inputs), &mut ctx);
            verdicts.push(V::create(RawVerdict {
                ctx: &ctx,
                factory: &self.verdict_factory,
            }));
            ctx.clear();
        }
        verdicts
    }

    fn eval_deadlines<const INCLUSIVE: bool>(&mut self, ts: Time) -> Vec<(Vt::InnerTime, V)> {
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
                self.verdict_time_factory.convert_into(deadline.ts),
                V::create(RawVerdict {
                    ctx: &ctx,
                    factory: &self.verdict_factory,
                }),
            ));
            ctx.clear();
        }

        #[cfg(feature = "queries")]
        verdicts.extend(
            self.eval_queries::<false>(ts)
                .into_iter()
                .map(|v| (self.verdict_time_factory.convert_into(ts), v)),
        );

        verdicts
    }
}

impl<S, St, V, Vt> Monitor<S, St, V, Vt>
where
    S: EventFactory,
    St: TimeRepresentation,
    V: VerdictRepresentation + for<'a> From<RawVerdict<'a>>,
    Vt: OutputTimeRepresentation + 'static,
{
    /// Returns the name of the stream
    pub fn name(&self, sr: StreamReference) -> Option<&str> {
        self.sr2name.get(&sr).map(|x| x.as_str())
    }
}
