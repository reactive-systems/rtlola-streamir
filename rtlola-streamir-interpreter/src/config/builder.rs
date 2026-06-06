//! Module to describe the [ConfigBuilder]
use std::time::Duration;
use std::{marker::PhantomData, path::PathBuf, time::SystemTime};

use rtlola_io_plugins::inputs::{
    ArrayFactory, EventFactory, InputMap, MappedFactory, VectorFactory,
};
use rtlola_io_plugins::outputs::VerdictRepresentation;
use rtlola_io_plugins::rtlola_frontend::{self, RtLolaMir};
use rtlola_io_plugins::time::{
    OutputTimeRepresentation, RealTime, RelativeFloat, TimeRepresentation,
};
use rtlola_io_plugins::value::Value;
use rtlola_io_plugins::{CondDeserialize, CondSerialize};
use rtlola_streamir::ir::StreamIr;
use rtlola_streamir::rewrite_rules::RewriteRule;

use crate::config::error::BuilderError;
use crate::config::Config;
use crate::queries::sqlite::SqliteDatabase;
use crate::queries::QueryInterface;
use crate::verdict::RawVerdict;

#[derive(Debug, Clone, Copy)]
/// Indication that the [StreamIr] is missing in the [ConfigBuilder]
pub struct MissingIR;
#[derive(Debug, Clone, Copy)]
/// Indication that the representation of the inputtime is missing in the [ConfigBuilder]
pub struct MissingInputTimeRepresentation;
#[derive(Debug, Clone, Copy)]
/// Indication that the [EventFactory] is missing in the [ConfigBuilder]
pub struct MissingEventFactory;

#[derive(Debug, Clone, Copy)]
/// Indication that the [VerdictRepresentation] is missing in the [ConfigBuilder]
pub struct MissingVerdictRepresentation;
/// Indication that the [QueryInterface] is missing in the [ConfigBuilder]

/// ConfigBuilder to build a [Config] for a [Monitor]
#[derive(Debug)]
pub struct ConfigBuilder<
    Ir,
    SourceTime,
    EventFactory,
    VerdictRepresentation,
    Ot: OutputTimeRepresentation,
    Qi,
> {
    ir: Ir,
    source_time: PhantomData<SourceTime>,
    event_factory: PhantomData<EventFactory>,
    verdict_representation: PhantomData<VerdictRepresentation>,
    output_time_representation: PhantomData<Ot>,
    start_time: Option<SystemTime>,
    connection: Option<String>,
    interface: PhantomData<Qi>,
    query_delay: Duration,
}

impl
    ConfigBuilder<
        MissingIR,
        MissingInputTimeRepresentation,
        MissingEventFactory,
        MissingVerdictRepresentation,
        RelativeFloat,
        SqliteDatabase,
    >
{
    /// Builds a new [ConfigBuilder].
    pub fn new() -> Self {
        Self {
            ir: MissingIR,
            source_time: PhantomData,
            event_factory: PhantomData,
            verdict_representation: PhantomData,
            output_time_representation: PhantomData,
            start_time: None,
            connection: None,
            interface: PhantomData,
            query_delay: Duration::new(0, 0),
        }
    }

    /// Sets the start time of the execution.
    pub fn start_time(mut self, time: SystemTime) -> Self {
        self.start_time = Some(time);
        self
    }
}

impl Default
    for ConfigBuilder<
        MissingIR,
        MissingInputTimeRepresentation,
        MissingEventFactory,
        MissingVerdictRepresentation,
        RelativeFloat,
        SqliteDatabase,
    >
{
    fn default() -> Self {
        Self::new()
    }
}

impl<SourceTime, EventFactory, VerdictRepresentation, Ot: OutputTimeRepresentation, Qi>
    ConfigBuilder<MissingIR, SourceTime, EventFactory, VerdictRepresentation, Ot, Qi>
{
    /// Use an existing [StreamIr] with the configuration
    pub fn with_stream_ir(
        self,
        ir: StreamIr,
    ) -> ConfigBuilder<StreamIr, SourceTime, EventFactory, VerdictRepresentation, Ot, Qi> {
        let ConfigBuilder {
            ir: _,
            source_time,
            event_factory,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        } = self;
        ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        }
    }

    /// Use an existing [RtLolaMir] with the configuration
    pub fn with_ir(
        self,
        ir: RtLolaMir,
    ) -> Result<
        ConfigBuilder<StreamIr, SourceTime, EventFactory, VerdictRepresentation, Ot, Qi>,
        BuilderError,
    > {
        let streamir: StreamIr = ir.try_into()?;
        Ok(self.with_stream_ir(streamir))
    }

    /// Read the specification from a [ParserConfig](rtlola_frontend::ParserConfig).
    pub fn with_parser_config(
        self,
        config: rtlola_frontend::ParserConfig,
    ) -> Result<
        ConfigBuilder<StreamIr, SourceTime, EventFactory, VerdictRepresentation, Ot, Qi>,
        BuilderError,
    > {
        let ir = rtlola_frontend::parse(&config)?;
        self.with_ir(ir)
    }

    /// Read the specification from a file at the given path.
    pub fn spec_file(
        self,
        path: PathBuf,
    ) -> Result<
        ConfigBuilder<StreamIr, SourceTime, EventFactory, VerdictRepresentation, Ot, Qi>,
        BuilderError,
    > {
        let config = rtlola_frontend::ParserConfig::from_path(path)?;
        self.with_parser_config(config)
    }

    /// Read the specification from the given string.
    pub fn spec_str(
        self,
        spec: &str,
    ) -> Result<
        ConfigBuilder<StreamIr, SourceTime, EventFactory, VerdictRepresentation, Ot, Qi>,
        BuilderError,
    > {
        let config = rtlola_frontend::ParserConfig::for_string(spec.to_string());
        self.with_parser_config(config)
    }
}

