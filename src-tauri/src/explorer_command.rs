use std::{
    cell::RefCell,
    ffi::c_void,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};

use windows::{
    Win32::{
        Foundation::{CLASS_E_NOAGGREGATION, E_FAIL, E_POINTER, POINT},
        System::Com::{
            CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoInitializeEx, CoRegisterClassObject,
            CoRevokeClassObject, CoTaskMemFree, CoUninitialize, IClassFactory, IClassFactory_Impl,
            REGCLS_SINGLEUSE,
        },
        UI::{
            Shell::{
                IExecuteCommand, IExecuteCommand_Impl, IObjectWithSelection,
                IObjectWithSelection_Impl, IShellItemArray, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::{
                DispatchMessageW, GetMessageW, KillTimer, MSG, PostQuitMessage, SetTimer, WM_TIMER,
            },
        },
    },
    core::{BOOL, Error, GUID, IUnknown, Interface, PCWSTR, Ref, Result, implement},
};

// This CLSID also identifies the per-user registration in Set-ExplorerIntegration.ps1.
const CLASS: GUID = GUID::from_u128(0x0ebec362_f901_4d20_84d8_a791132c2dac);
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        if object.is_null() || iid.is_null() {
            return Err(E_POINTER.into());
        }
        let command: IExecuteCommand = ExplorerCommand::default().into();
        // COM supplies the requested IID and writable interface pointer storage.
        unsafe { command.query(iid, object).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

#[implement(IExecuteCommand, IObjectWithSelection)]
#[derive(Default)]
struct ExplorerCommand {
    selection: RefCell<Option<IShellItemArray>>,
}

impl IObjectWithSelection_Impl for ExplorerCommand_Impl {
    fn SetSelection(&self, selection: Ref<'_, IShellItemArray>) -> Result<()> {
        self.selection.replace(Some(selection.ok()?.clone()));
        Ok(())
    }

    fn GetSelection(&self, iid: *const GUID, object: *mut *mut c_void) -> Result<()> {
        if object.is_null() || iid.is_null() {
            return Err(E_POINTER.into());
        }
        let selection = self.selection.borrow();
        let selection = selection.as_ref().ok_or(E_FAIL)?;
        // COM supplies the requested IID and writable interface pointer storage.
        unsafe { selection.query(iid, object).ok() }
    }
}

impl IExecuteCommand_Impl for ExplorerCommand_Impl {
    fn SetKeyState(&self, _keys: u32) -> Result<()> {
        Ok(())
    }
    fn SetParameters(&self, _parameters: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn SetPosition(&self, _position: &POINT) -> Result<()> {
        Ok(())
    }
    fn SetShowWindow(&self, _mode: i32) -> Result<()> {
        Ok(())
    }
    fn SetNoShowUI(&self, _no_ui: BOOL) -> Result<()> {
        Ok(())
    }
    fn SetDirectory(&self, _directory: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn Execute(&self) -> Result<()> {
        let result = self.selection.take().ok_or(E_FAIL.into()).and_then(launch);
        // The single-use server can finish after this COM call returns.
        unsafe { PostQuitMessage(0) };
        result
    }
}

fn launch(selection: IShellItemArray) -> Result<()> {
    let mut paths = Vec::new();
    // Each returned string is owned by the caller and freed after copying its UTF-16 units.
    unsafe {
        for index in 0..selection.GetCount()? {
            let item = selection.GetItemAt(index)?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            paths.push(path.as_wide().to_vec());
            CoTaskMemFree(Some(path.0.cast()));
        }
    }
    let mut popup = Command::new(std::env::current_exe().map_err(Error::from)?)
        .arg("--quick-tag-selection")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(Error::from)?;
    // Keep the selected paths off the command line and preserve their native UTF-16 spelling.
    let pipe = popup.stdin.take().ok_or(E_FAIL)?;
    serde_json::to_writer(pipe, &paths).map_err(|issue| Error::new(E_FAIL, issue.to_string()))
}

pub(crate) fn run() -> Result<()> {
    // COM and its message loop live on this process's main thread.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = serve();
        CoUninitialize();
        result
    }
}

unsafe fn serve() -> Result<()> {
    let factory: IClassFactory = Factory.into();
    // Bound the lifetime if a client activates the server without executing the verb.
    let timer = unsafe { SetTimer(None, 0, 30_000, None) };
    if timer == 0 {
        return Err(Error::from_win32());
    }
    let registration =
        unsafe { CoRegisterClassObject(&CLASS, &factory, CLSCTX_LOCAL_SERVER, REGCLS_SINGLEUSE) };
    let result = registration.and_then(|cookie| {
        let mut message = MSG::default();
        let result = loop {
            match unsafe { GetMessageW(&mut message, None, 0, 0) }.0 {
                -1 => break Err(Error::from_win32()),
                0 => break Ok(()),
                _ if message.message == WM_TIMER && message.wParam.0 == timer => break Ok(()),
                _ => unsafe { DispatchMessageW(&message) },
            };
        };
        let revoked = unsafe { CoRevokeClassObject(cookie) };
        result.and(revoked)
    });
    let _ = unsafe { KillTimer(None, timer) };
    result
}
