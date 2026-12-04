mod archive_picker;
mod catalog;
#[cfg(windows)]
mod desktop_mount;
#[cfg(windows)]
mod explorer_command;
#[cfg(windows)]
pub mod mount;
mod quick_tag;
mod tag_search;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use catalog::{Catalog, HistoryEntry, Item, Result, Scan, Scope, ScopedTag, error};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
struct Session {
    scope: Option<Scope>,
    scope_id: u64,
    selection_request: u64,
    selected: Option<ActiveSelection>,
}

enum ActiveSelection {
    Single(Item),
    Batch(Vec<Item>),
}

impl Session {
    fn begin_selection(&mut self, scope_id: u64, request_id: u64) -> Result<Scope> {
        if self.scope_id != scope_id || request_id <= self.selection_request {
            return Err("The selection changed. Choose the item again.".into());
        }
        let scope = self
            .scope
            .clone()
            .ok_or("Open an archive directory first.")?;
        self.selection_request = request_id;
        Ok(scope)
    }

    fn check_selection(&self, scope_id: u64, request_id: u64) -> Result<()> {
        if self.scope_id != scope_id || self.selection_request != request_id {
            return Err("The selection changed. Choose the item again.".into());
        }
        Ok(())
    }
}

#[derive(Serialize)]
struct OpenDirectory {
    path: String,
    scope_id: u64,
    scan: Scan,
}

#[derive(Serialize)]
struct SelectedItem {
    path: String,
    folder: bool,
    tags: Vec<String>,
    ancestors: Vec<String>,
}

#[derive(Serialize)]
struct RecursiveResult {
    selected: SelectedItem,
    count: usize,
}

impl SelectedItem {
    fn new(scope: &Scope, item: &Item, tags: Vec<String>) -> Self {
        let mut ancestors: Vec<_> = item
            .path
            .ancestors()
            .skip(1)
            .take_while(|path| path.starts_with(scope.path()))
            .map(display_path)
            .collect();
        ancestors.reverse();
        Self {
            path: display_path(&item.path),
            folder: item.folder,
            tags,
            ancestors,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Selection {
    File,
    Folder,
    Path { path: String },
}

fn display_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}

fn catalog_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(error)?
        .join("catalog.sqlite3"))
}

fn catalog(app: &AppHandle) -> Result<Catalog> {
    let path = catalog_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(error)?;
    }
    Catalog::open(&path)
}

async fn background<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(error)?
}

#[tauri::command]
async fn open_directory(app: AppHandle, startup: bool) -> Result<Option<OpenDirectory>> {
    background(move || {
        let path = if startup {
            std::env::args_os().nth(1).map(PathBuf::from)
        } else {
            app.dialog()
                .file()
                .set_title("Open archive directory")
                .blocking_pick_folder()
                .map(|path| path.into_path().map_err(error))
                .transpose()?
        };
        let Some(path) = path else { return Ok(None) };
        #[cfg(windows)]
        if std::path::absolute(&path)
            .is_ok_and(|absolute| mount::tag_target::is_projection(&absolute).unwrap_or(false))
        {
            return Err(
                "Open the original archive directory instead of a mounted search result.".into(),
            );
        }
        let scope = Scope::open(&path)?;
        let path = display_path(scope.path());
        let scan = scope.scan()?;
        catalog(&app)?.reconcile(&scope)?;
        let state = app.state::<Mutex<Session>>();
        let mut session = state.lock().map_err(error)?;
        session.scope_id += 1;
        session.selection_request = 0;
        session.scope = Some(scope);
        session.selected = None;
        Ok(Some(OpenDirectory {
            path,
            scan,
            scope_id: session.scope_id,
        }))
    })
    .await
}

