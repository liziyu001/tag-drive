mod names;
mod projection;
#[cfg(test)]
mod tests;
mod windows;

use std::path::{Path, PathBuf};

use crate::{
    catalog::{Catalog, Result, Scope, error},
    tag_search::TagQuery,
};

use names::allocate_names;
use projection::{ProjectedEntry, project};
pub use windows::MountedDrive;

pub const FIXTURE_DIRECTORY: &str = "日本映画-修復版";

/// Mount a snapshot of the current catalog matches for `expression` in `directory`.
pub fn mount_query(database: &Path, directory: &Path, expression: &str) -> Result<MountedDrive> {
    let scope = Scope::open(directory)?;
    let query = TagQuery::parse(expression)?;
    if !database.is_file() {
        return Err("Select an existing catalog.sqlite3 file.".into());
    }
    let mut entries = project(Catalog::open(database)?.search(&scope, &query)?);
    allocate_names(&mut entries);
    MountedDrive::open(entries)
}

/// Mount disposable files under a fixed folder for the Windows development probe.
pub fn mount_fixture(paths: &[PathBuf]) -> Result<MountedDrive> {
    let mut entries = vec![
        ProjectedEntry::root(),
        ProjectedEntry {
            name: FIXTURE_DIRECTORY.into(),
            parent: 0,
            source: None,
        },
    ];
    for path in paths {
        let name = path.file_name().ok_or("Fixture file has no name.")?;
        let source = path.canonicalize().map_err(error)?;
        if !source.is_file() {
            return Err("Fixture inputs must be files.".into());
        }
        entries.push(ProjectedEntry {
            name: name.to_owned(),
            parent: 1,
            source: Some(source),
        });
    }
    allocate_names(&mut entries);
    if entries[2..]
        .iter()
        .zip(paths)
        .any(|(entry, path)| Some(entry.name.as_os_str()) != path.file_name())
    {
        return Err("Fixture inputs must have distinct names.".into());
    }
    MountedDrive::open(entries)
}
