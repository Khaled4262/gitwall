//! What a web wallpaper may know about the PC, and whether it may use the internet. It asks for
//! live data in `LivelyInfo.json`, as in Lively (see `library::Feeds`), and gets it only once the
//! user allows it for the files it has then; the internet is the user's to turn on. A change to any
//! of its files takes both back, and the user is asked about live data again. The built-in
//! wallpapers come allowed what they ask for.
use crate::library::{self, Feeds, Kind, Wallpaper};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use windows::Win32::Security::Cryptography::*;

/// The user's decision for a web wallpaper.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Grant {
    /// The wallpaper's files when the user decided (see [`fingerprint`]).
    pub files: String,
    pub allowed: Feeds,
    pub internet: bool,
}

fn matches_files(grant: &Grant, files: &str) -> bool {
    !files.is_empty() && grant.files == files
}

/// Whether `w` is a web page that asks for live data, which the user decides on.
pub fn asks(w: &Wallpaper) -> bool {
    w.kind == Kind::Web && w.feeds != Feeds::default()
}

/// Whether to ask the user about `w`: it asks for live data and they haven't decided for `files`,
/// the fingerprint of its files now.
pub fn undecided(w: &Wallpaper, grant: Option<&Grant>, files: &str) -> bool {
    (asks(w) || w.kind == Kind::Url) && !files.is_empty() && grant.is_none_or(|g| g.files != files)
}

/// The live data `w` gets of what it asks for. Shaders and scenes are drawn by gitwall, so the
/// sound levels they get never leave it; a web page gets what the user allowed for `files`.
pub fn allowed(w: &Wallpaper, grant: Option<&Grant>, files: &str) -> Feeds {
    match (w.kind, grant) {
        (Kind::Shader | Kind::Scene, _) => w.feeds,
        (Kind::Web, Some(g)) if matches_files(g, files) => Feeds {
            system: w.feeds.system && g.allowed.system,
            music: w.feeds.music && g.allowed.music,
            audio: w.feeds.audio && g.allowed.audio,
            volume: w.feeds.volume && g.allowed.volume,
        },
        _ => Feeds::default(),
    }
}

/// Whether `w` may use the internet: a web page or a website once the user allowed it for `files`
/// (a website's address), and nothing else needs to.
pub fn online(w: &Wallpaper, grant: Option<&Grant>, files: &str) -> bool {
    match w.kind {
        Kind::Web | Kind::Url => grant.is_some_and(|g| matches_files(g, files) && g.internet),
        _ => false,
    }
}

/// Allow the built-in wallpapers what they ask for, while `files` finds their files to be the ones
/// this version of gitwall wrote. A choice the user made stays across versions. Returns whether to
/// save.
pub fn approve_bundled(
    grants: &mut HashMap<String, Grant>,
    lib: &[Wallpaper],
    files: impl Fn(&Wallpaper) -> String,
) -> bool {
    let mut changed = false;
    let as_shipped = lib.iter().filter(|w| asks(w)).filter_map(|w| {
        let shipped = library::shipped(&w.id)?;
        (!shipped.is_empty() && files(w) == shipped).then_some((w, shipped))
    });
    for (w, shipped) in as_shipped {
        let grant = grants.entry(w.id.clone()).or_insert_with(|| Grant { allowed: w.feeds, ..Grant::default() });
        changed |= grant.files != shipped;
        grant.files = shipped;
    }
    changed
}

/// The live data in plain words, one line each.
pub fn describe(f: Feeds) -> String {
    let lines = [
        (f.system, "• how busy the PC is: its processor, graphics card, memory and network, and their names"),
        (f.music, "• the song playing in any app: its title, artist and cover"),
        (f.audio, "• the sound the PC plays, as volume levels"),
        (f.volume, "• the PC's volume, which it can read and change"),
    ];
    lines.iter().filter(|(asked, _)| *asked).map(|(_, line)| *line).collect::<Vec<_>>().join("\n")
}

/// The buttons of the question `ask` shows.
const ALLOW: i32 = 100;
const DONT_ALLOW: i32 = 101;