#[tauri::command]
async fn list_archive_children(
    app: AppHandle,
    scope_id: u64,
    path: String,
) -> Result<Vec<archive_picker::ArchiveEntry>> {
    background(move || {
        let state = app.state::<Mutex<Session>>();
        let scope = {
            let session = state.lock().map_err(error)?;
            if session.scope_id != scope_id {
                return Err("The opened directory changed.".into());
            }
            session
                .scope
                .clone()
                .ok_or("Open an archive directory first.")?
        };
        let entries = archive_picker::list(&scope, Path::new(&path))?;
        if state.lock().map_err(error)?.scope_id != scope_id {
            return Err("The opened directory changed.".into());
        }
        Ok(entries)
    })
    .await
}

#[tauri::command]
async fn pick_item(
    app: AppHandle,
    scope_id: u64,
    request_id: u64,
    selection: Selection,
) -> Result<Option<SelectedItem>> {
    let scope = app
        .state::<Mutex<Session>>()
        .lock()
        .map_err(error)?
        .begin_selection(scope_id, request_id)?;
    background(move || {
        let picker = app.dialog().file().set_directory(scope.path());
        let path = match selection {
            Selection::Path { path } => Some(PathBuf::from(
                path.strip_prefix('"')
                    .and_then(|inner| inner.strip_suffix('"'))
                    .unwrap_or(&path),
            )),
            Selection::Folder => picker
                .blocking_pick_folder()
                .map(|path| path.into_path().map_err(error))
                .transpose()?,
            Selection::File => picker
                .blocking_pick_file()
                .map(|path| path.into_path().map_err(error))
                .transpose()?,
        };
        let Some(path) = path else { return Ok(None) };
        let item = capture_selection_item(&scope, &path)?;
        let state = app.state::<Mutex<Session>>();
        let mut session = state.lock().map_err(error)?;
        session.check_selection(scope_id, request_id)?;
        let mut catalog = catalog(&app)?;
        catalog.reconcile(&scope)?;
        let tags = catalog.track(&item)?;
        let details = SelectedItem::new(&scope, &item, tags);
        session.selected = Some(ActiveSelection::Single(item));
        Ok(Some(details))
    })
    .await
}

fn capture_selection_item(scope: &Scope, path: &Path) -> Result<Item> {
    let mut item = archive_picker::resolve_item(scope, path)?;
    item.known_identity = item.filesystem_identity()?;
    Ok(item)
}

fn capture_archive_batch(scope: &Scope, paths: Vec<String>) -> Result<Option<ActiveSelection>> {
    use std::collections::HashSet;

    if paths.is_empty() {
        return Ok(None);
    }
    let mut seen = HashSet::new();
    let mut items = Vec::with_capacity(paths.len());
    for path in paths {
        let item = capture_selection_item(scope, Path::new(&path))
            .map_err(|issue| format!("{path}\n{issue}"))?;
        if seen.insert(item.path.clone()) {
            items.push(item);
        }
    }
    if items.len() < 2 {
        return Err("Choose at least two different items for batch tagging.".into());
    }
    Ok(Some(ActiveSelection::Batch(items)))
}

#[tauri::command]
async fn pick_archive_batch(
    app: AppHandle,
    scope_id: u64,
    request_id: u64,
    paths: Vec<String>,
) -> Result<Vec<String>> {
    let scope = app
        .state::<Mutex<Session>>()
        .lock()
        .map_err(error)?
        .begin_selection(scope_id, request_id)?;
    background(move || {
        let selected = capture_archive_batch(&scope, paths)?;
        let tags = match &selected {
            Some(ActiveSelection::Batch(items)) => {
                Catalog::existing_batch_tags(&catalog_path(&app)?, items)?
            }
            _ => Vec::new(),
        };
        let state = app.state::<Mutex<Session>>();
        let mut session = state.lock().map_err(error)?;
        session.check_selection(scope_id, request_id)?;
        session.selected = selected;
        Ok(tags)
    })
    .await
}

