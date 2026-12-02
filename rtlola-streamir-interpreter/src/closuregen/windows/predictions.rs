use std::{collections::VecDeque, fmt::Debug};

use compute::predict::PolynomialRegressor;
use dyn_clone::DynClone;
use ordered_float::NotNan;
use rtlola_io_plugins::value::Value;
use rtlola_streamir::ir::expressions::PredictionFunction;

use crate::monitor::Time;

/// A method that predicts a future value from the last values of a stream.
pub(crate) trait PredictionModel: DynClone + Debug + Send + Sync {
    /// Fits the model to the (timestamp, value) pairs, oldest first.
    fn fit(&mut self, values: &VecDeque<(f64, f64)>);
    /// The value predicted at time `x`, or `None` if the model cannot predict.
    fn predict(&self, x: f64) -> Option<f64>;
}
dyn_clone::clone_trait_object!(PredictionModel);

/// Predicts the value of a float stream with a model fitted to its last values.
#[derive(Clone, Debug)]
pub(crate) struct PredictionMemory {
    /// The timestamps and values the model is fitted to, oldest first
    values: VecDeque<(f64, f64)>,
    over: usize,
    future: Time,
    model: Box<dyn PredictionModel>,
}

impl PredictionMemory {
    pub(crate) fn new(over: u32, function: PredictionFunction, future: Time) -> Self {
        let model: Box<dyn PredictionModel> = match function {
            PredictionFunction::Linear | PredictionFunction::PolyReg => Box::new(Polynomial {
                degree: function.degree(),
                coefficients: Vec::new(),
            }),
        };
        Self {
            values: VecDeque::with_capacity(over as usize),
            over: over as usize,
            future,
            model,
        }
    }

    /// The value predicted for `future` after the timestamp.
    pub(crate) fn get_value(&self, ts: Time) -> Value {
        // The model is only fitted once there are `over` values.
        if self.values.len() < self.over {
            return Value::None;
        }
        self.model
            .predict((ts + self.future).as_secs_f64())
            .and_then(|prediction| NotNan::new(prediction).ok())
            .map_or(Value::None, Value::Float)
    }

    /// Adds the value and refits the model to the last `over` values.
    pub(crate) fn accept_value(&mut self, ts: Time, value: Value) {
        let Value::Float(value) = value else {
            unreachable!("only float streams can be predicted")
        };
        if self.values.len() == self.over {
            self.values.pop_front();
        }
        self.values
            .push_back((ts.as_secs_f64(), value.into_inner()));
        if self.values.len() == self.over {
            self.model.fit(&self.values);
        }
    }
}

/// A polynomial of the given degree, fitted by least squares.
#[derive(Clone, Debug)]
struct Polynomial {
    degree: usize,
    /// The coefficients of the fitted polynomial, constant term first
    coefficients: Vec<f64>,
}

impl PredictionModel for Polynomial {
    fn fit(&mut self, values: &VecDeque<(f64, f64)>) {
        let (x, y): (Vec<f64>, Vec<f64>) = values.iter().copied().unzip();
        let mut regressor = PolynomialRegressor::new(self.degree);
        regressor.fit(&x, &y);
        self.coefficients = regressor.coef;
    }

    fn predict(&self, x: f64) -> Option<f64> {
        // Horner's method
        Some(
            self.coefficients
                .iter()
                .rev()
                .fold(0.0, |acc, c| acc * x + c),
        )
    }
}
