use std::{
    collections::{BTreeMap, HashMap},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

use thiserror::Error;

#[derive(Debug)]
pub struct ConstructStore<F: FilesFormatter>(Mutex<HashMap<PathBuf, FileConstructs<F>>>);

impl<F: FilesFormatter> Default for ConstructStore<F> {
    fn default() -> Self {
        Self(Mutex::new(HashMap::new()))
    }
}

#[derive(Debug, Clone)]
struct FileConstructs<F: FilesFormatter>(BTreeMap<F::Key, String>);

impl<F: FilesFormatter> Default for FileConstructs<F> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

#[derive(Debug, Error)]
pub enum ConstructWriteError {
    #[error("The output file already exists")]
    AlreadyExist(PathBuf),
    #[error("IO Error")]
    IO(#[from] std::io::Error),
}

pub trait FilesFormatter
where
    Self: Sized,
{
    type Key: Ord + std::fmt::Debug;
    fn get_construct_store(&self) -> &ConstructStore<Self>;

    fn add_requirement_string<P: AsRef<Path>>(&self, file: P, key: Self::Key, requirement: String) {
        let store = self.get_construct_store();
        let mut store = store.0.lock().unwrap();
        if !store.contains_key(file.as_ref()) {
            store.insert(file.as_ref().to_owned(), FileConstructs::default());
        }
        let file = store.get_mut(file.as_ref()).unwrap();
        if !file.0.contains_key(&key) {
            file.0.insert(key, requirement);
        }
    }

    fn add_requirement<P: AsRef<Path>, R: Requirement<Self>>(&self, file: P, requirement: R) {
        let key = requirement.key();
        let string = requirement.format(self);
        self.add_requirement_string(file, key, string);
    }

    fn overwrite(&self) -> bool {
        false
    }

    fn generate_files(self) -> Result<(), ConstructWriteError> {
        let mut store = self.get_construct_store().0.lock().unwrap();
        for (path, content) in store.drain() {
            if path.exists() && !self.overwrite() {
                return Err(ConstructWriteError::AlreadyExist(path));
            }
            let file = std::fs::File::create(path)?;
            let writer = BufWriter::new(file);
            self.write_file(writer, content.0.into_values())?;
        }
        Ok(())
    }

    fn write_file<W: Write>(
        &self,
        mut w: W,
        constructs: impl Iterator<Item = String>,
    ) -> Result<(), ConstructWriteError> {
        for construct in constructs {
            write!(w, "{construct}")?;
        }
        Ok(())
    }
}

pub trait Requirement<F: FilesFormatter> {
    fn key(&self) -> F::Key;
    fn format(self, formatter: &F) -> String;
}
