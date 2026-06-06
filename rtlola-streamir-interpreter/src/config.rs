//! Module to configure a [Monitor]
use std::{
    marker::PhantomData,
    time::{Duration, SystemTime},
};

use bit_set::BitSet;
use rtlola_io_plugins::{
    inputs::{EventFactory, EventFactoryError},
    outputs::VerdictRepresentation,
    time::{OutputTimeRepresentation, TimeRepresentation},
};
use rtlola_streamir::{
    formatter::statements::StmtFormatter,
    ir::{StreamIr, Type},
    optimize,
    rewrite_rules::FastGuards,
};
use thiserror::Error;

use crate::{
    closuregen::{Closuregen, InstanceCollection},
    monitor::{Inputs, Monitor},
    queries::{OpenDatabaseError, PrepareQueryError, QueryInterface, QueryManager},
    schedule::{DeadlineEvent, Schedule},
    verdict::{RawVerdict, VerdictFactory},
};
pub mod builder;
pub mod error;

#[derive(Debug)]
/// A configuration for a [Monitor]
pub struct Config<
    S: EventFactory,
    St: TimeRepresentation,
    V: VerdictRepresentation + for<'a> From<RawVerdict<'a>>,
    Vt: OutputTimeRepresentation,
    I,
> {
    /// The representation of the specification as [StreamIr]
    ir: StreamIr,
    /// The input type of the monitor
    event_factory: PhantomData<S>,
    /// The time format of the input
    source_time: PhantomData<St>,
    /// The output type of the monitor
    verdict_representation: PhantomData<V>,
    /// The time format of the output
    output_time_representation: PhantomData<Vt>,
    /// The start time to assume
    pub start_time: Option<SystemTime>,

    connection: Option<String>,
    interface: PhantomData<I>,
    query_delay: Duration,
}

impl<S, St, V, Vt, Qi> Config<S, St, V, Vt, Qi>
where
    S: EventFactory,
    St: TimeRepresentation,
    V: VerdictRepresentation + for<'a> From<RawVerdict<'a>>,
    Vt: OutputTimeRepresentation + 'static,
    Qi: QueryInterface,
{
    /// Transformes the configuration into a [Monitor] using the provided data to setup the input source
    pub fn monitor_with_data(
        self,
        data: S::CreationData,
    ) -> Result<Monitor<S, St, V, Vt, Qi>, BuildMonitorError> {
        Monitor::build(self, data)
    }

    /// Transformes the configuration into a [Monitor]
    pub fn monitor(self) -> Result<Monitor<S, St, V, Vt, Qi>, BuildMonitorError>
    where
        S: EventFactory<CreationData = ()>,
    {
        Monitor::build(self, ())
    }
}

