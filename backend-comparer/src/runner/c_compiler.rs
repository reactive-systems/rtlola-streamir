use std::{path::Path, process::Command};

use super::compiler_runner::Compiler;

pub(crate) struct OptimizedCCompiler;

impl Compiler for OptimizedCCompiler {
    fn lola_compiler(
        lola_path: &Path,
        compiler_binary: &Path,
        to: &Path,
        only_output: Option<&[String]>,
    ) -> Command {
        let mut cmd = Command::new(compiler_binary);
        cmd.args(["--main", "csv-offline", "--optimize", "--output-dir"])
            .arg(to)
            .arg(lola_path);
        if let Some(streams) = only_output {
            cmd.arg("--output-streams").arg(streams.join(","));
        }
        cmd
    }

    fn compile_generated(generated_code_path: &Path, binary_path: &Path) -> Command {
        let mut cmd = Command::new("gcc");
        cmd.arg("-o")
            .arg(binary_path)
            .arg(generated_code_path.join("monitor.c"))
            // .arg(generated_code_path.join("monitor.h"))
            .arg("-lm");

        cmd
    }

    fn binary_runner(binary_path: &Path, trace: &Path, _only_output: Option<&[String]>) -> Command {
        let mut cmd = Command::new(binary_path);
        cmd.arg(trace);
        cmd
    }
}

pub(crate) struct CCompiler;

impl Compiler for CCompiler {
    fn lola_compiler(
        lola_path: &Path,
        compiler_binary: &Path,
        to: &Path,
        only_output: Option<&[String]>,
    ) -> Command {
        let mut cmd = Command::new(compiler_binary);
        cmd.args(["--main", "csv-offline", "--output-dir"])
            .arg(to)
            .arg(lola_path);
        if let Some(streams) = only_output {
            cmd.arg("--output-streams").arg(streams.join(","));
        }
        cmd
    }

    fn compile_generated(generated_code_path: &Path, binary_path: &Path) -> Command {
        let mut cmd = Command::new("gcc");
        cmd.arg("-o")
            .arg(binary_path)
            .arg(generated_code_path.join("monitor.c"))
            // .arg(generated_code_path.join("monitor.h"))
            .arg("-lm");

        cmd
    }

    fn binary_runner(binary_path: &Path, trace: &Path, _only_output: Option<&[String]>) -> Command {
        let mut cmd = Command::new(binary_path);
        cmd.arg(trace);
        cmd
    }
}