impl<SourceTime, EventFactory, VerdictRepresentation, Ot: OutputTimeRepresentation, Qi>
    ConfigBuilder<StreamIr, SourceTime, EventFactory, VerdictRepresentation, Ot, Qi>
{
    /// Returns the a reference to the [StreamIr]
    pub fn stream_ir(&self) -> &StreamIr {
        &self.ir
    }
    /// Optimzes the [StreamIr] with the given [RewriteRules]
    pub fn optimize(mut self, rules: Vec<Box<dyn RewriteRule>>) -> Result<Self, BuilderError> {
        self.ir = rtlola_streamir::optimize(self.ir, rules)?;
        Ok(self)
    }

    /// Optimzes the [StreamIr] with all [RewriteRules]
    pub fn optimize_all(mut self) -> Result<Self, BuilderError> {
        self.ir = rtlola_streamir::optimize_all(self.ir)?;
        Ok(self)
    }
}

impl<Ir, EventFactory, VerdictRepresentation, Ot: OutputTimeRepresentation, Qi>
    ConfigBuilder<Ir, MissingInputTimeRepresentation, EventFactory, VerdictRepresentation, Ot, Qi>
{
    /// Sets the format in which the time is given.
    /// For possible formats see the [TimeRepresentation](rtlola_io_plugins::time::TimeRepresentation) trait.
    pub fn source_time<T: TimeRepresentation>(
        self,
    ) -> ConfigBuilder<Ir, T, EventFactory, VerdictRepresentation, Ot, Qi> {
        let ConfigBuilder {
            ir,
            source_time: _,
            event_factory,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        } = self;
        ConfigBuilder {
            ir,
            source_time: PhantomData,
            event_factory,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        }
    }

    /// Sets the input time format to [RealTime]
    pub fn online(
        self,
    ) -> ConfigBuilder<Ir, RealTime, EventFactory, VerdictRepresentation, Ot, Qi> {
        self.source_time()
    }

    /// Sets the input time format to the an offline format
    pub fn offline<T: TimeRepresentation>(
        self,
    ) -> ConfigBuilder<Ir, T, EventFactory, VerdictRepresentation, Ot, Qi> {
        self.source_time()
    }
}

impl<Ir, SourceTime, EventFactory, VerdictRepresentation, Ot: OutputTimeRepresentation, Qi>
    ConfigBuilder<Ir, SourceTime, EventFactory, VerdictRepresentation, Ot, Qi>
{
    /// Sets the format in which the time is returned.
    /// For possible formats see the [OutputTimeRepresentation](rtlola_io_plugins::time::OutputTimeRepresentation) trait.
    pub fn output_time<T: OutputTimeRepresentation>(
        self,
    ) -> ConfigBuilder<Ir, SourceTime, EventFactory, VerdictRepresentation, T, Qi> {
        let ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation,
            output_time_representation: _,
            start_time,
            connection,
            interface,
            query_delay,
        } = self;
        ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation,
            output_time_representation: PhantomData,
            start_time,
            connection,
            interface,
            query_delay,
        }
    }
}

