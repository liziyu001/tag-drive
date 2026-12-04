use std::fs;

use super::{Catalog, Scope};

#[test]
fn scoped_tag_list_counts_direct_assignments_in_the_open_tree() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("archive");
    let folder = root.join("日本映画");
    let sibling = root.join("日本映画-old");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir(&sibling).unwrap();
    let film = folder.join("珍藏.mkv");
    fs::write(&film, b"fixture").unwrap();
    let outer = Scope::open(&root).unwrap();
    let inner = Scope::open(&folder).unwrap();
    let mut catalog = Catalog::open(&fixture.path().join("catalog.sqlite3")).unwrap();

    for (path, name) in [
        (&root, "parent"),
        (&sibling, "sibling"),
        (&folder, "珍藏"),
        (&film, "珍藏"),
        (&film, "Rare"),
        (&film, "rare"),
    ] {
        catalog
            .edit_tag(&outer.item(path).unwrap(), name, true)
            .unwrap();
    }

    let list = |catalog: &mut Catalog| {
        catalog
            .scoped_tag_list(&inner)
            .unwrap()
            .into_iter()
            .map(|entry| (entry.name, entry.count))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        list(&mut catalog),
        [("Rare".into(), 1), ("rare".into(), 1), ("珍藏".into(), 2)]
    );
    catalog
        .edit_tag(&inner.item(&film).unwrap(), "rare", false)
        .unwrap();
    assert_eq!(list(&mut catalog), [("Rare".into(), 1), ("珍藏".into(), 2)]);

    let disconnected = root.join("disconnected");
    fs::rename(&folder, &disconnected).unwrap();
    assert!(list(&mut catalog).is_empty());
    fs::rename(&disconnected, &folder).unwrap();
    assert_eq!(list(&mut catalog), [("Rare".into(), 1), ("珍藏".into(), 2)]);
}

#[cfg(windows)]
#[test]
fn identity_recovery_follows_a_moved_folder_and_its_files_past_replacements() {
    use crate::tag_search::TagQuery;

    let fixture = tempfile::tempdir().unwrap();
    let archive = fixture.path().join("archive");
    let old = archive.join("日本映画");
    let new = archive.join("修復版");
    let name = "珍藏.mkv";
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join(name), b"original").unwrap();
    let scope = Scope::open(&archive).unwrap();
    let mut catalog = Catalog::open(&fixture.path().join("catalog.sqlite3")).unwrap();
    for path in [&old, &old.join(name)] {
        catalog
            .edit_tag(&scope.item(path).unwrap(), "move", true)
            .unwrap();
    }
    fs::rename(&old, &new).unwrap();
    fs::create_dir(&old).unwrap();
    fs::write(old.join(name), b"original").unwrap();

    catalog.reconcile(&scope).unwrap();
    let paths: Vec<_> = catalog
        .search(&scope, &TagQuery::parse("+move").unwrap())
        .unwrap()
        .into_iter()
        .map(|(_, item)| item.path)
        .collect();
    assert_eq!(paths.len(), 2);
    assert!(paths.contains(&new.canonicalize().unwrap()));
    assert!(paths.contains(&new.join(name).canonicalize().unwrap()));
    assert!(
        catalog
            .track(&scope.item(&old.join(name)).unwrap())
            .unwrap()
            .is_empty()
    );
}

#[cfg(windows)]
#[test]
fn identity_recovery_preserves_items_in_an_unavailable_or_different_scope() {
    let fixture = tempfile::tempdir().unwrap();
    let archive = fixture.path().join("archive");
    let left = archive.join("left");
    let right = archive.join("right");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    let origin = left.join("original.txt");
    fs::write(&origin, b"source").unwrap();
    let scope = Scope::open(&left).unwrap();
    let other = Scope::open(&right).unwrap();
    let mut catalog = Catalog::open(&fixture.path().join("catalog.sqlite3")).unwrap();
    catalog
        .edit_tag(&scope.item(&origin).unwrap(), "keep", true)
        .unwrap();
    let disconnected = fixture.path().join("disconnected");
    fs::rename(&left, &disconnected).unwrap();
    catalog.reconcile(&scope).unwrap();
    catalog.reconcile(&other).unwrap();
    fs::rename(&disconnected, &left).unwrap();
    catalog.reconcile(&scope).unwrap();
    assert_eq!(
        catalog.track(&scope.item(&origin).unwrap()).unwrap(),
        ["keep"]
    );
}

