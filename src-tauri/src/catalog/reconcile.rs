use std::{
    collections::{HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::PathBuf,
};

use rusqlite::{TransactionBehavior, params};

use super::{Catalog, Result, Scope, error, identity, is_link, path_from_key, path_key, walk};

struct Record {
    id: i64,
    path: PathBuf,
    folder: bool,
    identity: Option<Vec<u8>>,
}

struct Location {
    key: Vec<u8>,
    identity: Option<Vec<u8>>,
}

enum Observation {
    Present(Location),
    Displaced,
    Unavailable,
}

fn observe(scope: &Scope, record: &Record) -> Observation {
    let metadata = match fs::symlink_metadata(&record.path) {
        Ok(metadata) => metadata,
        Err(err) if err.kind() == ErrorKind::NotFound => return Observation::Displaced,
        Err(_) => return Observation::Unavailable,
    };
    if is_link(&metadata) {
        return Observation::Unavailable;
    }
    let Ok(item) = scope.item(&record.path) else {
        return Observation::Unavailable;
    };
    let Ok(identity) = identity::read(&item.path) else {
        return Observation::Unavailable;
    };
    if item.folder != record.folder {
        return Observation::Displaced;
    }
    match (&record.identity, &identity) {
        (Some(_), None) => Observation::Unavailable,
        (Some(old), Some(current)) if old != current => Observation::Displaced,
        _ => Observation::Present(Location {
            key: path_key(&item.path),
            identity,
        }),
    }
}

impl Catalog {
    pub fn reconcile(&mut self, scope: &Scope) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(error)?;
        let records = {
            let mut statement = tx
                .prepare(
                    "SELECT id, path, is_folder, identity FROM items
                 WHERE path = ?1 OR (path >= ?2 AND path < ?3)",
                )
                .map_err(error)?;
            statement
                .query_map(scope.bounds(), |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })
                .map_err(error)?
                .map(|row| {
                    let (id, key, folder, identity) = row.map_err(error)?;
                    Ok(Record {
                        id,
                        path: path_from_key(key)?,
                        folder,
                        identity,
                    })
                })
                .collect::<Result<Vec<_>>>()?
        };
        let mut displaced = Vec::new();
        let mut locations = HashMap::new();
        let mut unavailable = HashSet::new();
        let root_identity = checked_root(scope);
        for record in &records {
            let observation = match &root_identity {
                Ok(volume) if same_volume(volume.as_deref(), record.identity.as_deref()) => {
                    observe(scope, record)
                }
                _ => Observation::Unavailable,
            };
            match observation {
                Observation::Present(location) => {
                    locations.insert(record.id, location);
                }
                Observation::Displaced => {
                    displaced.push(record);
                    unavailable.insert(record.id);
                }
                Observation::Unavailable => {
                    unavailable.insert(record.id);
                }
            }
        }

        let wanted: HashSet<_> = displaced
            .iter()
            .filter_map(|record| Some((record.folder, record.identity.as_deref()?)))
            .collect();
        if !wanted.is_empty() {
            let mut candidates = HashMap::new();
            let mut complete = true;
            let scan = walk(scope.path(), |path, folder| {
                match identity::read(path) {
                    Ok(Some(id)) if wanted.contains(&(folder, id.as_slice())) => {
                        candidates
                            .entry((folder, id))
                            .or_insert_with(Vec::new)
                            .push(path_key(path));
                    }
                    Ok(Some(_)) => {}
                    _ => complete = false,
                }
                Ok(())
            })?;
            if complete && scan.unreadable == 0 && checked_root(scope) == root_identity {
                for record in displaced {
                    if let Some(identity) = &record.identity
                        && let Some([key]) = candidates
                            .get(&(record.folder, identity.clone()))
                            .map(Vec::as_slice)
                    {
                        locations.insert(
                            record.id,
                            Location {
                                key: key.clone(),
                                identity: Some(identity.clone()),
                            },
                        );
                    }
                }
            }
        }

        // Every destination needs one claimant. Keep existing records whose path cannot be released.
        let mut claims = HashMap::new();
        for location in locations.values() {
            *claims.entry(location.key.clone()).or_insert(0) += 1;
        }
        let mut moves: HashMap<_, _> = records
            .iter()
            .filter_map(|record| {
                let location = locations.get(&record.id)?;
                (location.key != path_key(&record.path) && claims[&location.key] == 1)
                    .then_some((record.id, location))
            })
            .collect();
        let owners: HashMap<_, _> = records
            .iter()
            .map(|record| (path_key(&record.path), record.id))
            .collect();
        loop {
            let count = moves.len();
            let blocked: HashSet<_> = moves
                .iter()
                .filter_map(|(&id, location)| {
                    owners
                        .get(&location.key)
                        .is_some_and(|owner| !moves.contains_key(owner))
                        .then_some(id)
                })
                .collect();
            moves.retain(|id, _| !blocked.contains(id));
            if moves.len() == count {
                break;
            }
        }

        // Temporary, invalid path keys free the old names even when two tracked paths were swapped.
        for &id in moves.keys() {
            let mut temporary = vec![0, 0];
            temporary.extend_from_slice(&id.to_le_bytes());
            tx.execute(
                "UPDATE items SET path = ?1 WHERE id = ?2",
                params![temporary, id],
            )
            .map_err(error)?;
        }
        for record in records {
            let Some(location) = locations.get(&record.id) else {
                continue;
            };
            if moves.contains_key(&record.id) || path_key(&record.path) == location.key {
                tx.execute(
                    "UPDATE items SET path = ?1, identity = ?2 WHERE id = ?3
                     AND (path <> ?1 OR identity IS NOT ?2)",
                    params![location.key, location.identity, record.id],
                )
                .map_err(error)?;
                unavailable.remove(&record.id);
            } else {
                unavailable.insert(record.id);
            }
        }
        tx.execute("DELETE FROM unavailable_items", [])
            .map_err(error)?;
        for id in unavailable {
            tx.execute("INSERT INTO unavailable_items (id) VALUES (?1)", [id])
                .map_err(error)?;
        }
        tx.commit().map_err(error)
    }
}

fn checked_root(scope: &Scope) -> Result<Option<Vec<u8>>> {
    if Scope::open(scope.path())? != *scope {
        return Err("The opened directory changed.".into());
    }
    fs::read_dir(scope.path()).map_err(error)?;
    identity::read(scope.path()).map_err(error)
}

fn same_volume(root: Option<&[u8]>, record: Option<&[u8]>) -> bool {
    match (root, record) {
        (Some(root), Some(record)) => root.get(..8) == record.get(..8),
        (None, Some(_)) => false,
        _ => true,
    }
}