/// Show `question` with Allow and Don't allow, and wait for the answer: true for Allow. Don't
/// allow is the default button, so Enter, like Esc or closing the question, gives a wallpaper
/// nothing it asked for.
pub fn ask(question: &str) -> bool {
    use windows::Win32::UI::Controls::*;
    use windows::core::{HSTRING, PCWSTR, w};
    let question = HSTRING::from(question);
    let buttons = [
        TASKDIALOG_BUTTON { nButtonID: ALLOW, pszButtonText: w!("Allow") },
        TASKDIALOG_BUTTON { nButtonID: DONT_ALLOW, pszButtonText: w!("Don't allow") },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT,
        pszWindowTitle: w!("gitwall"),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: TD_INFORMATION_ICON },
        pszContent: PCWSTR(question.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: DONT_ALLOW,
        ..Default::default()
    };
    let mut answer = 0;
    unsafe { TaskDialogIndirect(&config, Some(&mut answer), None, None) }.is_ok() && answer == ALLOW
}

/// SHA-256 of a wallpaper's files, in hex: a single file, or every file in a folder with its
/// name. Empty if Windows can't hash.
pub fn fingerprint(path: &Path) -> String {
    let mut files = Vec::new();
    if list(path, "", &mut files).is_err() {
        return String::new();
    }
    files.sort();
    let open = |(name, path): (String, PathBuf)| {
        let file = File::open(path).ok()?;
        Some((name, file.metadata().ok()?.len(), file))
    };
    digest(files.into_iter().map(open)).unwrap_or_default()
}

/// The [`fingerprint`] of a folder holding these files.
pub fn fingerprint_of(mut files: Vec<(String, &[u8])>) -> String {
    files.sort();
    digest(files.into_iter().map(|(name, bytes)| Some((name, bytes.len() as u64, bytes)))).unwrap_or_default()
}

/// SHA-256 of `data`, in hex. Empty if Windows can't hash.
pub fn sha256(data: &[u8]) -> String {
    let Some(mut hash) = Sha256::new() else { return String::new() };
    hash.update(data).and_then(|_| hash.finish()).map(hex).unwrap_or_default()
}

fn digest<R: Read>(files: impl Iterator<Item = Option<(String, u64, R)>>) -> Option<String> {
    let mut hash = Sha256::new()?;
    let mut buffer = vec![0u8; 1 << 16];
    for file in files {
        let (name, size, mut content) = file?;
        hash.update(name.as_bytes())?;
        hash.update(&[0])?;
        hash.update(&size.to_le_bytes())?;
        let mut remaining = size;
        loop {
            let n = content.read(&mut buffer).ok()?;
            if n == 0 {
                break;
            }
            remaining = remaining.checked_sub(n as u64)?;
            hash.update(&buffer[..n])?;
        }
        if remaining != 0 {
            return None;
        }
    }
    Some(hex(hash.finish()?))
}

fn hex(bytes: [u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The files under `path`, or `path` itself, each named relative to it with `/`. Links to folders
/// are not followed, so a folder can't loop back on itself.
fn list(path: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    let metadata = std::fs::symlink_metadata(path)?;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(std::io::Error::other("cannot verify a linked file"));
    }
    if metadata.is_file() {
        out.push((prefix.to_string(), path.to_path_buf()));
    } else {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let name = entry.file_name().into_string().map_err(|_| std::io::Error::other("invalid file name"))?;
            let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
            list(&entry.path(), &rel, out)?;
        }
    }
    Ok(())
}

/// SHA-256 from Windows (CNG).
struct Sha256(BCRYPT_HASH_HANDLE);

