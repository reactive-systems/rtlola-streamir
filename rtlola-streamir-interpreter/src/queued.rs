use crossbeam::channel::{
    unbounded, ReadyTimeoutError, Receiver, Select, Sender, TryRecvError,
};
use std::{
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use rtlola_io_plugins::{
    inputs::{EventFactory, EventFactoryError},
    outputs::{VerdictRepresentation, Verdicts},
    time::{OutputTimeRepresentation, TimeRepresentation},
};
use thiserror::Error;

use crate::{config::Config, monitor::Monitor, queries::QueryInterface, verdict::RawVerdict};

#[derive(Debug)]
pub struct QueuedMonitor<T: TimeRepresentation, E: EventFactory> {
    input_queue: Sender<WorkItem<T, E>>,
    handle: JoinHandle<Result<(), QueuedMonitorError>>,
}

/// A verdict sent by the [QueuedMonitor], tagged with what caused it.
///
/// Use [AsRef] to get the verdict and [QueuedVerdict::ts] to get its time without matching on
/// the variants.
#[derive(Debug, Clone)]
pub enum QueuedVerdict<T, V> {
    /// The verdict of an event, at the time of the event.
    Event(T, V),
    /// The verdict of the periodic streams, at the deadline at which they were evaluated.
    Timed(T, V),
}

impl<T, V> QueuedVerdict<T, V> {
    /// The time of the verdict.
    pub fn ts(&self) -> &T {
        match self {
            Self::Event(ts, _) | Self::Timed(ts, _) => ts,
        }
    }

    /// Splits the verdict into its time and the verdict itself, dropping the tag.
    pub fn into_parts(self) -> (T, V) {
        match self {
            Self::Event(ts, verdict) | Self::Timed(ts, verdict) => (ts, verdict),
        }
    }
}

impl<T, V> AsRef<V> for QueuedVerdict<T, V> {
    fn as_ref(&self) -> &V {
        match self {
            Self::Event(_, verdict) | Self::Timed(_, verdict) => verdict,
        }
    }
}

enum WorkItem<T: TimeRepresentation, E: EventFactory> {
    Start,
    Event(T::InnerTime, E::Record),
}

#[derive(Error, Debug)]
pub enum QueuedMonitorError {
    #[error("An event was send before the monitor was started")]
    EventBeforeStart,
    #[error("The monitor was started more than once")]
    StartedTwice,
    #[error("Error sending new work item")]
    SendError,
    #[error("The queued monitor has crashed")]
    WorkerCrashed,
    #[error("An event factory error occured")]
    EventFactory(#[from] EventFactoryError),
}

struct Worker<
    S: EventFactory,
    St: TimeRepresentation,
    V: VerdictRepresentation,
    Vt: OutputTimeRepresentation,
    Qi: QueryInterface,
> {
    input_queue: Receiver<WorkItem<St, S>>,
    output_queue: Sender<QueuedVerdict<Vt::InnerTime, V>>,
    monitor: Monitor<S, St, V, Vt, Qi>,
}

impl<S, St, V, Vt, Qi> Worker<S, St, V, Vt, Qi>
where
    S: EventFactory,
    St: TimeRepresentation,
    V: VerdictRepresentation,
    Vt: OutputTimeRepresentation,
    Qi: QueryInterface,
{
    fn wait_for_start(&self) -> Result<Instant, QueuedMonitorError> {
        match self.input_queue.recv() {
            Ok(WorkItem::Start) => Ok(Instant::now()),
            Ok(WorkItem::Event(_, _)) => Err(QueuedMonitorError::EventBeforeStart),
            Err(_) => todo!(),
        }
    }
}

impl<S, St, V, Vt, Qi> Worker<S, St, V, Vt, Qi>
where
    S: EventFactory,
    St: TimeRepresentation,
    V: VerdictRepresentation + for<'a> From<RawVerdict<'a>>,
    Vt: OutputTimeRepresentation,
    Qi: QueryInterface,
{
    fn run(mut self) -> Result<(), QueuedMonitorError> {
        let start_time = self.wait_for_start()?;
        let mut wait_time = Duration::new(0, 0);

        let mut sel = Select::new();
        sel.recv(&self.input_queue);
        let query_queue = self.monitor.query_queue.clone();
        if let Some(queue) = query_queue.as_ref() {
            sel.recv(queue);
        }

        loop {
            let (timed, event) = match sel.ready_timeout(wait_time) {
                Ok(0) => match self.input_queue.try_recv() {
                    Ok(WorkItem::Event(ts, event)) => {
                        let Verdicts { timed, ts, event } = self.monitor.accept_event(event, ts)?;
                        (timed, Some((ts, event)))
                    }
                    Ok(WorkItem::Start) => {
                        return Err(QueuedMonitorError::StartedTwice);
                    }
                    Err(TryRecvError::Empty) => {
                        panic!("We should be the only ones consuming from this channel")
                    }
                    Err(TryRecvError::Disconnected) => {
                        return Ok(());
                    }
                },
                Ok(1..) | Err(ReadyTimeoutError) => {
                    let verdict = self.monitor.accept_time::<true>(
                        self.monitor.source_time.convert_into(start_time.elapsed()),
                    );
                    (verdict, None)
                }
            };
            for (ts, verdict) in timed {
                self.output_queue
                    .send(QueuedVerdict::Timed(ts, verdict))
                    .unwrap();
            }
            if let Some((ts, verdict)) = event {
                self.output_queue
                    .send(QueuedVerdict::Event(ts, verdict))
                    .unwrap()
            }

            let dynamic_deadline = self.monitor.schedule.dynamic_schedule.peek_time();
            let static_deadline = self
                .monitor
                .schedule
                .static_schedule
                .as_ref()
                .map(|s| s.peek_time());
            wait_time = dynamic_deadline
                .into_iter()
                .chain(static_deadline)
                .min()
                .map(|dl| dl - start_time.elapsed())
                .unwrap_or_else(|| Duration::new(1000, 0));
        }
    }
}

impl<S, St, V, Vt, Qi> Config<S, St, V, Vt, Qi>
where
    S: EventFactory + Send + 'static,
    St: TimeRepresentation,
    V: VerdictRepresentation + for<'a> From<RawVerdict<'a>> + Send + 'static,
    Vt: OutputTimeRepresentation,
    Qi: QueryInterface,
{
    /// Turn the monitor into a queued monitor which automatically evaluates periodic output streams and sends verdicts to a queue
    pub fn into_queued(
        self,
        init_data: S::CreationData,
    ) -> (
        QueuedMonitor<St, S>,
        Receiver<QueuedVerdict<Vt::InnerTime, V>>,
    ) {
        let (input_sender, input_receiver) = unbounded();
        let (verdict_sender, verdict_receiver) = unbounded();

        let handle = thread::spawn(move || {
            let monitor = self.monitor_with_data(init_data).unwrap();
            let worker = Worker {
                input_queue: input_receiver,
                output_queue: verdict_sender,
                monitor,
            };
            worker.run()
        });

        let queued_monitor = QueuedMonitor {
            input_queue: input_sender,
            handle,
        };

        (queued_monitor, verdict_receiver)
    }
}

impl<T: TimeRepresentation, E: EventFactory> QueuedMonitor<T, E> {
    pub fn accept_event(
        &self,
        event: E::Record,
        ts: T::InnerTime,
    ) -> Result<(), QueuedMonitorError> {
        self.input_queue
            .send(WorkItem::Event(ts, event))
            .map_err(|_| QueuedMonitorError::SendError)
    }

    pub fn start(&self) -> Result<(), QueuedMonitorError> {
        self.input_queue
            .send(WorkItem::Start)
            .map_err(|_| QueuedMonitorError::SendError)
    }

    pub fn end(self) -> Result<(), QueuedMonitorError> {
        let Self {
            input_queue,
            handle,
        } = self;
        drop(input_queue);
        handle
            .join()
            .map_err(|_| QueuedMonitorError::WorkerCrashed)?
    }
}
