use streamir_lib::{formatter::expressions::ExprFormatter, ir::expressions::Expr};

use crate::{
    constructs::{FunctionDefinition, RequirementKey, RustType},
    RustFormatter,
};

pub(crate) struct ExprFunction(Expr, usize);

impl ExprFunction {
    fn new(expr: Expr, f: RustFormatter) -> Self {
        let mut expr_counter = f.expr_counter.lock().unwrap();
        let i = *expr_counter;
        *expr_counter += 1;
        Self(expr, i)
    }
}

impl FunctionDefinition for ExprFunction {
    fn name(&self, f: &RustFormatter) -> String {
        let mut expr_counter = f.expr_counter.lock().unwrap();
        let i = *expr_counter;
        *expr_counter += 1;
        f.expr_function_name(i)
    }

    fn arguments(&self, f: &RustFormatter) -> Vec<(String, RustType)> {
        // if self.0.contains_parameter_access() {
        //     f.parameter_arguments(sr)
        // }
        todo!()
    }

    fn returns(&self, _f: &RustFormatter) -> Option<RustType> {
        Some(self.0.ty.clone().into())
    }

    fn body(self, f: &RustFormatter) -> String {
        f.expr(self.0)
    }

    fn key(&self) -> RequirementKey {
        RequirementKey::ExprFunction(self.1)
    }
}
