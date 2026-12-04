use std::{
    ffi::OsString,
    fs,
    path::{Component, Path, PathBuf},
    sync::Mutex,
};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow, Window, WindowEvent};

use crate::{
    archive_picker::check_path,
    background, catalog,
    catalog::{Catalog, Item, Result, error},
    display_path,
};

pub(crate) const WINDOW: &str = "quick-tag";

pub(crate) struct QuickTag {
    path: Option<Result<PathBuf>>,
    item: Mutex<Option<Item>>,
}

impl QuickTag {
    pub(crate) fn new(path: Option<Result<PathBuf>>) -> Self {
        Self {
            path,
            item: Mutex::new(None),
        }
    }
}

pub(crate) fn launch_target(mut args: impl Iterator<Item = OsString>) -> Option<Result<PathBuf>> {
    if args.next().as_deref()? != "--quick-tag" {
        return None;
    }
    Some(match (args.next(), args.next()) {
        (Some(path), None) if Path::new(&path).is_absolute() => Ok(PathBuf::from(path)),
        _ => Err("Quick tagging requires one absolute file or folder path.".into()),
    })
}

fn resolve_target(path: &Path) -> Result<Item> {
    if !path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err("Choose an absolute path to a source file or folder.".into());
    }
    #[cfg(windows)]
    require_source_volume(path)?;
    for ancestor in path
        .ancestors()
        .take_while(|ancestor| ancestor.is_absolute())
    {
        check_path(ancestor)?;
    }
    let path = path.canonicalize().map_err(error)?;
    let metadata = fs::symlink_metadata(&path).map_err(error)?;
    if !metadata.is_file() && !metadata.is_dir() {
        return Err("Choose a regular file or folder.".into());
    }
    let mut item = Item {
        path,
        folder: metadata.is_dir(),
        known_identity: None,
    };
    item.known_identity = item.filesystem_identity()?;
    Ok(item)
}

#[cfg(windows)]
fn require_source_volume(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{Win32::Storage::FileSystem::GetVolumeInformationW, core::PCWSTR};

    let root = path
        .ancestors()
        .take_while(|part| part.is_absolute())
        .last()
        .ok_or("Could not identify the source volume.")?;
    let mut root: Vec<u16> = root.as_os_str().encode_wide().collect();
    if root.last() != Some(&(b'\\' as u16)) {
        root.push(b'\\' as u16);
    }
    root.push(0);
    let mut filesystem = [0; 64];
    // The API reads a nul-terminated root and writes within the supplied slice.
    unsafe {
        GetVolumeInformationW(
            PCWSTR(root.as_ptr()),
            None,
            None,
            None,
            None,
            Some(&mut filesystem),
        )
    }
    .map_err(error)?;
    let name = String::from_utf16_lossy(&filesystem);
    if name.trim_end_matches('\0').ends_with("TagDrive") {
        return Err("Tag the original item instead of a mounted search result.".into());
    }
    Ok(())
}

fn save(catalog: &mut Catalog, item: &Item, tag: &str) -> Result<()> {
    catalog.edit_tag(item, tag, true).map(|_| ())
}

fn revalidate(item: &Item) -> Result<()> {
    let current = resolve_target(&item.path)?;
    if current.path != item.path
        || current.folder != item.folder
        || current.known_identity != item.known_identity
    {
        return Err("This item changed. Reopen quick tagging from Explorer.".into());
    }
    Ok(())
}

#[derive(Serialize)]
pub(crate) struct TargetDetails {
    name: String,
    path: String,
}

#[tauri::command]
pub(crate) async fn load_quick_tag(app: AppHandle) -> Result<TargetDetails> {
    background(move || {
        let state = app.state::<QuickTag>();
        let path = state.path.as_ref().ok_or("Quick tagging is not active.")?;
        let path = path.as_ref().map_err(Clone::clone)?;
        let resolved = resolve_target(path)?;
        let mut target = state.item.lock().map_err(error)?;
        let item = target.get_or_insert(resolved);
        Ok(TargetDetails {
            name: item
                .path
                .file_name()
                .unwrap_or(item.path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            path: display_path(&item.path),
        })
    })
    .await
}

#[tauri::command]
pub(crate) async fn save_quick_tag(app: AppHandle, tag: String) -> Result<()> {
    background(move || {
        let state = app.state::<QuickTag>();
        let target = state.item.lock().map_err(error)?;
        let item = target.as_ref().ok_or("Choose a source item.")?;
        revalidate(item)?;
        save(&mut catalog(&app)?, item, &tag)
    })
    .await
}

#[tauri::command]
pub(crate) fn dismiss_quick_tag(window: WebviewWindow) -> Result<()> {
    if window.label() != WINDOW {
        return Err("Quick tagging is not active.".into());
    }
    window.close().map_err(error)
}

pub(crate) fn window_event(window: &Window, event: &WindowEvent) {
    if window.label() == WINDOW
        && let WindowEvent::CloseRequested { api, .. } = event
        && let Err(std::sync::TryLockError::WouldBlock) = window.state::<QuickTag>().item.try_lock()
    {
        api.prevent_close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::Scope, tag_search::TagQuery};

    #[test]
    fn quick_tag_launch_accepts_one_native_path() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("日本語 珍藏.txt");
        assert_eq!(
            launch_target([OsString::from("--quick-tag"), path.clone().into()].into_iter()),
            Some(Ok(path))
        );
        assert!(
            launch_target([OsString::from("--quick-tag")].into_iter())
                .unwrap()
                .is_err()
        );
        assert!(launch_target([directory.path().as_os_str().to_owned()].into_iter()).is_none());
    }

    #[test]
    fn quick_tag_save_is_direct_and_visible_to_search() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("Archive");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("child.txt"), b"contents").unwrap();
        let item = resolve_target(&root).unwrap();
        let database = directory.path().join("catalog.sqlite3");
        assert!(!database.exists());
        assert!(resolve_target(&root.join("missing.txt")).is_err());
        let mut catalog = Catalog::open(&database).unwrap();
        revalidate(&item).unwrap();
        save(&mut catalog, &item, "珍藏").unwrap();
        save(&mut catalog, &item, "珍藏").unwrap();
        assert_eq!(catalog.track(&item).unwrap(), ["珍藏"]);
        let scope = Scope::open(&root).unwrap();
        let query = TagQuery::parse("+珍藏").unwrap();
        let matches = catalog.search(&scope, &query).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].1.path, item.path);
    }

    #[cfg(windows)]
    #[test]
    fn quick_tag_rejects_a_replaced_target() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("source.txt");
        fs::write(&path, b"original").unwrap();
        let item = resolve_target(&path).unwrap();
        fs::rename(&path, directory.path().join("moved.txt")).unwrap();
        fs::write(&path, b"replacement").unwrap();
        assert!(revalidate(&item).is_err());
        let mut catalog = Catalog::open(&directory.path().join("catalog.sqlite3")).unwrap();
        assert!(save(&mut catalog, &item, "test").is_err());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires the installed WinFsp driver and a free Windows drive letter"]
    fn quick_tag_rejects_a_projected_target() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.txt");
        fs::write(&source, b"original").unwrap();
        let drive = crate::mount::mount_fixture(&[source]).unwrap();
        let path = drive
            .root()
            .join(crate::mount::FIXTURE_DIRECTORY)
            .join("source.txt");
        assert!(path.is_file());
        let issue = resolve_target(&path).err().unwrap();
        assert!(issue.contains("mounted search result"), "{issue}");
    }
}
