use std::collections::HashMap;

use rtlola_frontend::mir::{self, StreamAccessKind};

use crate::ir::{
    expressions::{Constant, Expr, ExprKind, Function, Operator},
    StreamReference, Type,
};

use super::LoweringError;

pub(super) fn convert_stream_expression(
    expr: rtlola_frontend::mir::Expression,
    default: Option<Expr>,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<Expr, LoweringError> {
    let rtlola_frontend::mir::Expression { ty, kind } = expr;

    let lir_ty = ty.into();

    let lir_kind = match kind {
        rtlola_frontend::mir::ExpressionKind::LoadConstant(c) => {
            Ok(ExprKind::Constant(translate_constant(c, &lir_ty)))
        }

        rtlola_frontend::mir::ExpressionKind::ArithLog(op, exprs) => {
            translate_operator(op, exprs, sr2sr)
        }

        rtlola_frontend::mir::ExpressionKind::Ite {
            condition,
            consequence,
            alternative,
        } => translate_ite(*condition, *consequence, *alternative, sr2sr),

        rtlola_frontend::mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Sync,
        } => translate_sync_access(target, parameters, sr2sr),

        rtlola_frontend::mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Offset(offset),
        } => translate_offset_access(
            target,
            parameters,
            offset,
            default.ok_or(LoweringError::DefaultRequired)?,
            sr2sr,
        ),
        rtlola_frontend::mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Hold,
        } => translate_hold_access(
            target,
            parameters,
            default.ok_or(LoweringError::DefaultRequired)?,
            sr2sr,
        ),

        rtlola_frontend::mir::ExpressionKind::Default { expr, default } => {
            let default_expr = convert_stream_expression(*default, None, sr2sr)?;
            return convert_stream_expression(*expr, Some(default_expr), sr2sr);
        }
        rtlola_frontend::mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind:
                StreamAccessKind::SlidingWindow(window)
                | StreamAccessKind::DiscreteWindow(window)
                | StreamAccessKind::InstanceAggregation(window),
        } => translate_window(target, parameters, window, default, sr2sr),

        rtlola_frontend::mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Fresh,
        } => translate_is_fresh(target, parameters, sr2sr),

        rtlola_frontend::mir::ExpressionKind::StreamAccess {
            target,
            parameters,
            access_kind: StreamAccessKind::Get,
        } => translate_get(
            target,
            parameters,
            default.ok_or(LoweringError::DefaultRequired)?,
            sr2sr,
        ),

        rtlola_frontend::mir::ExpressionKind::Convert { expr: inner_exp } => {
            translate_convert(*inner_exp, &lir_ty, sr2sr)
        }

        rtlola_frontend::mir::ExpressionKind::Function(func, inner_exp) if func == "cast" => {
            let inner_exp = inner_exp.into_iter().next().unwrap();
            translate_convert(inner_exp, &lir_ty, sr2sr)
        }

        rtlola_frontend::mir::ExpressionKind::ParameterAccess(target, parameter) => {
            translate_parameter_access(target, parameter, sr2sr)
        }

        rtlola_frontend::mir::ExpressionKind::Function(func, inner_exps) => {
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
                name => return Err(LoweringError::UnsupportedFunction(name.into())),
            };
            let args = inner_exps
                .into_iter()
                .map(|expr| convert_stream_expression(expr, None, sr2sr))
                .collect::<Result<Vec<_>, LoweringError>>()?;
            Ok(ExprKind::FunctionCall(f, args))
        }

        rtlola_frontend::mir::ExpressionKind::Tuple(inner_exps) => {
            let inner_exps = inner_exps
                .into_iter()
                .map(|expr| convert_stream_expression(expr, None, sr2sr))
                .collect::<Result<Vec<_>, LoweringError>>()?;
            Ok(ExprKind::Tuple(inner_exps))
        }
        rtlola_frontend::mir::ExpressionKind::TupleAccess(tuple_expr, i) => {
            let tuple_expr = convert_stream_expression(*tuple_expr, None, sr2sr)?;
            Ok(ExprKind::TupleAccess(Box::new(tuple_expr), i))
        }
        rtlola_frontend::mir::ExpressionKind::LambdaParameterAccess { wref, pref } => {
            Ok(ExprKind::LambdaParameterAccess(wref.into(), pref))
        }
    }?;

    Ok(Expr {
        ty: lir_ty,
        kind: lir_kind,
    })
}

