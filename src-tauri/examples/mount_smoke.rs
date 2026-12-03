#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{
        ffi::OsStr,
        fs,
        io::{Read, Seek, SeekFrom},
        path::PathBuf,
    };
    use tag_drive_lib::mount;

    let mut args = std::env::args_os().skip(1).peekable();
    if args.next_if(|arg| arg == OsStr::new("--query")).is_some() {
        let database = args
            .next()
            .ok_or("usage: mount_smoke --query <catalog> <directory> [expression]")?;
        let directory = args.next().ok_or("Select a directory for the query.")?;
        let expression = args
            .next()
            .unwrap_or_default()
            .into_string()
            .map_err(|_| "The query must be text.")?;
        if args.next().is_some() {
            return Err("Pass the whole query expression as one argument.".into());
        }
        let drive = mount::mount_query(database.as_ref(), directory.as_ref(), &expression)?;
        println!("Mounted {}", drive.root().display());
        println!("Press Enter to unmount.");
        std::io::stdin().read_line(&mut String::new())?;
        return Ok(());
    }
    let check = args.next_if(|arg| arg == OsStr::new("--check")).is_some();
    let paths: Vec<PathBuf> = args.map(PathBuf::from).collect();
    if paths.is_empty() {
        return Err("usage: mount_smoke [--check] <fixture file> [fixture file …]".into());
    }
    let drive = mount::mount_fixture(&paths)?;
    println!("Mounted {}", drive.root().display());
    if check {
        let directory = drive.root().join(mount::FIXTURE_DIRECTORY);
        let names = fs::read_dir(&directory)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<Result<Vec<_>, _>>()?;
        for source in paths {
            let name = source.file_name().ok_or("fixture has no filename")?;
            assert!(names.iter().any(|entry| entry == name));
            let target = directory.join(name);
            let original = fs::read(&source)?;
            assert_eq!(fs::read(&target)?, original);
            let mut file = fs::File::open(&target)?;
            let offset = original.len() / 2;
            file.seek(SeekFrom::Start(offset as u64))?;
            let mut tail = Vec::new();
            file.read_to_end(&mut tail)?;
            assert_eq!(tail, original[offset..]);
            drop(file);
            assert!(fs::OpenOptions::new().write(true).open(&target).is_err());
            assert!(fs::rename(&target, directory.join("renamed")).is_err());
            assert!(fs::remove_file(&target).is_err());
            assert_eq!(fs::read(&source)?, original);
        }
    } else {
        println!("Press Enter to unmount.");
        std::io::stdin().read_line(&mut String::new())?;
    }
    let root = drive.root().to_owned();
    drop(drive);
    assert!(!root.exists(), "drive letter remained mounted");
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The mount example requires Windows.");
}
