use streamir_lib::formatter::expressions::{
    DefaultConstantFormatter, DefaultExprFormatter, DefaultFunctionFormatter,
    DefaultOperatorFormatter,
};

use crate::SolidityFormatter;

impl DefaultExprFormatter for SolidityFormatter {
    fn sync_access(
        &self,
        sr: streamir_lib::ir::StreamReference,
        parameters: Vec<streamir_lib::ir::expressions::Expr>,
    ) -> String {
        todo!()
    }

    fn offset_access(
        &self,
        sr: streamir_lib::ir::StreamReference,
        offset: u32,
        default: streamir_lib::ir::expressions::Expr,
        parameters: Vec<streamir_lib::ir::expressions::Expr>,
    ) -> String {
        todo!()
    }

    fn hold_access(
        &self,
        sr: streamir_lib::ir::StreamReference,
        default: streamir_lib::ir::expressions::Expr,
        parameters: Vec<streamir_lib::ir::expressions::Expr>,
    ) -> String {
        todo!()
    }

    fn get_access(
        &self,
        sr: streamir_lib::ir::StreamReference,
        default: streamir_lib::ir::expressions::Expr,
        parameters: Vec<streamir_lib::ir::expressions::Expr>,
    ) -> String {
        todo!()
    }

    fn is_fresh(
        &self,
        sr: streamir_lib::ir::StreamReference,
        parameters: Vec<streamir_lib::ir::expressions::Expr>,
    ) -> String {
        todo!()
    }

    fn sliding_window_access(
        &self,
        wref: usize,
        default: Option<streamir_lib::ir::expressions::Expr>,
    ) -> String {
        todo!()
    }

    fn discrete_window_access(
        &self,
        wref: usize,
        default: Option<streamir_lib::ir::expressions::Expr>,
    ) -> String {
        todo!()
    }

    fn instance_aggregation(
        &self,
        wref: usize,
        default: Option<streamir_lib::ir::expressions::Expr>,
    ) -> String {
        todo!()
    }

    fn parameter_access(&self, sr: streamir_lib::ir::StreamReference, p: usize) -> String {
        todo!()
    }

    fn lambda_parameter_access(
        &self,
        wref: streamir_lib::ir::WindowReference,
        idx: usize,
    ) -> String {
        todo!()
    }

    fn cast(
        &self,
        ty: streamir_lib::ir::Type,
        expr: streamir_lib::ir::expressions::Expr,
    ) -> String {
        todo!()
    }
}

impl DefaultConstantFormatter for SolidityFormatter {}

impl DefaultFunctionFormatter for SolidityFormatter {}

impl DefaultOperatorFormatter for SolidityFormatter {}
