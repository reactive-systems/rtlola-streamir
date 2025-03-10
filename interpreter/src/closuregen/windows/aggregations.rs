use std::fmt::Debug;
use std::marker::PhantomData;
use std::ops::{Add, AddAssign};

use crate::value::Value;
use crate::Time;

pub(crate) trait Aggregation:
    Clone + Add<Output = Self> + AddAssign + Sized + std::fmt::Debug
{
    fn default(ts: Time) -> Self;

    fn from_value(v: Value, ts: Time) -> Self;

    fn lower(&self) -> Value;
}

#[derive(Debug, Clone)]
pub(crate) struct Sum<T: FromValue> {
    v: Value,
    _phantom: PhantomData<T>,
}
impl<T: FromValue> Sum<T> {
    fn new(v: Value) -> Self {
        Self {
            v,
            _phantom: PhantomData,
        }
    }
}

impl<T: FromValue> Aggregation for Sum<T> {
    fn default(_ts: Time) -> Self {
        Self::new(T::from_value(Value::Unsigned(0)))
    }

    fn from_value(v: Value, _ts: Time) -> Self {
        Self::new(T::from_value(v))
    }

    fn lower(&self) -> Value {
        self.v.clone()
    }
}

impl<T: FromValue> Add for Sum<T> {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.v + rhs.v)
    }
}

impl<T: FromValue> AddAssign for Sum<T> {
    fn add_assign(&mut self, rhs: Self) {
        self.v += rhs.v
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Count(usize);

impl Aggregation for Count {
    fn default(_ts: Time) -> Self {
        Count(0)
    }

    fn from_value(_v: Value, _ts: Time) -> Self {
        Count(1)
    }

    fn lower(&self) -> Value {
        Value::Unsigned(self.0 as u64)
    }
}

impl Add for Count {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Count(self.0 + rhs.0)
    }
}

impl AddAssign for Count {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Conjunction(Value);

impl Aggregation for Conjunction {
    fn default(_ts: Time) -> Self {
        Self(Value::Bool(true))
    }

    fn from_value(v: Value, _ts: Time) -> Self {
        Self(v)
    }

    fn lower(&self) -> Value {
        self.0.clone()
    }
}

impl Add for Conjunction {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl AddAssign for Conjunction {
    fn add_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Disjunction(Value);

impl Aggregation for Disjunction {
    fn default(_ts: Time) -> Self {
        Self(Value::Bool(false))
    }

    fn from_value(v: Value, _ts: Time) -> Self {
        Self(v)
    }

    fn lower(&self) -> Value {
        self.0.clone()
    }
}

impl Add for Disjunction {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl AddAssign for Disjunction {
    fn add_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0
    }
}

pub(crate) trait FromValue: Debug + Clone + Copy {
    fn from_value(v: Value) -> Value;
}

#[derive(Debug, Clone, Copy)]
pub struct Unsigned {}
impl FromValue for Unsigned {
    fn from_value(v: Value) -> Value {
        match v {
            Value::Bool(true) => Value::Unsigned(1),
            Value::Bool(false) => Value::Unsigned(0),
            Value::Unsigned(_) => v,
            Value::Signed(s) => Value::Unsigned(s as u64),
            Value::Float(_) | Value::Str(_) | Value::Tuple(_) | Value::None => {
                unreachable!("{}", v)
            }
        }
    }
}
