mod archive_picker;
mod catalog;
#[cfg(windows)]
mod desktop_mount;
#[cfg(windows)]
pub mod mount;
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
    selected: Option<(PathBuf, Option<Vec<u8>>)>,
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
}

#[derive(Serialize)]
struct RecursiveResult {
    selected: SelectedItem,
    count: usize,
}

impl SelectedItem {
    fn new(item: Item, tags: Vec<String>) -> Self {
        Self {
            path: display_path(&item.path),
            folder: item.folder,
            tags,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Selection {
    File,
    Folder,
    OpenedDirectory,
}

fn display_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}

fn catalog(app: &AppHandle) -> Result<Catalog> {
    let directory = app.path().app_local_data_dir().map_err(error)?;
    fs::create_dir_all(&directory).map_err(error)?;
    Catalog::open(&directory.join("catalog.sqlite3"))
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
        let scope = Scope::open(&path)?;
        let path = display_path(scope.path());
        let scan = scope.scan()?;
        catalog(&app)?.reconcile(&scope)?;
        let state = app.state::<Mutex<Session>>();
        let mut session = state.lock().map_err(error)?;
        session.scope_id += 1;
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
async fn pick_item(app: AppHandle, selection: Selection) -> Result<Option<SelectedItem>> {
    background(move || {
        let state = app.state::<Mutex<Session>>();
        let scope = state
            .lock()
            .map_err(error)?
            .scope
            .clone()
            .ok_or("Open an archive directory first.")?;
        let picker = app.dialog().file().set_directory(scope.path());
        let path = match selection {
            Selection::OpenedDirectory => Some(scope.path().to_owned()),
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
        let mut session = state.lock().map_err(error)?;
        if session.scope.as_ref() != Some(&scope) {
            return Err("The opened directory changed. Select the item again.".into());
        }
        let item = scope.item(&path)?;
        let mut catalog = catalog(&app)?;
        catalog.reconcile(&scope)?;
        let identity = item.filesystem_identity()?;
        let tags = catalog.track(&item)?;
        session.selected = Some((item.path.clone(), identity));
        Ok(Some(SelectedItem::new(item, tags)))
    })
    .await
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
    let (path, identity) = session.selected.as_ref().ok_or("Select an item first.")?;
    let item = scope.item(path)?;
    if identity.is_some() && item.filesystem_identity()? != *identity {
        return Err("The selected item changed. Select it again.".into());
    }
    operation(&mut catalog(app)?, scope, item)
}

#[tauri::command]
async fn edit_tag(app: AppHandle, name: String, add: bool) -> Result<SelectedItem> {
    background(move || {
        with_selected(&app, |catalog, _, item| {
            let tags = catalog.edit_tag(&item, &name, add)?;
            Ok(SelectedItem::new(item, tags))
        })
    })
    .await
}

#[tauri::command]
async fn recursive_apply(app: AppHandle, name: String) -> Result<RecursiveResult> {
    background(move || {
        with_selected(&app, |catalog, _, item| {
            let (count, tags) = catalog.recursive_apply(&item, &name)?;
            Ok(RecursiveResult {
                selected: SelectedItem::new(item, tags),
                count,
            })
        })
    })
    .await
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
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(Session::default()));
    #[cfg(windows)]
    let builder = builder.manage(Mutex::new(mount::MountState::default()));
    builder
        .invoke_handler(tauri::generate_handler![
            open_directory,
            list_archive_children,
            pick_item,
            edit_tag,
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
        .build(tauri::generate_context!())
        .expect("could not start Tag Drive")
        .run(|_app, _event| {
            #[cfg(windows)]
            if matches!(_event, tauri::RunEvent::Exit) {
                desktop_mount::close_mount(_app);
            }
        });
}
