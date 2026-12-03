use std::{io, path::Path};

pub(super) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    #[cfg(windows)]
    {
        use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
        use windows::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;

        let file = OpenOptions::new()
            .access_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
            .open(path)?;
        read_handle(&file)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Ok(None)
    }
}

pub(crate) fn read_handle(file: &std::fs::File) -> io::Result<Option<Vec<u8>>> {
    #[cfg(windows)]
    {
        use std::{mem::size_of, os::windows::io::AsRawHandle};
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{FILE_ID_INFO, FileIdInfo, GetFileInformationByHandleEx},
        };

        let mut info = FILE_ID_INFO::default();
        // SAFETY: file owns the handle and info is writable storage for FileIdInfo.
        let result = unsafe {
            GetFileInformationByHandleEx(
                HANDLE(file.as_raw_handle()),
                FileIdInfo,
                (&mut info as *mut FILE_ID_INFO).cast(),
                size_of::<FILE_ID_INFO>() as u32,
            )
        };
        if let Err(error) = result {
            let code = error.code().0 as u32;
            return match code {
                // Invalid function, not supported, invalid parameter.
                0x80070001 | 0x80070032 | 0x80070057 => Ok(None),
                0x80070000..=0x8007ffff => {
                    Err(io::Error::from_raw_os_error((code & 0xffff) as i32))
                }
                _ => Err(io::Error::other(error)),
            };
        }
        if info.FileId.Identifier == [0; 16] {
            return Ok(None);
        }
        let mut id = info.VolumeSerialNumber.to_le_bytes().to_vec();
        id.extend_from_slice(&info.FileId.Identifier);
        Ok(Some(id))
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        Ok(None)
    }
}
