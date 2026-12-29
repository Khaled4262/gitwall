//! Where gitwall keeps what it makes itself: its own pages and the WebView2 profiles in
//! `%LOCALAPPDATA%\gitwall`, its shortcuts and its start with Windows.
use std::io::{self, Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Names a folder to use in place of this Windows account's own places, for `scripts/check.ps1`: a
/// test can then never touch an installed gitwall, not even when it is stopped halfway.
const TEST_ROOT: &str = "GITWALL_TEST_ROOT";

/// The folders gitwall starts afresh in its data folder: its own pages, and the browser profiles
/// of pages that may, and may not, use the internet.
pub const WEB: &str = "web";
pub const ONLINE: &str = "WebView2";
pub const OFFLINE: &str = "WebView2-offline";
/// Where wallpapers are noted while they load (see `library::Loading`), and when their permissions
/// were turned off (see `consent::Revoked`).
pub const LOADING: &str = "loading";
pub const REVOKED: &str = "revoked";

/// gitwall's own pages: the panel and the media player each get a folder, as each is served on its
/// own host.
const PAGES: [(&str, &str); 6] = [
    ("panel/panel.html", include_str!("../web/panel.html")),
    ("panel/panel.css", include_str!("../web/panel.css")),
    ("panel/panel.js", include_str!("../web/panel.js")),
    ("player/player.html", include_str!("../web/player.html")),
    ("player/player.css", include_str!("../web/player.css")),
    ("player/player.js", include_str!("../web/player.js")),
];

/// The places on this PC that gitwall writes to, besides its own folder.
pub struct Places {
    pub data: PathBuf,
    /// The folders for its shortcuts, if they aren't this account's own.
    pub shortcuts: Option<(PathBuf, PathBuf)>,
    /// The key under HKEY_CURRENT_USER that starts it with Windows.
    pub run_key: &'static str,
}

impl Places {
    pub fn here() -> Places {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        Places::of(std::env::var_os(TEST_ROOT).map(PathBuf::from).as_deref(), &local)
    }

    fn of(test: Option<&Path>, local: &Path) -> Places {
        match test {
            Some(root) => Places {
                data: root.join("data"),
                shortcuts: Some((root.join("Start menu"), root.join("Desktop"))),
                run_key: r"Software\gitwall-check\Run",
            },
            None => Places {
                data: local.join("gitwall"),
                shortcuts: None,
                run_key: r"Software\Microsoft\Windows\CurrentVersion\Run",
            },
        }
    }
}

/// Writing files, so that tests can make it fail.
pub trait Disk {
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        std::fs::create_dir_all(path)
    }
    fn write(&self, path: &Path, text: &str) -> io::Result<()> {
        std::fs::write(path, text)
    }
}

pub struct RealDisk;
impl Disk for RealDisk {}

/// Write `text` to `path`, and read it back: a full disk or a virus scanner can leave less.
pub fn write_checked(disk: &impl Disk, path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        disk.create_dir_all(folder)?;
    }
    disk.write(path, text)?;
    if std::fs::read(path)? == text.as_bytes() { Ok(()) } else { Err(Error::other("it wasn't written whole")) }
}

/// The folders in `data` called `name`, or `name.1` and so on (see `Fresh`).
pub fn copies(data: &Path, name: &str) -> io::Result<Vec<PathBuf>> {
    let numbered = |file: &str| file.strip_prefix(name)?.strip_prefix('.')?.parse::<u8>().ok();
    let ours = |file: &str| file == name || numbered(file).is_some();
    let entries = match std::fs::read_dir(data) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_name().to_str().is_some_and(ours) {
            found.push(entry.path());
        }
    }
    Ok(found)
}

