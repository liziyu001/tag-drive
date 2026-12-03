use std::fs;

use super::{Catalog, Scope};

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
    assert_eq!(parent_scope.scan().files, 1);
    assert_eq!(child_scope.scan().folders, 1);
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
