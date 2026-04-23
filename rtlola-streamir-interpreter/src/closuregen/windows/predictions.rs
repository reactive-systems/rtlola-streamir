use std::marker::PhantomData;

use compute::predict::PolynomialRegressor;
use ordered_float::NotNan;
use rtlola_io_plugins::value::Value;
use rtlola_streamir::ir::Type;

use crate::{closuregen::windows::PredictionTrait, monitor::Time};

#[derive(Clone, Debug)]
pub(crate) struct PredictionMemory<PredictMethod> {
    time_x: Vec<f64>,
    value_y: Vec<f64>,
    pub(crate) over: usize,
    future: Time,
    val_ty: Type,
    method: PhantomData<PredictMethod>,
}

impl<M> PredictionMemory<M> {
    pub(crate) fn new(over: u32, future: Time, val_ty: Type) -> Self {
        Self {
            time_x: Vec::with_capacity(over as usize),
            value_y: Vec::with_capacity(over as usize),
            over: over as usize,
            future: future,
            val_ty: val_ty,
            method: PhantomData,
        }
    }
}

impl<M: PredictMethod> PredictionTrait for PredictionMemory<M> {
    fn get_value(&self, ts: Time) -> Value {
        if self.time_x.len() < self.over {
            return Value::None;
        };
        let fut_time = self.future.as_secs_f64() + ts.as_secs_f64();
        let res = M::predict(&self.time_x, &self.value_y, fut_time);
        if res.is_nan() {
            return Value::None;
        }
        match self.val_ty {
            Type::UInt(_) => Value::Unsigned(res as u64),
            Type::Int(_) => Value::Signed(res as i64),
            Type::Float(_) => Value::Float(NotNan::new(res).unwrap()),
            _ => unimplemented!("not a number"),
        }
    }

    fn accept_value(&mut self, ts: Time, val: Value) {
        let float_val = match val {
            Value::Unsigned(v) => v as f64,
            Value::Signed(v) => v as f64,
            Value::Float(v) => v.into_inner(),
            _ => unimplemented!("not a number"),
        };
        let float_ts = ts.as_secs_f64();
        if self.time_x.len() == self.over {
            self.time_x.remove(0);
            self.value_y.remove(0);
        }
        self.time_x.push(float_ts);
        self.value_y.push(float_val);
    }
}

trait PredictMethod: std::fmt::Debug + Send + Sync + Clone {
    fn predict(x_times: &[f64], y_value: &[f64], fut_time: f64) -> f64;
}

#[derive(Debug, Clone)]
pub(crate) struct Polyreg<const DEGREE: usize>;

impl<const DEGREE: usize> PredictMethod for Polyreg<DEGREE> {
    fn predict(x_times: &[f64], y_value: &[f64], fut_time: f64) -> f64 {
        let mut pr = PolynomialRegressor::new(DEGREE);
        pr.fit(x_times, y_value); // fit regressionfunction
        let fut = vec![fut_time];
        let binding = pr.predict(&fut);
        *binding.first().expect("model should return a value")
    }
}
