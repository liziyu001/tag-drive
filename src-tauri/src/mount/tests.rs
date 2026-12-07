use std::{
    fs,
    io::{Read, Seek, SeekFrom},
};

use crate::catalog::{Catalog, Scope};

use super::{MountState, mount_fixture, mount_query};

#[test]
fn mount_state_stays_empty_after_failure() {
    let mut state = MountState::default();
    assert!(
        state
            .start("+keep".into(), "archive".into(), || Err(
                "fixture failure".into()
            ))
            .is_err()
    );
    assert!(state.info().is_none());
}

#[test]
#[ignore = "requires the installed WinFsp driver and a free Windows drive letter"]
fn mount_state_refuses_a_second_drive_until_unmounted() {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().join("file.txt");
    fs::write(&path, b"fixture").unwrap();
    let mut state = MountState::default();
    let info = state
        .start("+keep".into(), "archive".into(), || {
            mount_fixture(std::slice::from_ref(&path))
        })
        .unwrap();
    assert_eq!(state.info().unwrap().root, info.root);
    assert!(
        state
            .start("other".into(), "archive".into(), || panic!(
                "second mount should not start"
            ))
            .is_err()
    );
    assert_eq!(state.info().unwrap().expression, "+keep");
    state.unmount();
    assert!(state.info().is_none());
    assert!(!std::path::Path::new(&info.root).exists());
}

#[test]
#[ignore = "requires the installed WinFsp driver and a free Windows drive letter"]
fn mount_snapshot_serves_catalog_results_until_remount() {
    let fixture = tempfile::tempdir().unwrap();
    let archive = fixture.path().join("archive");
    let data = archive.join("日本映画");
    let left = data.join("video").join("cut A");
    let right = data.join("video").join("cut B");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    let first = left.join("Film.mkv");
    let second = right.join("Film.mkv");
    let missing = right.join("珍藏.txt");
    fs::write(&first, b"0123456789").unwrap();
    fs::write(&second, b"other film").unwrap();
    fs::write(&missing, b"missing fixture").unwrap();
    let database = fixture.path().join("catalog.sqlite3");
    let scope = Scope::open(&archive).unwrap();
    let mut catalog = Catalog::open(&database).unwrap();
    for path in [&data, &first, &second, &missing] {
        catalog
            .edit_tag(&scope.item(path).unwrap(), "keep", true)
            .unwrap();
    }
    fs::remove_file(&missing).unwrap();

    let drive = mount_query(&database, &archive, "+keep -excluded").unwrap();
    let root = drive.root().to_owned();
    let folder = root.join("日本映画");
    let first_view = folder.join("video").join("cut A").join("Film.mkv");
    let second_view = folder.join("video").join("cut B").join("Film.mkv");
    assert!(folder.is_dir());
    assert!(folder.join("video").is_dir());
    assert_eq!(
        fs::read(first_view.with_file_name("fILm.MKV")).unwrap(),
        b"0123456789"
    );
    assert_eq!(fs::read(&second_view).unwrap(), b"other film");
    assert!(fs::File::open(second_view.with_file_name("珍藏.txt")).is_err());
    let mut opened = fs::File::open(&first_view).unwrap();
    opened.seek(SeekFrom::Start(5)).unwrap();
    let mut tail = Vec::new();
    opened.read_to_end(&mut tail).unwrap();
    assert_eq!(tail, b"56789");
    drop(opened);
    assert!(
        fs::OpenOptions::new()
            .write(true)
            .open(&first_view)
            .is_err()
    );
    assert!(fs::rename(&first_view, folder.join("renamed.mkv")).is_err());
    assert!(fs::remove_file(&first_view).is_err());

    catalog
        .edit_tag(&scope.item(&first).unwrap(), "excluded", true)
        .unwrap();
    assert_eq!(fs::read(&first_view).unwrap(), b"0123456789");
    fs::write(right.join("Late.mkv"), b"new film").unwrap();
    assert!(!second_view.with_file_name("Late.mkv").exists());

    let saved = second.with_file_name("original.mkv");
    fs::rename(&second, &saved).unwrap();
    fs::write(&second, b"other film").unwrap();
    assert!(
        fs::read(&second_view).is_err(),
        "a replacement must not stand in for the mounted file"
    );
    fs::remove_file(&second).unwrap();
    fs::rename(&saved, &second).unwrap();
    drop(drive);
    assert!(!root.exists());

    let new = mount_query(&database, &archive, "+keep -excluded").unwrap();
    let new_folder = new.root().join("日本映画");
    assert_eq!(
        fs::read(new_folder.join("video").join("cut B").join("Film.mkv")).unwrap(),
        b"other film"
    );
    assert!(
        !new_folder
            .join("video")
            .join("cut A")
            .join("Film.mkv")
            .exists()
    );
    assert!(
        new_folder
            .join("video")
            .join("cut B")
            .join("Late.mkv")
            .is_file()
    );
    assert_eq!(fs::read(first).unwrap(), b"0123456789");
    drop(new);

    let blank = mount_query(&database, &archive, "").unwrap();
    let archive_view = blank.root().join("archive");
    assert!(
        archive_view
            .join("日本映画")
            .join("video")
            .join("cut A")
            .join("Film.mkv")
            .is_file()
    );
    drop(blank);

    let empty = mount_query(&database, &archive, "+unmatched").unwrap();
    assert_eq!(fs::read_dir(empty.root()).unwrap().count(), 0);
}
