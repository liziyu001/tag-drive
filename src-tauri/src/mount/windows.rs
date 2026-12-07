use std::ffi::c_void;
use std::fs::File;
use std::io;
use std::os::windows::{ffi::OsStrExt, fs::FileExt, io::AsRawHandle};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ::windows::Win32::Foundation::{
    ERROR_DIRECTORY, ERROR_FILE_NOT_FOUND, ERROR_FILENAME_EXCED_RANGE, ERROR_GEN_FAILURE,
    ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, ERROR_SUCCESS,
    FILETIME, HANDLE,
};
use ::windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY,
    GetFileInformationByHandle, GetLogicalDrives,
};
use ::windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LoadLibraryExW,
};
use ::windows::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY, RRF_SUBKEY_WOW6464KEY, RegGetValueW,
};
use ::windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
use ::windows::core::{HSTRING, PCWSTR, w};
use winfsp::filesystem::{
    DirBuffer, DirInfo, DirMarker, FileInfo, FileSecurity, FileSystemContext, OpenFileInfo,
    VolumeInfo, WideNameInfo,
};
use winfsp::host::{FileSystemHost, VolumeParams};
use winfsp::{FspError, U16CStr};

use super::names::compare_names;
use super::projection::{ProjectedEntry, children};
use super::tag_target::GET_TAG_TARGET;

pub struct MountedDrive {
    root: PathBuf,
    _host: FileSystemHost<Snapshot>,
}

