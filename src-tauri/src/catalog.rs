use std::collections::BTreeSet;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

mod fingerprint;
pub(crate) mod identity;
mod reconcile;

use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde::Serialize;

use crate::tag_search::{TagQuery, tag_literal};

pub type Result<T> = std::result::Result<T, String>;
const CATALOG_VERSION: i64 = 4;

const SEARCHABLE_SCOPE: &str = "(i.path = ?1 OR (i.path >= ?2 AND i.path < ?3))
    AND i.id NOT IN (SELECT id FROM unavailable_items)";

#[derive(Serialize)]
pub struct ScopedTag {
    pub name: String,
    pub count: i64,
    pub literal: String,
}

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
    pub known_identity: Option<Vec<u8>>,
}

impl Item {
    pub fn filesystem_identity(&self) -> Result<Option<Vec<u8>>> {
        identity::read(&self.path).map_err(error)
    }

    #[cfg(windows)]
    pub(crate) fn mount_tag_key(&self, id: i64) -> MountTagKey {
        use sha2::{Digest, Sha256};

        let path = path_key(&self.path);
        let mut hash = Sha256::new();
        hash.update([u8::from(self.folder)]);
        hash.update((path.len() as u64).to_le_bytes());
        hash.update(path);
        if let Some(identity) = &self.known_identity {
            hash.update(identity);
        }
        let mut key = [0; 40];
        key[..8].copy_from_slice(&id.to_le_bytes());
        key[8..].copy_from_slice(&hash.finalize());
        key
    }
}

