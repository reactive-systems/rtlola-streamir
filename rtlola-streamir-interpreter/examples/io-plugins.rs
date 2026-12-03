use std::time::Duration;

use rtlola_interpreter_macros::VerdictFactory;
use rtlola_interpreter_macros::{CompositFactory, ValueFactory};
use rtlola_io_plugins::inputs::AssociatedEventFactory;
use rtlola_io_plugins::outputs::factory::AssociatedVerdictFactory;
use rtlola_io_plugins::outputs::factory::VerdictFactory;
use rtlola_io_plugins::outputs::TotalIncremental;
use rtlola_io_plugins::rtlola_frontend::{self};
use rtlola_io_plugins::time::{AbsoluteFloat, RelativeFloat};

use rtlola_streamir_interpreter::config::builder::ConfigBuilder;

#[derive(ValueFactory)]
struct EventA {
    a: f64,
    b: Option<u32>,
}

#[derive(ValueFactory)]
struct EventB {
    b: Option<u32>,
    c: bool,
}

#[derive(CompositFactory)]
enum Event {
    A(EventA),
    _B(EventB),
}

#[derive(VerdictFactory)]
struct VerdictStruct {
    _d: f64,
}

fn main() {
    let spec = "input a : Float64
	input b : UInt32
	input c : Bool
    output d := a";
    let config = rtlola_frontend::ParserConfig::for_string(spec.to_string());
    let ir = rtlola_frontend::parse(&config).unwrap();
    let factory: &mut dyn VerdictFactory<TotalIncremental, RelativeFloat, Error = _, Record = _> =
        &mut <<VerdictStruct as AssociatedVerdictFactory<TotalIncremental, RelativeFloat>>::Factory>::new(&ir).unwrap();
    let config = ConfigBuilder::new()
        .with_ir(ir)
        .unwrap()
        .with_event_factory::<<Event as AssociatedEventFactory>::Factory>()
        .with_verdict::<TotalIncremental>()
        .offline::<AbsoluteFloat>()
        .build();
    let mut monitor = config.monitor().unwrap();

    let verdict = monitor
        .accept_event(Event::A(EventA { a: 10.0, b: None }), Duration::new(0, 0))
        .unwrap();

    let _verdict = factory.get_verdict(verdict.event, verdict.ts).unwrap();
}