fn revalidate_selection_item(scope: &Scope, selected: &Item) -> Result<Item> {
    let item = capture_selection_item(scope, &selected.path)?;
    if item.path != selected.path
        || item.folder != selected.folder
        || item.known_identity != selected.known_identity
    {
        return Err("The selected item changed. Select it again.".into());
    }
    Ok(item)
}

fn with_selected<T>(
    app: &AppHandle,
    operation: impl FnOnce(&mut Catalog, &Scope, Item) -> Result<T>,
) -> Result<T> {
    let state = app.state::<Mutex<Session>>();
    let session = state.lock().map_err(error)?;
    let scope = session
        .scope
        .as_ref()
        .ok_or("Open an archive directory first.")?;
    let Some(ActiveSelection::Single(selected)) = session.selected.as_ref() else {
        return Err("Select a single item first.".into());
    };
    let item = revalidate_selection_item(scope, selected)?;
    operation(&mut catalog(app)?, scope, item)
}

#[tauri::command]
async fn edit_tag(app: AppHandle, name: String, add: bool) -> Result<SelectedItem> {
    background(move || {
        with_selected(&app, |catalog, scope, item| {
            let tags = catalog.edit_tag(&item, &name, add)?;
            Ok(SelectedItem::new(scope, &item, tags))
        })
    })
    .await
}

fn edit_archive_batch(
    catalog: &mut Catalog,
    scope: &Scope,
    items: &[Item],
    name: &str,
    add: bool,
) -> Result<Vec<String>> {
    for item in items {
        revalidate_selection_item(scope, item)
            .map_err(|issue| format!("{}\n{issue}", display_path(&item.path)))?;
    }
    catalog.edit_batch_tag(items, name, add)
}

#[tauri::command]
async fn edit_archive_batch_tag(app: AppHandle, name: String, add: bool) -> Result<Vec<String>> {
    background(move || {
        let state = app.state::<Mutex<Session>>();
        let session = state.lock().map_err(error)?;
        let scope = session
            .scope
            .as_ref()
            .ok_or("Open an archive directory first.")?;
        let Some(ActiveSelection::Batch(items)) = session.selected.as_ref() else {
            return Err("Select two or more items first.".into());
        };
        edit_archive_batch(&mut catalog(&app)?, scope, items, &name, add)
    })
    .await
}

#[tauri::command]
async fn recursive_apply(app: AppHandle, name: String) -> Result<RecursiveResult> {
    background(move || {
        with_selected(&app, |catalog, scope, item| {
            let (count, tags) = catalog.recursive_apply(&item, &name)?;
            Ok(RecursiveResult {
                selected: SelectedItem::new(scope, &item, tags),
                count,
            })
        })
    })
    .await
}

#[cfg(test)]
mod picker_tests {
    use super::*;

    #[test]
    fn archive_batch_validates_scope_and_saves_only_selected_items() {
        let fixture = tempfile::tempdir().unwrap();
        let archive = fixture.path().join("archive");
        let folder = archive.join("資料");
        fs::create_dir_all(&folder).unwrap();
        fs::write(archive.join("映画.txt"), "file").unwrap();
        fs::write(folder.join("child.txt"), "child").unwrap();
        fs::write(fixture.path().join("outside.txt"), "outside").unwrap();
        let scope = Scope::open(&archive).unwrap();
        assert!(
            capture_archive_batch(&scope, vec!["映画.txt".into(), "../outside.txt".into()])
                .is_err()
        );
        assert!(capture_archive_batch(&scope, vec!["映画.txt".into(), "映画.txt".into()]).is_err());
        assert!(capture_archive_batch(&scope, Vec::new()).unwrap().is_none());
        let Some(ActiveSelection::Batch(items)) =
            capture_archive_batch(&scope, vec!["映画.txt".into(), "資料".into()]).unwrap()
        else {
            panic!("expected a batch");
        };
        let mut catalog = Catalog::open(&fixture.path().join("catalog.sqlite3")).unwrap();
        assert_eq!(
            edit_archive_batch(&mut catalog, &scope, &items, "珍藏", true).unwrap(),
            ["珍藏"]
        );
        edit_archive_batch(&mut catalog, &scope, &items, "珍藏", true).unwrap();
        let matches = catalog
            .search(&scope, &tag_search::TagQuery::parse("+珍藏").unwrap())
            .unwrap();
        assert_eq!(matches.len(), 2);
        assert!(matches.iter().any(|(_, item)| item.folder));
        assert!(
            !matches
                .iter()
                .any(|(_, item)| item.path.ends_with("child.txt"))
        );

        fs::remove_file(archive.join("映画.txt")).unwrap();
        assert!(edit_archive_batch(&mut catalog, &scope, &items, "invalid", true).is_err());
        let matches = catalog
            .search(&scope, &tag_search::TagQuery::parse("+invalid").unwrap())
            .unwrap();
        assert!(matches.is_empty());
    }