#[cfg(windows)]
pub(crate) type MountTagKey = [u8; 40];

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
            known_identity: None,
        })
    }

    pub fn scan(&self) -> Result<Scan> {
        walk(&self.0, |_, _| Ok(()))
    }

    fn bounds(&self) -> [Vec<u8>; 3] {
        let root = path_key(self.path());
        let separator = path_key(Path::new(std::path::MAIN_SEPARATOR_STR));
        let mut prefix = root.clone();
        if !prefix.ends_with(&separator) {
            prefix.extend(separator);
        }
        // Increase the last byte of the encoded separator to bound the descendant range.
        let mut limit = prefix.clone();
        *limit.last_mut().expect("directory prefix has a separator") += 1;
        [root, prefix, limit]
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

pub(crate) fn is_link(metadata: &Metadata) -> bool {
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

#[derive(Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub expression: String,
}

impl Catalog {
    #[cfg(windows)]
    pub(crate) fn mounted_tag_item(database: &Path, key: MountTagKey) -> Result<Item> {
        let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(error)?;
        let id = i64::from_le_bytes(key[..8].try_into().expect("mount key contains an item ID"));
        let record: Option<(Vec<u8>, bool, Option<Vec<u8>>)> = connection
            .query_row(
                "SELECT path, is_folder, identity FROM items WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(error)?;
        let stale = "The mounted item no longer matches its catalog record. Remount the search and try again.";
        let (path, folder, known_identity) = record.ok_or(stale)?;
        let item = Item {
            path: path_from_key(path)?,
            folder,
            known_identity,
        };
        if item.mount_tag_key(id) != key {
            return Err(stale.into());
        }
        Ok(item)
    }

    pub(crate) fn existing_tags(database: &Path, item: &Item) -> Result<Vec<String>> {
        Self::existing_batch_tags(database, std::slice::from_ref(item))
    }

    pub(crate) fn existing_batch_tags(database: &Path, items: &[Item]) -> Result<Vec<String>> {
        match fs::metadata(database) {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(issue) => return Err(error(issue)),
        }
        let mut connection =
            Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(error)?;
        let snapshot = connection.transaction().map_err(error)?;
        let version: i64 = snapshot
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(error)?;
        let mut tags = BTreeSet::new();
        for item in items {
            if let Some(id) = existing_tag_item(&snapshot, item, version)? {
                tags.extend(tags_for(&snapshot, id)?);
            }
        }
        Ok(tags.into_iter().collect())
    }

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
        if !(0..=CATALOG_VERSION).contains(&version) {
            return Err(format!("Unsupported catalog version {version}."));
        }
        if version == 0 {
            transaction.execute_batch(
                "CREATE TABLE items (id INTEGER PRIMARY KEY, path BLOB NOT NULL UNIQUE, is_folder INTEGER NOT NULL);
                 CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
                 CREATE TABLE item_tags (
                   item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                   tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
                   PRIMARY KEY (item_id, tag_id)
                 );",
            ).map_err(error)?;
        }
        if version < 2 {
            transaction
                .execute_batch(
                    "CREATE TABLE search_history (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    expression TEXT NOT NULL UNIQUE,
                    run_order INTEGER NOT NULL UNIQUE
                 );
                 PRAGMA user_version = 2;",
                )
                .map_err(error)?;
        }
        if version < 3 {
            transaction
                .execute_batch(
                    "ALTER TABLE items ADD COLUMN identity BLOB;
                 PRAGMA user_version = 3;",
                )
                .map_err(error)?;
        }
        if version < 4 {
            transaction
                .execute_batch(
                    "CREATE TABLE fingerprints (
                    item_id INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
                    scope BLOB NOT NULL,
                    size INTEGER NOT NULL,
                    digest BLOB NOT NULL,
                    modified TEXT NOT NULL
                 );
                 PRAGMA user_version = 4;",
                )
                .map_err(error)?;
        }
        transaction.commit().map_err(error)?;
        connection
            .execute_batch("CREATE TEMP TABLE unavailable_items (id INTEGER PRIMARY KEY);")
            .map_err(error)?;
        Ok(Self(connection))
    }

    pub fn track(&mut self, item: &Item) -> Result<Vec<String>> {
        let tx = self.0.transaction().map_err(error)?;
        let item_id = ensure_item(&tx, &item.path, item.folder)?;
        let tags = tags_for(&tx, item_id)?;
        tx.commit().map_err(error)?;
        Ok(tags)
    }

    pub fn scoped_tag_list(&mut self, scope: &Scope) -> Result<Vec<ScopedTag>> {
        self.reconcile(scope)?;
        let mut statement = self
            .0
            .prepare(&format!(
                "SELECT t.name, COUNT(*)
             FROM items i
             JOIN item_tags a ON a.item_id = i.id
             JOIN tags t ON t.id = a.tag_id
             WHERE {SEARCHABLE_SCOPE}
             GROUP BY t.id ORDER BY t.name"
            ))
            .map_err(error)?;
        statement
            .query_map(scope.bounds(), |row| {
                let name: String = row.get(0)?;
                Ok(ScopedTag {
                    literal: tag_literal(&name),
                    name,
                    count: row.get(1)?,
                })
            })
            .map_err(error)?
            .collect::<rusqlite::Result<_>>()
            .map_err(error)
    }

    pub fn search(&self, scope: &Scope, query: &TagQuery) -> Result<Vec<(i64, Item)>> {
        let [root, prefix, limit] = scope.bounds();

        let mut statement = self
            .0
            .prepare(&format!(
                "SELECT i.id, i.path, i.is_folder, i.identity FROM items i
             WHERE {SEARCHABLE_SCOPE}
               AND NOT EXISTS (
                 SELECT 1 FROM json_each(?4) required
                 WHERE NOT EXISTS (
                   SELECT 1 FROM item_tags a JOIN tags t ON t.id = a.tag_id
                   WHERE a.item_id = i.id AND t.name = required.value
                 )
               )
               AND (json_array_length(?5) = 0 OR EXISTS (
                 SELECT 1 FROM item_tags a JOIN tags t ON t.id = a.tag_id
                 JOIN json_each(?5) choice ON t.name = choice.value
                 WHERE a.item_id = i.id
               ))
               AND NOT EXISTS (
                 SELECT 1 FROM item_tags a JOIN tags t ON t.id = a.tag_id
                 JOIN json_each(?6) excluded ON t.name = excluded.value
                 WHERE a.item_id = i.id
               )
             ORDER BY i.path",
            ))
            .map_err(error)?;

        let parameters = params![
            root,
            prefix,
            limit,
            serde_json::to_string(&query.all).map_err(error)?,
            serde_json::to_string(&query.any).map_err(error)?,
            serde_json::to_string(&query.none).map_err(error)?
        ];
        let mut rows = statement.query(parameters).map_err(error)?;
        let mut matches = Vec::new();
        while let Some(row) = rows.next().map_err(error)? {
            let key: Vec<u8> = row.get(1).map_err(error)?;
            matches.push((
                row.get(0).map_err(error)?,
                Item {
                    path: path_from_key(key)?,
                    folder: row.get(2).map_err(error)?,
                    known_identity: row.get(3).map_err(error)?,
                },
            ));
        }
        Ok(matches)
    }

    pub fn run_search(
        &mut self,
        scope: &Scope,
        expression: &str,
        edit_id: Option<i64>,
    ) -> Result<usize> {
        let expression = expression.trim();
        let query = TagQuery::parse(expression)?;
        self.reconcile(scope)?;
        let count = self.search(scope, &query)?.len();
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(error)?;
        if let Some(id) = edit_id {
            tx.execute(
                "DELETE FROM search_history WHERE expression = ?1 AND id <> ?2",
                params![expression, id],
            )
            .map_err(error)?;
            let updated = tx
                .execute(
                    "UPDATE search_history SET expression = ?1,
                    run_order = (SELECT COALESCE(MAX(run_order), 0) + 1 FROM search_history)
                 WHERE id = ?2",
                    params![expression, id],
                )
                .map_err(error)?;
            if updated == 0 {
                return Err("This past search has already been removed.".into());
            }
        } else {
            tx.execute(
                "INSERT INTO search_history (expression, run_order)
                 VALUES (?1, (SELECT COALESCE(MAX(run_order), 0) + 1 FROM search_history))
                 ON CONFLICT(expression) DO UPDATE SET run_order = excluded.run_order",
                [expression],
            )
            .map_err(error)?;
        }
        tx.commit().map_err(error)?;
        Ok(count)
    }

    pub fn search_history(&self) -> Result<Vec<HistoryEntry>> {
        let mut statement = self
            .0
            .prepare("SELECT id, expression FROM search_history ORDER BY run_order DESC")
            .map_err(error)?;
        statement
            .query_map([], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    expression: row.get(1)?,
                })
            })
            .map_err(error)?
            .collect::<rusqlite::Result<_>>()
            .map_err(error)
    }

    pub fn remove_search(&mut self, id: i64) -> Result<()> {
        self.0
            .execute("DELETE FROM search_history WHERE id = ?1", [id])
            .map_err(error)?;
        Ok(())
    }

    pub fn edit_tag(&mut self, item: &Item, tag: &str, add: bool) -> Result<Vec<String>> {
        let tag = tag_name(tag)?;
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(error)?;
        let item_id = resolve_tag_item(&tx, item, false)?;
        if add {
            assign(&tx, item_id, ensure_tag(&tx, tag)?)?;
        } else {
            tx.execute("DELETE FROM item_tags WHERE item_id = ?1 AND tag_id = (SELECT id FROM tags WHERE name = ?2)", params![item_id, tag]).map_err(error)?;
        }
        let tags = tags_for(&tx, item_id)?;
        tx.commit().map_err(error)?;
        Ok(tags)
    }

    pub(crate) fn add_quick_tag(&mut self, items: &[Item], tag: &str) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(error)?;
        apply_batch_tag(&tx, items, tag, true)?;
        tx.commit().map_err(error)
    }

    pub(crate) fn edit_batch_tag(
        &mut self,
        items: &[Item],
        tag: &str,
        add: bool,
    ) -> Result<Vec<String>> {
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(error)?;
        let ids = apply_batch_tag(&tx, items, tag, add)?;
        let mut tags = BTreeSet::new();
        for id in ids {
            tags.extend(tags_for(&tx, id)?);
        }
        tx.commit().map_err(error)?;
        Ok(tags.into_iter().collect())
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

fn apply_batch_tag(tx: &Transaction<'_>, items: &[Item], tag: &str, add: bool) -> Result<Vec<i64>> {
    let tag = tag_name(tag)?;
    let tag_id = if add {
        Some(ensure_tag(tx, tag)?)
    } else {
        tx.query_row("SELECT id FROM tags WHERE name = ?1", [tag], |row| {
            row.get(0)
        })
        .optional()
        .map_err(error)?
    };
    let mut ids = Vec::with_capacity(items.len());
    for item in items {
        let id = if add {
            resolve_tag_item(tx, item, true).map(Some)
        } else {
            verify_tag_identity(item).and_then(|_| existing_tag_item(tx, item, CATALOG_VERSION))
        }
        .map_err(|issue| format!("{}\n{issue}", crate::display_path(&item.path)))?;
        let Some(id) = id else { continue };
        if let Some(tag_id) = tag_id {
            if add {
                assign(tx, id, tag_id)?;
            } else {
                tx.execute(
                    "DELETE FROM item_tags WHERE item_id = ?1 AND tag_id = ?2",
                    params![id, tag_id],
                )
                .map_err(error)?;
            }
        }
        ids.push(id);
    }
    Ok(ids)
}

fn path_key(path: &Path) -> Vec<u8> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str()
            .encode_wide()
            .flat_map(u16::to_le_bytes)
            .collect()
    }
    #[cfg(not(windows))]
    path.as_os_str().as_encoded_bytes().to_vec()
}

