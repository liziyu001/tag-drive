use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

mod fingerprint;
pub(crate) mod identity;
mod reconcile;
mod search;

use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde::Serialize;

use crate::tag_search::TagQuery;

pub type Result<T> = std::result::Result<T, String>;
const CATALOG_VERSION: i64 = 4;

#[derive(Serialize)]
pub struct ScopedTag {
    pub name: String,
    pub literal: String,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct SearchTotals {
    pub files: usize,
    pub folders: usize,
}

#[derive(Serialize)]
pub(crate) struct TagAssignment {
    pub name: String,
    pub explicit: bool,
    pub inherited_from: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Scope(PathBuf);

#[derive(Default, Serialize)]
pub struct Scan {
    pub folders: usize,
    pub files: usize,
    pub unreadable: usize,
}

#[derive(Clone)]
pub struct Item {
    pub path: PathBuf,
    pub folder: bool,
    pub known_identity: Option<Vec<u8>>,
}

impl Item {
    pub fn filesystem_identity(&self) -> Result<Option<Vec<u8>>> {
        identity::read(&self.path).map_err(error)
    }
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
    #[cfg(test)]
    pub(crate) fn existing_tags(database: &Path, item: &Item) -> Result<Vec<String>> {
        Self::existing_batch_tags(database, std::slice::from_ref(item))
    }

    #[cfg(test)]
    pub(crate) fn existing_batch_tags(database: &Path, items: &[Item]) -> Result<Vec<String>> {
        Ok(Self::read_assignments(database, items)?
            .into_iter()
            .map(|tag| tag.name)
            .collect())
    }

    pub(crate) fn read_assignments(database: &Path, items: &[Item]) -> Result<Vec<TagAssignment>> {
        let Some(mut connection) = open_read_only(database)? else {
            return Ok(Vec::new());
        };
        let snapshot = connection.transaction().map_err(error)?;
        assignments_for(&snapshot, items)
    }

