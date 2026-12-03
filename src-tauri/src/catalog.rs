use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, Transaction, params};
use serde::Serialize;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, PartialEq, Eq)]
pub struct Scope(PathBuf);

#[derive(Default, Serialize)]
pub struct Scan {
    pub folders: usize,
    pub files: usize,
    pub unreadable: usize,
}

pub struct Item {
    pub path: PathBuf,
    pub folder: bool,
}

impl Scope {
    pub fn open(path: &Path) -> Result<Self> {
        let metadata = fs::symlink_metadata(path).map_err(error)?;
        if !metadata.is_dir() || is_link(&metadata) {
            return Err("Open a directory rather than a file or directory link.".into());
        }
        Ok(Self(path.canonicalize().map_err(error)?))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn item(&self, path: &Path) -> Result<Item> {
        let metadata = fs::symlink_metadata(path).map_err(error)?;
        if is_link(&metadata) || (!metadata.is_file() && !metadata.is_dir()) {
            return Err("Select a regular file or folder inside the opened directory.".into());
        }
        let path = path.canonicalize().map_err(error)?;
        if !path.starts_with(&self.0) {
            return Err("That item is outside the opened directory.".into());
        }
        Ok(Item {
            path,
            folder: metadata.is_dir(),
        })
    }

    pub fn scan(&self) -> Result<Scan> {
        walk(&self.0, |_, _| Ok(()))
    }
}

fn walk(root: &Path, mut visit: impl FnMut(&Path, bool) -> Result<()>) -> Result<Scan> {
    let mut report = Scan::default();
    let mut pending = vec![root.to_owned()];
    while let Some(path) = pending.pop() {
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            report.unreadable += 1;
            continue;
        };
        if is_link(&metadata) {
            continue;
        }
        if metadata.is_dir() {
            report.folders += 1;
            visit(&path, true)?;
            match fs::read_dir(&path) {
                Ok(entries) => {
                    for entry in entries {
                        match entry {
                            Ok(entry) => pending.push(entry.path()),
                            Err(_) => report.unreadable += 1,
                        }
                    }
                }
                Err(_) => report.unreadable += 1,
            }
        } else if metadata.is_file() {
            report.files += 1;
            visit(&path, false)?;
        }
    }
    Ok(report)
}

fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Windows directory junctions are reparse points even when is_symlink is false.
        if metadata.is_dir() && metadata.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    metadata.is_symlink()
}

pub struct Catalog(Connection);

impl Catalog {
    pub fn open(path: &Path) -> Result<Self> {
        let mut connection = Connection::open(path).map_err(error)?;
        connection
            .pragma_update(None, "foreign_keys", true)
            .map_err(error)?;
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(error)?;
        let version: i64 = transaction
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(error)?;
        match version {
            0 => transaction.execute_batch(
                "CREATE TABLE items (id INTEGER PRIMARY KEY, path BLOB NOT NULL UNIQUE, is_folder INTEGER NOT NULL);
                 CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
                 CREATE TABLE item_tags (
                   item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                   tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
                   PRIMARY KEY (item_id, tag_id)
                 );
                 PRAGMA user_version = 1;",
            ).map_err(error)?,
            1 => (),
            _ => return Err(format!("Unsupported catalog version {version}.")),
        }
        transaction.commit().map_err(error)?;
        Ok(Self(connection))
    }

    pub fn track(&mut self, item: &Item) -> Result<Vec<String>> {
        let tx = self.0.transaction().map_err(error)?;
        let item_id = ensure_item(&tx, &item.path, item.folder)?;
        let tags = tags_for(&tx, item_id)?;
        tx.commit().map_err(error)?;
        Ok(tags)
    }

    pub fn edit_tag(&mut self, item: &Item, tag: &str, add: bool) -> Result<Vec<String>> {
        let tag = tag_name(tag)?;
        let tx = self.0.transaction().map_err(error)?;
        let item_id = ensure_item(&tx, &item.path, item.folder)?;
        if add {
            assign(&tx, item_id, ensure_tag(&tx, tag)?)?;
        } else {
            tx.execute("DELETE FROM item_tags WHERE item_id = ?1 AND tag_id = (SELECT id FROM tags WHERE name = ?2)", params![item_id, tag]).map_err(error)?;
        }
        let tags = tags_for(&tx, item_id)?;
        tx.commit().map_err(error)?;
        Ok(tags)
    }

    pub fn recursive_apply(&mut self, folder: &Item, tag: &str) -> Result<(usize, Vec<String>)> {
        if !folder.folder {
            return Err("Recursive apply needs a folder.".into());
        }
        let tag = tag_name(tag)?;
        let tx = self.0.transaction().map_err(error)?;
        let tag_id = ensure_tag(&tx, tag)?;
        let scan = walk(&folder.path, |path, is_folder| {
            assign(&tx, ensure_item(&tx, path, is_folder)?, tag_id)
        })?;
        if scan.unreadable > 0 || scan.folders == 0 {
            return Err("The whole folder could not be read. No tags were changed.".into());
        }
        let tags = tags_for(&tx, ensure_item(&tx, &folder.path, true)?)?;
        tx.commit().map_err(error)?;
        Ok((scan.files + scan.folders, tags))
    }
}

fn tag_name(tag: &str) -> Result<&str> {
    let tag = tag.trim();
    if tag.is_empty() {
        return Err("Enter a tag name.".into());
    }
    Ok(tag)
}

fn ensure_tag(tx: &Transaction<'_>, tag: &str) -> Result<i64> {
    tx.execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", [tag])
        .map_err(error)?;
    tx.query_row("SELECT id FROM tags WHERE name = ?1", [tag], |row| {
        row.get(0)
    })
    .map_err(error)
}

fn assign(tx: &Transaction<'_>, item: i64, tag: i64) -> Result<()> {
    tx.execute(
        "INSERT OR IGNORE INTO item_tags (item_id, tag_id) VALUES (?1, ?2)",
        params![item, tag],
    )
    .map_err(error)?;
    Ok(())
}

fn ensure_item(tx: &Transaction<'_>, path: &Path, folder: bool) -> Result<i64> {
    #[cfg(windows)]
    let key: Vec<u8> = {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str()
            .encode_wide()
            .flat_map(u16::to_le_bytes)
            .collect()
    };
    #[cfg(not(windows))]
    let key = path.as_os_str().as_encoded_bytes().to_vec();

    tx.execute(
        "INSERT OR IGNORE INTO items (path, is_folder) VALUES (?1, ?2)",
        params![&key, folder],
    )
    .map_err(error)?;
    tx.query_row("SELECT id FROM items WHERE path = ?1", [&key], |row| {
        row.get(0)
    })
    .map_err(error)
}

fn tags_for(tx: &Transaction<'_>, item_id: i64) -> Result<Vec<String>> {
    let mut statement = tx.prepare(
        "SELECT tags.name FROM tags JOIN item_tags ON tags.id = item_tags.tag_id WHERE item_tags.item_id = ?1 ORDER BY tags.name",
    ).map_err(error)?;
    statement
        .query_map([item_id], |row| row.get(0))
        .map_err(error)?
        .collect::<rusqlite::Result<_>>()
        .map_err(error)
}

pub fn error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests;
