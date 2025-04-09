mod get_access;

use streamir_lib::{
    formatter::{
        expressions::{
            DefaultConstantFormatter, DefaultExprFormatter, DefaultFunctionFormatter,
            DefaultOperatorFormatter, ExprFormatter,
        },
        files::FilesFormatter,
        types::TypeFormatter,
    },
    ir::{expressions::Expr, StreamReference, Type, WindowReference},
};

use crate::{types::TupleType, SolidityFormatter};

impl DefaultExprFormatter for SolidityFormatter {
    fn sync_access(&self, sr: StreamReference, parameters: Vec<Expr>) -> String {
        assert!(parameters.is_empty());
        self.name(sr).into()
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

    fn sliding_window_access(&self, _wref: usize, _default: Option<Expr>) -> String {
        unimplemented!()
    }

    fn discrete_window_access(&self, _wref: usize, _default: Option<Expr>) -> String {
        unimplemented!()
    }

    fn instance_aggregation(&self, _wref: usize, _default: Option<Expr>) -> String {
        unimplemented!()
    }

    fn parameter_access(&self, sr: StreamReference, p: usize) -> String {
        self.stream_parameter(sr).unwrap()[p].name.to_owned()
    }

    fn lambda_parameter_access(&self, _wref: WindowReference, _idx: usize) -> String {
        unimplemented!()
    }

    fn cast(&self, ty: Type, expr: Expr) -> String {
        format!("{}({})", self.ty(ty), self.expr(expr))
    }

    fn tuple(&self, inner: Vec<Expr>) -> String {
        let inner_tys = inner.iter().map(|e| e.ty.clone()).collect();
        let tuple = TupleType(inner_tys);
        let expr = tuple.expr(inner, self);
        self.add_requirement(tuple);
        expr
    }
}

impl DefaultConstantFormatter for SolidityFormatter {
    fn constant_int(&self, i: i64, bits: u16) -> String {
        format!("int{bits}({i})")
    }

    fn constant_uint(&self, i: u64, bits: u16) -> String {
        format!("uint{bits}({i})")
    }
}

impl DefaultFunctionFormatter for SolidityFormatter {}

impl DefaultOperatorFormatter for SolidityFormatter {}
