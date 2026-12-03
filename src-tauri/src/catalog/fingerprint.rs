use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, Metadata},
    io::{self, Read},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use rusqlite::params;
use sha2::{Digest, Sha256};

use super::{Catalog, Item, Result, Scope, ensure_item, error, path_key, walk};

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct Signature {
    pub size: i64,
    pub digest: Vec<u8>,
}

pub(super) struct Fingerprint {
    pub scope: Vec<u8>,
    pub signature: Signature,
    pub modified: String,
}

impl Fingerprint {
    pub fn matches_metadata(&self, metadata: &Metadata) -> io::Result<bool> {
        Ok(i64::try_from(metadata.len()) == Ok(self.signature.size)
            && stamp(metadata)? == self.modified)
    }
}

pub(super) struct Match {
    pub path: PathBuf,
    pub modified: String,
    pub identity: Option<Vec<u8>>,
}

fn stamp(metadata: &Metadata) -> io::Result<String> {
    Ok(match metadata.modified()?.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_nanos().to_string(),
        Err(before_epoch) => format!("-{}", before_epoch.duration().as_nanos()),
    })
}

fn read(path: &Path) -> io::Result<(Signature, Match)> {
    let mut file = File::open(path)?;
    let identity = super::identity::read_handle(&file)?;
    let before = file.metadata()?;
    let modified = stamp(&before)?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut size = 0u64;
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        size += count as u64;
        digest.update(&buffer[..count]);
    }
    let after = file.metadata()?;
    if before.len() != size || after.len() != size || stamp(&after)? != modified {
        return Err(io::Error::other("The file changed while reading it."));
    }
    let signature = Signature {
        size: i64::try_from(size).map_err(io::Error::other)?,
        digest: digest.finalize().to_vec(),
    };
    Ok((
        signature,
        Match {
            path: path.to_owned(),
            modified,
            identity,
        },
    ))
}

// A missing key means no candidate. A key with no value means more than one.
pub(super) fn scan(
    scope: &Scope,
    wanted: &HashSet<&Signature>,
    skip: Option<&Path>,
) -> Option<HashMap<Signature, Option<Match>>> {
    let sizes: HashSet<_> = wanted.iter().map(|signature| signature.size).collect();
    let mut matches = HashMap::new();
    let report = walk(scope.path(), |path, folder| {
        if !folder
            && skip != Some(path)
            && i64::try_from(fs::metadata(path).map_err(error)?.len())
                .is_ok_and(|size| sizes.contains(&size))
        {
            let (signature, candidate) = read(path).map_err(error)?;
            if wanted.contains(&signature) {
                matches
                    .entry(signature)
                    .and_modify(|entry| *entry = None)
                    .or_insert(Some(candidate));
            }
        }
        Ok(())
    });
    match report {
        Ok(report) if report.unreadable == 0 && report.folders > 0 => Some(matches),
        _ => None,
    }
}

impl Catalog {
    pub fn save_fingerprint(&mut self, scope: &Scope, item: &Item) -> Result<()> {
        if item.folder {
            return Err("Select a file to save a recovery fingerprint.".into());
        }
        let root_id = super::identity::read(scope.path()).map_err(error)?;
        let (signature, original) = read(&item.path).map_err(error)?;
        let candidates = scan(scope, &HashSet::from([&signature]), Some(&item.path))
            .ok_or("The whole archive could not be checked. The fingerprint was not saved.")?;
        if candidates.contains_key(&signature) {
            return Err(
                "An identical copy exists in the opened directory. The fingerprint was not saved."
                    .into(),
            );
        }
        if super::identity::read(scope.path()).map_err(error)? != root_id
            || item.filesystem_identity()? != original.identity
            || stamp(&fs::metadata(&item.path).map_err(error)?).map_err(error)? != original.modified
        {
            return Err("The archive changed while checking the fingerprint. Try again.".into());
        }
        let tx = self.0.transaction().map_err(error)?;
        let id = ensure_item(&tx, &item.path, false)?;
        tx.execute(
            "INSERT INTO fingerprints (item_id, scope, size, digest, modified)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(item_id) DO UPDATE SET scope = excluded.scope, size = excluded.size,
                 digest = excluded.digest, modified = excluded.modified",
            params![
                id,
                path_key(scope.path()),
                signature.size,
                signature.digest,
                original.modified
            ],
        )
        .map_err(error)?;
        tx.commit().map_err(error)
    }
}
