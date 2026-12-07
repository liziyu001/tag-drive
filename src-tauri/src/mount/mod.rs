mod names;
mod projection;
pub(crate) mod tag_target;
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
use serde::Serialize;
pub use windows::MountedDrive;

pub const FIXTURE_DIRECTORY: &str = "日本映画-修復版";

/// Mount a snapshot of the current catalog matches for `expression` in `directory`.
pub fn mount_query(database: &Path, directory: &Path, expression: &str) -> Result<MountedDrive> {
    let scope = Scope::open(directory)?;
    if !database.is_file() {
        return Err("Select an existing catalog.sqlite3 file.".into());
    }
    mount_catalog(&mut Catalog::open(database)?, &scope, expression)
}

pub(crate) fn mount_catalog(
    catalog: &mut Catalog,
    scope: &Scope,
    expression: &str,
) -> Result<MountedDrive> {
    let query = TagQuery::parse(expression)?;
    catalog.reconcile(scope)?;
    let mut entries = project(catalog.search(scope, &query)?);
    allocate_names(&mut entries);
    MountedDrive::open(entries)
}

#[derive(Clone, Serialize)]
pub(crate) struct MountInfo {
    pub root: String,
    pub expression: String,
    pub directory: String,
}

#[derive(Default)]
pub(crate) struct MountState(Option<(MountInfo, MountedDrive)>);

impl MountState {
    pub(crate) fn start(
        &mut self,
        expression: String,
        directory: String,
        mount: impl FnOnce() -> Result<MountedDrive>,
    ) -> Result<MountInfo> {
        if self.0.is_some() {
            return Err("Unmount the current drive before mounting another search.".into());
        }
        let drive = mount()?;
        let info = MountInfo {
            root: drive.root().to_string_lossy().into_owned(),
            expression,
            directory,
        };
        self.0 = Some((info.clone(), drive));
        Ok(info)
    }

    pub(crate) fn info(&self) -> Option<MountInfo> {
        self.0.as_ref().map(|(info, _)| info.clone())
    }

    pub(crate) fn open_explorer(&self) -> Result<()> {
        self.0
            .as_ref()
            .ok_or("Mount a search first.")?
            .1
            .open_explorer()
    }

    pub(crate) fn unmount(&mut self) {
        self.0.take();
    }
}

/// Mount disposable files under a fixed folder for the Windows development probe.
pub fn mount_fixture(paths: &[PathBuf]) -> Result<MountedDrive> {
    let mut entries = vec![
        ProjectedEntry::root(),
        ProjectedEntry {
            name: FIXTURE_DIRECTORY.into(),
            parent: 0,
            source: None,
            source_identity: None,
            tag_target: None,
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
            source_identity: None,
            tag_target: None,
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
