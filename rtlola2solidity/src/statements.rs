use close::CloseFunction;
use input::EvalInputFunction;
use shift::ShiftFunction;
use spawn::SpawnFunction;
use std::fmt::Write;
use streamir_lib::{
    formatter::{
        guards::GuardFormatter,
        statements::{DefaultStmtFormatter, StmtFormatter},
    },
    ir::{
        expressions::Expr,
        memory::{Parameter, StreamMemory},
        InputReference, OutputReference, StreamReference,
    },
};
mod close;
mod eval;
mod input;
mod shift;
mod spawn;

use crate::SolidityFormatter;

impl DefaultStmtFormatter for SolidityFormatter {
    fn shift(&self, sr: StreamReference) -> String {
        self.call_function(ShiftFunction(sr), vec![])
    }

    fn input(&self, sr: InputReference) -> String {
        let sref = StreamReference::In(sr);
        let name = self.name(sref);
        match self.stream_memory(sref) {
            StreamMemory::NoMemory => "".into(),
            StreamMemory::Static(_) => self.call_function(EvalInputFunction(sref), vec![]),
            _ => unreachable!("for inputs"),
        }
    }

    fn spawn(
        &self,
        sr: OutputReference,
        with: Option<Vec<Expr>>,
        _local_frequencies: Vec<streamir_lib::ir::LocalFreqRef>,
        _windows: Vec<streamir_lib::ir::WindowReference>,
    ) -> String {
        self.call_function(SpawnFunction { sr, with }, vec![])
    }

    fn eval(
        &self,
        sr: streamir_lib::ir::OutputReference,
        with: streamir_lib::ir::expressions::Expr,
    ) -> String {
        todo!()
    }

    fn close(
        &self,
        sr: OutputReference,
        _local_frequencies: Vec<streamir_lib::ir::LocalFreqRef>,
        _windows: Vec<streamir_lib::ir::WindowReference>,
    ) -> String {
        self.call_function(CloseFunction(sr), vec![])
    }

    fn r#if(
        &self,
        guard: streamir_lib::ir::Guard,
        cons: streamir_lib::ir::Stmt,
        alt: Option<streamir_lib::ir::Stmt>,
    ) -> String {
        let cond = self.guard(guard);
        let cons = self.stmt(cons);
        if let Some(alt) = alt {
            let alt = self.stmt(alt);
            format!("if ({cond}) {{ {cons} }} else {{ {alt} }}")
        } else {
            format!("if ({cond}) {{ {cons} }}")
        }
    }

    fn iterate(
        &self,
        sr: Vec<streamir_lib::ir::OutputReference>,
        inner: streamir_lib::ir::Stmt,
    ) -> String {
        todo!()
    }

    fn assign(
        &self,
        sr: Vec<streamir_lib::ir::OutputReference>,
        parameter_expr: Vec<streamir_lib::ir::expressions::Expr>,
        inner: streamir_lib::ir::Stmt,
    ) -> String {
        todo!()
    }
}

impl SolidityFormatter {
    fn param_access(&self, sr: StreamReference) -> String {
        self.sr2memory[&sr]
            .parameters()
            .unwrap()
            .iter()
            .map(|Parameter { name, ty: _ }| format!("[{name}]"))
            .collect()
    }

    fn set_buffer_value(&self, sr: StreamReference, value: &str) -> String {
        let memory = self.stream_memory(sr);
        let name = self.name(sr);
        match memory {
            StreamMemory::NoMemory => unreachable!(),
            StreamMemory::Static(buffer) | StreamMemory::Dynamic { buffer, .. } => match buffer {
                streamir_lib::ir::memory::StreamBuffer::SingleValue => {
                    format!("{name}_buffer = {value};\n{name}_valid = true;")
                }
                streamir_lib::ir::memory::StreamBuffer::Bounded(_) => format!("{name}_buffer[{name}_current] = {value};\n{name}_valid[{name}_current] = true;"),
                streamir_lib::ir::memory::StreamBuffer::UnBounded => unimplemented!("Unbounded streambuffer not implemented"),
            },
            StreamMemory::Instances { buffer, parameter: _ } => {
                let parameter = self.param_access(sr);
                match buffer {
                    streamir_lib::ir::memory::StreamBuffer::SingleValue => {
                        let mut res = format!("{name}_buffer{parameter}.{name}_buffer = {value};\n");
                        write!(res, "{name}_buffer{parameter}.{name}_valid = true;").unwrap();
                        res
                    }
                    streamir_lib::ir::memory::StreamBuffer::Bounded(_) => {
                        let mut res = format!("{name}_buffer{parameter}.{name}_buffer[{name}_buffer{parameter}.{name}_current] = {value};");
                        write!(res, "\n{name}_buffer{parameter}.{name}_valid[{name}_buffer{parameter}.{name}_current] = true;").unwrap();
                        res
                    },
                    streamir_lib::ir::memory::StreamBuffer::UnBounded => unimplemented!("Unbounded streambuffer not implemented"),
                }
            },
        }
    }
}
