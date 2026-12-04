//! The application layer: what `vegapunk init` and `vegapunk project` do
//! (Spec 001), coordinating the manifest, the filesystem, detection, and the
//! report.

use std::io::Write;
use std::path::Path;

use crate::detect;
use crate::error::Error;
use crate::files;
use crate::manifest;
use crate::report::{self, Report};

/// `vegapunk project`: reads and validates the manifest, runs detection, and
/// prints the report. Changes nothing (001-PRJ-01).
///
/// # Errors
///
/// A missing or invalid manifest, a project directory that cannot be listed,
/// or output that cannot be written.
pub fn show(root: &Path, json: bool, stdout: &mut dyn Write) -> Result<(), Error> {
    let bytes = files::read_manifest(root)?;
    let manifest = manifest::parse(&bytes).map_err(Error::InvalidManifest)?;
    let detection = detect::analyze(&files::walk(root, &files::LIMITS)?);
    let report = Report {
        name: &manifest.name,
        layout: report::layout_view(manifest.layout, &detection),
        detection: &detection,
    };
    let output = if json {
        report::json(&report)
    } else {
        report::text(&report)
    };
    report::write(stdout, &output)
}
