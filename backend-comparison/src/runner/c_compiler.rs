use std::{path::Path, process::Command};

use super::compiler_runner::Compiler;

pub(crate) struct CCompiler;

impl Compiler for CCompiler {
    fn lola_compiler(lola_path: &Path, compiler_binary: &Path, compiled_path: &Path) -> Command {
        todo!();
        let mut cmd = Command::new(compiler_binary);
        cmd.arg("--main")
            .arg("csv-offline")
            .arg("--verbosity")
            .arg("outputs")
            .arg(lola_path);
        cmd
    }

    fn compile_generated(generated_code_path: &Path, binary_path: &Path) -> Command {
        let mut cmd = Command::new("gcc");
        // treat warnings as errors
        cmd.arg("-Werror")
            .arg("-o")
            .arg(binary_path)
            .args(["-x", "c"])
            .arg(generated_code_path)
            // math library
            .arg("-lm")
            // pthread library
            .arg("-lpthread");
        cmd
    }

    fn binary_runner(binary_path: &Path, trace: &Path) -> Command {
        let mut cmd = Command::new(binary_path);
        cmd.arg(trace);
        cmd
    }
}
