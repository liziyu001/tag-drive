use std::{
    fs::OpenOptions,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
};

use windows::{
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, GetVolumeInformationW},
        System::IO::DeviceIoControl,
    },
    core::PCWSTR,
};

use crate::catalog::{MountTagKey, Result, error};

// WinFsp forwards vendor device types with METHOD_BUFFERED to the snapshot.
pub(super) const GET_TAG_TARGET: u32 = (0x8000 << 16) | (0x800 << 2);

pub(crate) fn is_projection(path: &Path) -> Result<bool> {
    let root = path
        .ancestors()
        .take_while(|part| part.is_absolute())
        .last()
        .ok_or("Could not identify the source volume.")?;
    let mut root: Vec<u16> = root.as_os_str().encode_wide().collect();
    if root.last() != Some(&(b'\\' as u16)) {
        root.push(b'\\' as u16);
    }
    root.push(0);
    let mut filesystem = [0; 64];
    // SAFETY: root is nul-terminated and the API writes within the supplied slice.
    unsafe {
        GetVolumeInformationW(
            PCWSTR(root.as_ptr()),
            None,
            None,
            None,
            None,
            Some(&mut filesystem),
        )
    }
    .map_err(error)?;
    let name = String::from_utf16_lossy(&filesystem);
    Ok(name.trim_end_matches('\0').ends_with("TagDrive"))
}

pub(crate) fn read_key(path: &Path) -> Result<MountTagKey> {
    if path.parent().is_none_or(|parent| !parent.is_absolute()) {
        return Err("The mounted drive root has no original item to tag.".into());
    }
    let file = OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
        .map_err(error)?;
    let mut key: MountTagKey = [0; 40];
    let mut received = 0;
    // SAFETY: the handle and output buffers live for this synchronous request.
    unsafe {
        DeviceIoControl(
            HANDLE(file.as_raw_handle()),
            GET_TAG_TARGET,
            None,
            0,
            Some(key.as_mut_ptr().cast()),
            key.len() as u32,
            Some(&mut received),
            None,
        )
    }
    .map_err(|issue| {
        format!("Could not identify the original item. Remount the search and try again. ({issue})")
    })?;
    if received != key.len() as u32 {
        return Err("The mounted item returned an invalid catalog reference.".into());
    }
    Ok(key)
}