fn translate_constant(c: rtlola_frontend::mir::Constant, ty: &Type) -> Constant {
    match (c, ty) {
        (rtlola_frontend::mir::Constant::Str(s), _) => Constant::Str(s),
        (rtlola_frontend::mir::Constant::Bool(b), _) => Constant::Bool(b),
        (rtlola_frontend::mir::Constant::UInt(u), Type::UInt(b)) => Constant::UInt(u, *b),
        (rtlola_frontend::mir::Constant::Int(i), Type::Int(b)) => Constant::Int(i, *b),
        (rtlola_frontend::mir::Constant::Float(i), Type::Float32) => Constant::Float32(i),
        (rtlola_frontend::mir::Constant::Float(i), Type::Float64) => Constant::Float64(i),
        (rtlola_frontend::mir::Constant::Tuple(inner), Type::Tuple(tys)) => {
            let translated_inner = inner
                .into_iter()
                .zip(tys)
                .map(|(c, ty)| translate_constant(c, ty))
                .collect();
            Constant::Tuple(translated_inner)
        }
        (c, t) => unreachable!("ensured by type checker: {c}: {t:?}"),
    }
}

fn translate_operator(
    op: rtlola_frontend::mir::ArithLogOp,
    operands: Vec<rtlola_frontend::mir::Expression>,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    let operator = match op {
        rtlola_frontend::mir::ArithLogOp::Not => Operator::Not,
        rtlola_frontend::mir::ArithLogOp::Neg => Operator::Neg,
        rtlola_frontend::mir::ArithLogOp::Add => Operator::Add,
        rtlola_frontend::mir::ArithLogOp::Sub => Operator::Sub,
        rtlola_frontend::mir::ArithLogOp::Mul => Operator::Mul,
        rtlola_frontend::mir::ArithLogOp::Div => Operator::Div,
        rtlola_frontend::mir::ArithLogOp::Rem => Operator::Rem,
        rtlola_frontend::mir::ArithLogOp::Pow => Operator::Pow,
        rtlola_frontend::mir::ArithLogOp::And => Operator::And,
        rtlola_frontend::mir::ArithLogOp::Or => Operator::Or,
        rtlola_frontend::mir::ArithLogOp::BitXor => Operator::BitXor,
        rtlola_frontend::mir::ArithLogOp::BitAnd => Operator::BitAnd,
        rtlola_frontend::mir::ArithLogOp::BitOr => Operator::BitOr,
        rtlola_frontend::mir::ArithLogOp::BitNot => Operator::BitNot,
        rtlola_frontend::mir::ArithLogOp::Shl => Operator::Shl,
        rtlola_frontend::mir::ArithLogOp::Shr => Operator::Shr,
        rtlola_frontend::mir::ArithLogOp::Eq => Operator::Eq,
        rtlola_frontend::mir::ArithLogOp::Lt => Operator::Lt,
        rtlola_frontend::mir::ArithLogOp::Le => Operator::Le,
        rtlola_frontend::mir::ArithLogOp::Ne => Operator::Ne,
        rtlola_frontend::mir::ArithLogOp::Ge => Operator::Ge,
        rtlola_frontend::mir::ArithLogOp::Gt => Operator::Gt,
    };

    Ok(match operands.len() {
        1 => {
            let operand = operands.into_iter().next().unwrap();
            ExprKind::UnaryOperation(
                operator,
                Box::new(convert_stream_expression(operand, None, sr2sr)?),
            )
        }
        2 => {
            let (lhs, rhs) = {
                let mut op_iter = operands.into_iter();
                (op_iter.next().unwrap(), op_iter.next().unwrap())
            };
            ExprKind::BinaryOperation(
                operator,
                Box::new(convert_stream_expression(lhs, None, sr2sr)?),
                Box::new(convert_stream_expression(rhs, None, sr2sr)?),
            )
        }
        _ => unreachable!(),
    })
}