fn path_from_key(key: Vec<u8>) -> Result<PathBuf> {
    #[cfg(windows)]
    {
        use std::{ffi::OsString, os::windows::ffi::OsStringExt};
        let (units, remainder) = key.as_chunks::<2>();
        if !remainder.is_empty() {
            return Err("Invalid Windows path in the catalog.".into());
        }
        let wide: Vec<u16> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
        Ok(OsString::from_wide(&wide).into())
    }
    #[cfg(unix)]
    {
        use std::{ffi::OsString, os::unix::ffi::OsStringExt};
        Ok(OsString::from_vec(key).into())
    }
}

fn existing_tag_item(connection: &Connection, item: &Item, version: i64) -> Result<Option<i64>> {
    let key = path_key(&item.path);
    let item_id: Option<i64> = match version {
        0 => return Ok(None),
        1..=2 => connection
            .prepare_cached("SELECT id FROM items WHERE path = ?1 AND is_folder = ?2")
            .map_err(error)?
            .query_row(params![key, item.folder], |row| row.get(0)),
        3..=CATALOG_VERSION => connection
            .prepare_cached(
                "SELECT id FROM items WHERE path = ?1 AND is_folder = ?2
             AND (identity IS NULL OR identity = ?3)",
            )
            .map_err(error)?
            .query_row(params![key, item.folder, item.known_identity], |row| {
                row.get(0)
            }),
        _ => return Err(format!("Unsupported catalog version {version}.")),
    }
    .optional()
    .map_err(error)?;
    if item_id.is_none() && version >= 3 {
        quick_tag_moved_item(connection, item)
    } else {
        Ok(item_id)
    }
}

