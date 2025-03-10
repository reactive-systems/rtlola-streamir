use std::ops::Add;

use crate::ir::expressions::{Expr, Operator};

pub trait OperatorTrait {
    type Return;
    fn op(op: Operator) -> Box<dyn Fn(Self::Return, Self::Return) -> Self::Return>;
}

pub trait GeneralExpressionFormatter {
    type Return;
    type Operator: OperatorTrait<Return = Self::Return>;
    fn bin(&self, op: Operator, rhs: Expr, lhs: Expr) -> Self::Return {
        let lhs = self.expr(lhs);
        let rhs = self.expr(rhs);
        let op = Self::Operator::op(op);
        op(lhs, rhs)
    }

    fn expr(&self, expr: Expr) -> Self::Return {
        todo!()
    }
}

struct BinOpString {}

impl OperatorTrait for BinOpString {
    type Return = String;

    fn op(op: Operator) -> Box<dyn Fn(Self::Return, Self::Return) -> Self::Return> {
        Box::new(|lhs, rhs| format!("{lhs} + {rhs}"))
    }
}

pub enum Value {}

impl Add for Value {
    type Output = Value;

    fn add(self, rhs: Self) -> Self::Output {
        todo!()
    }
}

struct JITBinOp {}
impl OperatorTrait for JITBinOp {
    type Return = Box<dyn Fn(u8) -> Value>;

    fn op(op: Operator) -> Box<dyn Fn(Self::Return, Self::Return) -> Self::Return> {
        Box::new(|lhs, rhs| {
            Box::new(move |ctx| {
                let lhs = lhs(ctx);
                let rhs = rhs(ctx);
                lhs + rhs
            })
        })
    }
}
