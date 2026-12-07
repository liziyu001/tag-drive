use std::{
    collections::HashSet,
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
    catalog::{Catalog, Item, Result, TagAssignment, error},
    catalog_path, display_path,
};

#[cfg(windows)]
use crate::mount::tag_target;

pub(crate) const WINDOW: &str = "quick-tag";

pub(crate) struct QuickTag {
    paths: Option<Result<Vec<PathBuf>>>,
    items: Mutex<Vec<Item>>,
}

impl QuickTag {
    pub(crate) fn new(paths: Option<Result<Vec<PathBuf>>>) -> Self {
        Self {
            paths,
            items: Mutex::new(Vec::new()),
        }
    }
}

pub(crate) fn launch_target(
    mut args: impl Iterator<Item = OsString>,
) -> Option<Result<Vec<PathBuf>>> {
    let mode = args.next()?;
    if mode == "--quick-tag" {
        return Some(match (args.next(), args.next()) {
            (Some(path), None) if Path::new(&path).is_absolute() => Ok(vec![PathBuf::from(path)]),
            _ => Err("Quick tagging requires one absolute file or folder path.".into()),
        });
    }
    #[cfg(windows)]
    if mode == "--quick-tag-selection" {
        return Some(read_selection(std::io::stdin().lock()));
    }
    None
}