/// Delete a folder; one that isn't there is fine.
pub fn remove(folder: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// gitwall's own pages and browser profiles for this run. They start empty, so that an updated
/// wallpaper is never served from an old cache, and no website data or crash report outlives the run
/// by more than it must. What another program still holds is left alone, never used again, and deleted
/// at a later start.
pub struct Fresh {
    /// gitwall's own pages, or why they can't be used.
    pub web: Result<PathBuf, String>,
    pub online: Result<PathBuf, String>,
    pub offline: Result<PathBuf, String>,
    /// What couldn't be deleted or written.
    pub problems: Vec<String>,
}

impl Fresh {
    /// Browser processes of the copy that just quit hold their files for a moment, so deleting
    /// takes up to `patience`.
    pub fn new(data: &Path, disk: &impl Disk, patience: Duration) -> Fresh {
        let (until, mut left) = (Instant::now() + patience, Vec::new());
        let mut fresh = |name| fresh(data, name, until, &mut left);
        let (web, online, offline) = (fresh(WEB), fresh(ONLINE), fresh(OFFLINE));
        let web = web.and_then(|web| {
            let written = PAGES.iter().try_for_each(|(file, text)| {
                write_checked(disk, &web.join(file), text).map_err(|e| format!("{file}: {e}"))
            });
            written.map(|()| web).map_err(|e| {
                format!(
                    "gitwall couldn't write its own pages ({e}). Check that the disk isn't full, then start it again."
                )
            })
        });
        let mut problems = Vec::new();
        if !left.is_empty() {
            problems.push(format!(
                "gitwall couldn't delete everything from last time, which can include website data and crash reports. \
                 It doesn't use it, and tries again at the next start. ({})",
                left.join("; ")
            ));
        }
        problems.extend(web.as_ref().err().cloned());
        Fresh { web, online, offline, problems }
    }
}

/// Delete the folders called `name`, and give the path of one that isn't there.
fn fresh(data: &Path, name: &str, until: Instant, left: &mut Vec<String>) -> Result<PathBuf, String> {
    match copies(data, name) {
        Ok(old) => {
            for folder in old {
                while let Err(e) = remove(&folder) {
                    if Instant::now() >= until {
                        left.push(format!("{}: {e}", folder.file_name().unwrap_or_default().display()));
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
        Err(e) => left.push(format!("{name}: {e}")),
    }
    let names = std::iter::once(name.to_string()).chain((1..=u8::MAX).map(|n| format!("{name}.{n}")));
    names.map(|n| data.join(n)).find(|path| matches!(path.try_exists(), Ok(false))).ok_or_else(|| {
        format!(
            "gitwall can't make its {name} folder in {}. Restart Windows, then start gitwall again.",
            data.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::windows::fs::OpenOptionsExt;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fresh_now(data: &Path) -> Fresh {
        Fresh::new(data, &RealDisk, Duration::ZERO)
    }

    #[test]
    fn a_held_profile_is_reported_never_reused_and_deleted_later() {
        let data = folder("gitwall-test-held");
        let first = fresh_now(&data);
        assert!(first.problems.is_empty(), "missing folders are clean");
        assert_eq!(first.online, Ok(data.join("WebView2")));
        let dump = data.join(r"WebView2\EBWebView\Crashpad\reports\old.dmp");
        fs::create_dir_all(dump.parent().unwrap()).unwrap();
        fs::write(&dump, "memory").unwrap();
        fs::write(data.join(r"web\panel\panel.js"), "old").unwrap();
        // Held as a browser process holds it: no one else may delete it.
        let held = [&dump, &data.join(r"web\panel\panel.js")]
            .map(|f| fs::File::options().read(true).share_mode(1).open(f).unwrap());
        for _ in 0..2 {
            let next = fresh_now(&data);
            assert_eq!(next.online, Ok(data.join("WebView2.1")));
            assert_eq!(next.offline, Ok(data.join("WebView2-offline")), "the other profile is clean");
            let web = next.web.unwrap();
            assert_eq!(web, data.join("web.1"));
            assert_eq!(fs::read_to_string(web.join("panel/panel.js")).unwrap(), include_str!("../web/panel.js"));
            assert!(next.problems.len() == 1 && next.problems[0].contains("WebView2: "), "{:?}", next.problems);
        }
        drop(held);
        let last = fresh_now(&data);
        assert!(last.problems.is_empty() && !dump.exists());
        assert_eq!((last.online, last.web), (Ok(data.join("WebView2")), Ok(data.join("web"))));
        assert!(!data.join("web.1").exists());
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn half_written_pages_are_not_used() {
        struct Fails(&'static str, bool);
        impl Disk for Fails {
            fn write(&self, path: &Path, text: &str) -> io::Result<()> {
                if !path.ends_with(self.0) {
                    return fs::write(path, text);
                }
                fs::write(path, &text[..10])?;
                if self.1 { Err(Error::other("interrupted")) } else { Ok(()) }
            }
        }
        let data = folder("gitwall-test-pages");
        for reported in [true, false] {
            for (file, _) in PAGES {
                let fresh = Fresh::new(&data, &Fails(file, reported), Duration::ZERO);
                assert!(fresh.web.unwrap_err().contains(file));
                assert_eq!(fresh.problems.len(), 1);
            }
        }
        assert!(fresh_now(&data).web.is_ok(), "the next start writes them all again");
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn only_gitwalls_own_folders_are_its_copies() {
        let data = folder("gitwall-test-copies");
        for name in ["WebView2", "WebView2.1", "WebView2.x", "WebView21", "WebView2-offline", "WebView2-offline.2"] {
            fs::create_dir(data.join(name)).unwrap();
        }
        let names = |name| {
            let mut found = copies(&data, name).unwrap();
            found.sort();
            found.iter().map(|p| p.file_name().unwrap().to_str().unwrap().to_string()).collect::<Vec<_>>()
        };
        assert_eq!(names(ONLINE), ["WebView2", "WebView2.1"]);
        assert_eq!(names(OFFLINE), ["WebView2-offline", "WebView2-offline.2"]);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_test_shares_no_place_with_an_installed_gitwall() {
        let (root, local) = (Path::new(r"C:\Temp\gitwall-check\root"), Path::new(r"D:\Profiles\Kim\AppData\Local"));
        let (test, installed) = (Places::of(Some(root), local), Places::of(None, local));
        let (start, desktop) = test.shortcuts.unwrap();
        assert!([&test.data, &start, &desktop].iter().all(|p| p.starts_with(root)));
        assert_eq!(installed.data, local.join("gitwall"));
        assert!(installed.shortcuts.is_none());
        assert_ne!(test.run_key, installed.run_key);
    }
}
