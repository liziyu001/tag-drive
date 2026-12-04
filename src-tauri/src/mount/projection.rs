use std::{
    collections::HashMap,
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

use crate::catalog::{Item, MountTagKey};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ProjectedEntry {
    pub name: OsString,
    pub parent: usize,
    pub source: Option<PathBuf>,
    pub source_identity: Option<Vec<u8>>,
    pub tag_key: Option<MountTagKey>,
}

impl ProjectedEntry {
    pub(super) fn root() -> Self {
        Self {
            name: OsString::new(),
            parent: 0,
            source: None,
            source_identity: None,
            tag_key: None,
        }
    }
}

pub(super) fn project(mut matches: Vec<(i64, Item)>) -> Vec<ProjectedEntry> {
    matches
        .sort_unstable_by(|(id_a, a), (id_b, b)| a.path.cmp(&b.path).then_with(|| id_a.cmp(id_b)));
    let folders: HashMap<&Path, usize> = matches
        .iter()
        .enumerate()
        .filter(|(_, (_, item))| item.folder)
        .map(|(index, (_, item))| (item.path.as_path(), index + 1))
        .collect();
    let mut entries = Vec::with_capacity(matches.len() + 1);
    entries.push(ProjectedEntry::root());
    entries.extend(matches.iter().map(|(id, item)| {
        let parent = item
            .path
            .ancestors()
            .skip(1)
            .find_map(|path| folders.get(path).copied())
            .unwrap_or(0);
        ProjectedEntry {
            name: item
                .path
                .file_name()
                .unwrap_or(OsStr::new("Archive"))
                .to_owned(),
            parent,
            source: (!item.folder).then(|| item.path.clone()),
            source_identity: item.known_identity.clone(),
            tag_key: Some(item.mount_tag_key(*id)),
        }
    }));
    entries
}

pub(super) fn children(entries: &[ProjectedEntry]) -> Vec<Vec<usize>> {
    let mut children = vec![Vec::new(); entries.len()];
    for (index, entry) in entries.iter().enumerate().skip(1) {
        children[entry.parent].push(index);
    }
    children
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use crate::catalog::Item;

    use super::{ProjectedEntry, project};

    fn item(path: &str, folder: bool) -> (i64, Item) {
        (
            1,
            Item {
                path: PathBuf::from(path),
                folder,
                known_identity: None,
            },
        )
    }

    fn mounted_path(entries: &[ProjectedEntry], mut index: usize) -> PathBuf {
        let mut parts = Vec::new();
        while index != 0 {
            parts.push(&entries[index].name);
            index = entries[index].parent;
        }
        parts.into_iter().rev().collect()
    }

    #[test]
    fn mount_projection_keeps_only_the_nearest_matched_ancestor() {
        let entries = project(vec![
            item(r"C:\Archive\data\video\films\cut B\B.mkv", false),
            item(r"C:\Archive\data", true),
            item(r"C:\Archive\data\video\films\cut A\A.mkv", false),
            item(r"C:\Archive\data\other\日本映画", true),
            item(r"C:\Archive\data\other\日本映画\scan\珍藏.jpg", false),
            item(r"C:\Archive\data\empty\空", true),
            item(r"D:\Import\standalone.png", false),
        ]);
        let paths: Vec<_> = (1..entries.len())
            .map(|index| mounted_path(&entries, index))
            .collect();
        let expected = [
            r"data",
            r"data\A.mkv",
            r"data\B.mkv",
            r"data\日本映画",
            r"data\日本映画\珍藏.jpg",
            r"data\空",
            r"standalone.png",
        ];
        assert_eq!(paths.len(), expected.len());
        for path in expected {
            assert!(
                paths.iter().any(|actual| actual == Path::new(path)),
                "missing {path}"
            );
        }
        let standalone = entries
            .iter()
            .find(|entry| entry.name == "standalone.png")
            .unwrap();
        assert_eq!(
            standalone.source.as_deref(),
            Some(Path::new(r"D:\Import\standalone.png"))
        );
    }

    #[test]
    fn mount_projection_keeps_the_root_with_no_matches_or_no_matched_ancestors() {
        let empty = project(Vec::new());
        assert_eq!(empty.len(), 1);
        assert!(empty[0].name.is_empty());
        assert!(empty[0].source.is_none());

        let single = project(vec![item(r"C:\Archive\data\films\A.mkv", false)]);
        assert_eq!(single.len(), 2);
        assert_eq!(mounted_path(&single, 1), Path::new("A.mkv"));

        let files = project(vec![
            item(r"C:\Archive\data\films\A.mkv", false),
            item(r"C:\Archive\data\films\B.mkv", false),
        ]);
        assert_eq!(files.len(), 3);
        assert!(files[1..].iter().all(|entry| entry.parent == 0));
    }
}
