struct ParameterizedAllBuffer<AggregationFunction: WindowAggregation, Parameter: Hash + Eq> {
    windows: std::collections::HashMap<Parameter, AllBuffer<AggregationFunction>>,
}

impl<AggregationFunction: WindowAggregation, Parameter: Hash + Eq>
    ParameterizedAllBuffer<AggregationFunction, Parameter>
{
    fn get_window(&mut self, parameter: &Parameter) -> Option<&mut AllBuffer<AggregationFunction>> {
        self.windows.get_mut(parameter)
    }

    fn new() -> Self {
        Self {
            windows: std::collections::HashMap::new(),
        }
    }

    fn spawn_window(&mut self, parameter: Parameter, start_time: core::time::Duration) {
        self.windows.insert(parameter, AllBuffer::new(start_time));
    }
}