fn translate_ite(
    condition: rtlola_frontend::mir::Expression,
    consequence: rtlola_frontend::mir::Expression,
    alternative: rtlola_frontend::mir::Expression,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::Ite(
        Box::new(convert_stream_expression(condition, None, sr2sr)?),
        Box::new(convert_stream_expression(consequence, None, sr2sr)?),
        Box::new(convert_stream_expression(alternative, None, sr2sr)?),
    ))
}

fn translate_sync_access(
    target: rtlola_frontend::mir::StreamReference,
    parameters: Vec<rtlola_frontend::mir::Expression>,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::SyncStreamAccess {
        target: sr2sr[&target],
        parameters: parameters
            .into_iter()
            .map(|expr| convert_stream_expression(expr, None, sr2sr))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}

fn translate_offset_access(
    target: rtlola_frontend::mir::StreamReference,
    parameters: Vec<rtlola_frontend::mir::Expression>,
    offset: rtlola_frontend::mir::Offset,
    default: Expr,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    let offset = match offset {
        rtlola_frontend::mir::Offset::Future(_) => return Err(LoweringError::FutureAccess),
        rtlola_frontend::mir::Offset::Past(i) => i,
    };

    Ok(ExprKind::OffsetStreamAccess {
        target: sr2sr[&target],
        offset,
        default: Box::new(default),
        parameters: parameters
            .into_iter()
            .map(|parameter| convert_stream_expression(parameter, None, sr2sr))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}

fn translate_hold_access(
    target: rtlola_frontend::mir::StreamReference,
    parameters: Vec<rtlola_frontend::mir::Expression>,
    default: Expr,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::HoldStreamAccess {
        target: sr2sr[&target],
        default: Box::new(default),
        parameters: parameters
            .into_iter()
            .map(|parameter| convert_stream_expression(parameter, None, sr2sr))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}

fn translate_window(
    target: rtlola_frontend::mir::StreamReference,
    parameters: Vec<rtlola_frontend::mir::Expression>,
    window: rtlola_frontend::mir::WindowReference,
    default: Option<Expr>,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    let default = default.map(Box::new);

    Ok(ExprKind::WindowAccess {
        target: sr2sr[&target],
        window: window.into(),
        parameters: parameters
            .into_iter()
            .map(|x| convert_stream_expression(x, None, sr2sr))
            .collect::<Result<Vec<_>, LoweringError>>()?,
        default,
    })
}

fn translate_convert(
    expr: rtlola_frontend::mir::Expression,
    convert_to: &Type,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::Cast(
        convert_to.clone(),
        Box::new(convert_stream_expression(expr, None, sr2sr)?),
    ))
}

fn translate_parameter_access(
    target: rtlola_frontend::mir::StreamReference,
    parameter: usize,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::ParameterAccess(sr2sr[&target], parameter))
}

fn translate_is_fresh(
    target: rtlola_frontend::mir::StreamReference,
    parameters: Vec<rtlola_frontend::mir::Expression>,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::IsFresh {
        target: sr2sr[&target],
        parameters: parameters
            .into_iter()
            .map(|x| convert_stream_expression(x, None, sr2sr))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}

fn translate_get(
    target: rtlola_frontend::mir::StreamReference,
    parameters: Vec<rtlola_frontend::mir::Expression>,
    default: Expr,
    sr2sr: &HashMap<mir::StreamReference, StreamReference>,
) -> Result<ExprKind, LoweringError> {
    Ok(ExprKind::GetAccess {
        target: sr2sr[&target],
        default: Box::new(default),
        parameters: parameters
            .into_iter()
            .map(|x| convert_stream_expression(x, None, sr2sr))
            .collect::<Result<Vec<_>, LoweringError>>()?,
    })
}
