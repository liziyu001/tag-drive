use super::{Catalog, Scope};
use crate::tag_search::TagQuery;
use std::{fs, path::Path};

fn copy_with_timestamp(source: &Path, destination: &Path) {
    fs::copy(source, destination).unwrap();
    let time = fs::metadata(source).unwrap().modified().unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(destination)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(time))
        .unwrap();
}

fn fixture() -> (tempfile::TempDir, Scope, Catalog) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("archive");
    fs::create_dir(&root).unwrap();
    let scope = Scope::open(&root).unwrap();
    let catalog = Catalog::open(&temp.path().join("catalog.sqlite3")).unwrap();
    (temp, scope, catalog)
}

fn tag(catalog: &mut Catalog, scope: &Scope, path: &Path) {
    catalog
        .edit_tag(&scope.item(path).unwrap(), "珍藏", true)
        .unwrap();
}

fn matches(catalog: &Catalog, scope: &Scope) -> Vec<std::path::PathBuf> {
    catalog
        .search(scope, &TagQuery::parse("+珍藏").unwrap())
        .unwrap()
        .into_iter()
        .map(|(_, item)| item.path)
        .collect()
}

#[test]
fn content_recovery_relinks_a_unique_copy_then_delete() {
    let (_temp, scope, mut catalog) = fixture();
    let old = scope.path().join("旧.mp4");
    let new = scope.path().join("保存版.mp4");
    fs::write(&old, vec![0x5a; 3 * 1024 * 1024]).unwrap();
    tag(&mut catalog, &scope, &old);
    catalog
        .save_fingerprint(&scope, &scope.item(&old).unwrap())
        .unwrap();
    copy_with_timestamp(&old, &new);
    fs::remove_file(&old).unwrap();
    catalog.reconcile(&scope).unwrap();
    assert_eq!(matches(&catalog, &scope), [new]);
}

#[test]
fn content_recovery_declines_known_duplicates_and_clears_the_deleted_item() {
    let (_temp, scope, mut catalog) = fixture();
    let old = scope.path().join("original");
    let copy = scope.path().join("independent");
    fs::write(&old, b"same bytes").unwrap();
    fs::copy(&old, &copy).unwrap();
    tag(&mut catalog, &scope, &old);
    catalog
        .edit_tag(&scope.item(&copy).unwrap(), "independent", true)
        .unwrap();
    assert!(
        catalog
            .save_fingerprint(&scope, &scope.item(&old).unwrap())
            .is_err()
    );
    fs::remove_file(&old).unwrap();
    catalog.reconcile(&scope).unwrap();
    assert!(matches(&catalog, &scope).is_empty());
    assert_eq!(
        catalog.track(&scope.item(&copy).unwrap()).unwrap(),
        ["independent"]
    );
    assert_eq!(
        catalog
            .0
            .query_row("SELECT COUNT(*) FROM items", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn content_recovery_does_not_choose_between_new_identical_candidates() {
    let (_temp, scope, mut catalog) = fixture();
    let old = scope.path().join("original");
    fs::write(&old, b"same bytes").unwrap();
    tag(&mut catalog, &scope, &old);
    catalog
        .save_fingerprint(&scope, &scope.item(&old).unwrap())
        .unwrap();
    let copies = [scope.path().join("copy-a"), scope.path().join("copy-b")];
    for copy in &copies {
        fs::copy(&old, copy).unwrap();
    }
    fs::remove_file(&old).unwrap();
    catalog.reconcile(&scope).unwrap();
    assert!(matches(&catalog, &scope).is_empty());
    assert_eq!(
        catalog
            .0
            .query_row("SELECT COUNT(*) FROM items", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        0
    );
    for copy in &copies {
        assert!(
            catalog
                .track(&scope.item(copy).unwrap())
                .unwrap()
                .is_empty()
        );
    }
}

#[cfg(windows)]
#[test]
fn content_recovery_preserves_records_when_a_candidate_cannot_be_read() {
    use std::os::windows::fs::OpenOptionsExt;

    let (_temp, scope, mut catalog) = fixture();
    let old = scope.path().join("original");
    let candidate = scope.path().join("candidate");
    fs::write(&old, b"same bytes").unwrap();
    tag(&mut catalog, &scope, &old);
    catalog
        .save_fingerprint(&scope, &scope.item(&old).unwrap())
        .unwrap();
    copy_with_timestamp(&old, &candidate);
    fs::remove_file(&old).unwrap();
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&candidate)
        .unwrap();
    catalog.reconcile(&scope).unwrap();
    assert!(matches(&catalog, &scope).is_empty());
    assert_eq!(
        catalog
            .0
            .query_row("SELECT COUNT(*) FROM items", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
    drop(locked);
    catalog.reconcile(&scope).unwrap();
    assert_eq!(matches(&catalog, &scope), [candidate]);
}

#[test]
fn content_recovery_waits_for_the_scope_that_verified_uniqueness() {
    let (_temp, scope, mut catalog) = fixture();
    let child = scope.path().join("child");
    let sibling = scope.path().join("sibling");
    fs::create_dir(&child).unwrap();
    fs::create_dir(&sibling).unwrap();
    let old = child.join("source");
    let new = sibling.join("new");
    fs::write(&old, b"archive file").unwrap();
    tag(&mut catalog, &scope, &old);
    catalog
        .save_fingerprint(&scope, &scope.item(&old).unwrap())
        .unwrap();
    copy_with_timestamp(&old, &new);
    fs::remove_file(&old).unwrap();

    let child = Scope::open(&child).unwrap();
    catalog.reconcile(&child).unwrap();
    assert!(matches(&catalog, &child).is_empty());
    catalog.reconcile(&scope).unwrap();
    assert_eq!(matches(&catalog, &scope), [new]);
}

#[cfg(windows)]
#[test]
fn content_recovery_rejects_a_same_path_replacement_even_with_matching_bytes() {
    let (_temp, scope, mut catalog) = fixture();
    let old = scope.path().join("original");
    let copy = scope.path().join("copy");
    fs::write(&old, b"same bytes").unwrap();
    tag(&mut catalog, &scope, &old);
    catalog
        .save_fingerprint(&scope, &scope.item(&old).unwrap())
        .unwrap();
    copy_with_timestamp(&old, &copy);
    fs::remove_file(&old).unwrap();
    fs::rename(&copy, &old).unwrap();

    catalog.reconcile(&scope).unwrap();
    assert!(matches(&catalog, &scope).is_empty());
    assert!(
        catalog
            .track(&scope.item(&old).unwrap())
            .unwrap()
            .is_empty()
    );
}
