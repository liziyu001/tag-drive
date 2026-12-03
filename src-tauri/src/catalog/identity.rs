use std::{io, path::Path};

pub(super) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    #[cfg(windows)]
    {
        use std::{
            fs::OpenOptions,
            mem::size_of,
            os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        };
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{
                FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_INFO, FileIdInfo, GetFileInformationByHandleEx,
            },
        };

        let file = OpenOptions::new()
            .access_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
            .open(path)?;
        let mut info = FILE_ID_INFO::default();
        let result = unsafe {
            GetFileInformationByHandleEx(
                HANDLE(file.as_raw_handle()),
                FileIdInfo,
                (&mut info as *mut FILE_ID_INFO).cast(),
                size_of::<FILE_ID_INFO>() as u32,
            )
        };
        if let Err(error) = result {
            let code = error.code().0;
            return match code as u32 {
                // Invalid function, not supported, invalid parameter.
                0x80070001 | 0x80070032 | 0x80070057 => Ok(None),
                _ => Err(io::Error::from_raw_os_error((code as u32 & 0xffff) as i32)),
            };
        }
        let mut id = info.VolumeSerialNumber.to_le_bytes().to_vec();
        id.extend_from_slice(&info.FileId.Identifier);
        Ok(Some(id))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Ok(None)
    }
}
