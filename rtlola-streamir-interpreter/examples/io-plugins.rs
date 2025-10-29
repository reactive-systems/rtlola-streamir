use std::time::Duration;

use itertools::Itertools;
use rtlola_interpreter_macros::VerdictFactory;
use rtlola_interpreter_macros::{CompositFactory, ValueFactory};
use rtlola_io_plugins::inputs::AssociatedEventFactory;
use rtlola_io_plugins::inputs::EventFactory as MyEventFactory;
use rtlola_io_plugins::outputs::factory::AssociatedVerdictFactory;
use rtlola_io_plugins::outputs::factory::VerdictFactory;
use rtlola_io_plugins::outputs::TotalIncremental;
use rtlola_io_plugins::rtlola_frontend::parse;
use rtlola_io_plugins::time::RelativeFloat;
use rtlola_streamir::ir::{StreamIr, StreamReference};
use rtlola_streamir::ParserConfig;
use rtlola_streamir_interpreter::Monitor;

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
    let config = ParserConfig::for_string(spec.into());
    let ir = parse(&config).unwrap();
    let factory: &mut dyn VerdictFactory<TotalIncremental, RelativeFloat, Error = _, Record = _> =
        &mut <<VerdictStruct as AssociatedVerdictFactory<TotalIncremental, RelativeFloat>>::Factory>::new(&ir).unwrap();

    let ir: StreamIr = ir.try_into().unwrap();

    let input_map = ir
        .inputs()
        .sorted()
        .map(|sr| (ir.sr2memory[&StreamReference::In(sr)].name.clone(), sr))
        .collect();

    let res = <Event as AssociatedEventFactory>::Factory::new(input_map, ()).unwrap();

    let mut monitor = Monitor::build(ir, true);

    let e = res
        .get_event(Event::A(EventA { a: 10.0, b: None }))
        .unwrap();

    let verdict = monitor.accept_event(e.into(), Duration::new(0, 0));

    let _verdict = factory.get_verdict(verdict.event, verdict.ts).unwrap();
}
