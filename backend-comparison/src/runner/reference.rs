use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

use crate::error::Error;

use super::Runner;

/// Produces reference log output from a reference file.
///
/// The references are expected to be in the following directory structure:
/// reference_dir      (first argument to Reference::new)
/// |-spec_name        (for example simple_ac for the specification specs/simple_ac.lola)
/// | |-trace_name.ref (for example two-ints.ref for the trace traces/two-ints.csv)
/// | |-...
/// |-...
///
/// The reference file contains the expected log output.
pub(crate) struct Reference {
    spec_dir: PathBuf,
}

impl Reference {
    pub(crate) fn new(reference_dir: &Path, spec: &Path) -> Result<Self, Error> {
        if !reference_dir.is_dir() {
            return Err(format!(
                "\"{}\" should be a directory holding the reference files.",
                reference_dir.display()
            )
            .into());
        }

        let spec_name = spec.file_stem().unwrap();

        let spec_dir = reference_dir.join(spec_name);
        if !spec_dir.is_dir() {
            return Err(format!(
                "\"{}\" does not exist or is not a directory.",
                spec_dir.display()
            )
            .into());
        }

        Ok(Reference { spec_dir })
    }
}

impl Runner for Reference {
    fn run(&self, trace: &Path) -> Result<super::RunOutput, Error> {
        let trace_name = trace.file_stem().unwrap();

        let reference_file = self.spec_dir.join(trace_name).with_extension("ref");
        if !reference_file.is_file() {
            return Err(format!(
                "reference file {} does not exist.",
                reference_file.display()
            )
            .into());
        }

        let reference_file = File::open(reference_file).expect("error reading reference file");
        let reader = BufReader::new(reference_file);

        super::RunOutput::from_reader(reader)
    }
}
