use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    ffi::{OsStr, OsString},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::Path,
};

use windows::Win32::Globalization::{
    CSTR_EQUAL, CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringOrdinal,
};

use super::projection::{ProjectedEntry, children};

const MAX_COMPONENT: usize = 255;

pub(super) fn compare_names(a: &[u16], b: &[u16]) -> Ordering {
    if a.is_empty() || b.is_empty() {
        return a.len().cmp(&b.len());
    }
    // SAFETY: the binding passes the lengths of both valid UTF-16 slices to Windows.
    match unsafe { CompareStringOrdinal(a, b, true) } {
        CSTR_LESS_THAN => Ordering::Less,
        CSTR_EQUAL => Ordering::Equal,
        CSTR_GREATER_THAN => Ordering::Greater,
        _ => a.cmp(b),
    }
}

#[derive(Clone, Eq)]
struct WindowsName(Vec<u16>);

impl WindowsName {
    fn new(name: &OsStr) -> Self {
        Self(name.encode_wide().collect())
    }
}

impl PartialEq for WindowsName {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl PartialOrd for WindowsName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for WindowsName {
    fn cmp(&self, other: &Self) -> Ordering {
        compare_names(&self.0, &other.0)
    }
}

pub(super) fn allocate_names(entries: &mut [ProjectedEntry]) {
    let siblings = children(entries);
    for group in siblings.iter().filter(|group| group.len() > 1) {
        let reserved: BTreeSet<_> = group
            .iter()
            .map(|&index| WindowsName::new(&entries[index].name))
            .collect();
        let mut used = BTreeSet::new();
        let mut next_suffix = BTreeMap::new();
        for &index in group {
            let entry = &mut entries[index];
            let original = WindowsName::new(&entry.name);
            if used.insert(original.clone()) {
                continue;
            }
            let is_file = entry.source.is_some();
            let next = next_suffix.entry((original, is_file)).or_insert(2);
            loop {
                let candidate = suffixed_name(&entry.name, is_file, *next);
                *next += 1;
                let key = WindowsName::new(&candidate);
                if !reserved.contains(&key) && used.insert(key) {
                    entry.name = candidate;
                    break;
                }
            }
        }
    }
}

fn suffixed_name(name: &OsStr, is_file: bool, count: usize) -> OsString {
    let path = Path::new(name);
    let (stem, extension) = if is_file {
        (path.file_stem().unwrap_or(name), path.extension())
    } else {
        (name, None)
    };
    let suffix: Vec<_> = format!(" ({count})").encode_utf16().collect();
    let mut tail = Vec::new();
    if let Some(extension) = extension {
        tail.push(u16::from(b'.'));
        tail.extend(extension.encode_wide());
        truncate_wide(&mut tail, MAX_COMPONENT - suffix.len() - 2);
    }
    let mut name: Vec<_> = stem.encode_wide().collect();
    truncate_wide(&mut name, MAX_COMPONENT - suffix.len() - tail.len());
    name.extend(suffix);
    name.extend(tail);
    OsString::from_wide(&name)
}

fn truncate_wide(name: &mut Vec<u16>, mut limit: usize) {
    if limit < name.len()
        && limit > 0
        && (0xD800..=0xDBFF).contains(&name[limit - 1])
        && (0xDC00..=0xDFFF).contains(&name[limit])
    {
        limit -= 1;
    }
    name.truncate(limit);
}

#[cfg(test)]
mod tests {
    use std::{
        os::windows::ffi::OsStrExt,
        path::{Path, PathBuf},
    };

    use super::super::projection::{ProjectedEntry, project};
    use super::allocate_names;
    use crate::catalog::Item;

    fn fixture(reversed: bool) -> Vec<ProjectedEntry> {
        let mut items: Vec<_> = [
            (r"C:\A\Film.mkv", false),
            (r"C:\B\film.MKV", false),
            (r"C:\C\Film (2).mkv", false),
            (r"C:\D\Film.mkv", true),
            (r"C:\D\Film.mkv\修復版\珍藏.png", false),
            (r"C:\E\Film.en.srt", false),
        ]
        .into_iter()
        .enumerate()
        .collect();
        if reversed {
            items.reverse();
        }
        let mut entries = project(
            items
                .into_iter()
                .map(|(id, (path, folder))| {
                    (
                        id as i64,
                        Item {
                            path: PathBuf::from(path),
                            folder,
                            known_identity: None,
                        },
                    )
                })
                .collect(),
        );
        allocate_names(&mut entries);
        entries
    }

    #[test]
    fn mount_names_reserves_existing_names_and_keeps_children_with_renamed_folders() {
        let entries = fixture(false);
        assert_eq!(entries, fixture(true));
        assert_eq!(entries[1].name, "Film.mkv");
        assert_eq!(entries[2].name, "film (3).MKV");
        assert_eq!(entries[3].name, "Film (2).mkv");
        assert_eq!(entries[4].name, "Film.mkv (2)");
        assert_eq!(entries[5].parent, 4);
        assert_eq!(entries[5].name, "珍藏.png");
        assert_eq!(entries[6].name, "Film.en.srt");
        assert_eq!(
            entries[2].source.as_deref(),
            Some(Path::new(r"C:\B\film.MKV"))
        );
    }

    #[test]
    fn mount_names_keeps_suffixes_within_windows_component_limits() {
        let name = format!("{}.mkv", "𠮷".repeat(125));
        let mut entries = vec![ProjectedEntry::root()];
        for source in [r"C:\A", r"C:\B"] {
            entries.push(ProjectedEntry {
                name: name.clone().into(),
                parent: 0,
                source: Some(Path::new(source).join(&name)),
                source_identity: None,
                tag_key: None,
            });
        }
        allocate_names(&mut entries);
        let suffixed = &entries[2].name;
        assert!(suffixed.encode_wide().count() <= 255);
        assert!(suffixed.to_str().unwrap().ends_with(" (2).mkv"));
    }
}