impl MountedDrive {
    pub(super) fn open(entries: Vec<ProjectedEntry>) -> Result<Self, String> {
        load_winfsp()?;
        // SAFETY: GetLogicalDrives takes no arguments and returns a bit mask.
        let used = unsafe { GetLogicalDrives() };
        if used == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        let index = (3..26)
            .rev()
            .find(|index| used & (1 << index) == 0)
            .ok_or("No free drive letter.")?;
        let letter = char::from(b'A' + index as u8);
        let mut params = VolumeParams::new();
        params
            .sector_size(512)
            .sectors_per_allocation_unit(8)
            .max_component_length(255)
            .read_only_volume(true)
            .case_sensitive_search(false)
            .case_preserved_names(true)
            .unicode_on_disk(true)
            .device_control(true)
            .filesystem_name("TagDrive");
        let mut host: FileSystemHost<Snapshot> =
            FileSystemHost::new(params, Snapshot::new(entries))
                .map_err(|error| format!("Could not create a WinFsp filesystem: {error:?}"))?;
        host.mount(&format!("{letter}:"))
            .map_err(|error| format!("Could not mount {letter}: {error:?}"))?;
        host.start()
            .map_err(|error| format!("Could not start the mounted drive: {error:?}"))?;
        Ok(Self {
            root: PathBuf::from(format!("{letter}:\\")),
            _host: host,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(super) fn open_explorer(&self) -> Result<(), String> {
        let path = HSTRING::from(self.root.as_os_str());
        // SAFETY: the open verb and drive path are null-terminated and live through the call.
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &path,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if result.0 as isize <= 32 {
            return Err(format!(
                "Could not open {} in Explorer (shell error {}).",
                self.root.display(),
                result.0 as isize
            ));
        }
        Ok(())
    }
}

fn load_winfsp() -> Result<(), String> {
    static LOADED: Mutex<bool> = Mutex::new(false);
    let mut loaded = LOADED.lock().map_err(|error| error.to_string())?;
    if *loaded {
        return Ok(());
    }
    let directory = installed_winfsp()
        .ok_or("WinFsp is required to mount searches. Install WinFsp and try again.")?;
    let dll = match std::env::consts::ARCH {
        "x86_64" => "winfsp-x64.dll",
        "aarch64" => "winfsp-a64.dll",
        "x86" => "winfsp-x86.dll",
        _ => return Err("WinFsp is unsupported on this Windows architecture.".into()),
    };
    let path = directory.join("bin").join(dll);
    let filename = HSTRING::from(path.as_os_str());
    // SAFETY: the fully qualified library path is from the machine installation registry.
    // Keep the runtime loaded for the lifetime of the process and its filesystem callbacks.
    unsafe {
        LoadLibraryExW(
            &filename,
            None,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
        )
    }
    .map_err(|error| format!("Could not load WinFsp from {}: {error}", path.display()))?;
    winfsp::winfsp_init().map_err(|error| format!("Could not initialize WinFsp: {error:?}"))?;
    *loaded = true;
    Ok(())
}

fn installed_winfsp() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    for view in [RRF_SUBKEY_WOW6432KEY, RRF_SUBKEY_WOW6464KEY] {
        let mut value = vec![0u16; 32_768];
        let mut size = (value.len() * 2) as u32;
        // SAFETY: value has size bytes of writable storage and size is an out parameter.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\WinFsp"),
                w!("InstallDir"),
                view | RRF_RT_REG_SZ,
                None,
                Some(value.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if status == ERROR_SUCCESS {
            let end = value
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(value.len());
            let path = PathBuf::from(OsString::from_wide(&value[..end]));
            if path.is_absolute() {
                return Some(path);
            }
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct FileIdentity {
    volume: u32,
    index: u64,
    created: u64,
}

fn file_details(file: &File) -> Result<(FileIdentity, BY_HANDLE_FILE_INFORMATION), u32> {
    let mut details = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: File owns the live handle and details is initialized, writable storage.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut details) }.map_err(
        |error| match FspError::from(error) {
            FspError::WIN32(code) => code,
            _ => ERROR_GEN_FAILURE.0,
        },
    )?;
    if details.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
        return Err(ERROR_DIRECTORY.0);
    }
    let index = join_words(details.nFileIndexHigh, details.nFileIndexLow);
    if index == 0 {
        return Err(ERROR_NOT_SUPPORTED.0);
    }
    Ok((
        FileIdentity {
            volume: details.dwVolumeSerialNumber,
            index,
            created: file_time(details.ftCreationTime),
        },
        details,
    ))
}

fn join_words(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

fn file_time(time: FILETIME) -> u64 {
    join_words(time.dwHighDateTime, time.dwLowDateTime)
}

fn io_code(error: io::Error) -> u32 {
    error
        .raw_os_error()
        .map_or(ERROR_GEN_FAILURE.0, |code| code as u32)
}

struct Source {
    path: PathBuf,
    identity: Result<FileIdentity, u32>,
    catalog_identity: Option<Vec<u8>>,
}

impl Source {
    fn capture(path: PathBuf, catalog_identity: Option<Vec<u8>>, info: &mut FileInfo) -> Self {
        let identity = File::open(&path)
            .map_err(io_code)
            .and_then(|file| {
                verify_identity(&file, catalog_identity.as_deref())?;
                file_details(&file)
            })
            .map(|(identity, details)| {
                info.file_size = join_words(details.nFileSizeHigh, details.nFileSizeLow);
                info.allocation_size = info.file_size.div_ceil(4096) * 4096;
                info.creation_time = identity.created;
                info.last_access_time = file_time(details.ftLastAccessTime);
                info.last_write_time = file_time(details.ftLastWriteTime);
                info.change_time = info.last_write_time;
                identity
            });
        Self {
            path,
            identity,
            catalog_identity,
        }
    }

    fn open(&self) -> winfsp::Result<File> {
        let identity = self.identity.map_err(FspError::WIN32)?;
        let file = File::open(&self.path).map_err(|error| FspError::WIN32(io_code(error)))?;
        verify_identity(&file, self.catalog_identity.as_deref()).map_err(FspError::WIN32)?;
        if file_details(&file).map_err(FspError::WIN32)?.0 != identity {
            return Err(ERROR_FILE_NOT_FOUND.into());
        }
        Ok(file)
    }
}

fn verify_identity(file: &File, expected: Option<&[u8]>) -> Result<(), u32> {
    if let Some(expected) = expected
        && crate::catalog::identity::read_handle(file)
            .map_err(io_code)?
            .as_deref()
            != Some(expected)
    {
        return Err(ERROR_FILE_NOT_FOUND.0);
    }
    Ok(())
}

struct Entry {
    name: Vec<u16>,
    parent: usize,
    children: Vec<usize>,
    source: Option<Source>,
    info: FileInfo,
    tag_target: Option<Vec<u8>>,
}

struct Snapshot(Vec<Entry>);

impl Snapshot {
    fn new(projected: Vec<ProjectedEntry>) -> Self {
        let siblings = children(&projected);
        let mut entries: Vec<_> = projected
            .into_iter()
            .zip(siblings)
            .enumerate()
            .map(|(index, (entry, children))| {
                let mut info = FileInfo {
                    file_attributes: if entry.source.is_some() {
                        FILE_ATTRIBUTE_READONLY.0
                    } else {
                        FILE_ATTRIBUTE_DIRECTORY.0
                    },
                    index_number: (index + 1) as u64,
                    ..FileInfo::default()
                };
                let source = entry
                    .source
                    .map(|path| Source::capture(path, entry.source_identity, &mut info));
                Entry {
                    name: entry.name.encode_wide().collect(),
                    parent: entry.parent,
                    children,
                    source,
                    info,
                    tag_target: entry.tag_target,
                }
            })
            .collect();
        for index in 0..entries.len() {
            let mut children = std::mem::take(&mut entries[index].children);
            children.sort_unstable_by(|&a, &b| compare_names(&entries[a].name, &entries[b].name));
            entries[index].children = children;
        }
        Self(entries)
    }

    fn index(&self, name: &U16CStr) -> winfsp::Result<usize> {
        let mut index = 0;
        for part in name
            .as_slice()
            .split(|&unit| unit == u16::from(b'\\'))
            .filter(|part| !part.is_empty())
        {
            let children = &self.0[index].children;
            let position = children
                .binary_search_by(|&child| compare_names(&self.0[child].name, part))
                .map_err(|_| FspError::from(ERROR_FILE_NOT_FOUND))?;
            index = children[position];
        }
        Ok(index)
    }

    fn normalized_name(&self, mut index: usize) -> Vec<u16> {
        let mut parts = Vec::new();
        while index != 0 {
            let entry = &self.0[index];
            parts.push(entry.name.as_slice());
            index = entry.parent;
        }
        let slash = u16::from(b'\\');
        if parts.is_empty() {
            return vec![slash];
        }
        parts
            .into_iter()
            .rev()
            .flat_map(|part| std::iter::once(slash).chain(part.iter().copied()))
            .collect()
    }
}

struct Handle {
    index: usize,
    file: Option<File>,
    directory: DirBuffer,
}

impl FileSystemContext for Snapshot {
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
        let normalized = self.normalized_name(index);
        if std::mem::size_of_val(normalized.as_slice()) > usize::from(info.normalized_name_size()) {
            return Err(ERROR_FILENAME_EXCED_RANGE.into());
        }
        let file = entry.source.as_ref().map(Source::open).transpose()?;
        *info.as_mut() = entry.info.clone();
        info.set_normalized_name(&normalized, None);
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

    fn control(
        &self,
        handle: &Handle,
        code: u32,
        input: &[u8],
        output: &mut [u8],
    ) -> winfsp::Result<u32> {
        if code != GET_TAG_TARGET {
            return Err(ERROR_NOT_SUPPORTED.into());
        }
        let key = self.0[handle.index]
            .tag_target
            .as_deref()
            .ok_or(ERROR_NOT_SUPPORTED)?;
        let offset = u32::from_le_bytes(
            input
                .try_into()
                .map_err(|_| FspError::WIN32(ERROR_INVALID_PARAMETER.0))?,
        ) as usize;
        let tail = key.get(offset..).ok_or(ERROR_INVALID_PARAMETER)?;
        let (length, destination) = output
            .split_first_chunk_mut::<4>()
            .ok_or(ERROR_INSUFFICIENT_BUFFER)?;
        *length = (key.len() as u32).to_le_bytes();
        let count = tail.len().min(destination.len());
        destination[..count].copy_from_slice(&tail[..count]);
        Ok((length.len() + count) as u32)
    }

    fn get_volume_info(&self, info: &mut VolumeInfo) -> winfsp::Result<()> {
        info.total_size = self
            .0
            .iter()
            .map(|entry| entry.info.allocation_size)
            .fold(0, u64::saturating_add);
        info.free_size = 0;
        info.set_volume_label("Tag Drive");
        Ok(())
    }

    fn read(&self, handle: &Handle, buffer: &mut [u8], offset: u64) -> winfsp::Result<u32> {
        let file = handle
            .file
            .as_ref()
            .ok_or(FspError::WIN32(ERROR_DIRECTORY.0))?;
        let count = file
            .seek_read(buffer, offset)
            .map_err(|error| FspError::WIN32(io_code(error)))?;
        Ok(count as u32)
    }

    fn read_directory(
        &self,
        handle: &Handle,
        _pattern: Option<&U16CStr>,
        marker: DirMarker<'_>,
        buffer: &mut [u8],
    ) -> winfsp::Result<u32> {
        match handle.directory.acquire(marker.is_none(), None) {
            Ok(directory) => {
                for &index in &self.0[handle.index].children {
                    let child = &self.0[index];
                    let mut info = DirInfo::<255>::new();
                    info.set_name_raw(child.name.as_slice())?;
                    *info.file_info_mut() = child.info.clone();
                    directory.write(&mut info)?;
                }
            }
            Err(FspError::NTSTATUS(0)) => (), // WinFsp already holds the cached listing.
            Err(error) => return Err(error),
        }
        Ok(handle.directory.read(marker, buffer))
    }
}
