use std::{path::Path, time::Duration};

use streamir_lib::{
    formatter::names::GetStreamName,
    function_names,
    ir::{StreamReference, WindowReference},
};

use crate::{RustFormatter, RustType};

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

    /// The function name of the input statement function
    input_statement_function_name(stream): "eval_{stream}",

    /// The function name of the eval statement function
    eval_statement_function_name(stream): "eval_{stream}",

    /// The function name of the syn access function to a stream
    sync_access_function_name(stream): "{stream}",

    /// The function name of the offset access function to a stream
    offset_access_function_name(stream): "{stream}_offset",

    /// The function name of the hold access function to a stream
    hold_access_function_name(stream): "{stream}_hold",

    /// The function name of the is fresh access function to a stream
    is_fresh_access_function_name(stream): "{stream}_is_fresh",

    /// The function name of the get access function to a stream
    get_access_function_name(stream): "{stream}_get",

    /// The function name of the function evaluating an expression
    expr_function_name(num): "expr_{num}",

    /// The name used in the cycle function for the num'th parameter
    cycle_parameter_name(num): "p{num}",

    /// The name of the error
    error_name(): "MonitorError",

    /// The name of the argument holding the start time of the monitor
    start_time_argument_name(): "start_time",
    /// The name of the argument holding the time of an event
    time_argument_name(): "time",

    /// The name of the function to clear all activations of streams at the end of the cycle
    clear_activations_function_name(): "clear_activations",

    /// The name of the function to clear the activation of a buffer at the end of the cycle
    clear_activation_function_name(): "clear_activation",

    /// The method of the instance buffer returning all fresh instances with their value
    fresh_instances_function(): "fresh_instances",

    deadline_enum_name(): "Deadline"
}

impl RustFormatter {
    pub(crate) fn time_argument<P: AsRef<Path>>(&self, f: P) -> (String, RustType) {
        self.import("std::time::Duration", f);
        (
            self.time_argument_name(),
            RustType::Other("Duration".into()),
        )
    }

    pub(crate) fn start_time_argument<P: AsRef<Path>>(&self, f: P) -> (String, RustType) {
        self.import("std::time::Duration", f);
        (
            self.start_time_argument_name(),
            RustType::Other("Duration".into()),
        )
    }

    pub(crate) fn format_duration_name(&self, d: Duration) -> String {
        todo!()
    }
}