impl<Ir, SourceTime, VerdictRepresentation, Ot: OutputTimeRepresentation, Qi>
    ConfigBuilder<Ir, SourceTime, MissingEventFactory, VerdictRepresentation, Ot, Qi>
{
    /// Use the predefined [ArrayFactory] method to provide inputs to the API.
    pub fn with_array_events<
        const N: usize,
        I: std::error::Error + Send + Sync + 'static,
        E: TryInto<[Value; N], Error = I> + CondSerialize + CondDeserialize + Send,
    >(
        self,
    ) -> ConfigBuilder<Ir, SourceTime, ArrayFactory<N, I, E>, VerdictRepresentation, Ot, Qi> {
        let ConfigBuilder {
            ir,
            source_time,
            event_factory: _,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        } = self;

        ConfigBuilder {
            ir,
            source_time,
            event_factory: PhantomData,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        }
    }

    /// Use the predefined [VectorFactory] method to provide inputs to the API.
    pub fn with_vector_events<
        I: std::error::Error + Send + 'static,
        E: TryInto<Vec<Value>, Error = I> + CondSerialize + CondDeserialize + Send,
    >(
        self,
    ) -> ConfigBuilder<Ir, SourceTime, VectorFactory<I, E>, VerdictRepresentation, Ot, Qi> {
        let ConfigBuilder {
            ir,
            source_time,
            event_factory: _,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        } = self;

        ConfigBuilder {
            ir,
            source_time,
            event_factory: PhantomData,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        }
    }

    /// Use the predefined [MappedFactory] method to provide inputs to the API.
    /// Requires implementing [InputMap] for your type defining how the values of input streams are extracted from it.
    pub fn with_mapped_events<Inner: InputMap>(
        self,
    ) -> ConfigBuilder<Ir, SourceTime, MappedFactory<Inner>, VerdictRepresentation, Ot, Qi> {
        let ConfigBuilder {
            ir,
            source_time,
            event_factory: _,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        } = self;

        ConfigBuilder {
            ir,
            source_time,
            event_factory: PhantomData,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        }
    }

    /// Use a custom input method to provide inputs to the API.
    pub fn with_event_factory<Source: EventFactory>(
        self,
    ) -> ConfigBuilder<Ir, SourceTime, Source, VerdictRepresentation, Ot, Qi> {
        let ConfigBuilder {
            ir,
            source_time,
            event_factory: _,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        } = self;

        ConfigBuilder {
            ir,
            source_time,
            event_factory: PhantomData,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        }
    }
}

impl<Ir, SourceTime, EventFactory, Ot: OutputTimeRepresentation, Qi>
    ConfigBuilder<Ir, SourceTime, EventFactory, MissingVerdictRepresentation, Ot, Qi>
{
    /// Sets the [VerdictRepresentation] for the monitor
    pub fn with_verdict<Verdict: VerdictRepresentation>(
        self,
    ) -> ConfigBuilder<Ir, SourceTime, EventFactory, Verdict, Ot, Qi> {
        let ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation: _,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        } = self;

        ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation: PhantomData,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        }
    }
}

impl<S, St, V, Vt: OutputTimeRepresentation, Qi> ConfigBuilder<StreamIr, St, S, V, Vt, Qi> {
    /// Sets the database connection string
    pub fn with_connection(self, conn: String) -> ConfigBuilder<StreamIr, St, S, V, Vt, Qi> {
        let ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation,
            output_time_representation,
            start_time,
            connection: _,
            interface: _,
            query_delay,
        } = self;
        ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation,
            output_time_representation,
            start_time,
            connection: Some(conn),
            interface: PhantomData,
            query_delay,
        }
    }

    /// Sets the type of database interface
    pub fn with_database_interface<I: QueryInterface>(
        self,
    ) -> ConfigBuilder<StreamIr, St, S, V, Vt, I> {
        let ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface: _,
            query_delay,
        } = self;
        ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface: PhantomData,
            query_delay,
        }
    }

    /// Sets the query delay
    pub fn with_query_delay(self, query_delay: Duration) -> Self {
        ConfigBuilder {
            query_delay,
            ..self
        }
    }
}

impl<
        S: EventFactory,
        St: TimeRepresentation,
        V: VerdictRepresentation + for<'a> From<RawVerdict<'a>>,
        Vt: OutputTimeRepresentation,
        Qi: QueryInterface,
    > From<ConfigBuilder<StreamIr, St, S, V, Vt, Qi>> for Config<S, St, V, Vt, Qi>
{
    fn from(value: ConfigBuilder<StreamIr, St, S, V, Vt, Qi>) -> Self {
        let ConfigBuilder {
            ir,
            source_time,
            event_factory,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        } = value;
        Self {
            ir,
            event_factory,
            source_time,
            verdict_representation,
            output_time_representation,
            start_time,
            connection,
            interface,
            query_delay,
        }
    }
}

impl<
        S: EventFactory,
        St: TimeRepresentation,
        V: VerdictRepresentation + for<'a> From<RawVerdict<'a>>,
        Vt: OutputTimeRepresentation,
        Qi: QueryInterface,
    > ConfigBuilder<StreamIr, St, S, V, Vt, Qi>
{
    /// Converts the [ConfigBuilder] into a [Config]
    pub fn build(self) -> Config<S, St, V, Vt, Qi> {
        self.into()
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use rtlola_io_plugins::{outputs::TotalIncremental, time::RelativeFloat, value::Value};

    use crate::config::builder::ConfigBuilder;

    #[test]
    fn simple() {
        let spec = "input a: Bool";
        let _monitor = ConfigBuilder::new()
            .spec_str(spec)
            .unwrap()
            .source_time::<RelativeFloat>()
            .output_time::<RelativeFloat>()
            .with_vector_events::<Infallible, Vec<Value>>()
            .with_verdict::<TotalIncremental>()
            .build()
            .monitor_with_data(1)
            .unwrap();
    }
}
