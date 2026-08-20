use std::{ffi::c_void, path::PathBuf, thread};

use anyhow::{Context as _, Result};
use futures::channel::oneshot::{self, Receiver};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    core::{HRESULT, HSTRING, PWSTR},
    Win32::{
        Foundation::HWND,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        },
        UI::Shell::{
            FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
            FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
        },
    },
};

const HRESULT_CANCELLED: HRESULT = HRESULT(0x8007_04C7_u32 as i32);

pub fn pick_folder(
    window: &Window,
    initial_folder: Option<PathBuf>,
) -> Result<Receiver<Result<Option<Vec<PathBuf>>>>> {
    let owner = owner_hwnd(window);
    let initial_folder = initial_folder.or_else(|| std::env::current_dir().ok());
    let (tx, rx) = oneshot::channel();

    // IFileOpenDialog::Show is synchronous. Run it in its own STA so Windows Shell
    // initialization never stalls GPUI's foreground executor. The Shell may still
    // briefly choose its own wait cursor while the native dialog is opening.
    thread::Builder::new()
        .name("rivus-folder-picker".into())
        .spawn(move || {
            let result =
                show_folder_picker(owner, initial_folder).map(|path| path.map(|path| vec![path]));
            let _ = tx.send(result);
        })
        .context("starting the folder picker thread")?;

    Ok(rx)
}

fn owner_hwnd(window: &Window) -> Option<isize> {
    let handle = HasWindowHandle::window_handle(window).ok()?.as_raw();
    match handle {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

fn show_folder_picker(
    owner: Option<isize>,
    initial_folder: Option<PathBuf>,
) -> Result<Option<PathBuf>> {
    let _apartment = ComApartment::initialize()?;
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }
            .context("creating the Windows folder picker")?;

    unsafe {
        dialog
            .SetOptions(FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_PICKFOLDERS)
            .context("configuring the Windows folder picker")?;
        dialog
            .SetTitle(&HSTRING::from("选择工作文件夹"))
            .context("setting the folder picker title")?;
        dialog
            .SetOkButtonLabel(&HSTRING::from("选择文件夹"))
            .context("setting the folder picker button label")?;
    }

    if let Some(folder) = initial_folder.as_deref().filter(|path| path.is_dir()) {
        // A concrete local starting folder avoids Shell restoring and enumerating a
        // potentially slow Quick Access, OneDrive, or network location.
        set_initial_folder(&dialog, folder).ok();
    }

    let owner = owner.map(|raw| HWND(raw as *mut c_void));
    if let Err(error) = unsafe { dialog.Show(owner) } {
        if error.code() == HRESULT_CANCELLED {
            return Ok(None);
        }
        return Err(error).context("showing the Windows folder picker");
    }

    let item = unsafe { dialog.GetResult() }.context("reading the selected folder")?;
    let display_name = OwnedCoTaskMemPwstr(
        unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }
            .context("reading the selected folder path")?,
    );
    let path =
        unsafe { display_name.0.to_string() }.context("decoding the selected folder path")?;
    Ok(Some(PathBuf::from(path)))
}

fn set_initial_folder(dialog: &IFileOpenDialog, folder: &std::path::Path) -> Result<()> {
    let folder = folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
    let item: IShellItem =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(folder.display().to_string()), None) }
            .context("creating the initial folder shell item")?;
    unsafe { dialog.SetFolder(&item) }.context("setting the initial folder")
}

struct ComApartment;

impl ComApartment {
    fn initialize() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
            .ok()
            .context("initializing the folder picker COM apartment")?;
        Ok(Self)
    }
}

struct OwnedCoTaskMemPwstr(PWSTR);

impl Drop for OwnedCoTaskMemPwstr {
    fn drop(&mut self) {
        // GetDisplayName transfers this task-allocator buffer to its caller.
        unsafe { CoTaskMemFree(Some(self.0.as_ptr() as *const c_void)) };
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}