    pub(crate) fn assignments(&self, items: &[Item]) -> Result<Vec<TagAssignment>> {
        assignments_for(&self.0, items)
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
        transaction
            .execute_batch(
                "CREATE INDEX IF NOT EXISTS item_tags_by_tag ON item_tags (tag_id, item_id);",
            )
            .map_err(error)?;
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

    pub fn run_search(
        &mut self,
        scope: &Scope,
        expression: &str,
        edit_id: Option<i64>,
    ) -> Result<SearchTotals> {
        let expression = expression.trim();
        let query = TagQuery::parse(expression)?;
        self.reconcile(scope)?;
        let totals = self.count_matches(scope, &query)?;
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
        Ok(totals)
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
        self.edit_batch_tag(std::slice::from_ref(item), tag, add)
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
    let mut targets = Vec::with_capacity(items.len());
    for item in items {
        let identity = verify_tag_identity(item)
            .map_err(|issue| format!("{}\n{issue}", crate::display_path(&item.path)))?;
        targets.push(Item {
            known_identity: identity,
            ..item.clone()
        });
    }
    let mut ids = Vec::with_capacity(items.len());
    if add {
        let tag_id = ensure_tag(tx, tag)?;
        targets.sort_by_key(|item| item.path.ancestors().count());
        for item in &targets {
            if inherited_tag(tx, &item.path, tag_id)? {
                if let Some(id) = existing_tag_item(tx, item, CATALOG_VERSION)? {
                    ids.push(id);
                }
                continue;
            }
            let id = resolve_tag_item(tx, item)
                .map_err(|issue| format!("{}\n{issue}", crate::display_path(&item.path)))?;
            assign(tx, id, tag_id)?;
            if item.folder {
                prune_assignments(tx, &item.path, tag_id)?;
            }
            ids.push(id);
        }
    } else {
        for item in &targets {
            if let Some(id) = existing_tag_item(tx, item, CATALOG_VERSION)? {
                tx.execute("DELETE FROM item_tags WHERE item_id = ?1 AND tag_id = (SELECT id FROM tags WHERE name = ?2)", params![id, tag]).map_err(error)?;
                ids.push(id);
            }
        }
    }
    Ok(ids)
}

fn inherited_tag(connection: &Connection, path: &Path, tag: i64) -> Result<bool> {
    let mut statement = connection
        .prepare_cached(
            "SELECT i.identity FROM items i JOIN item_tags a ON a.item_id = i.id
         WHERE i.path = ?1 AND i.is_folder AND a.tag_id = ?2",
        )
        .map_err(error)?;
    for ancestor in path.ancestors().skip(1).filter(|part| part.is_absolute()) {
        let identity: Option<Option<Vec<u8>>> = statement
            .query_row(params![path_key(ancestor), tag], |row| row.get(0))
            .optional()
            .map_err(error)?;
        if identity.is_some_and(|identity| valid_source(ancestor, true, identity.as_deref())) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn valid_source(path: &Path, folder: bool, identity: Option<&[u8]>) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| {
        !is_link(&metadata)
            && if folder {
                metadata.is_dir()
            } else {
                metadata.is_file()
            }
    }) && identity.is_none_or(|known| {
        self::identity::read(path).is_ok_and(|actual| actual.as_deref() == Some(known))
    })
}

fn prune_assignments(tx: &Transaction<'_>, folder: &Path, tag: i64) -> Result<()> {
    let [root, prefix, limit] = Scope(folder.to_owned()).bounds();
    let mut statement = tx
        .prepare_cached(
            "SELECT i.id, i.path, i.is_folder, i.identity FROM items i
         JOIN item_tags a ON a.item_id = i.id
         WHERE a.tag_id = ?1 AND i.path >= ?2 AND i.path < ?3 AND i.path <> ?4",
        )
        .map_err(error)?;
    let mut rows = statement
        .query(params![tag, prefix, limit, root])
        .map_err(error)?;
    let mut verified = Vec::new();
    while let Some(row) = rows.next().map_err(error)? {
        let path = path_from_key(row.get(1).map_err(error)?)?;
        let is_folder = row.get(2).map_err(error)?;
        let identity: Option<Vec<u8>> = row.get(3).map_err(error)?;
        if let Some(identity) = identity
            && valid_source(&path, is_folder, Some(&identity))
            && path
                .ancestors()
                .skip(1)
                .take_while(|parent| *parent != folder)
                .all(|parent| crate::archive_picker::check_path(parent).is_ok())
        {
            verified.push(row.get::<_, i64>(0).map_err(error)?);
        }
    }
    drop(rows);
    let mut delete = tx
        .prepare_cached("DELETE FROM item_tags WHERE item_id = ?1 AND tag_id = ?2")
        .map_err(error)?;
    for id in verified {
        delete.execute(params![id, tag]).map_err(error)?;
    }
    Ok(())
}

pub(crate) fn path_key(path: &Path) -> Vec<u8> {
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

pub(crate) fn path_from_key(key: Vec<u8>) -> Result<PathBuf> {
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
    if !valid_source(&item.path, item.folder, None) {
        return Err("The selected item is no longer available. Select it again.".into());
    }
    let identity = item.filesystem_identity()?;
    if item.known_identity.is_some() && item.known_identity != identity {
        return Err("The selected item changed. Select it again.".into());
    }
    Ok(identity)
}

fn resolve_tag_item(tx: &Transaction<'_>, item: &Item) -> Result<i64> {
    if let Some(moved) = quick_tag_moved_item(tx, item)? {
        tx.execute(
            "UPDATE items SET path = ?1 WHERE id = ?2",
            params![path_key(&item.path), moved],
        )
        .map_err(error)?;
        return Ok(moved);
    }
    ensure_item_with_identity(tx, &item.path, item.folder, item.known_identity.clone())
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

fn open_read_only(path: &Path) -> Result<Option<Connection>> {
    match fs::metadata(path) {
        Ok(_) => Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map(Some)
            .map_err(error),
        Err(issue) if issue.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(issue) => Err(error(issue)),
    }
}

fn catalog_version(connection: &Connection) -> Result<i64> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(error)
}

fn assignments_for(connection: &Connection, items: &[Item]) -> Result<Vec<TagAssignment>> {
    let version = catalog_version(connection)?;
    if version == 0 {
        return Ok(Vec::new());
    }
    let mut assignments = BTreeMap::<String, (bool, BTreeSet<String>)>::new();
    let mut ancestors = BTreeSet::new();
    for item in items {
        if let Some(id) = existing_tag_item(connection, item, version)? {
            for name in tags_for(connection, id)? {
                assignments.entry(name).or_default().0 = true;
            }
        }
        ancestors.extend(
            item.path
                .ancestors()
                .skip(1)
                .filter(|part| part.is_absolute()),
        );
    }
    let identity_column = if version >= 3 { "i.identity" } else { "NULL" };
    let mut statement = connection
        .prepare_cached(&format!(
            "SELECT t.name, {identity_column} FROM items i JOIN item_tags a ON a.item_id = i.id
         JOIN tags t ON t.id = a.tag_id WHERE i.path = ?1 AND i.is_folder"
        ))
        .map_err(error)?;
    for path in ancestors {
        let mut rows = statement.query([path_key(path)]).map_err(error)?;
        let Some(first) = rows.next().map_err(error)? else {
            continue;
        };
        let identity: Option<Vec<u8>> = first.get(1).map_err(error)?;
        if !valid_source(path, true, identity.as_deref()) {
            continue;
        }
        let source = crate::display_path(path);
        let mut name: String = first.get(0).map_err(error)?;
        loop {
            assignments
                .entry(name)
                .or_default()
                .1
                .insert(source.clone());
            let Some(row) = rows.next().map_err(error)? else {
                break;
            };
            name = row.get(0).map_err(error)?;
        }
    }
    Ok(assignments
        .into_iter()
        .map(|(name, (explicit, sources))| TagAssignment {
            name,
            explicit,
            inherited_from: sources.into_iter().collect(),
        })
        .collect())
}

pub fn error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod tests;