impl Sha256 {
    fn new() -> Option<Sha256> {
        let mut handle = BCRYPT_HASH_HANDLE::default();
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut handle, None, None, 0) }.ok().ok()?;
        Some(Sha256(handle))
    }

    fn update(&mut self, data: &[u8]) -> Option<()> {
        unsafe { BCryptHashData(self.0, data, 0) }.ok().ok()
    }

    fn finish(self) -> Option<[u8; 32]> {
        let mut out = [0u8; 32];
        unsafe { BCryptFinishHash(self.0, &mut out, 0) }.ok().ok()?;
        Some(out)
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// How a test answers the question `ask` shows.
    #[derive(Clone, Copy, Debug)]
    enum Answer {
        Enter,
        Escape,
        ClickAllow,
    }

    /// Once a question on the thread `thread` has put the focus on one of its buttons, answer it
    /// with `how`. Gives the text of that button, or what went wrong, after closing a question the
    /// answer left open.
    fn answer(thread: u32, how: Answer) -> Result<String, String> {
        let started = Instant::now();
        let focus = loop {
            let mut gui = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            let _ = unsafe { GetGUIThreadInfo(thread, &mut gui) };
            if !gui.hwndFocus.is_invalid() && unsafe { GetAncestor(gui.hwndFocus, GA_ROOT) } != gui.hwndFocus {
                break gui.hwndFocus;
            }
            if started.elapsed() > Duration::from_secs(10) {
                let _ = unsafe { PostMessageW(Some(gui.hwndActive), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                return Err("none of the question's buttons got the focus".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let mut text = [0u16; 64];
        let length = unsafe { GetWindowTextW(focus, &mut text) } as usize;
        let question = unsafe { GetAncestor(focus, GA_ROOT) };
        let key = |key| unsafe {
            let _ = PostMessageW(Some(focus), WM_KEYDOWN, WPARAM(key), LPARAM(1));
            let _ = PostMessageW(Some(focus), WM_KEYUP, WPARAM(key), LPARAM(0xC000_0001));
        };
        match how {
            Answer::Enter => key(0x0D),
            Answer::Escape => key(0x1B),
            Answer::ClickAllow => unsafe {
                let click = windows::Win32::UI::Controls::TDM_CLICK_BUTTON.0 as u32;
                let _ = PostMessageW(Some(question), click, WPARAM(ALLOW as usize), LPARAM(0));
            },
        }
        while unsafe { IsWindow(Some(question)) }.as_bool() {
            if started.elapsed() > Duration::from_secs(20) {
                let _ = unsafe { PostMessageW(Some(question), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                return Err(format!("{how:?} left the question open"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(String::from_utf16_lossy(&text[..length]))
    }

    #[test]
    #[ignore = "needs an interactive desktop; scripts/check.ps1 runs it"]
    fn only_a_click_on_allow_allows() {
        for (how, allows) in [(Answer::Enter, false), (Answer::Escape, false), (Answer::ClickAllow, true)] {
            let thread = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
            let answerer = std::thread::spawn(move || answer(thread, how));
            assert_eq!(ask("A test wallpaper asks to see how busy the PC is. Allow it?"), allows, "{how:?}");
            assert_eq!(answerer.join().unwrap(), Ok("Don't allow".into()), "the button that has the focus at first");
        }
    }

    fn wallpaper(id: &str, kind: Kind, feeds: Feeds) -> Wallpaper {
        Wallpaper { id: id.into(), title: id.into(), kind, url: String::new(), thumb: None, props: None, feeds }
    }

    const SYSTEM_AND_MUSIC: Feeds = Feeds { system: true, music: true, audio: false, volume: false };
    const MUSIC: Feeds = Feeds { system: false, music: true, audio: false, volume: false };

    #[test]
    fn pages_get_only_what_was_allowed_for_their_files() {
        let page = wallpaper("monitor", Kind::Web, SYSTEM_AND_MUSIC);
        let music = Grant {
            files: "a".into(),
            allowed: Feeds { music: true, audio: true, ..Feeds::default() },
            internet: false,
        };
        assert!(undecided(&page, None, "a"));
        assert_eq!(allowed(&page, None, "a"), Feeds::default());
        assert!(!undecided(&page, Some(&music), "a"));
        assert_eq!(allowed(&page, Some(&music), "a"), MUSIC);
        // Changed files take the permission back and ask again.
        assert!(undecided(&page, Some(&music), "b"));
        assert_eq!(allowed(&page, Some(&music), "b"), Feeds::default());
    }

    #[test]
    fn incomplete_files_never_authorize_a_page() {
        let page = wallpaper("monitor", Kind::Web, MUSIC);
        let grant = Grant { files: String::new(), allowed: MUSIC, internet: true };
        assert!(!online(&page, Some(&grant), ""));
        assert_eq!(allowed(&page, Some(&grant), ""), Feeds::default());
        assert!(!undecided(&page, None, ""));
        for size in [1, 3] {
            assert!(digest(std::iter::once(Some(("x".into(), size, &b"ab"[..])))).is_none());
        }
    }

    #[test]
    fn pages_go_online_only_once_allowed_for_their_files() {
        let page = wallpaper("weather", Kind::Web, Feeds::default());
        let grant = Grant { files: "a".into(), internet: true, ..Grant::default() };
        assert!(!online(&page, None, "a"));
        assert!(online(&page, Some(&grant), "a"));
        // Changed files take it back.
        assert!(!online(&page, Some(&grant), "b"));
        assert!(!online(&page, Some(&Grant { files: "a".into(), ..Grant::default() }), "a"));
        let site = wallpaper("example.com.url", Kind::Url, Feeds::default());
        assert!(!online(&site, None, "a"), "a website waits for the user's answer");
        assert!(undecided(&site, None, "a"));
        assert!(online(&site, Some(&grant), "a"));
        assert!(!online(&site, Some(&grant), "b"), "another address needs a new answer");
        assert!(!online(&wallpaper("clip.mp4", Kind::Video, Feeds::default()), Some(&grant), ""));
    }

    #[test]
    fn only_pages_that_ask_are_asked() {
        let all = Grant {
            files: "a".into(),
            allowed: Feeds { system: true, music: true, audio: true, volume: true },
            internet: true,
        };
        let quiet = wallpaper("quiet", Kind::Web, Feeds::default());
        assert!(!undecided(&quiet, None, "a"));
        let site = wallpaper("example.com.url", Kind::Url, SYSTEM_AND_MUSIC);
        // A website is asked about its address, never about live data.
        assert!(undecided(&site, None, "a"));
        assert_eq!(allowed(&site, Some(&all), "a"), Feeds::default());
        let shader = wallpaper("bars", Kind::Shader, Feeds { audio: true, ..Feeds::default() });
        assert!(!undecided(&shader, None, ""));
        assert_eq!(allowed(&shader, None, ""), Feeds { audio: true, ..Feeds::default() });
    }

    #[test]
    fn built_in_pages_come_allowed_what_they_ask() {
        let shipped = library::shipped("vinyl").unwrap();
        let as_shipped = |_: &Wallpaper| shipped.clone();
        let lib = [wallpaper("vinyl", Kind::Web, MUSIC), wallpaper("my-vinyl", Kind::Web, MUSIC)];
        let mut grants = HashMap::new();
        assert!(approve_bundled(&mut grants, &lib, as_shipped));
        assert_eq!(grants["vinyl"], Grant { files: shipped.clone(), allowed: MUSIC, internet: false });
        assert!(!grants.contains_key("my-vinyl"));
        // Files gitwall didn't write are asked about like any others.
        assert!(!approve_bundled(&mut grants, &lib, |_| "edited".into()));
        assert!(undecided(&lib[0], grants.get("vinyl"), "edited"));
        // The user's choice stays, also when a new version of gitwall brings new files.
        grants.get_mut("vinyl").unwrap().allowed = Feeds::default();
        assert!(!approve_bundled(&mut grants, &lib, as_shipped));
        grants.get_mut("vinyl").unwrap().files = "an earlier version".into();
        assert!(approve_bundled(&mut grants, &lib, as_shipped));
        assert_eq!(grants["vinyl"], Grant { files: shipped, allowed: Feeds::default(), internet: false });
    }

    #[test]
    fn any_change_to_the_files_shows_in_the_fingerprint() {
        let dir = std::env::temp_dir().join("gitwall-test-fingerprint");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("js")).unwrap();
        std::fs::write(dir.join("index.html"), "<p>hi</p>").unwrap();
        std::fs::write(dir.join("js/a.js"), "1").unwrap();
        let first = fingerprint(&dir);
        assert_eq!(first.len(), 64);
        assert_eq!(first, fingerprint_of(vec![("js/a.js".into(), b"1"), ("index.html".into(), b"<p>hi</p>")]));
        std::fs::write(dir.join("js/a.js"), "2").unwrap();
        let edited = fingerprint(&dir);
        assert_ne!(edited, first);
        std::fs::write(dir.join("js/b.js"), "").unwrap();
        let added = fingerprint(&dir);
        assert_ne!(added, edited);
        std::fs::rename(dir.join("js/b.js"), dir.join("js/c.js")).unwrap();
        assert_ne!(fingerprint(&dir), added);
        assert_ne!(fingerprint(&dir.join("index.html")), fingerprint(&dir.join("js/a.js")));
    }
}
