//! An interpreter based one JIT compilation of the StreamIR

#![forbid(unused_must_use)]
#![warn(
    missing_docs,
    missing_debug_implementations,
    missing_copy_implementations,
    trivial_casts,
    trivial_numeric_casts,
    unsafe_code,
    unstable_features,
    unused_import_braces,
    unused_qualifications
)]

pub use rtlola_io_plugins;

mod closuregen;
// pub mod csv;
pub mod config;
mod memory;
pub mod monitor;
#[cfg(feature = "queries")]
pub mod queries;
pub mod queued;
mod schedule;
#[cfg(test)]
mod tests;
pub mod verdict;
