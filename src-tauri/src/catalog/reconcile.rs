use std::{
    collections::{HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use rusqlite::{Transaction, TransactionBehavior, params};

use super::{
    Catalog, Result, Scope, error,
    fingerprint::{self, Fingerprint, Signature},
    identity, is_link, path_from_key, path_key, walk,
};

struct Record {
    id: i64,
    path: PathBuf,
    folder: bool,
    identity: Option<Vec<u8>>,
    fingerprint: Option<Fingerprint>,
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
        Err(err) if missing(&err) && reachable_parents(scope, &record.path) => {
            return Observation::Displaced;
        }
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

fn missing(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn reachable_parents(scope: &Scope, path: &Path) -> bool {
    path.ancestors()
        .skip(1)
        .take_while(|parent| parent.starts_with(scope.path()))
        .all(|parent| match fs::symlink_metadata(parent) {
            Ok(metadata) => !is_link(&metadata),
            Err(err) => missing(&err),
        })
}

type IdentityCandidates = HashMap<(bool, Vec<u8>), Vec<PathBuf>>;

fn find_identities(scope: &Scope, displaced: &[&Record]) -> Result<Option<IdentityCandidates>> {
    let wanted: HashSet<_> = displaced
        .iter()
        .filter_map(|record| Some((record.folder, record.identity.as_deref()?)))
        .collect();
    let mut candidates = IdentityCandidates::new();
    let mut complete = true;
    let scan = walk(scope.path(), |path, folder| {
        if !wanted.is_empty() {
            match identity::read(path) {
                Ok(Some(id)) if wanted.contains(&(folder, id.as_slice())) => {
                    candidates
                        .entry((folder, id))
                        .or_default()
                        .push(path.to_owned());
                }
                Ok(Some(_)) => {}
                _ => complete = false,
            }
        }
        Ok(())
    })?;
    Ok((complete && scan.unreadable == 0 && scan.folders > 0).then_some(candidates))
}

fn recover_displaced(
    scope: &Scope,
    displaced: &[&Record],
    root_identity: &Result<Option<Vec<u8>>>,
    owners: &mut HashMap<Vec<u8>, i64>,
    locations: &mut HashMap<i64, Location>,
    tx: &Transaction<'_>,
) -> Result<()> {
    if displaced.is_empty() {
        return Ok(());
    }
    let Some(candidates) = find_identities(scope, displaced)? else {
        return Ok(());
    };
    if &checked_root(scope) != root_identity {
        return Ok(());
    }
    let mut unresolved = Vec::new();
    for &record in displaced {
        let paths = record
            .identity
            .as_ref()
            .and_then(|id| candidates.get(&(record.folder, id.clone())));
        match paths.map(Vec::as_slice) {
            None => unresolved.push(record),
            Some([path]) if identity::read(path).ok().flatten() == record.identity => {
                locations.insert(
                    record.id,
                    Location {
                        key: path_key(path),
                        identity: record.identity.clone(),
                    },
                );
            }
            Some(_) => {}
        }
    }
    let root_key = path_key(scope.path());
    let mut wanted = HashMap::new();
    for record in &unresolved {
        if let Some(saved) = &record.fingerprint
            && saved.scope == root_key
        {
            *wanted.entry(&saved.signature).or_insert(0) += 1;
        }
    }
    let content = if wanted.is_empty() {
        Some(HashMap::new())
    } else {
        fingerprint::scan(scope, &wanted.keys().copied().collect(), None)
    };
    let Some(content) = content.filter(|_| &checked_root(scope) == root_identity) else {
        return Ok(());
    };
    let strong_paths: HashSet<_> = locations
        .values()
        .map(|location| location.key.clone())
        .collect();
    // Compare against the original owners, even if their dangling records are cleared below.
    let mut dangling = Vec::new();
    for record in unresolved {
        if let Some(saved) = &record.fingerprint {
            if saved.scope != root_key {
                continue;
            }
            if wanted[&saved.signature] == 1
                && let Some(Some(candidate)) = content.get(&saved.signature)
                && candidate.modified == saved.modified
            {
                let key = path_key(&candidate.path);
                if !owners.contains_key(&key) && !strong_paths.contains(&key) {
                    if let Ok(identity) = identity::read(&candidate.path)
                        && identity == candidate.identity
                        && let Ok(metadata) = fs::metadata(&candidate.path)
                        && saved
                            .matches_metadata(&metadata)
                            .is_ok_and(|matches| matches)
                    {
                        locations.insert(record.id, Location { key, identity });
                    }
                    continue;
                }
            }
        }
        if matches!(observe(scope, record), Observation::Displaced) {
            dangling.push(record);
        }
    }
    for record in dangling {
        tx.execute("DELETE FROM items WHERE id = ?1", [record.id])
            .map_err(error)?;
        owners.remove(&path_key(&record.path));
    }
    Ok(())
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
                    "SELECT i.id, i.path, i.is_folder, i.identity, f.scope, f.size, f.digest, f.modified
                     FROM items i LEFT JOIN fingerprints f ON f.item_id = i.id
                     WHERE i.path = ?1 OR (i.path >= ?2 AND i.path < ?3)",
                )
                .map_err(error)?;
            statement
                .query_map(scope.bounds(), |row| {
                    let fingerprint = if let Some(scope) = row.get(4)? {
                        Some(Fingerprint {
                            scope,
                            signature: Signature {
                                size: row.get(5)?,
                                digest: row.get(6)?,
                            },
                            modified: row.get(7)?,
                        })
                    } else {
                        None
                    };
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        fingerprint,
                    ))
                })
                .map_err(error)?
                .map(|row| {
                    let (id, key, folder, identity, fingerprint) = row.map_err(error)?;
                    Ok(Record {
                        id,
                        path: path_from_key(key)?,
                        folder,
                        identity,
                        fingerprint,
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
                    if let Some(fingerprint) = &record.fingerprint
                        && let Ok(metadata) = fs::metadata(&record.path)
                        && fingerprint
                            .matches_metadata(&metadata)
                            .is_ok_and(|matches| !matches)
                    {
                        tx.execute("DELETE FROM fingerprints WHERE item_id = ?1", [record.id])
                            .map_err(error)?;
                    }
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

        let mut owners: HashMap<_, _> = records
            .iter()
            .map(|record| (path_key(&record.path), record.id))
            .collect();
        recover_displaced(
            scope,
            &displaced,
            &root_identity,
            &mut owners,
            &mut locations,
            &tx,
        )?;
        if checked_root(scope) != root_identity {
            return Err(
                "The opened directory changed while checking tracked items. Try again.".into(),
            );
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
        loop {
            let blocked: Vec<_> = moves
                .iter()
                .filter_map(|(&id, location)| {
                    owners
                        .get(&location.key)
                        .filter(|owner| !moves.contains_key(owner))
                        .map(|_| id)
                })
                .collect();
            if blocked.is_empty() {
                break;
            }
            for id in blocked {
                moves.remove(&id);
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
            tx.execute(
                "INSERT INTO unavailable_items SELECT id FROM items WHERE id = ?1",
                [id],
            )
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
