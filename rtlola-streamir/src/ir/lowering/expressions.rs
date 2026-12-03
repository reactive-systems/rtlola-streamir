use rtlola_frontend::mir::{self, StreamAccessKind, Type};

use crate::ir::{
    expressions::{Constant, Expr, ExprKind, Function, Operator},
    StreamReference,
};

use super::LoweringError;

pub(super) fn convert_stream_expression(
    expr: mir::Expression,
    default: Option<Expr>,
) -> Result<Expr, LoweringError> {
    let mir::Expression { ty, kind } = expr;

    let lir_ty = match ty {
        Type::Option(inner) => *inner,
        other => other,
    };

    let lir_kind = match kind {
        mir::ExpressionKind::LoadConstant(c) => {
            Ok(ExprKind::Constant(translate_constant(c, &lir_ty)))
        }

        mir::ExpressionKind::ArithLog(op, exprs) => translate_operator(op, exprs),

        mir::ExpressionKind::Ite {
            condition,
            consequence,
            alternative,
        } => translate_ite(*condition, *consequence, *alternative),

        mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Sync,
        } => translate_sync_access(target, parameters),

        mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Offset(offset),
        } => translate_offset_access(
            target,
            parameters,
            offset,
            default.ok_or(LoweringError::DefaultRequired)?,
        ),
        mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Hold,
        } => translate_hold_access(
            target,
            parameters,
            default.ok_or(LoweringError::DefaultRequired)?,
        ),

        #[cfg(feature = "predict")]
        mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Predict(predict),
        } => {
            debug_assert!(
                parameters.is_empty(),
                "the frontend rejects predictions of parameterized streams"
            );
            Ok(ExprKind::PredictAccess {
                target,
                predict,
                default: Box::new(default.ok_or(LoweringError::DefaultRequired)?),
            })
        }

        mir::ExpressionKind::Default { expr, default } => {
            let default_expr = convert_stream_expression(*default, None)?;
            return convert_stream_expression(*expr, Some(default_expr));
        }
        mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind:
                StreamAccessKind::SlidingWindow(window)
                | StreamAccessKind::DiscreteWindow(window)
                | StreamAccessKind::InstanceAggregation(window)
                | StreamAccessKind::AllAggregation(window),
        } => translate_window(target, parameters, window, default),

        mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Fresh,
        } => translate_is_fresh(target, parameters),

        mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Get,
        } => translate_get(
            target,
            parameters,
            default.ok_or(LoweringError::DefaultRequired)?,
        ),

        mir::ExpressionKind::Convert { expr: inner_exp } => translate_convert(*inner_exp, &lir_ty),

        mir::ExpressionKind::Function(func, inner_exp) if func == "cast" => {
            let inner_exp = inner_exp.into_iter().next().unwrap();
            translate_convert(inner_exp, &lir_ty)
        }

        mir::ExpressionKind::ParameterAccess(target, parameter) => {
            translate_parameter_access(target, parameter)
        }

        mir::ExpressionKind::Function(func, inner_exps) => {
            let f = match func.as_str() {
                "sqrt" => Function::Sqrt,
                "sin" => Function::Sin,
                "arcsin" => Function::Arcsin,
                "cos" => Function::Cos,
                "arccos" => Function::Arccos,
                "tan" => Function::Tan,
                "arctan" => Function::Arctan,
                "abs" => Function::Abs,
                "min" => Function::Min,
                "max" => Function::Max,
                "ln" => Function::Ln,
                "log" => Function::Log,
                "format" => Function::Format,
                name => return Err(LoweringError::UnsupportedFunction(name.into())),
            };
            let args = inner_exps
                .into_iter()
                .map(|expr| convert_stream_expression(expr, None))
                .collect::<Result<Vec<_>, LoweringError>>()?;
            Ok(ExprKind::FunctionCall(f, args))
        }

        mir::ExpressionKind::Tuple(inner_exps) => {
            let inner_exps = inner_exps
                .into_iter()
                .map(|expr| convert_stream_expression(expr, None))
                .collect::<Result<Vec<_>, LoweringError>>()?;
            Ok(ExprKind::Tuple(inner_exps))
        }
        mir::ExpressionKind::TupleAccess(tuple_expr, i) => {
            let tuple_expr = convert_stream_expression(*tuple_expr, None)?;
            Ok(ExprKind::TupleAccess(Box::new(tuple_expr), i))
        }
        mir::ExpressionKind::LambdaParameterAccess { wref, pref } => {
            Ok(ExprKind::LambdaParameterAccess(wref.into(), pref))
        }

        #[cfg(feature = "queries")]
        mir::ExpressionKind::Query {
            target,
            query,
            placeholder,
            unchecked,
        } => {
            let placeholder = placeholder
                .map(|p| convert_stream_expression(*p, None))
                .transpose()?
                .map(|p| Box::new(p));
            Ok(ExprKind::Query {
                target,
                query,
                placeholder,
                unchecked,
            })
        }
    }?;

    Ok(Expr {
        ty: lir_ty,
        kind: lir_kind,
    })
}

