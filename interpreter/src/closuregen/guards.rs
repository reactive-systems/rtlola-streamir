use std::time::Duration;

use streamir_lib::{
    formatter::guards::GuardFormatter,
    ir::{expressions::Expr, Guard, StreamReference},
};

use super::{Closuregen, EvaluationContext, Event};

pub(crate) struct CompiledGuard<Event>(Box<dyn Fn(&Event, &mut EvaluationContext) -> bool>);

impl<Event> CompiledGuard<Event> {
    fn new(f: impl Fn(&Event, &mut EvaluationContext) -> bool + 'static) -> Self {
        Self(Box::new(f))
    }

    pub(crate) fn execute(&self, inputs: &Event, memory: &mut EvaluationContext) -> bool {
        (self.0)(inputs, memory)
    }
}

impl<E: Event + 'static> GuardFormatter for Closuregen<E> {
    type Return = CompiledGuard<E>;

    fn stream(&self, sr: StreamReference) -> Self::Return {
        todo!()
    }

    fn alive(&self, sr: StreamReference) -> Self::Return {
        todo!()
    }

    fn dynamic(&self, expr: Expr) -> Self::Return {
        todo!()
    }

    fn global_freq(&self, duration: Duration) -> Self::Return {
        todo!()
    }

    fn local_freq(&self, duration: Duration, sr: StreamReference) -> Self::Return {
        todo!()
    }

    fn and(&self, lhs: Guard, rhs: Guard) -> Self::Return {
        todo!()
    }

    fn or(&self, lhs: Guard, rhs: Guard) -> Self::Return {
        todo!()
    }

    fn constant(&self, b: bool) -> Self::Return {
        CompiledGuard::new(move |_, _| b)
    }
}
