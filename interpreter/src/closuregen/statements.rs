use std::rc::Rc;

use streamir_lib::{
    formatter::{expressions::ExprFormatter, guards::GuardFormatter, statements::StmtFormatter},
    ir::{expressions::Expr, Guard, InputReference, OutputReference, Stmt, StreamReference},
};

use super::{Closuregen, EvaluationContext, Event};

pub(crate) struct CompiledStmt<Event>(Box<dyn Fn(&Event, &mut EvaluationContext)>);

impl<Event> CompiledStmt<Event> {
    fn new(f: impl Fn(&Event, &mut EvaluationContext) + 'static) -> Self {
        Self(Box::new(f))
    }

    pub(crate) fn execute(&self, inputs: &Event, memory: &mut EvaluationContext) {
        (self.0)(inputs, memory)
    }
}

impl<E: Event + 'static> StmtFormatter for Closuregen<E> {
    type Return = CompiledStmt<E>;

    fn skip(&self) -> Self::Return {
        CompiledStmt::new(move |_, _| {})
    }

    fn seq(&self, inner: Vec<Stmt>) -> Self::Return {
        let inner: Vec<_> = inner.into_iter().map(|stmt| self.stmt(stmt)).collect();
        CompiledStmt::new(move |inputs, ctx| inner.iter().for_each(|m| m.execute(inputs, ctx)))
    }

    fn parallel(&self, inner: Vec<Stmt>) -> Self::Return {
        self.seq(inner)
    }

    fn shift(&self, sr: StreamReference) -> Self::Return {
        match sr {
            StreamReference::In(idx) => {
                CompiledStmt::new(move |_ev, ctx| ctx.memory.shift_input(idx))
            }
            StreamReference::Out(idx) => match idx {
                OutputReference::Unparameterized(i) => {
                    CompiledStmt::new(move |_ev, ctx| ctx.memory.shift_output_value(i))
                }
                OutputReference::Parameterized(i) => CompiledStmt::new(move |_ev, ctx| {
                    ctx.memory
                        .shift_output_instance(i, ctx.parameter.as_ref().unwrap())
                }),
            },
        }
    }

    fn input(&self, sr: InputReference) -> Self::Return {
        let windows = self.accept_values(StreamReference::In(sr));
        CompiledStmt::new(move |inputs, ctx| {
            let value = E::get_input(sr, inputs);
            windows.execute(value, ctx);
            ctx.memory.eval_input(sr, value.clone());
        })
    }

    fn spawn(&self, sr: OutputReference, with: Option<Expr>) -> Self::Return {
        todo!()
    }

    fn eval(&self, sr: OutputReference, with: Expr) -> Self::Return {
        let compiled_expr = self.expr(with);
        let windows = self.accept_values(StreamReference::Out(sr));
        match sr {
            OutputReference::Unparameterized(i) => CompiledStmt::new(move |_ev, ctx| {
                let new_value = compiled_expr.execute(ctx);
                ctx.fresh_outputs.insert(i);
                windows.execute(&new_value, ctx);
                ctx.memory.eval_output_value(i, new_value);
            }),
            OutputReference::Parameterized(i) => CompiledStmt::new(move |_, ctx| {
                let new_value = compiled_expr.execute(ctx);
                windows.execute(&new_value, ctx);
                ctx.instances[i].eval(ctx.parameter.as_ref().unwrap().clone());
                ctx.memory
                    .eval_output_instance(i, ctx.parameter.as_ref().unwrap(), new_value);
            }),
        }
    }

    fn close(&self, sr: OutputReference) -> Self::Return {
        match sr {
            OutputReference::Unparameterized(i) => CompiledStmt::new(move |_, ctx| {
                ctx.closing_streams.insert(i);
            }),
            OutputReference::Parameterized(i) => CompiledStmt::new(move |_, ctx| {
                ctx.instances[i].close(ctx.parameter.as_ref().unwrap().clone());
            }),
        }
    }

    fn r#if(&self, guard: Guard, cons: Stmt, alt: Option<Stmt>) -> Self::Return {
        let guard = self.guard(guard);
        let cons = self.stmt(cons);
        if let Some(alt) = alt {
            let alt = self.stmt(alt);
            CompiledStmt::new(move |ev, ctx| {
                if guard.execute(ev, ctx) {
                    cons.execute(ev, ctx);
                } else {
                    alt.execute(ev, ctx);
                }
            })
        } else {
            CompiledStmt::new(move |ev, ctx| {
                if guard.execute(ev, ctx) {
                    cons.execute(ev, ctx);
                }
            })
        }
    }

    fn iterate(&self, sr: OutputReference, inner: Stmt) -> Self::Return {
        let compiled_stmt = self.stmt(inner);
        let sr = sr.parameterized_idx();
        CompiledStmt::new(move |ev, ctx| {
            // we replace the buffer with a default value during iteration,
            // but need to ensure it is returned afterwards.
            // This is only possible because for every iterate parameters block,
            // it can never happen an instance is spawned or removed from the memory inside the block.
            let instances = ctx.memory.instance_buffer(sr).take_instances();
            for p in &instances {
                ctx.parameter = Some(p.clone());
                compiled_stmt.execute(ev, ctx);
            }
            ctx.memory.instance_buffer(sr).return_instances(instances);
        })
    }

    fn assign(&self, sr: OutputReference, parameter_expr: Vec<Expr>, inner: Stmt) -> Self::Return {
        let inner = self.stmt(inner);
        let parameter_expr = parameter_expr
            .into_iter()
            .map(|p| self.expr(p))
            .collect::<Vec<_>>();
        let sr = sr.parameterized_idx();
        CompiledStmt::new(move |ev, ctx| {
            let instance = parameter_expr
                .iter()
                .map(|e| e.execute(ctx))
                .collect::<Vec<_>>();
            if ctx.memory.instance_is_alive(sr, &instance) {
                ctx.parameter = Some(Rc::new(instance));
                inner.execute(ev, ctx);
            }
        })
    }
}
