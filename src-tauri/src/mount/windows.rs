use std::ffi::{OsStr, OsString, c_void};
use std::fs::{self, File};
use std::io;
use std::os::windows::{ffi::OsStringExt, fs::FileExt};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{ERROR_DIRECTORY, ERROR_FILE_NOT_FOUND, ERROR_GEN_FAILURE};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY, GetLogicalDrives,
};
use winfsp::filesystem::{
    DirBuffer, DirInfo, DirMarker, FileInfo, FileSecurity, FileSystemContext, OpenFileInfo,
    VolumeInfo, WideNameInfo,
};
use winfsp::host::{FileSystemHost, VolumeParams};
use winfsp::{FspError, U16CStr};

pub const FIXTURE_DIRECTORY: &str = "日本映画-修復版";

pub struct FixtureMount {
    root: PathBuf,
    _host: FileSystemHost<Fixture>,
}

impl FixtureMount {
    pub fn open(paths: &[PathBuf]) -> Result<Self, Box<dyn std::error::Error>> {
        let mut entries = vec![
            Entry::directory(PathBuf::from("\\")),
            Entry::directory(Path::new("\\").join(FIXTURE_DIRECTORY)),
        ];
        for path in paths {
            let name = path.file_name().ok_or("fixture file has no name")?;
            let virtual_path = entries[1].path.join(name);
            let source = path.canonicalize()?;
            let metadata = fs::metadata(&source)?;
            if !metadata.is_file() || entries.iter().any(|entry| entry.path == virtual_path) {
                return Err("fixture inputs must be files with distinct names".into());
            }
            entries.push(Entry {
                path: virtual_path,
                source: Some(source),
                info: FileInfo {
                    file_attributes: FILE_ATTRIBUTE_READONLY.0,
                    allocation_size: metadata.len().div_ceil(4096) * 4096,
                    file_size: metadata.len(),
                    index_number: (entries.len() + 1) as u64,
                    ..FileInfo::default()
                },
            });
        }
        winfsp::winfsp_init()
            .map_err(|_| "could not load WinFsp; add its bin directory to PATH")?;
        // SAFETY: GetLogicalDrives has no arguments and returns a process-visible bit mask.
        let used = unsafe { GetLogicalDrives() };
        if used == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let letter = (3..26)
            .rev()
            .find(|index| used & (1 << index) == 0)
            .ok_or("no free drive letter")?;
        let letter = char::from(b'A' + letter as u8);
        let mut params = VolumeParams::new();
        params
            .sector_size(512)
            .sectors_per_allocation_unit(8)
            .max_component_length(255)
            .read_only_volume(true)
            .case_sensitive_search(true)
            .case_preserved_names(true)
            .unicode_on_disk(true)
            .filesystem_name("TagDrive");
        let mut host: FileSystemHost<Fixture> = FileSystemHost::new(params, Fixture(entries))?;
        host.mount(&format!("{letter}:"))?;
        host.start()?;
        Ok(Self {
            root: PathBuf::from(format!("{letter}:\\")),
            _host: host,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

struct Entry {
    path: PathBuf,
    source: Option<PathBuf>,
    info: FileInfo,
}

impl Entry {
    fn directory(path: PathBuf) -> Self {
        let index_number = if path.parent().is_none() { 1 } else { 2 };
        Self {
            path,
            source: None,
            info: FileInfo {
                file_attributes: FILE_ATTRIBUTE_DIRECTORY.0,
                index_number,
                ..FileInfo::default()
            },
        }
    }
}

struct Fixture(Vec<Entry>);

impl Fixture {
    fn index(&self, name: &U16CStr) -> winfsp::Result<usize> {
        let path = PathBuf::from(OsString::from_wide(name.as_slice()));
        self.0
            .iter()
            .position(|entry| entry.path == path)
            .ok_or(ERROR_FILE_NOT_FOUND.into())
    }
}

struct Handle {
    index: usize,
    file: Option<File>,
    directory: DirBuffer,
}

fn io_error(error: io::Error) -> FspError {
    FspError::WIN32(
        error
            .raw_os_error()
            .map_or(ERROR_GEN_FAILURE.0, |code| code as u32),
    )
}

impl FileSystemContext for Fixture {
    type FileContext = Handle;

    fn get_security_by_name(
        &self,
        name: &U16CStr,
        _descriptor: Option<&mut [c_void]>,
        _resolve: impl FnOnce(&U16CStr) -> Option<FileSecurity>,
    ) -> winfsp::Result<FileSecurity> {
        Ok(FileSecurity {
            reparse: false,
            sz_security_descriptor: 0,
            attributes: self.0[self.index(name)?].info.file_attributes,
        })
    }

    fn open(
        &self,
        name: &U16CStr,
        _options: u32,
        _access: u32,
        info: &mut OpenFileInfo,
    ) -> winfsp::Result<Handle> {
        let index = self.index(name)?;
        let entry = &self.0[index];
        *info.as_mut() = entry.info.clone();
        let file = entry
            .source
            .as_ref()
            .map(File::open)
            .transpose()
            .map_err(io_error)?;
        Ok(Handle {
            index,
            file,
            directory: DirBuffer::new(),
        })
    }

    fn close(&self, _handle: Handle) {}

    fn get_file_info(&self, handle: &Handle, info: &mut FileInfo) -> winfsp::Result<()> {
        *info = self.0[handle.index].info.clone();
        Ok(())
    }

    fn get_volume_info(&self, info: &mut VolumeInfo) -> winfsp::Result<()> {
        info.total_size = self.0.iter().map(|entry| entry.info.allocation_size).sum();
        info.free_size = 0;
        info.set_volume_label("Tag Drive Fixture");
        Ok(())
    }

    fn read(&self, handle: &Handle, buffer: &mut [u8], offset: u64) -> winfsp::Result<u32> {
        let file = handle
            .file
            .as_ref()
            .ok_or(FspError::WIN32(ERROR_DIRECTORY.0))?;
        let count = file.seek_read(buffer, offset).map_err(io_error)?;
        Ok(count as u32)
    }

    fn read_directory(
        &self,
        handle: &Handle,
        _pattern: Option<&U16CStr>,
        marker: DirMarker<'_>,
        buffer: &mut [u8],
    ) -> winfsp::Result<u32> {
        let path = &self.0[handle.index].path;
        if let Ok(directory) = handle.directory.acquire(marker.is_none(), None) {
            for child in self
                .0
                .iter()
                .filter(|entry| entry.path.parent() == Some(path))
            {
                let mut info = DirInfo::<255>::new();
                info.set_name(child.path.file_name().unwrap_or(OsStr::new("")))?;
                *info.file_info_mut() = child.info.clone();
                directory.write(&mut info)?;
            }
        }
        Ok(handle.directory.read(marker, buffer))
    }
}
