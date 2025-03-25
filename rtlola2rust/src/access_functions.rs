use streamir_lib::{formatter::expressions::ExprFormatter, ir::expressions::Expr};

use crate::{
    constructs::{FunctionDefinition, RequirementKey, RustType},
    RustFormatter,
};

pub(crate) struct ExprFunction(Expr, usize);

impl ExprFunction {
    pub(crate) fn new(expr: Expr, f: &RustFormatter) -> Self {
        let mut expr_counter = f.expr_counter.lock().unwrap();
        let i = *expr_counter;
        *expr_counter += 1;
        Self(expr, i)
    }
}

impl FunctionDefinition for ExprFunction {
    fn name(&self, f: &RustFormatter) -> String {
        f.expr_function_name(self.1)
    }

    fn arguments(&self, f: &RustFormatter) -> Vec<(String, RustType)> {
        if let Some(sr) = self.0.contains_parameter_access() {
            f.parameter_arguments(sr)
        } else {
            Vec::new()
        }
    }

    fn call_arguments(&self, _f: &RustFormatter) -> Vec<String> {
        // we assume that this function is only called from inside the cycle function
        // there we have a different naming scheme for the parameters
        self.arguments(_f)
            .into_iter()
            .enumerate()
            .map(|(n, _)| _f.cycle_parameter_name(n))
            .collect()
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
