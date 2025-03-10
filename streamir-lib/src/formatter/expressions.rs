use crate::ir::{
    expressions::{Constant, Expr, ExprKind, Function, Operator},
    StreamReference, Type, WindowReference,
};

pub trait ExprFormatter {
    type Return;

    /// Formats a constant
    fn constant(&self, c: Constant) -> Self::Return;

    /// Returns the code for the application of an unary operator
    fn unary(&self, op: Operator, operand: Expr) -> Self::Return;

    /// Returns the code for the application of an binary operator
    fn binary(&self, op: Operator, lhs: Expr, rhs: Expr) -> Self::Return;

    /// Returns the code for an if-then-else operator
    fn if_then_else(&self, condition: Expr, consequence: Expr, alternative: Expr) -> Self::Return;

    /// Returns the code, that is used to access the given stream synchronously.
    fn sync_access(&self, stream: StreamReference, parameters: Vec<Expr>) -> Self::Return;

    /// Returns the code, that is used to access the given stream with an offset.
    fn offset_access(
        &self,
        stream: StreamReference,
        offset: u32,
        default: Expr,
        parameters: Vec<Expr>,
    ) -> Self::Return;

    /// Returns the code, that is used to access the given stream asyncronously.
    fn hold_access(
        &self,
        stream: StreamReference,
        default: Expr,
        parameters: Vec<Expr>,
    ) -> Self::Return;

    /// Returns the code that is used to access a stream with a get access.
    fn get_access(
        &self,
        stream: StreamReference,
        default: Expr,
        parameters: Vec<Expr>,
    ) -> Self::Return;

    /// Returns the code that is used to access a stream with is_fresh.
    fn is_fresh(&self, stream: StreamReference, parameters: Vec<Expr>) -> Self::Return;

    /// Returns the code, that is used to access the given sliding window.
    fn sliding_window_access(&self, window_idx: usize, default: Option<Expr>) -> Self::Return;

    /// Returns the code, that is used to access the given discrete window.
    fn discrete_window_access(&self, window_idx: usize, default: Option<Expr>) -> Self::Return;

    /// Returns the code, that is used to access an instance aggregation window.
    fn instance_aggregation(&self, window_idx: usize, default: Option<Expr>) -> Self::Return;

    /// Returns the code, that is used to access a streams parameter.
    fn parameter_access(&self, sr: StreamReference, p: usize) -> Self::Return;

    /// Returns the code, that is used to access the parameter of a lambda Expr
    fn lambda_parameter_access(&self, wref: WindowReference, idx: usize) -> Self::Return;

    /// Returns the code, that is used to cast an Expr to a given type.
    fn cast(&self, ty: Type, expr: Expr) -> Self::Return;

    /// Returns the code, that constructs a tuple out of its elements.
    fn tuple(&self, inner_exprs: Vec<Expr>) -> Self::Return;

    /// Returns the code, that is used to access a tuple element.
    fn tuple_access(&self, expr: Expr, i: usize) -> Self::Return;

    /// Returns the code, that is used to call a function.
    fn function_call(&self, function: Function, args: Vec<Expr>) -> Self::Return;

    fn expr(&self, expr: Expr) -> Self::Return {
        match expr.kind {
            ExprKind::Constant(c) => self.constant(c),
            ExprKind::BinaryOperation(op, lhs, rhs) => self.binary(op, *lhs, *rhs),
            ExprKind::UnaryOperation(op, operand) => self.unary(op, *operand),
            ExprKind::Ite(condition, consequence, alternative) => {
                self.if_then_else(*condition, *consequence, *alternative)
            }
            ExprKind::SyncStreamAccess { target, parameters } => {
                self.sync_access(target, parameters)
            }
            ExprKind::OffsetStreamAccess {
                target,
                offset,
                default,
                parameters,
            } => self.offset_access(target, offset, *default, parameters),
            ExprKind::HoldStreamAccess {
                target,
                default,
                parameters,
            } => self.hold_access(target, *default, parameters),
            ExprKind::IsFresh { target, parameters } => self.is_fresh(target, parameters),
            ExprKind::GetAccess {
                target,
                default,
                parameters,
            } => self.get_access(target, *default, parameters),
            ExprKind::WindowAccess {
                target: _,
                window,
                parameters: _,
                default,
            } => match window {
                WindowReference::Sliding(w) => self.sliding_window_access(w, default.map(|b| *b)),
                WindowReference::Discrete(w) => self.discrete_window_access(w, default.map(|b| *b)),
                WindowReference::Instance(w) => self.instance_aggregation(w, default.map(|b| *b)),
            },
            ExprKind::Cast(ty, inner) => self.cast(ty, *inner),
            ExprKind::ParameterAccess(sr, p) => self.parameter_access(sr, p),
            ExprKind::FunctionCall(f, args) => self.function_call(f, args),
            ExprKind::Tuple(inner) => self.tuple(inner),
            ExprKind::TupleAccess(tuple, idx) => self.tuple_access(*tuple, idx),
            ExprKind::LambdaParameterAccess(window_reference, idx) => {
                self.lambda_parameter_access(window_reference, idx)
            }
        }
    }
}

