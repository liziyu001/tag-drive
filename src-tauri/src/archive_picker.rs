use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use serde::Serialize;

use crate::{
    catalog::{Item, Result, Scope, error, is_link},
    display_path,
};

#[derive(Serialize)]
pub(crate) struct ArchiveEntry {
    pub path: String,
    pub name: String,
    pub folder: bool,
}

pub(crate) fn check_path(path: &Path) -> Result<()> {
    if is_link(&fs::symlink_metadata(path).map_err(error)?) {
        return Err("Archive paths through links or junctions are unavailable.".into());
    }
    Ok(())
}

pub(crate) fn resolve_item(scope: &Scope, input: &Path) -> Result<Item> {
    if input.as_os_str().is_empty() {
        return Err("Enter a file or folder path.".into());
    }
    let mut components = input.components();
    if input.is_absolute() {
        // Native dialogs and pasted paths need not use the canonical drive spelling.
        let anchor: PathBuf = components
            .by_ref()
            .take(scope.path().components().count())
            .collect();
        if anchor.canonicalize().map_err(error)? != scope.path() {
            return Err("That item is outside the opened directory.".into());
        }
        for path in anchor.ancestors().filter(|path| path.is_absolute()) {
            check_path(path)?;
        }
    }
    let mut path = scope.path().to_owned();
    check_path(&path)?;
    for component in components {
        match component {
            Component::Normal(name) => {
                path.push(name);
                check_path(&path)?;
            }
            Component::CurDir => {}
            Component::ParentDir if path != scope.path() => {
                path.pop();
            }
            _ => return Err("That item is outside the opened directory.".into()),
        }
    }
    scope.item(&path)
}

pub(crate) fn list(scope: &Scope, directory: &Path) -> Result<Vec<ArchiveEntry>> {
    let directory = resolve_item(scope, directory)?;
    if !directory.folder {
        return Err("Choose a folder to list its contents.".into());
    }
    let mut children = Vec::new();
    for entry in fs::read_dir(&directory.path).map_err(error)? {
        let entry = entry.map_err(error)?;
        let metadata = entry.metadata().map_err(error)?;
        if !is_link(&metadata) && (metadata.is_dir() || metadata.is_file()) {
            children.push(ArchiveEntry {
                path: display_path(&entry.path()),
                name: entry.file_name().to_string_lossy().into_owned(),
                folder: metadata.is_dir(),
            });
        }
    }
    children
        .sort_by_cached_key(|entry| (!entry.folder, entry.name.to_lowercase(), entry.name.clone()));
    Ok(children)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_picker_lists_only_direct_children() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("archive");
        fs::create_dir_all(root.join("写真")).unwrap();
        fs::write(root.join("写真/内部.jpg"), "").unwrap();
        fs::write(root.join("B.jpg"), "").unwrap();
        fs::write(root.join("a.jpg"), "").unwrap();
        let scope = Scope::open(&root).unwrap();
        let entries = list(&scope, &root).unwrap();
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>(),
            ["写真", "a.jpg", "B.jpg"]
        );
        assert!(entries[0].folder);
        assert!(list(&scope, Path::new("a.jpg")).is_err());
        assert!(list(&scope, Path::new("missing")).is_err());
    }

    #[test]
    fn archive_picker_resolves_relative_paths_inside_the_scope() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("archive");
        fs::create_dir_all(root.join("写真")).unwrap();
        fs::write(root.join("珍藏.jpg"), "").unwrap();
        let sibling = fixture.path().join("archive-old");
        fs::create_dir(&sibling).unwrap();
        let scope = Scope::open(&root).unwrap();
        assert_eq!(
            resolve_item(&scope, Path::new("写真/../珍藏.jpg"))
                .unwrap()
                .path,
            root.join("珍藏.jpg").canonicalize().unwrap()
        );
        assert!(resolve_item(&scope, Path::new("../archive-old")).is_err());
        assert!(resolve_item(&scope, &sibling).is_err());
        assert!(resolve_item(&scope, &root).unwrap().folder);
    }

    #[cfg(windows)]
    #[test]
    fn archive_picker_skips_and_rejects_junctions() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("archive");
        let target = root.join("original");
        let link = root.join("alias");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("photo.jpg"), "").unwrap();
        let output = std::process::Command::new("powershell.exe").args([
            "-NoProfile", "-NonInteractive", "-Command",
            "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:TAG_DRIVE_TEST_LINK -Target $env:TAG_DRIVE_TEST_TARGET | Out-Null"
        ]).env("TAG_DRIVE_TEST_LINK", &link).env("TAG_DRIVE_TEST_TARGET", &target).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let scope = Scope::open(&root).unwrap();
        assert_eq!(list(&scope, &root).unwrap().len(), 1);
        assert!(resolve_item(&scope, Path::new("alias/photo.jpg")).is_err());
        assert!(resolve_item(&scope, &link.join("photo.jpg")).is_err());
        fs::remove_dir(&link).unwrap();
    }
}
