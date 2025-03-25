use streamir_lib::{
    formatter::names::GetStreamName,
    function_names,
    ir::{StreamReference, WindowReference},
};

use crate::RustFormatter;

impl GetStreamName for RustFormatter {
    fn stream_name(&self, sr: StreamReference) -> String {
        self.sr2name[&sr].clone()
    }

    fn window_name(&self, _sref: WindowReference) -> String {
        todo!()
    }
}

function_names! {RustFormatter,
    /// The type name of topmost monitor struct
    monitor_struct_name(): "Monitor",

    /// The function name of the cycle function containing the statement
    cycle_function_name(): "cycle",

    /// The function name of the hold access function to a stream
    hold_access_function_name(stream): "{stream}_hold",

    /// The function name of the function evaluating an expression
    expr_function_name(num): "expr_{num}",

    /// The type name of the event passed to the cycle function
    event_ty_name(): "Event",

    /// The name used in the cycle function for the num'th parameter
    cycle_parameter_name(num): "p{num}"
}