fn quick_tag_moved_item(connection: &Connection, item: &Item) -> Result<Option<i64>> {
    let Some(identity) = item.known_identity.as_deref() else {
        return Ok(None);
    };
    let recorded_here: bool = connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM items WHERE path = ?1)",
            [path_key(&item.path)],
            |row| row.get(0),
        )
        .map_err(error)?;
    if recorded_here {
        return Ok(None);
    }

    // An explicit selection can find a moved item by ID without scanning its archive.
    let mut statement = connection
        .prepare_cached("SELECT id, path FROM items WHERE identity = ?1 AND is_folder = ?2 LIMIT 2")
        .map_err(error)?;
    let mut records = statement
        .query(params![identity, item.folder])
        .map_err(error)?;
    let Some(record) = records.next().map_err(error)? else {
        return Ok(None);
    };
    let id = record.get(0).map_err(error)?;
    let previous = path_from_key(record.get(1).map_err(error)?)?;
    if records.next().map_err(error)?.is_some() {
        return Ok(None);
    }
    let displaced = match fs::symlink_metadata(&previous) {
        Err(issue) => matches!(
            issue.kind(),
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
        ),
        Ok(metadata) if !is_link(&metadata) => {
            identity::read(&previous).is_ok_and(|old| old.is_some_and(|old| old != identity))
        }
        Ok(_) => false,
    };
    Ok(displaced.then_some(id))
}

fn verify_tag_identity(item: &Item) -> Result<Option<Vec<u8>>> {
    let identity = item.filesystem_identity()?;
    if item.known_identity.is_some() && item.known_identity != identity {
        return Err("The selected item changed. Select it again.".into());
    }
    Ok(identity)
}

fn resolve_tag_item(tx: &Transaction<'_>, item: &Item, follow_move: bool) -> Result<i64> {
    let identity = verify_tag_identity(item)?;
    if follow_move && let Some(moved) = quick_tag_moved_item(tx, item)? {
        tx.execute(
            "UPDATE items SET path = ?1 WHERE id = ?2",
            params![path_key(&item.path), moved],
        )
        .map_err(error)?;
        return Ok(moved);
    }
    ensure_item_with_identity(tx, &item.path, item.folder, identity)
}

fn ensure_item(tx: &Transaction<'_>, path: &Path, folder: bool) -> Result<i64> {
    let identity = identity::read(path).map_err(error)?;
    ensure_item_with_identity(tx, path, folder, identity)
}

fn ensure_item_with_identity(
    tx: &Transaction<'_>,
    path: &Path,
    folder: bool,
    identity: Option<Vec<u8>>,
) -> Result<i64> {
    let key = path_key(path);
    let existing: Option<(i64, bool, Option<Vec<u8>>)> = tx
        .query_row(
            "SELECT id, is_folder, identity FROM items WHERE path = ?1",
            [&key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(error)?;
    if let Some((id, was_folder, old_identity)) = existing {
        if was_folder != folder || (old_identity.is_some() && old_identity != identity) {
            return Err("This path no longer identifies the tracked item. Run a search to reconcile the archive.".into());
        }
        if old_identity.is_none() && identity.is_some() {
            tx.execute(
                "UPDATE items SET identity = ?1 WHERE id = ?2",
                params![identity, id],
            )
            .map_err(error)?;
        }
        return Ok(id);
    }
    tx.execute(
        "INSERT INTO items (path, is_folder, identity) VALUES (?1, ?2, ?3)",
        params![key, folder, identity],
    )
    .map_err(error)?;
    Ok(tx.last_insert_rowid())
}

fn tags_for(connection: &Connection, item_id: i64) -> Result<Vec<String>> {
    let mut statement = connection.prepare_cached(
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
mod recovery_tests;
#[cfg(test)]
mod tests;