#[test]
fn search_history_migrates_an_existing_catalog_and_records_successful_queries() {
    use super::path_key;
    use rusqlite::{Connection, params};

    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("archive");
    fs::create_dir(&root).unwrap();
    let path = root.join("日本映画.mkv");
    fs::write(&path, b"fixture").unwrap();
    let database = fixture.path().join("catalog.sqlite3");
    let scope = Scope::open(&root).unwrap();
    let original = Connection::open(&database).unwrap();
    original.execute_batch(
        "CREATE TABLE items (id INTEGER PRIMARY KEY, path BLOB NOT NULL UNIQUE, is_folder INTEGER NOT NULL);
         CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
         CREATE TABLE item_tags (item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                                 tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
                                 PRIMARY KEY (item_id, tag_id));
         INSERT INTO tags VALUES (1, '珍藏');
         PRAGMA user_version = 1;",
    ).unwrap();
    original
        .execute(
            "INSERT INTO items VALUES (1, ?1, 0)",
            params![path_key(&path.canonicalize().unwrap())],
        )
        .unwrap();
    original
        .execute("INSERT INTO item_tags VALUES (1, 1)", [])
        .unwrap();
    drop(original);

    let mut catalog = Catalog::open(&database).unwrap();
    assert_eq!(catalog.run_search(&scope, "  +珍藏  ", None).unwrap(), 1);
    assert_eq!(catalog.run_search(&scope, "|missing", None).unwrap(), 0);
    assert!(catalog.run_search(&scope, "+", None).is_err());
    assert_eq!(catalog.run_search(&scope, "+珍藏", None).unwrap(), 1);
    drop(catalog);

    let reopened = Catalog::open(&database).unwrap();
    let mut statement = reopened
        .0
        .prepare("SELECT expression FROM search_history ORDER BY run_order DESC")
        .unwrap();
    let expressions = statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(expressions, ["+珍藏", "|missing"]);
}

#[test]
fn search_history_reruns_in_scope_edits_safely_and_removes_only_history() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("archive");
    let child = root.join("日本");
    let sibling = root.join("照片");
    fs::create_dir_all(&child).unwrap();
    fs::create_dir(&sibling).unwrap();
    let outer = Scope::open(&root).unwrap();
    let inner = Scope::open(&child).unwrap();
    let database = fixture.path().join("catalog.sqlite3");
    let mut catalog = Catalog::open(&database).unwrap();
    let child_item = outer.item(&child).unwrap();
    let sibling_item = outer.item(&sibling).unwrap();
    catalog.edit_tag(&child_item, "珍藏", true).unwrap();
    catalog.edit_tag(&sibling_item, "珍藏", true).unwrap();

    assert_eq!(catalog.run_search(&outer, "+珍藏", None).unwrap(), 2);
    let saved = catalog.search_history().unwrap()[0].id;
    assert_eq!(catalog.run_search(&inner, "-duplicate", None).unwrap(), 1);
    assert_eq!(catalog.run_search(&inner, "+珍藏", None).unwrap(), 1);
    assert_eq!(catalog.search_history().unwrap()[0].id, saved);
    catalog.edit_tag(&child_item, "珍藏", false).unwrap();
    assert_eq!(catalog.run_search(&inner, "+珍藏", None).unwrap(), 0);

    assert!(catalog.run_search(&inner, "+", Some(saved)).is_err());
    assert_eq!(catalog.search_history().unwrap()[0].expression, "+珍藏");
    assert!(
        catalog
            .run_search(&inner, "-duplicate", Some(saved + 100))
            .is_err()
    );
    assert_eq!(catalog.search_history().unwrap().len(), 2);
    assert_eq!(
        catalog
            .run_search(&inner, "-duplicate", Some(saved))
            .unwrap(),
        1
    );
    let merged = catalog.search_history().unwrap();
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].id, saved);
    assert_eq!(merged[0].expression, "-duplicate");

    catalog.remove_search(saved).unwrap();
    drop(catalog);
    let mut reopened = Catalog::open(&database).unwrap();
    assert!(reopened.search_history().unwrap().is_empty());
    assert_eq!(reopened.track(&sibling_item).unwrap(), ["珍藏"]);
    assert!(reopened.track(&child_item).unwrap().is_empty());
}

#[test]
fn catalog_preserves_direct_tags_across_scopes_and_restarts() {
    let fixture = tempfile::tempdir().unwrap();
    let parent = fixture.path().join("archive");
    let child = parent.join("日本映画");
    let sibling = parent.join("photos");
    fs::create_dir_all(&child).unwrap();
    fs::create_dir(&sibling).unwrap();
    let file = child.join("Film 珍藏.mkv");
    fs::write(&file, b"archive fixture").unwrap();
    let database = fixture.path().join("catalog.sqlite3");
    let parent_scope = Scope::open(&parent).unwrap();
    let child_scope = Scope::open(&child).unwrap();
    assert_eq!(parent_scope.scan().unwrap().files, 1);
    assert_eq!(child_scope.scan().unwrap().folders, 1);
    let item = child_scope.item(&file).unwrap();
    assert!(child_scope.item(&parent).is_err());
    assert!(child_scope.item(&sibling).is_err());
    assert!(child_scope.item(&child.join("missing")).is_err());

    let mut catalog = Catalog::open(&database).unwrap();
    assert!(catalog.track(&item).unwrap().is_empty());
    assert!(
        catalog
            .track(&child_scope.item(&child).unwrap())
            .unwrap()
            .is_empty()
    );
    assert_eq!(catalog.edit_tag(&item, "珍藏", true).unwrap(), ["珍藏"]);
    drop(catalog);

    let mut reopened = Catalog::open(&database).unwrap();
    let from_parent = parent_scope.item(&file).unwrap();
    assert_eq!(reopened.track(&from_parent).unwrap(), ["珍藏"]);
    assert!(
        reopened
            .edit_tag(&from_parent, "珍藏", false)
            .unwrap()
            .is_empty()
    );
    assert!(
        reopened
            .track(&parent_scope.item(&child).unwrap())
            .unwrap()
            .is_empty()
    );
    assert_eq!(fs::read(&file).unwrap(), b"archive fixture");
}

