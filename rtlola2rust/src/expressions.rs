use streamir_lib::{
    formatter::{
        expressions::{
            DefaultConstantFormatter, DefaultExprFormatter, DefaultFunctionFormatter,
            DefaultOperatorFormatter, ExprFormatter,
        },
        names::GetStreamName,
        types::TypeFormatter,
    },
    ir::{expressions::Expr, StreamReference, Type},
};

use crate::RustFormatter;

impl DefaultExprFormatter for RustFormatter {
    fn sync_access(&self, sr: StreamReference, parameters: Vec<Expr>) -> String {
        // TODO!
        let name = self.stream_name(sr);
        name
    }

    fn offset_access(
        &self,
        sr: StreamReference,
        offset: u32,
        default: Expr,
        parameters: Vec<Expr>,
    ) -> String {
        todo!()
    }

    fn hold_access(&self, sr: StreamReference, default: Expr, parameters: Vec<Expr>) -> String {
        todo!()
    }

    fn get_access(&self, sr: StreamReference, default: Expr, parameters: Vec<Expr>) -> String {
        todo!()
    }

    fn is_fresh(&self, sr: StreamReference, parameters: Vec<Expr>) -> String {
        todo!()
    }

    fn sliding_window_access(&self, wref: usize, default: Option<Expr>) -> String {
        todo!()
    }

    fn discrete_window_access(&self, wref: usize, default: Option<Expr>) -> String {
        todo!()
    }

    fn instance_aggregation(&self, wref: usize, default: Option<Expr>) -> String {
        todo!()
    }

    fn parameter_access(&self, sr: StreamReference, p: usize) -> String {
        // expressions are always inside a function with the corresponding parameter arguments
        self.parameter_arguments(sr)[p].0.to_owned()
    }

    fn lambda_parameter_access(
        &self,
        wref: streamir_lib::ir::WindowReference,
        idx: usize,
    ) -> String {
        todo!()
    }

    fn cast(&self, ty: Type, expr: Expr) -> String {
        match (&expr.ty, &ty) {
            (Type::UInt(_), Type::UInt(_)) | (Type::Int(_), Type::Int(_)) => {
                let expr_code = self.expr(expr);
                format!("(({expr_code}) as {})", self.ty(ty))
            }
            (from, to) => panic!("Unsupported cast from: {from} to {to}"),
        }
    }
}

impl DefaultConstantFormatter for RustFormatter {}

impl DefaultFunctionFormatter for RustFormatter {}

impl DefaultOperatorFormatter for RustFormatter {}
