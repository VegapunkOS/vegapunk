//! The project doctor (Spec 005): judges what Vegapunk sees of a project.
//! No I/O: `project::doctor` gathers the inputs.

/// What is at `.vegapunk/project.toml.tmp` (005-CHK-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Temporary {
    /// Nothing, or no `.vegapunk` directory.
    Absent,
    /// Something: a file, a directory, a link, or anything else.
    Present,
    /// It could not be checked, for this reason.
    Unchecked(String),
}
