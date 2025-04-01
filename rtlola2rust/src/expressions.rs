use get::GetAccess;
use hold::HoldAccess;
use is_fresh::IsFresh;
use itertools::Itertools;
use offset::OffsetAccess;
use streamir_lib::{
    formatter::{
        expressions::{
            DefaultConstantFormatter, DefaultExprFormatter, DefaultFunctionFormatter,
            DefaultOperatorFormatter, ExprFormatter,
        },
        names::GetStreamName,
        types::TypeFormatter,
    },
    ir::{expressions::Expr, memory::Parameter, StreamReference, Type},
};
use sync::SyncAccess;

use crate::{error::MonitorError, RustFormatter, StreamMemoryStruct, StructDefinition};

pub(crate) mod get;
mod hold;
mod is_fresh;
mod offset;
mod sync;

impl DefaultExprFormatter for RustFormatter {
    fn sync_access(&self, sr: StreamReference, parameters: Vec<Expr>) -> String {
        let parameters: Vec<_> = parameters.into_iter().map(|p| self.expr(p)).collect();
        let sync = SyncAccess(sr);
        format!("{}?", self.call_self_function(sync, &parameters))
    }

    fn offset_access(
        &self,
        sr: StreamReference,
        offset: u32,
        default: Expr,
        parameters: Vec<Expr>,
    ) -> String {
        let mut args = parameters
            .into_iter()
            .map(|p| self.expr(p))
            .collect::<Vec<_>>();
        args.insert(0, offset.to_string());
        let default = self.expr(default);
        let offset = OffsetAccess(sr);
        let offset = self.call_self_function(offset, &args);
        format!("{offset}?.unwrap_or({default})")
    }

    fn hold_access(&self, sr: StreamReference, default: Expr, parameters: Vec<Expr>) -> String {
        let parameters: Vec<_> = parameters.into_iter().map(|p| self.expr(p)).collect();
        let hold = HoldAccess(sr);
        let default = self.expr(default);
        let hold = self.call_self_function(hold, &parameters);
        format!("{hold}?.unwrap_or({default})")
    }

    fn get_access(&self, sr: StreamReference, default: Expr, parameters: Vec<Expr>) -> String {
        let parameters: Vec<_> = parameters.into_iter().map(|p| self.expr(p)).collect();
        let call = self.call_self_function(GetAccess(sr), &parameters);
        let default = self.expr(default);
        format!("{call}.unwrap_or({default})")
    }

    fn is_fresh(&self, sr: StreamReference, parameters: Vec<Expr>) -> String {
        let parameters: Vec<_> = parameters.into_iter().map(|p| self.expr(p)).collect();
        self.call_self_function(IsFresh(sr), &parameters)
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

impl RustFormatter {
    pub(crate) fn get_stream_value(&self, sr: StreamReference, offset: &str) -> String {
        let stream = self.stream_name(sr);
        let mut res = format!("self.{}.{}", StreamMemoryStruct.argument_name(self), stream);
        res += &match self.stream_parameter(sr) {
            [] => String::new(),
            [Parameter { name, .. }] => {
                format!(
                    ".get_instance(&{name}).ok_or_else(|| {{ {} }})?",
                    MonitorError::instance_not_found(sr, name, self)
                )
            }
            p => {
                let instance = p.iter().map(|Parameter { name, ty: _ }| name).join(",");
                format!(
                    ".get_instance(&({instance})).ok_or_else(|| {{ {} }})?",
                    MonitorError::instance_not_found(sr, &instance, self)
                )
            }
        };
        res += &format!(".get({offset})?.copied()");
        res
    }

    pub(crate) fn get_stream_buffer_mut(&self, sr: StreamReference, parameter: &[&str]) -> String {
        let stream = self.stream_name(sr);
        let mut res = format!("self.{}.{}", StreamMemoryStruct.argument_name(self), stream);

        res += &match parameter {
            [] => String::new(),
            [p] => {
                format!(
                    ".get_instance_mut(&{p}).expect(\"Cannot happen! Checked by RTLola Typechecker\")"
                )
            }
            p => {
                format!(
                    ".get_instance_mut(&({})).expect(\"Cannot happen! Checked by RTLola Typechecker\")",p.into_iter().join(",")
                )
            }
        };
        res
    }
}
