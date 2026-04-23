use ordered_float::NotNan;
use rtlola_io_plugins::value::Value;
use compute::predict::PolynomialRegressor;
use rtlola_streamir::ir::Type;

use crate::monitor::Time;

#[derive(Clone, Debug)]
pub(crate) struct PredictionOperation {
    time_x: Vec<f64>,
    value_y: Vec<f64>,
    pub(crate) over: usize,
    future: Time,
    val_ty: Type,
}

impl PredictionOperation {
    pub(crate) fn new(over: u32, future: Time, val_ty: Type) -> Self {
        Self {
            time_x: Vec::with_capacity(over as usize),
            value_y: Vec::with_capacity(over as usize),
            over: over as usize,
            future: future,
            val_ty: val_ty,
        }
    }

    pub(crate) fn accept_value(&mut self, ts: Time, val: Value) {
        let float_val = match val {
            Value::Unsigned(v) => v as f64,
            Value::Signed(v) => v as f64,
            Value::Float(v) => v.into_inner(),
            _ => unimplemented!("not a number")
        };
        let float_ts = ts.as_secs_f64();
        if self.time_x.len() == self.over {
            self.time_x.remove(0);
            self.value_y.remove(0);
        }
        self.time_x.push(float_ts);
        self.value_y.push(float_val);
    }

    pub(crate) fn get_value(&self, ts: Time) -> Value {
        let mut pr = PolynomialRegressor::new(2);
        pr.fit(&self.time_x, &self.value_y); // fit regressionfunction
        let fut_time = self.future.as_secs_f64() + ts.as_secs_f64();
        let fut = vec![fut_time];
        let binding = pr.predict(&fut);
        let res = binding.first().expect("model should return a value"); // res gets predicted value
        match self.val_ty {
            Type::UInt(_) => Value::Unsigned(*res as u64),
            Type::Int(_) => Value::Signed(*res as i64),
            Type::Float(_) => Value::Float(NotNan::new(*res).unwrap()),
            _ => unimplemented!("not a number")
        }
    }
}