#[cfg(windows)]
fn read_selection(input: impl std::io::Read) -> Result<Vec<PathBuf>> {
    use std::os::windows::ffi::OsStringExt;
    let paths: Vec<Vec<u16>> = serde_json::from_reader(input).map_err(error)?;
    Ok(paths
        .into_iter()
        .map(|path| PathBuf::from(OsString::from_wide(&path)))
        .collect())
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
    if tag_target::is_projection(path)? {
        return Err("Choose an original file or folder.".into());
    }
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

fn resolve_selection(path: &Path) -> Result<Item> {
    #[cfg(windows)]
    if path.is_absolute() && tag_target::is_projection(path)? {
        let original = tag_target::read_original(path)?;
        let item = resolve_target(&original.path)?;
        if item.folder != original.folder
            || (original.known_identity.is_some() && item.known_identity != original.known_identity)
        {
            return Err("The original item changed. Remount the search and try again.".into());
        }
        return Ok(item);
    }
    resolve_target(path)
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
    tags: Vec<TagAssignment>,
    folder: bool,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum SelectionDetails {
    Single(TargetDetails),
    Batch { count: usize, includes_folder: bool },
}

#[tauri::command]
pub(crate) async fn load_quick_tag(app: AppHandle) -> Result<SelectionDetails> {
    background(move || {
        let state = app.state::<QuickTag>();
        let paths = state.paths.as_ref().ok_or("Quick tagging is not active.")?;
        let paths = paths.as_ref().map_err(Clone::clone)?;
        let database = catalog_path(&app)?;
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for path in paths {
            let item = resolve_selection(path)
                .map_err(|issue| format!("{}\n{issue}", display_path(path)))?;
            if seen.insert(item.path.clone()) {
                items.push(item);
            }
        }
        let details = match items.as_slice() {
            [] => return Err("Select at least one source item.".into()),
            [item] => SelectionDetails::Single(TargetDetails {
                name: item
                    .path
                    .file_name()
                    .unwrap_or(item.path.as_os_str())
                    .to_string_lossy()
                    .into_owned(),
                path: display_path(&item.path),
                tags: Catalog::read_assignments(&database, std::slice::from_ref(item))?,
                folder: item.folder,
            }),
            _ => SelectionDetails::Batch {
                count: items.len(),
                includes_folder: items.iter().any(|item| item.folder),
            },
        };
        *state.items.lock().map_err(error)? = items;
        Ok(details)
    })
    .await
}

#[tauri::command]
pub(crate) async fn save_quick_tag(app: AppHandle, tag: String) -> Result<()> {
    background(move || {
        let state = app.state::<QuickTag>();
        let items = state.items.lock().map_err(error)?;
        if items.is_empty() {
            return Err("Choose a source item.".into());
        }
        for item in items.iter() {
            revalidate(item).map_err(|issue| format!("{}\n{issue}", display_path(&item.path)))?;
        }
        catalog(&app)?.add_quick_tag(&items, &tag)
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
        && let Err(std::sync::TryLockError::WouldBlock) =
            window.state::<QuickTag>().items.try_lock()
    {
        api.prevent_close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::Scope, tag_search::TagQuery};

    fn save(catalog: &mut Catalog, item: &Item, tag: &str) -> Result<()> {
        catalog.add_quick_tag(std::slice::from_ref(item), tag)
    }

    #[test]
    fn quick_tag_launch_accepts_one_native_path() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("日本語 珍藏.txt");
        assert_eq!(
            launch_target([OsString::from("--quick-tag"), path.clone().into()].into_iter()),
            Some(Ok(vec![path]))
        );
        assert!(
            launch_target([OsString::from("--quick-tag")].into_iter())
                .unwrap()
                .is_err()
        );
        assert!(launch_target([directory.path().as_os_str().to_owned()].into_iter()).is_none());
    }

    #[test]
    fn quick_tag_folder_covers_children_without_tracking_them() {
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
        assert_eq!(matches.len(), 2);
        assert!(matches.iter().any(|matched| matched.path == item.path));
    }

    #[test]
    fn quick_tag_batch_skips_duplicates_and_rolls_back_on_failure() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("映画.txt");
        let folder = directory.path().join("資料");
        fs::write(&file, "source").unwrap();
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("child.txt"), "child").unwrap();
        let scope = Scope::open(directory.path()).unwrap();
        let mut catalog = Catalog::open(&directory.path().join("catalog.sqlite3")).unwrap();
        let items = [
            resolve_target(&file).unwrap(),
            resolve_target(&folder).unwrap(),
        ];
        save(&mut catalog, &items[0], "珍藏").unwrap();
        catalog.add_quick_tag(&items, "珍藏").unwrap();
        assert_eq!(
            catalog
                .search(&scope, &TagQuery::parse("+珍藏").unwrap())
                .unwrap()
                .len(),
            3
        );
        fs::remove_file(folder.join("child.txt")).unwrap();
        fs::remove_dir(folder).unwrap();
        // Confirm the stale selection produces no partial write.
        if cfg!(windows) {
            assert!(catalog.add_quick_tag(&items, "failed").is_err());
            assert!(
                catalog
                    .search(&scope, &TagQuery::parse("+failed").unwrap())
                    .unwrap()
                    .is_empty()
            );
        }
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
            .search(&scope, &TagQuery::parse("+previous").unwrap())
            .unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].path, item.path);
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
    fn quick_tag_mount_resolves_originals_without_changing_snapshot() {
        let directory = tempfile::tempdir().unwrap();
        let archive = directory.path().join("archive");
        let first = archive.join("cut A").join("映画.txt");
        let second = archive.join("cut B").join("映画.txt");
        let folder = archive.join("資料");
        fs::create_dir_all(first.parent().unwrap()).unwrap();
        fs::create_dir_all(second.parent().unwrap()).unwrap();
        fs::create_dir(&folder).unwrap();
        fs::write(&first, b"first").unwrap();
        fs::write(&second, b"second").unwrap();
        fs::write(folder.join("child.txt"), b"child").unwrap();
        let component = "長".repeat(170);
        let long_parent = archive.join(&component).join(&component).join(&component);
        fs::create_dir_all(&long_parent).unwrap();
        let long_path = long_parent.join("long.txt");
        fs::write(&long_path, b"long").unwrap();
        let database = directory.path().join("catalog.sqlite3");
        let mut catalog = Catalog::open(&database).unwrap();
        for path in [&first, &second, &folder, &long_path] {
            save(&mut catalog, &resolve_target(path).unwrap(), "mounted").unwrap();
        }
        let scope = Scope::open(&archive).unwrap();
        {
            let drive =
                crate::mount::mount_catalog(&mut catalog, &scope, "+mounted -shortlist").unwrap();
            let root = drive.root();
            let unsuffixed = root.join("映画.txt");
            let suffixed = root.join("映画 (2).txt");
            let projected_folder = root.join("資料");
            let root_error = resolve_selection(root).err().unwrap();
            assert!(root_error.contains("no original item"), "{root_error}");
            assert_eq!(
                resolve_selection(&unsuffixed).unwrap().path,
                first.canonicalize().unwrap()
            );
            assert_eq!(
                resolve_selection(&root.join("long.txt")).unwrap().path,
                long_path.canonicalize().unwrap()
            );
            let selected = [
                resolve_selection(&suffixed).unwrap(),
                resolve_selection(&projected_folder).unwrap(),
                resolve_selection(&projected_folder.join("child.txt")).unwrap(),
            ];
            assert_eq!(selected[0].path, second.canonicalize().unwrap());
            assert_eq!(selected[1].path, folder.canonicalize().unwrap());
            assert_eq!(
                selected[2].path,
                folder.join("child.txt").canonicalize().unwrap()
            );
            catalog.add_quick_tag(&selected, "shortlist").unwrap();
            assert!(
                catalog
                    .assignments(&selected[2..])
                    .unwrap()
                    .iter()
                    .all(|tag| !tag.explicit)
            );
            assert_eq!(fs::read(suffixed).unwrap(), b"second");
            assert!(projected_folder.is_dir());
            assert!(unsuffixed.is_file());
        }
        let shortlist = catalog
            .search(&scope, &TagQuery::parse("+shortlist").unwrap())
            .unwrap();
        assert_eq!(shortlist.len(), 3);
        let drive =
            crate::mount::mount_catalog(&mut catalog, &scope, "+mounted -shortlist").unwrap();
        assert!(drive.root().join("映画.txt").is_file());
        assert!(!drive.root().join("映画 (2).txt").exists());
        assert!(!drive.root().join("資料").exists());
        assert_eq!(fs::read(second).unwrap(), b"second");
    }
}