#[derive(Error, Debug)]
/// An error that can happen when building the monitor
pub enum BuildMonitorError {
    #[error("Error while building query interface")]
    /// There is an error preparing the query interface
    QueryInterface(#[from] PrepareQueryError),
    #[error("Error while building event factory")]
    /// There is an error with the event factory
    EventFactory(#[from] EventFactoryError),
    #[error("Error opening the database")]
    /// There is an error opening a database
    OpenDatabase(#[from] OpenDatabaseError),
    #[error("Faulty query status annotation")]
    /// There is an error with the tags on the query status stream
    InvalidQueryStatus(&'static str),
}

impl<S, St, V, Vt, Qi> Monitor<S, St, V, Vt, Qi>
where
    S: EventFactory,
    St: TimeRepresentation,
    V: VerdictRepresentation + for<'a> From<RawVerdict<'a>>,
    Vt: OutputTimeRepresentation + 'static,
    Qi: QueryInterface,
{
    /// Construct a new monitor for the given StreamIR
    ///
    /// Performs partial evaluation to split the IR into event-based and time-based fragment,
    /// and performs JIT compilation of both parts.
    pub(crate) fn build(
        config: Config<S, St, V, Vt, Qi>,
        data: S::CreationData,
    ) -> Result<Self, BuildMonitorError> {
        let Config {
            ir,
            start_time,
            connection,
            ..
        } = config;
        let ir = optimize(ir, vec![Box::new(FastGuards)]).unwrap();
        let schedule = Schedule::new(&ir);
        let verdict_factory = VerdictFactory::new(&ir);
        let sr2name = ir
            .streams()
            .map(|sr| (sr, ir.name(sr).to_string()))
            .collect();
        let num_inputs = ir.num_inputs();
        let num_parameterized_outputs = ir.parameterized_outputs().count();
        let num_unparameterized_outputs = ir.num_outputs() - num_parameterized_outputs;
        let input_map = ir
            .inputs()
            .map(|i| {
                (
                    ir.name(rtlola_streamir::ir::StreamReference::In(i))
                        .to_string(),
                    i,
                )
            })
            .collect();

        // Partially evaluate the StreamIR for the event-based fragment
        let (event_based, time_based) = rtlola_streamir::split(ir).unwrap();

        let StreamIr {
            stmt,
            sr2memory,
            wref2window,
            lref2lfreq,
            stream_tags,
            ..
        } = event_based;

        let query_status_stream = stream_tags
            .iter()
            .find_map(|(sr, tags)| tags.get("query_status").map(|s| (sr, s)));
        let query_status_stream = if let Some((sr, value)) = query_status_stream {
            if value.is_some() {
                return Err(BuildMonitorError::InvalidQueryStatus(
                    "The query status tag can not have an associated value",
                ));
            }
            if sr.is_output() {
                return Err(BuildMonitorError::InvalidQueryStatus(
                    "The query status tag was annotated to an output",
                ));
            }
            if sr2memory[sr].ty != Type::Tuple(vec![Type::QueryId, Type::QueryStatus]) {
                return Err(BuildMonitorError::InvalidQueryStatus(
                    "The query status tag did not have the correct type",
                ));
            }
            Some(sr.in_ix())
        } else {
            None
        };

        let (manager, queue) = if let Some(connection) = connection {
            let (manager, queue) = QueryManager::new(connection, query_status_stream)?;
            (Some(manager), Some(queue))
        } else {
            (None, None)
        };

        // compile the event-based fragment using JIT compilation
        let event_clouregen = Closuregen::<Inputs, Qi>::new(
            sr2memory,
            wref2window,
            lref2lfreq,
            schedule.static_schedule.clone(),
            manager,
        );
        let event_prog = event_clouregen.stmt(stmt);

        let StreamIr {
            stmt,
            sr2memory: timed_sr2memory,
            ..
        } = time_based;

        // The optimizations should not change the memory differently for timed- and event-based parts
        assert_eq!(event_clouregen.sr2memory, timed_sr2memory);
        // So we just reuse the old StreamIR information for compilating the time-based fragment
        let timed_closuregen = event_clouregen.with_event::<DeadlineEvent>();
        let timed_prog = timed_closuregen.stmt(stmt);
        // And construct the memory (for the time-based fragment, but the memory information is identical to the event-based fragment).
        let memory = timed_closuregen.memory();
        let manager = timed_closuregen.query_manager;

        let fresh_inputs = BitSet::with_capacity(num_inputs);
        let fresh_outputs = BitSet::with_capacity(num_unparameterized_outputs);
        let spawned_streams = BitSet::with_capacity(num_unparameterized_outputs);
        let closing_streams = BitSet::with_capacity(num_unparameterized_outputs);
        let closing_unparam_local = BitSet::with_capacity(num_unparameterized_outputs);
        let closing_param_local = BitSet::with_capacity(num_parameterized_outputs);
        let instances = (0..num_parameterized_outputs)
            .map(|_| InstanceCollection::new())
            .collect();

        let source = S::new(input_map, data)?;
        let mut source_time = St::default();
        let mut verdict_time_factory = Vt::default();
        let st = source_time.init_start_time(start_time);
        verdict_time_factory.set_start_time(st);

        Ok(Self {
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
            phantom: PhantomData,
            source,
            source_time,
            verdict_time_factory,
            sr2name,
            query_queue: queue,
            interface: manager,
            query_delay: config.query_delay,
        })
    }
}
