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
    catalog_path, display_path,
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
    catalog.add_quick_tag(item, tag)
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
    tags: Vec<String>,
}

#[tauri::command]
pub(crate) async fn load_quick_tag(app: AppHandle) -> Result<TargetDetails> {
    background(move || {
        let state = app.state::<QuickTag>();
        let path = state.path.as_ref().ok_or("Quick tagging is not active.")?;
        let path = path.as_ref().map_err(Clone::clone)?;
        let item = resolve_target(path)?;
        let details = TargetDetails {
            name: item
                .path
                .file_name()
                .unwrap_or(item.path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            path: display_path(&item.path),
            tags: Catalog::existing_tags(&catalog_path(&app)?, &item)?,
        };
        let mut target = state.item.lock().map_err(error)?;
        target.get_or_insert(item);
        Ok(details)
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

    #[test]
    fn quick_tag_reads_tags_without_tracking() {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("catalog.sqlite3");
        let source = directory.path().join("映画.txt");
        let untracked = directory.path().join("untracked.txt");
        fs::write(&source, b"source").unwrap();
        fs::write(&untracked, b"untracked").unwrap();
        let tracked = resolve_target(&source).unwrap();
        let untracked = resolve_target(&untracked).unwrap();
        assert!(
            Catalog::existing_tags(&database, &tracked)
                .unwrap()
                .is_empty()
        );
        assert!(!database.exists());
        save(&mut Catalog::open(&database).unwrap(), &tracked, "珍藏").unwrap();
        let before = fs::read(&database).unwrap();
        assert_eq!(
            Catalog::existing_tags(&database, &tracked).unwrap(),
            ["珍藏"]
        );
        assert!(
            Catalog::existing_tags(&database, &untracked)
                .unwrap()
                .is_empty()
        );
        assert_eq!(fs::read(&database).unwrap(), before);
    }

    #[cfg(windows)]
    #[test]
    fn quick_tag_keeps_previous_tags_after_a_same_volume_rename() {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("catalog.sqlite3");
        let previous = directory.path().join("source.txt");
        let current = directory.path().join("renamed.txt");
        fs::write(&previous, b"source").unwrap();
        let mut catalog = Catalog::open(&database).unwrap();
        let original = resolve_target(&previous).unwrap();
        catalog.edit_tag(&original, "previous", true).unwrap();
        fs::rename(previous, &current).unwrap();
        let item = resolve_target(&current).unwrap();
        assert_eq!(
            Catalog::existing_tags(&database, &item).unwrap(),
            ["previous"]
        );
        save(&mut catalog, &item, "quick").unwrap();
        assert_eq!(
            Catalog::existing_tags(&database, &item).unwrap(),
            ["previous", "quick"]
        );
        let scope = Scope::open(directory.path()).unwrap();
        let matches = catalog
            .search(&scope, &TagQuery::parse("").unwrap())
            .unwrap();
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
        let database = directory.path().join("catalog.sqlite3");
        let mut catalog = Catalog::open(&database).unwrap();
        save(&mut catalog, &item, "original tag").unwrap();
        fs::rename(&path, directory.path().join("moved.txt")).unwrap();
        fs::write(&path, b"replacement").unwrap();
        assert!(revalidate(&item).is_err());
        assert!(save(&mut catalog, &item, "test").is_err());
        let replacement = resolve_target(&path).unwrap();
        assert!(
            Catalog::existing_tags(&database, &replacement)
                .unwrap()
                .is_empty()
        );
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