pub trait DefaultExprFormatter {
    fn sync_access(&self, stream: StreamReference, parameters: Vec<Expr>) -> String;

    fn offset_access(
        &self,
        stream: StreamReference,
        offset: u32,
        default: Expr,
        parameters: Vec<Expr>,
    ) -> String;

    fn hold_access(&self, stream: StreamReference, default: Expr, parameters: Vec<Expr>) -> String;

    fn get_access(&self, stream: StreamReference, default: Expr, parameters: Vec<Expr>) -> String;

    fn is_fresh(&self, stream: StreamReference, parameters: Vec<Expr>) -> String;
}

impl<X> ExprFormatter for X
where
    X: DefaultExprFormatter,
{
    type Return = String;

    fn constant(&self, c: Constant) -> Self::Return {
        todo!()
    }

    fn unary(&self, op: Operator, operand: Expr) -> Self::Return {
        todo!()
    }

    fn binary(&self, op: Operator, lhs: Expr, rhs: Expr) -> Self::Return {
        todo!()
    }

    fn if_then_else(&self, condition: Expr, consequence: Expr, alternative: Expr) -> Self::Return {
        let condition = self.expr(condition);
        let consequence = self.expr(consequence);
        let alternative = self.expr(alternative);
        format!("({condition}?{consequence}:{alternative})")
    }

    fn sync_access(&self, stream: StreamReference, parameters: Vec<Expr>) -> Self::Return {
        <Self as DefaultExprFormatter>::sync_access(self, stream, parameters)
    }

    fn offset_access(
        &self,
        stream: StreamReference,
        offset: u32,
        default: Expr,
        parameters: Vec<Expr>,
    ) -> Self::Return {
        <Self as DefaultExprFormatter>::offset_access(self, stream, offset, default, parameters)
    }

    fn hold_access(
        &self,
        stream: StreamReference,
        default: Expr,
        parameters: Vec<Expr>,
    ) -> Self::Return {
        <Self as DefaultExprFormatter>::hold_access(self, stream, default, parameters)
    }

    fn get_access(
        &self,
        stream: StreamReference,
        default: Expr,
        parameters: Vec<Expr>,
    ) -> Self::Return {
        <Self as DefaultExprFormatter>::get_access(self, stream, default, parameters)
    }

    fn is_fresh(&self, stream: StreamReference, parameters: Vec<Expr>) -> Self::Return {
        todo!()
    }

    fn sliding_window_access(&self, window_idx: usize, default: Option<Expr>) -> Self::Return {
        todo!()
    }

    fn discrete_window_access(&self, window_idx: usize, default: Option<Expr>) -> Self::Return {
        todo!()
    }

    fn instance_aggregation(&self, window_idx: usize, default: Option<Expr>) -> Self::Return {
        todo!()
    }

    fn parameter_access(&self, sr: StreamReference, p: usize) -> Self::Return {
        todo!()
    }

    fn lambda_parameter_access(&self, wref: WindowReference, idx: usize) -> Self::Return {
        todo!()
    }

    fn cast(&self, ty: Type, expr: Expr) -> Self::Return {
        todo!()
    }

    fn tuple(&self, inner_exprs: Vec<Expr>) -> Self::Return {
        todo!()
    }

    fn tuple_access(&self, expr: Expr, i: usize) -> Self::Return {
        todo!()
    }

    fn function_call(&self, function: Function, args: Vec<Expr>) -> Self::Return {
        todo!()
    }
}