    #[test]
    fn archive_batch_unions_tags_and_removes_only_selected_assignments() {
        let fixture = tempfile::tempdir().unwrap();
        let archive = fixture.path().join("archive");
        fs::create_dir(&archive).unwrap();
        for path in ["first.txt", "second.txt", "untagged.txt", "unselected.txt"] {
            fs::write(archive.join(path), path).unwrap();
        }
        let scope = Scope::open(&archive).unwrap();
        let database = fixture.path().join("catalog.sqlite3");
        let Some(ActiveSelection::Batch(items)) = capture_archive_batch(
            &scope,
            vec![
                "first.txt".into(),
                "second.txt".into(),
                "untagged.txt".into(),
            ],
        )
        .unwrap() else {
            panic!("expected a batch");
        };
        assert!(
            Catalog::existing_batch_tags(&database, &items)
                .unwrap()
                .is_empty()
        );
        assert!(!database.exists());
        let mut catalog = Catalog::open(&database).unwrap();
        catalog.edit_tag(&items[0], "first", true).unwrap();
        catalog.edit_tag(&items[1], "second", true).unwrap();
        catalog.edit_tag(&items[0], "shared", true).unwrap();
        catalog.edit_tag(&items[1], "shared", true).unwrap();
        let unselected = capture_selection_item(&scope, &archive.join("unselected.txt")).unwrap();
        catalog.edit_tag(&unselected, "shared", true).unwrap();
        assert_eq!(
            Catalog::existing_batch_tags(&database, &items).unwrap(),
            ["first", "second", "shared"]
        );

        assert_eq!(
            edit_archive_batch(&mut catalog, &scope, &items, "shared", false).unwrap(),
            ["first", "second"]
        );
        let shared = tag_search::TagQuery::parse("+shared").unwrap();
        let matches = catalog.search(&scope, &shared).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].1.path, unselected.path);
        assert_eq!(
            edit_archive_batch(&mut catalog, &scope, &items, "first", false).unwrap(),
            ["second"]
        );
        assert_eq!(
            catalog
                .search(&scope, &tag_search::TagQuery::parse("").unwrap())
                .unwrap()
                .len(),
            3
        );

        fs::remove_file(&items[2].path).unwrap();
        assert!(edit_archive_batch(&mut catalog, &scope, &items, "second", false).is_err());
        assert_eq!(
            Catalog::existing_tags(&database, &items[1]).unwrap(),
            ["second"]
        );
    }

    #[test]
    fn archive_picker_rejects_late_selection_for_the_same_or_an_older_scope() {
        let archive = tempfile::tempdir().unwrap();
        let scope = Scope::open(archive.path()).unwrap();
        let mut session = Session {
            scope: Some(scope),
            scope_id: 1,
            ..Session::default()
        };
        assert!(session.begin_selection(1, 1).is_ok());
        assert!(session.begin_selection(1, 3).is_ok());
        assert!(session.begin_selection(1, 2).is_err());
        assert!(session.check_selection(1, 1).is_err());
        assert!(session.check_selection(1, 3).is_ok());
        session.scope_id += 1;
        session.selection_request = 0;
        assert!(session.check_selection(1, 3).is_err());
        assert!(session.begin_selection(2, 1).is_ok());
    }
}

