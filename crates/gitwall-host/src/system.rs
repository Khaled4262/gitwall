//! Process-level Windows helpers: one running copy, shortcuts, start with Windows, battery state,
//! and whether anyone can see the desktop.
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::core::{GUID, HSTRING, Interface, w};

/// Command-line flag used when Windows starts gitwall at sign-in.
pub const BACKGROUND_FLAG: &str = "--background";

/// What a running copy is asked to do by a newly started one.
#[derive(Clone, Copy)]
pub enum Signal {
    /// The same version was started again: show the control panel.
    Open,
    /// A different version was started: quit so it can take over.
    Quit,
}

const OPEN_EVENT: windows::core::PCWSTR = w!("gitwall-open");
const QUIT_EVENT: windows::core::PCWSTR = w!("gitwall-quit");

/// From now on, look for a DLL loaded by name in System32 only. Windows would look in the exe's own
/// folder first, often Downloads, where a file of the same name would run inside gitwall. The DLLs
/// the exe imports are kept to System32 by its `/DEPENDENTLOADFLAG` (see `build.rs`).
pub fn load_dlls_from_windows_only() {
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
}

/// Makes sure only one gitwall runs. Returns false if this copy should exit because the same
/// version is already running (it has been asked to show its panel instead). If another version
/// is running, it is asked to quit and this copy waits to take over, or says why it can't.
pub fn claim_single_instance() -> Result<bool, &'static str> {
    unsafe {
        let open = CreateEventW(None, false, false, OPEN_EVENT).unwrap_or_default();
        let quit = CreateEventW(None, true, false, QUIT_EVENT).unwrap_or_default();
        let version = HSTRING::from(format!("gitwall-{}", env!("CARGO_PKG_VERSION")));
        // Named mutexes live until the process exits, marking which version is running.
        let _ = CreateMutexW(None, false, &version);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = SetEvent(open);
            return Ok(false);
        }
        let running = CreateMutexW(None, false, w!("gitwall-running")).unwrap_or_default();
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = SetEvent(quit);
        }
        if take_over(running, quit, 10_000) {
            Ok(true)
        } else {
            Err("Another copy of gitwall is running and didn't close. Quit it from its tray icon, or end it in Task \
                 Manager, then start gitwall again.")
        }
    }
}

/// Wait up to `ms` milliseconds for the copy that holds `running` to exit, after `quit` asked it
/// to. The mutex is ours once it does, even though it exits without letting go.
fn take_over(running: HANDLE, quit: HANDLE, ms: u32) -> bool {
    unsafe {
        let taken = matches!(WaitForSingleObject(running, ms), WAIT_OBJECT_0 | WAIT_ABANDONED);
        let _ = ResetEvent(quit);
        taken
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

/// Where gitwall's shortcut in `place` goes.
fn shortcut(place: Place) -> Option<PathBuf> {
    let id = match place {
        Place::StartMenu => FOLDERID_Programs,
        Place::Desktop => FOLDERID_Desktop,
    };
    Some(known_folder(&id)?.join("gitwall.lnk"))
}

/// Make sure `place` has a "gitwall" shortcut that opens this exe.
pub fn create_shortcut(place: Place) -> windows::core::Result<()> {
    let fail = || windows::core::Error::from(E_FAIL);
    let exe = std::env::current_exe().map_err(|_| fail())?;
    ensure_shortcut(&shortcut(place).ok_or_else(fail)?, &exe)
}

/// Write a shortcut at `path` that opens `exe`, unless one does already: rewriting it at every
/// start would undo what the user changed in it, such as a key that opens it.
fn ensure_shortcut(path: &Path, exe: &Path) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file = link.cast::<IPersistFile>()?;
        let path = HSTRING::from(path.as_os_str());
        let mut target = [0u16; MAX_PATH as usize];
        if file.Load(&path, STGM_READ).and_then(|()| link.GetPath(&mut target, std::ptr::null_mut(), 0)).is_ok() {
            let end = target.iter().position(|&c| c == 0).unwrap_or(target.len());
            if OsString::from_wide(&target[..end]).eq_ignore_ascii_case(exe) {
                return Ok(());
            }
        }
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        if let Some(folder) = exe.parent() {
            link.SetWorkingDirectory(&HSTRING::from(folder.as_os_str()))?;
        }
        link.SetDescription(w!("Live wallpapers for Windows"))?;
        link.cast::<IPersistFile>()?.Save(&path, true)
    }
}

