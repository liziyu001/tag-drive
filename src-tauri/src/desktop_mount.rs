use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::catalog::{Result, error};
use crate::mount::{MountInfo, MountState, mount_catalog};
use crate::{Session, background, catalog, display_path};

#[tauri::command]
pub async fn start_mount(app: AppHandle, expression: String) -> Result<MountInfo> {
    background(move || {
        let state = app.state::<Mutex<MountState>>();
        let scope = app
            .state::<Mutex<Session>>()
            .lock()
            .map_err(error)?
            .scope
            .clone()
            .ok_or("Open an archive directory first.")?;
        state.lock().map_err(error)?.start(
            expression.trim().to_owned(),
            display_path(scope.path()),
            || mount_catalog(&mut catalog(&app)?, &scope, &expression),
        )
    })
    .await
}

#[tauri::command]
pub async fn get_mount_info(app: AppHandle) -> Result<Option<MountInfo>> {
    background(move || {
        Ok(app
            .state::<Mutex<MountState>>()
            .lock()
            .map_err(error)?
            .info())
    })
    .await
}

#[tauri::command]
pub fn open_mount(app: AppHandle) -> Result<()> {
    app.state::<Mutex<MountState>>()
        .lock()
        .map_err(error)?
        .open_explorer()
}

#[tauri::command]
pub async fn unmount_search(app: AppHandle) -> Result<()> {
    background(move || {
        app.state::<Mutex<MountState>>()
            .lock()
            .map_err(error)?
            .unmount();
        Ok(())
    })
    .await
}

pub fn close_mount(app: &AppHandle) {
    let state = app.state::<Mutex<MountState>>();
    state
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .unmount();
}