#[test]
fn recursive_apply_is_one_time_and_keeps_assignments_independent() {
    let fixture = tempfile::tempdir().unwrap();
    let archive = fixture.path().join("archive");
    let branch = archive.join("日本映画");
    let nested = branch.join("修復版");
    let sibling = archive.join("photos");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir(&sibling).unwrap();
    let film = nested.join("Film 珍藏.mkv");
    fs::write(&film, b"test").unwrap();
    let mut catalog = Catalog::open(&fixture.path().join("catalog.sqlite3")).unwrap();
    let outer = Scope::open(&archive).unwrap();
    let scope = Scope::open(&branch).unwrap();
    let root = scope.item(&branch).unwrap();
    let (count, tags) = catalog.recursive_apply(&root, "珍藏").unwrap();
    assert_eq!(count, 3);
    assert_eq!(tags, ["珍藏"]);
    assert_eq!(catalog.recursive_apply(&root, "珍藏").unwrap().0, 3);

    let file = scope.item(&film).unwrap();
    assert_eq!(catalog.track(&file).unwrap(), ["珍藏"]);
    assert!(catalog.edit_tag(&file, "珍藏", false).unwrap().is_empty());
    assert_eq!(
        catalog.track(&scope.item(&nested).unwrap()).unwrap(),
        ["珍藏"]
    );
    let later = nested.join("later.mkv");
    fs::write(&later, b"new").unwrap();
    for path in [&archive, &sibling, &later] {
        assert!(
            catalog
                .track(&outer.item(path).unwrap())
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn recursive_apply_rolls_back_and_rejects_missing_roots() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("archive");
    fs::create_dir(&root).unwrap();
    let leaf = root.join("file");
    fs::write(&leaf, b"data").unwrap();
    let scope = Scope::open(&root).unwrap();
    let item = scope.item(&root).unwrap();
    let mut catalog = Catalog::open(&fixture.path().join("catalog.sqlite3")).unwrap();
    catalog
        .0
        .execute_batch(
            "CREATE TRIGGER reject_second_item BEFORE INSERT ON items
         WHEN (SELECT count(*) FROM items) > 0 BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;",
        )
        .unwrap();
    assert!(
        catalog
            .recursive_apply(&item, "fixture")
            .unwrap_err()
            .contains("fixture failure")
    );
    for table in ["items", "tags", "item_tags"] {
        let count: i64 = catalog
            .0
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
    }
    fs::remove_file(&leaf).unwrap();
    fs::remove_dir(&root).unwrap();
    assert!(
        catalog
            .recursive_apply(&item, "fixture")
            .unwrap_err()
            .contains("could not be read")
    );
}

#[cfg(windows)]
#[test]
fn recursive_apply_skips_directory_junctions() {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("archive");
    let outside = fixture.path().join("outside");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&outside).unwrap();
    let file = outside.join("source.txt");
    fs::write(&file, b"untouched").unwrap();
    let link = root.join("outside-link");
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command",
            "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:TAG_DRIVE_TEST_JUNCTION -Target $env:TAG_DRIVE_TEST_TARGET | Out-Null"])
        .env("TAG_DRIVE_TEST_JUNCTION", &link)
        .env("TAG_DRIVE_TEST_TARGET", &outside)
        .creation_flags(0x08000000)
        .output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let scope = Scope::open(&root).unwrap();
    assert_eq!(scope.scan().unwrap().folders, 1);
    assert!(scope.item(&link.join("source.txt")).is_err());
    let mut catalog = Catalog::open(&fixture.path().join("catalog.sqlite3")).unwrap();
    assert_eq!(
        catalog
            .recursive_apply(&scope.item(&root).unwrap(), "fixture")
            .unwrap()
            .0,
        1
    );
    assert!(
        catalog
            .track(&Scope::open(&outside).unwrap().item(&file).unwrap())
            .unwrap()
            .is_empty()
    );
    fs::remove_dir(link).unwrap();
}
