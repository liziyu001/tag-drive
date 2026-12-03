#[tauri::command]
fn hello() -> Result<String, String> {
    let database = rusqlite::Connection::open_in_memory().map_err(|error| error.to_string())?;
    let version: String = database
        .query_row("SELECT sqlite_version()", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;

    Ok(format!("Hello from Rust and SQLite {version}."))
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![hello])
        .run(tauri::generate_context!())
        .expect("could not start Tag Drive");
}