#[tauri::command]
async fn save_recovery_fingerprint(app: AppHandle) -> Result<()> {
    background(move || {
        with_selected(&app, |catalog, scope, item| {
            catalog.save_fingerprint(scope, &item)
        })
    })
    .await
}

#[tauri::command]
async fn run_search(app: AppHandle, expression: String, edit_id: Option<i64>) -> Result<usize> {
    background(move || {
        let state = app.state::<Mutex<Session>>();
        let session = state.lock().map_err(error)?;
        let scope = session
            .scope
            .as_ref()
            .ok_or("Open an archive directory first.")?;
        catalog(&app)?.run_search(scope, &expression, edit_id)
    })
    .await
}

#[tauri::command]
async fn get_scoped_tags(app: AppHandle) -> Result<Vec<ScopedTag>> {
    background(move || {
        let scope = app
            .state::<Mutex<Session>>()
            .lock()
            .map_err(error)?
            .scope
            .clone()
            .ok_or("Open an archive directory first.")?;
        catalog(&app)?.scoped_tag_list(&scope)
    })
    .await
}

#[tauri::command]
fn format_tag_query(groups: tag_search::TagQuery) -> String {
    groups.expression()
}

#[tauri::command]
fn parse_tag_query(expression: &str) -> Result<tag_search::TagQuery> {
    tag_search::TagQuery::parse(expression)
}

#[tauri::command]
async fn get_search_history(app: AppHandle) -> Result<Vec<HistoryEntry>> {
    background(move || catalog(&app)?.search_history()).await
}

#[tauri::command]
async fn remove_search(app: AppHandle, id: i64) -> Result<()> {
    background(move || catalog(&app)?.remove_search(id)).await
}

pub fn run() {
    #[cfg(windows)]
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--explorer-command-server"))
    {
        if let Err(issue) = explorer_command::run() {
            eprintln!("Tag Drive Explorer command: {issue}");
            std::process::exit(1);
        }
        return;
    }
    let quick_tag = quick_tag::launch_target(std::env::args_os().skip(1));
    let mut context = tauri::generate_context!();
    if quick_tag.is_some() {
        let window = &mut context.config_mut().app.windows[0];
        window.label = quick_tag::WINDOW.into();
        window.title = "Tag with Tag Drive".into();
        window.width = 480.0;
        window.height = 340.0;
        window.min_width = Some(360.0);
        window.min_height = Some(270.0);
        window.center = true;
    }
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(quick_tag::QuickTag::new(quick_tag))
        .manage(Mutex::new(Session::default()));
    #[cfg(windows)]
    let builder = builder.manage(Mutex::new(mount::MountState::default()));
    builder
        .on_window_event(quick_tag::window_event)
        .invoke_handler(tauri::generate_handler![
            quick_tag::load_quick_tag,
            quick_tag::save_quick_tag,
            quick_tag::dismiss_quick_tag,
            open_directory,
            list_archive_children,
            pick_item,
            pick_archive_batch,
            edit_tag,
            edit_archive_batch_tag,
            recursive_apply,
            save_recovery_fingerprint,
            run_search,
            get_scoped_tags,
            format_tag_query,
            parse_tag_query,
            get_search_history,
            remove_search,
            #[cfg(windows)]
            desktop_mount::start_mount,
            #[cfg(windows)]
            desktop_mount::get_mount_info,
            #[cfg(windows)]
            desktop_mount::open_mount,
            #[cfg(windows)]
            desktop_mount::unmount_search
        ])
        .build(context)
        .expect("could not start Tag Drive")
        .run(|_app, _event| {
            #[cfg(windows)]
            if matches!(_event, tauri::RunEvent::Exit) {
                desktop_mount::close_mount(_app);
            }
        });
}
