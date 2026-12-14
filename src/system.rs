//! Process-level Windows helpers: one running copy, shortcuts, start with Windows, battery state.
use std::path::PathBuf;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::core::{GUID, HSTRING, Interface, w};

/// Command-line flag used when Windows starts GitWall at sign-in.
pub const BACKGROUND_FLAG: &str = "--background";

/// What a running copy is asked to do by a newly started one.
#[derive(Clone, Copy)]
pub enum Signal {
    /// The same version was started again: show the control panel.
    Open,
    /// A different version was started: quit so it can take over.
    Quit,
}

const OPEN_EVENT: windows::core::PCWSTR = w!("GitWall-open");
const QUIT_EVENT: windows::core::PCWSTR = w!("GitWall-quit");

/// Makes sure only one GitWall runs. Returns false if this copy should exit because the same
/// version is already running (it has been asked to show its panel instead). If another version
/// is running, it is asked to quit and this copy waits to take over.
pub fn claim_single_instance() -> bool {
    unsafe {
        let open = CreateEventW(None, false, false, OPEN_EVENT).unwrap_or_default();
        let quit = CreateEventW(None, true, false, QUIT_EVENT).unwrap_or_default();
        let version = HSTRING::from(format!("GitWall-{}", env!("CARGO_PKG_VERSION")));
        // Named mutexes live until the process exits, marking which version is running.
        let _ = CreateMutexW(None, false, &version);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = SetEvent(open);
            return false;
        }
        let running = CreateMutexW(None, false, w!("GitWall-running")).unwrap_or_default();
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = SetEvent(quit);
        }
        WaitForSingleObject(running, 10_000); // until the old copy has exited
        let _ = ResetEvent(quit);
        true
    }
}

/// Calls `on_signal` (from a background thread) whenever another copy sends a signal.
pub fn listen(on_signal: impl Fn(Signal) + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let events = [
            CreateEventW(None, false, false, OPEN_EVENT).unwrap_or_default(),
            CreateEventW(None, true, false, QUIT_EVENT).unwrap_or_default(),
        ];
        loop {
            match WaitForMultipleObjects(&events, false, INFINITE) {
                WAIT_OBJECT_0 => on_signal(Signal::Open),
                w if w.0 == WAIT_OBJECT_0.0 + 1 => return on_signal(Signal::Quit),
                _ => return,
            }
        }
    });
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let out = PathBuf::from(path.to_string().ok()?);
        CoTaskMemFree(Some(path.0 as *const _));
        Some(out)
    }
}

pub enum Place {
    StartMenu,
    Desktop,
}

/// Create (or refresh) a "GitWall" shortcut to this exe.
pub fn create_shortcut(place: Place) -> windows::core::Result<()> {
    let id = match place {
        Place::StartMenu => FOLDERID_Programs,
        Place::Desktop => FOLDERID_Desktop,
    };
    let dir = known_folder(&id).ok_or(windows::core::Error::from(E_FAIL))?;
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from(E_FAIL))?;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        if let Some(folder) = exe.parent() {
            link.SetWorkingDirectory(&HSTRING::from(folder.as_os_str()))?;
        }
        link.SetDescription(w!("Live wallpapers for Windows"))?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(dir.join("GitWall.lnk").as_os_str()), true)
    }
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn autostart() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .and_then(|k| k.get_value::<String, _>("GitWall"))
        .is_ok()
}

pub fn set_autostart(on: bool) {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey(RUN_KEY) {
        let _ = if on {
            let exe = std::env::current_exe().unwrap_or_default();
            key.set_value("GitWall", &format!("\"{}\" {BACKGROUND_FLAG}", exe.display()))
        } else {
            key.delete_value("GitWall")
        };
    }
}

pub fn on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status).is_ok() && status.ACLineStatus == 0 }
}
