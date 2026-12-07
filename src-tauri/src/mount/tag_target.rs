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

use crate::catalog::{Item, Result, error, path_from_key, path_key};

// WinFsp forwards vendor device types with METHOD_BUFFERED to the snapshot.
pub(super) const GET_TAG_TARGET: u32 = (0x8000 << 16) | (0x800 << 2);
const MAX_TARGET_BYTES: usize = 2 * 32_768 + 256;
pub(super) const TARGET_CHUNK_BYTES: usize = 1024;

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

pub(super) fn encode(item: &Item) -> Option<Vec<u8>> {
    let identity = item.known_identity.as_deref()?;
    let len = u8::try_from(identity.len()).ok()?;
    let path = path_key(&item.path);
    let mut data = Vec::with_capacity(2 + identity.len() + path.len());
    data.extend([u8::from(item.folder), len]);
    data.extend(identity);
    data.extend(path);
    (data.len() <= MAX_TARGET_BYTES).then_some(data)
}

fn decode(data: &[u8]) -> Result<Item> {
    let [kind @ (0 | 1), len, content @ ..] = data else {
        return Err("The mounted item returned an invalid original reference.".into());
    };
    let (identity, path) = content
        .split_at_checked(usize::from(*len))
        .ok_or("The mounted item returned an incomplete original reference.")?;
    if identity.is_empty() || path.is_empty() {
        return Err("The mounted item returned an incomplete original reference.".into());
    }
    Ok(Item {
        path: path_from_key(path.to_vec())?,
        folder: *kind == 1,
        known_identity: Some(identity.to_vec()),
    })
}

pub(crate) fn read_original(path: &Path) -> Result<Item> {
    if path.parent().is_none_or(|parent| !parent.is_absolute()) {
        return Err("The mounted drive root has no original item to tag.".into());
    }
    let file = OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
        .map_err(error)?;
    let mut data = Vec::new();
    let mut expected = None;
    loop {
        let offset = (data.len() as u32).to_le_bytes();
        let mut chunk = [0u8; TARGET_CHUNK_BYTES];
        let mut received = 0;
        // SAFETY: the handle and both buffers live for this synchronous request.
        unsafe {
            DeviceIoControl(
                HANDLE(file.as_raw_handle()),
                GET_TAG_TARGET,
                Some(offset.as_ptr().cast()),
                offset.len() as u32,
                Some(chunk.as_mut_ptr().cast()),
                chunk.len() as u32,
                Some(&mut received),
                None,
            )
        }
        .map_err(|issue| {
            format!(
                "Could not identify the original item. Remount the search and try again. ({issue})"
            )
        })?;
        let Some((header, bytes)) = chunk
            .get(..received as usize)
            .and_then(|part| part.split_first_chunk::<4>())
        else {
            return Err("The mount returned an invalid original reference.".into());
        };
        let total = u32::from_le_bytes(*header) as usize;
        if total > MAX_TARGET_BYTES
            || expected.is_some_and(|prior| prior != total)
            || bytes.is_empty()
            || data.len() + bytes.len() > total
        {
            return Err("The mount returned an invalid original reference.".into());
        }
        expected = Some(total);
        data.extend_from_slice(bytes);
        if data.len() == total {
            return decode(&data);
        }
    }
}
