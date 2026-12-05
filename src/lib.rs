//! Vegapunk OS: an engineering control plane for agentic software development.
//!
//! The binary in `src/main.rs` only forwards process arguments and standard
//! streams to [`cli::run`] and turns the returned [`Status`] into an exit code.

pub mod cli;
pub mod detect;
pub mod discover;
pub mod doctor;
pub mod error;
pub mod files;
pub mod interview;
pub mod manifest;
pub mod project;
pub mod report;
pub mod text;

pub use error::{Error, Status};