/// Why gitwall can't run on this PC or from this folder, in words for the user; None if it can.
pub fn missing_requirement() -> Option<String> {
    if wry::webview_version().is_err() {
        return Some(
            "gitwall needs the Microsoft Edge WebView2 Runtime. Install it from \
             https://developer.microsoft.com/microsoft-edge/webview2 and start gitwall again."
                .into(),
        );
    }
    let dir = crate::library::root();
    let probe = dir.join("gitwall-write-test");
    if std::fs::write(&probe, b"").and_then(|()| std::fs::remove_file(&probe)).is_err() {
        return Some(format!(
            "gitwall can't save its settings in {}. Move the gitwall folder somewhere you can \
             change files, such as Documents, and start it from there.",
            dir.display()
        ));
    }
    None
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn autostart() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .and_then(|k| k.get_value::<String, _>("gitwall"))
        .is_ok()
}

pub fn set_autostart(on: bool) {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey(RUN_KEY) {
        let _ = if on {
            let exe = std::env::current_exe().unwrap_or_default();
            key.set_value("gitwall", &format!("\"{}\" {BACKGROUND_FLAG}", exe.display()))
        } else {
            key.delete_value("gitwall")
        };
    }
}

/// The screen is locked (or another user's session is showing), or the PC is being used over
/// Remote Desktop: either way, no one sees the wallpaper.
pub fn away() -> bool {
    use windows::Win32::System::StationsAndDesktops::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};
    if unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 {
        return true;
    }
    // While locked, the desktop taking input is Winlogon's, which we may not even open.
    let Ok(desk) = (unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_ACCESS_FLAGS(0)) }) else {
        return true;
    };
    let mut name = [0u16; 32];
    let mut len = 0;
    let read = unsafe {
        GetUserObjectInformationW(
            HANDLE(desk.0),
            UOI_NAME,
            Some(name.as_mut_ptr().cast()),
            size_of_val(&name) as u32,
            Some(&mut len),
        )
    };
    let _ = unsafe { CloseDesktop(desk) };
    read.is_ok() && !String::from_utf16_lossy(&name).trim_end_matches('\0').eq_ignore_ascii_case("Default")
}

pub fn on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status).is_ok() && status.ACLineStatus == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_written_only_when_missing_or_opening_another_program() {
        let dir = std::env::temp_dir().join("gitwall-test-shortcut");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (path, one, two) = (dir.join("gitwall.lnk"), dir.join("one.exe"), dir.join("two.exe"));
        let modified = || std::fs::metadata(&path).and_then(|m| m.modified()).unwrap();
        ensure_shortcut(&path, &one).unwrap();
        let old = std::time::SystemTime::UNIX_EPOCH;
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(old).unwrap();
        ensure_shortcut(&path, &one).unwrap();
        assert_eq!(modified(), old, "a shortcut that opens this program is kept as it is");
        ensure_shortcut(&path, &two).unwrap();
        assert_ne!(modified(), old, "one that opens another program is replaced");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_that_does_not_quit_is_not_joined_by_a_second() {
        let (running, quit) = unsafe {
            (
                CreateMutexW(None, false, None).unwrap().0 as isize,
                CreateEventW(None, true, true, None).unwrap().0 as isize,
            )
        };
        let handle = |h: isize| HANDLE(h as *mut _);
        let take_over_elsewhere = || std::thread::spawn(move || take_over(handle(running), handle(quit), 50)).join();
        let hold = || std::thread::spawn(move || unsafe { WaitForSingleObject(handle(running), 0) }).join();
        // The thread that holds it ends without letting go, as a copy that exits does.
        assert_eq!(hold().unwrap(), WAIT_OBJECT_0);
        assert!(take_over_elsewhere().unwrap(), "a copy that exited leaves its place");
        unsafe { WaitForSingleObject(handle(running), 0) };
        assert!(!take_over_elsewhere().unwrap(), "a copy that is still running keeps its place");
        assert_eq!(unsafe { WaitForSingleObject(handle(quit), 0) }, WAIT_TIMEOUT, "and isn't asked to quit again");
    }
}