fn translate_constant(c: mir::Constant, ty: &Type) -> Constant {
    match (c, ty) {
        (mir::Constant::Str(s), _) => Constant::Str(s),
        (mir::Constant::Bool(b), _) => Constant::Bool(b),
        (mir::Constant::UInt(u), Type::UInt(b)) => Constant::UInt(u, *b),
        (mir::Constant::Int(i), Type::Int(b)) => Constant::Int(i, *b),
        (mir::Constant::Float(i), Type::Float(mir::FloatTy::Float32)) => Constant::Float32(i),
        (mir::Constant::Float(i), Type::Float(mir::FloatTy::Float64)) => Constant::Float64(i),
        #[cfg(feature = "queries")]
        (mir::Constant::QueryStatus(s), _) => Constant::QueryStatus(s),
        (c, t) => unreachable!("ensured by type checker: {c}: {t:?}"),
    }
}

fn translate_operator(
    op: mir::ArithLogOp,
    operands: Vec<mir::Expression>,
) -> Result<ExprKind, LoweringError> {
    let operator = match op {
        mir::ArithLogOp::Not => Operator::Not,
        mir::ArithLogOp::Neg => Operator::Neg,
        mir::ArithLogOp::Add => Operator::Add,
        mir::ArithLogOp::Sub => Operator::Sub,
        mir::ArithLogOp::Mul => Operator::Mul,
        mir::ArithLogOp::Div => Operator::Div,
        mir::ArithLogOp::Rem => Operator::Rem,
        mir::ArithLogOp::Pow => Operator::Pow,
        mir::ArithLogOp::And => Operator::And,
        mir::ArithLogOp::Or => Operator::Or,
        mir::ArithLogOp::BitXor => Operator::BitXor,
        mir::ArithLogOp::BitAnd => Operator::BitAnd,
        mir::ArithLogOp::BitOr => Operator::BitOr,
        mir::ArithLogOp::BitNot => Operator::BitNot,
        mir::ArithLogOp::Shl => Operator::Shl,
        mir::ArithLogOp::Shr => Operator::Shr,
        mir::ArithLogOp::Eq => Operator::Eq,
        mir::ArithLogOp::Lt => Operator::Lt,
        mir::ArithLogOp::Le => Operator::Le,
        mir::ArithLogOp::Ne => Operator::Ne,
        mir::ArithLogOp::Ge => Operator::Ge,
        mir::ArithLogOp::Gt => Operator::Gt,
    };

    Ok(match operands.len() {
        1 => {
            let operand = operands.into_iter().next().unwrap();
            ExprKind::UnaryOperation(
                operator,
                Box::new(convert_stream_expression(operand, None)?),
            )
        }
        2 => {
            let (lhs, rhs) = {
                let mut op_iter = operands.into_iter();
                (op_iter.next().unwrap(), op_iter.next().unwrap())
            };
            ExprKind::BinaryOperation(
                operator,
                Box::new(convert_stream_expression(lhs, None)?),
                Box::new(convert_stream_expression(rhs, None)?),
            )
        }
        _ => unreachable!(),
    })
}

fn translate_ite(
    condition: mir::Expression,
    consequence: mir::Expression,
    alternative: mir::Expression,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::Ite(
        Box::new(convert_stream_expression(condition, None)?),
        Box::new(convert_stream_expression(consequence, None)?),
        Box::new(convert_stream_expression(alternative, None)?),
    ))
}

fn translate_sync_access(
    target: StreamReference,
    parameters: Vec<mir::Expression>,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::SyncStreamAccess {
        target,
        parameters: parameters
            .into_iter()
            .map(|expr| convert_stream_expression(expr, None))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}

fn translate_offset_access(
    target: StreamReference,
    parameters: Vec<mir::Expression>,
    offset: mir::Offset,
    default: Expr,
) -> Result<ExprKind, LoweringError> {
    let offset = match offset {
        mir::Offset::Future(_) => return Err(LoweringError::FutureAccess),
        mir::Offset::Past(i) => i,
    };

    Ok(ExprKind::OffsetStreamAccess {
        target,
        offset,
        default: Box::new(default),
        parameters: parameters
            .into_iter()
            .map(|parameter| convert_stream_expression(parameter, None))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}

fn translate_hold_access(
    target: StreamReference,
    parameters: Vec<mir::Expression>,
    default: Expr,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::HoldStreamAccess {
        target,
        default: Box::new(default),
        parameters: parameters
            .into_iter()
            .map(|parameter| convert_stream_expression(parameter, None))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}

fn translate_window(
    target: StreamReference,
    parameters: Vec<mir::Expression>,
    window: mir::WindowReference,
    default: Option<Expr>,
) -> Result<ExprKind, LoweringError> {
    let default = default.map(Box::new);

    Ok(ExprKind::WindowAccess {
        target,
        window: window.into(),
        parameters: parameters
            .into_iter()
            .map(|x| convert_stream_expression(x, None))
            .collect::<Result<Vec<_>, LoweringError>>()?,
        default,
    })
}

fn translate_convert(expr: mir::Expression, convert_to: &Type) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::Cast(
        convert_to.clone(),
        Box::new(convert_stream_expression(expr, None)?),
    ))
}

fn translate_parameter_access(
    target: StreamReference,
    parameter: usize,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::ParameterAccess(target, parameter))
}

fn translate_is_fresh(
    target: StreamReference,
    parameters: Vec<mir::Expression>,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::IsFresh {
        target,
        parameters: parameters
            .into_iter()
            .map(|x| convert_stream_expression(x, None))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}

fn translate_get(
    target: StreamReference,
    parameters: Vec<mir::Expression>,
    default: Expr,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::GetAccess {
        target,
        default: Box::new(default),
        parameters: parameters
            .into_iter()
            .map(|x| convert_stream_expression(x, None))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}
