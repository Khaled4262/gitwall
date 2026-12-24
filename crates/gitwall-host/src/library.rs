//! The wallpaper library: the `wallpapers` folder next to the exe.
use crate::hash;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) const VIDEO: &[&str] = &["mp4", "webm", "mkv", "mov", "m4v"];
pub(crate) const IMAGE: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "bmp", "avif"];
const THUMBNAILS: &[&str] = &["preview.jpg", "preview.png", "preview.gif", "thumbnail.jpg"];

/// File types the "Add wallpaper" dialog accepts.
pub fn importable() -> Vec<&'static str> {
    [&["zip", "html", "htm", "wgsl", "url"][..], VIDEO, IMAGE].concat()
}

#[derive(Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Web,
    Video,
    Image,
    Url,
    /// A still picture that gitwall paints itself. Animated formats are `Image`, shown by a page.
    Picture,
    /// A WGSL shader that gitwall draws itself.
    Shader,
    /// A `scene.json` that gitwall draws itself.
    Scene,
}

#[derive(Serialize, Clone)]
pub struct Wallpaper {
    /// File or folder name inside `wallpapers`.
    pub id: String,
    pub title: String,
    pub kind: Kind,
    /// The address the wallpaper window loads, or for a shader, its file.
    pub url: String,
    pub thumb: Option<String>,
    /// Setting definitions from `LivelyProperties.json`.
    pub props: Option<Value>,
    #[serde(skip)]
    pub feeds: Feeds,
}

impl Wallpaper {
    /// The fingerprint of the wallpaper's files now (see `consent`), if it is a web page. It reads
    /// every file, so it is taken only when needed.
    pub fn fingerprint(&self) -> String {
        match self.kind {
            Kind::Web => hash::fingerprint(&walls_dir().join(&self.id)),
            // A website is decided on by its address, as its pages can change at any time.
            Kind::Url => hash::sha256(self.url.as_bytes()),
            _ => String::new(),
        }
    }
}

/// Live data a wallpaper asks for with `Arguments` in `LivelyInfo.json`, as in Lively. A shader
/// that calls `audio(...)` and a scene with a `music` layer get the audio levels without asking.
/// Websites, videos and pictures get none.
#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Feeds {
    /// `--system-information`: CPU, GPU, memory and network use.
    pub system: bool,
    /// `--system-nowplaying`: the playing song.
    pub music: bool,
    /// `--audio`: levels of the sound the PC is playing.
    pub audio: bool,
    /// `--volume`: the PC's volume, which the page can read and set.
    pub volume: bool,
}

impl Feeds {
    fn new(arguments: &str, kind: Kind, file: &Path) -> Feeds {
        if !matches!(kind, Kind::Web | Kind::Shader | Kind::Scene) {
            return Feeds::default();
        }
        let listens = || {
            let needs = match kind {
                Kind::Shader => "audio(",
                Kind::Scene => "\"music\"",
                _ => return false,
            };
            read_text(file, SOURCE_BYTES).is_ok_and(|text| text.contains(needs))
        };
        Feeds {
            system: arguments.contains("--system-information"),
            music: arguments.contains("--system-nowplaying"),
            audio: arguments.contains("--audio") || listens(),
            volume: arguments.contains("--volume"),
        }
    }
}

/// Folder that holds the exe, its settings and the `wallpapers` folder.
pub fn root() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

pub fn walls_dir() -> PathBuf {
    root().join("wallpapers")
}

/// A file in `dir` that names a wallpaper while it loads, so that one that crashed or hung gitwall
/// as it loaded is known at the next start, rather than crashing it again.
pub struct Loading(Option<(PathBuf, String)>);

impl Loading {
    pub fn new(dir: &Path, id: &str) -> Loading {
        let hash = hash::sha256(id.as_bytes());
        let Some(key) = hash.get(..16) else { return Loading(None) };
        let path = dir.join(key);
        let _ = fs::create_dir_all(dir);
        let loading = Loading(Some((path, id.to_string())));
        loading.mark();
        loading
    }

    /// Note the wallpaper again, after `release`.
    pub fn mark(&self) {
        if let Some((path, id)) = &self.0 {
            let _ = fs::write(path, id);
        }
    }

    /// Forget the wallpaper for now.
    pub fn release(&self) {
        if let Some((path, _)) = &self.0 {
            let _ = fs::remove_file(path);
        }
    }

    /// The wallpapers that were still loading when gitwall last stopped. Forgets them.
    pub fn unfinished(dir: &Path) -> Vec<String> {
        let files = fs::read_dir(dir).into_iter().flatten().flatten();
        let ids = files.filter_map(|f| fs::read_to_string(f.path()).ok()).collect();
        let _ = fs::remove_dir_all(dir);
        ids
    }
}

impl Drop for Loading {
    fn drop(&mut self) {
        self.release();
    }
}

/// Percent-encode every byte of `text` except ASCII letters, digits and `keep`.
fn escape(text: &str, keep: &[u8]) -> String {
    let mut s = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || keep.contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// `https://gw.example/...` URL for a path inside the wallpapers folder.
fn local(rel: &str) -> String {
    format!("https://gw.example/{}", escape(&rel.replace('\\', "/"), b"/-_.~"))
}

/// The address of a page in the library, on its wallpaper's own host (see `site`).
fn page(rel: &str) -> String {
    let rel = rel.replace('\\', "/");
    let (id, file) = rel.split_once('/').unwrap_or((&rel, &rel));
    format!("https://{}/{}", site(id), escape(file, b"/-_.~"))
}

/// The host a web wallpaper is served from. Each has its own, so no page can reach another
/// wallpaper's files, cache or storage. It starts with the wallpaper's name, for people reading
/// addresses.
pub fn site(id: &str) -> String {
    let words: Vec<String> =
        id.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_ascii_lowercase).collect();
    let name = words.join("-");
    let name = name.get(..40).unwrap_or(&name).trim_end_matches('-');
    let hash = hash::sha256(id.as_bytes());
    format!("{}-{}.example", if name.is_empty() { "w" } else { name }, hash.get(..16).unwrap_or_default())
}

/// `rel` inside `folder`, if it is a relative path of plain names: no drive, root, `..`, stream
/// or device such as `CON`. Wallpapers name their own files this way; anything else could reach
/// other files on the PC, or a network share that is sent the user's Windows sign-in.
pub fn inside(folder: &Path, rel: &str) -> Option<PathBuf> {
    let mut path = folder.to_path_buf();
    for name in rel.split(['/', '\\']) {
        let odd = |c: char| c.is_control() || r#"<>:"|?*"#.contains(c);
        if name.is_empty() || name.ends_with(['.', ' ']) || name.contains(odd) || device(name) {
            return None;
        }
        path.push(name);
    }
    Some(path)
}

/// Whether Windows takes the file name `name` for a device, as it does `nul` or `COM1.txt`.
fn device(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let port = matches!(base.get(..3), Some("COM" | "LPT"))
        && matches!(base.get(3..), Some("0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"));
    port || matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
}

/// A file name's extension in lower case, or "" if it has none.
pub fn ext(p: &str) -> String {
    Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// How to show a file, given its path inside `wallpapers`: None if gitwall can't show that kind
/// of file, and an error for a shortcut to anything but an https website.
fn kind_url(rel: &str) -> Result<Option<(Kind, String)>, String> {
    let file = || walls_dir().join(rel).to_string_lossy().into_owned();
    let player =
        |kind| Some((kind, format!("https://player.example/player.html?src={}", escape(&local(rel), b"-_.~"))));
    Ok(match ext(rel).as_str() {
        "html" | "htm" => Some((Kind::Web, page(rel))),
        "wgsl" => Some((Kind::Shader, file())),
        "json" if rel.ends_with("/scene.json") => Some((Kind::Scene, file())),
        "url" => {
            let text = read_text(&walls_dir().join(rel), SETTINGS_BYTES).map_err(|e| e.to_string())?;
            Some((Kind::Url, website(text.lines().find_map(|l| l.trim().strip_prefix("URL=")).unwrap_or_default())?))
        }
        e if VIDEO.contains(&e) => player(Kind::Video),
        "jpg" | "jpeg" | "png" | "bmp" => Some((Kind::Picture, file())),
        e if IMAGE.contains(&e) => player(Kind::Image),
        _ => None,
    })
}

/// `url` if it is an https website, or why gitwall won't open it.
fn website(url: &str) -> Result<String, String> {
    https_link(url)
        .map(String::from)
        .ok_or_else(|| format!("{url} isn't a secure website, whose address starts with https://"))
}

/// The most gitwall reads of a wallpaper's settings or shortcut, and of its shader or scene, so
/// that a crafted file can't stall every start.
const SETTINGS_BYTES: u64 = 1 << 20;
pub const SOURCE_BYTES: u64 = 2 << 20;

/// The text of a wallpaper's file, unless it is larger than `most` bytes.
pub fn read_text(path: &Path, most: u64) -> std::io::Result<String> {
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(fs::File::open(path)?, most + 1), &mut text)?;
    if text.len() as u64 > most {
        return Err(std::io::Error::other(format!("it is larger than {} MB", most >> 20)));
    }
    Ok(text)
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&read_text(path, SETTINGS_BYTES).ok()?).ok()
}

fn title_of(name: &str) -> String {
    let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    stem.replace(['-', '_'], " ")
}

/// Wallpapers that ship inside the exe: (path in `wallpapers`, contents, replace on start).
/// They are rewritten on every start so updates reach users; `quotes.js` is the user's to edit.
const BUNDLED: &[(&str, &[u8], bool)] = &[
    ("koi-pond/index.html", include_bytes!("../../../wallpapers/koi-pond/index.html"), true),
    ("koi-pond/koi.js", include_bytes!("../../../wallpapers/koi-pond/koi.js"), true),
    ("koi-pond/LivelyInfo.json", include_bytes!("../../../wallpapers/koi-pond/LivelyInfo.json"), true),
    ("koi-pond/LivelyProperties.json", include_bytes!("../../../wallpapers/koi-pond/LivelyProperties.json"), true),
    ("koi-pond/preview.jpg", include_bytes!("../../../wallpapers/koi-pond/preview.jpg"), true),
    ("koi-pond/quotes.js", include_bytes!("../../../wallpapers/koi-pond/quotes.js"), false),
    ("inside-the-machine/index.html", include_bytes!("../../../wallpapers/inside-the-machine/index.html"), true),
    ("inside-the-machine/machine.js", include_bytes!("../../../wallpapers/inside-the-machine/machine.js"), true),
    (
        "inside-the-machine/LivelyInfo.json",
        include_bytes!("../../../wallpapers/inside-the-machine/LivelyInfo.json"),
        true,
    ),
    (
        "inside-the-machine/LivelyProperties.json",
        include_bytes!("../../../wallpapers/inside-the-machine/LivelyProperties.json"),
        true,
    ),
    ("inside-the-machine/preview.jpg", include_bytes!("../../../wallpapers/inside-the-machine/preview.jpg"), true),
    ("vinyl/index.html", include_bytes!("../../../wallpapers/vinyl/index.html"), true),
    ("vinyl/vinyl.js", include_bytes!("../../../wallpapers/vinyl/vinyl.js"), true),
    ("vinyl/LivelyInfo.json", include_bytes!("../../../wallpapers/vinyl/LivelyInfo.json"), true),
    ("vinyl/LivelyProperties.json", include_bytes!("../../../wallpapers/vinyl/LivelyProperties.json"), true),
    ("vinyl/preview.jpg", include_bytes!("../../../wallpapers/vinyl/preview.jpg"), true),
];

/// The built-in wallpapers, by id.
pub fn bundled() -> Vec<String> {
    let mut ids: Vec<String> =
        BUNDLED.iter().filter_map(|(rel, ..)| Some(rel.split_once('/')?.0.to_string())).collect();
    ids.dedup();
    ids
}

/// The fingerprint of a built-in wallpaper's files as this version of gitwall writes them.
pub fn shipped(id: &str) -> Option<String> {
    let files: Vec<(String, &[u8])> = BUNDLED
        .iter()
        .filter_map(|(rel, bytes, _)| Some((rel.strip_prefix(id)?.strip_prefix('/')?.to_string(), *bytes)))
        .collect();
    (!files.is_empty()).then(|| hash::fingerprint_of(files))
}

pub fn install_bundled() {
    for (rel, bytes, replace) in BUNDLED {
        let path = walls_dir().join(rel);
        if *replace || !path.exists() {
            if let Some(dir) = path.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(path, bytes);
        }
    }
}

/// A wallpaper folder: `index.html`, `scene.json` or `shader.wgsl`, or whatever `LivelyInfo.json`
/// names. None if the folder holds no wallpaper, and an error if `LivelyInfo.json` names a file
/// outside the folder.
fn from_folder(name: &str, path: &Path) -> Result<Option<Wallpaper>, String> {
    let settings = path.join("LivelyInfo.json");
    if fs::metadata(&settings).is_ok_and(|m| m.len() > SETTINGS_BYTES) {
        return Err(format!("its LivelyInfo.json is larger than {} MB", SETTINGS_BYTES >> 20));
    }
    let info = read_json(&settings).unwrap_or(json!({}));
    let file = info["FileName"]
        .as_str()
        .or_else(|| ["scene.json", "shader.wgsl"].into_iter().find(|f| path.join(f).is_file()))
        .unwrap_or("index.html");
    let pictures: Vec<&str> = [info["Thumbnail"].as_str(), info["Preview"].as_str()].into_iter().flatten().collect();
    let local_file = (!file.contains("://")).then_some(file);
    if let Some(bad) = local_file.iter().chain(&pictures).find(|f| inside(path, f).is_none()) {
        return Err(format!("LivelyInfo.json names {bad}, which isn't a file in the wallpaper's folder"));
    }
    let rel = format!("{name}/{file}");
    let (kind, url) = match local_file {
        None => (Kind::Url, website(file)?),
        Some(_) => match kind_url(&rel)? {
            Some(found) if walls_dir().join(&rel).is_file() => found,
            _ => return Ok(None),
        },
    };
    let thumb = pictures
        .into_iter()
        .chain(THUMBNAILS.iter().copied())
        .find(|t| path.join(t).is_file())
        .map(|t| local(&format!("{name}/{t}")));
    Ok(Some(Wallpaper {
        id: name.to_string(),
        title: info["Title"].as_str().map_or_else(|| title_of(name), String::from),
        kind,
        url,
        thumb,
        props: read_json(&path.join("LivelyProperties.json")),
        feeds: Feeds::new(info["Arguments"].as_str().unwrap_or_default(), kind, &walls_dir().join(&rel)),
    }))
}

fn from_file(name: &str) -> Result<Option<Wallpaper>, String> {
    let Some((kind, url)) = kind_url(name)? else { return Ok(None) };
    let thumb = matches!(kind, Kind::Image | Kind::Picture | Kind::Video).then(|| local(name));
    Ok(Some(Wallpaper {
        id: name.to_string(),
        title: title_of(name),
        kind,
        url,
        thumb,
        props: None,
        feeds: Feeds::new("", kind, &walls_dir().join(name)),
    }))
}

/// The wallpapers in the library, and those it can't show, by id, with the reason.
pub fn scan() -> (Vec<Wallpaper>, Vec<(String, String)>) {
    let dir = walls_dir();
    let _ = fs::create_dir_all(&dir);
    let (mut walls, mut skipped) = (Vec::new(), Vec::new());
    for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        match if e.path().is_dir() { from_folder(&name, &e.path()) } else { from_file(&name) } {
            Ok(Some(w)) => walls.push(w),
            Ok(None) => {}
            Err(why) => skipped.push((name, why)),
        }
    }
    walls.sort_by_key(|w| w.title.to_lowercase());
    (walls, skipped)
}

/// Whether `id` names a wallpaper that ships with gitwall.
pub fn is_bundled(id: &str) -> bool {
    bundled().iter().any(|b| id.eq_ignore_ascii_case(b))
}

/// Copy a picked file into the library; zips are unpacked into their own folder. Returns the id
/// it gets there.
pub fn import(src: &Path) -> std::io::Result<(String, usize)> {
    let name = src.file_name().unwrap_or_default().to_string_lossy();
    let zip = ext(&name) == "zip";
    let id = if zip { src.file_stem().unwrap_or_default().to_string_lossy() } else { name.clone() };
    // A built-in wallpaper comes allowed what it asks for, so nothing may take its place; `inside`
    // refuses names Windows reads as another, such as `vinyl.`.
    if is_bundled(&id) {
        return Err(std::io::Error::other("a built-in wallpaper has that name"));
    }
    let target = inside(&walls_dir(), &id).ok_or_else(|| std::io::Error::other("a wallpaper can't have that name"))?;
    let mut left_out = 0;
    if zip {
        left_out = crate::unzip::unpack(src, &target)?;
    } else if ext(&name) == "url" {
        // Written anew: the rest of a shortcut can name an icon on another computer.
        let text = read_text(src, SETTINGS_BYTES)?;
        let url = text.lines().find_map(|l| l.trim().strip_prefix("URL=")).unwrap_or_default();
        let url = website(url).map_err(std::io::Error::other)?;
        fs::write(&target, format!("[InternetShortcut]\r\nURL={url}\r\n"))?;
    } else {
        fs::copy(src, &target)?;
    }
    Ok((id.into_owned(), left_out))
}

/// `url` if it is an https address with a host (and maybe a port), without a user name, spaces or
/// control characters. Anything else could reach the PC's own files or network shares, or hide
/// where it really goes.
fn https_link(url: &str) -> Option<&str> {
    let rest = url.get(..8).filter(|s| s.eq_ignore_ascii_case("https://")).and(url.get(8..))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok() => host,
        _ => authority,
    };
    let named =
        host.split('.').all(|label| !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || c == '-'));
    (named && public_name(host) && !url.chars().any(|c| c.is_whitespace() || c.is_control())).then_some(url)
}

/// Whether `host` is a name on the public internet: not an address (a top-level name never starts
/// with a digit, which also refuses `127.1`, `2130706433` and `0x7f000001`), not a name with no
/// dot, and not one that only means this PC or a local network.
fn public_name(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let last = host.rsplit('.').next().unwrap_or_default();
    host.contains('.')
        && !last.starts_with(|c: char| c.is_ascii_digit())
        && !["localhost", "local", "internal", "lan", "home", "corp", "intranet", "arpa", "example", "invalid", "test"]
            .contains(&last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(rel: &str) -> Option<Kind> {
        kind_url(rel).unwrap().map(|(kind, _)| kind)
    }

    #[test]
    fn local_urls_are_percent_encoded() {
        assert_eq!(local("koi-pond/index.html"), "https://gw.example/koi-pond/index.html");
        assert_eq!(local(r"my walls\café.mp4"), "https://gw.example/my%20walls/caf%C3%A9.mp4");
    }

    #[test]
    fn each_web_wallpaper_has_a_host_of_its_own() {
        let pond = site("koi-pond");
        assert!(pond.starts_with("koi-pond-") && pond.ends_with(".example"), "{pond}");
        assert_eq!(site("koi-pond"), pond);
        for other in ["Koi Pond", "koi_pond", "koi-pond2", "日本", "a.b"] {
            let host = site(other);
            assert_ne!(host, pond);
            let label = host.strip_suffix(".example").unwrap();
            assert!(
                label.len() <= 63 && label.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            );
            assert!(!label.starts_with('-'), "{host}");
        }
        assert_eq!(kind_url("koi-pond/index.html").unwrap().unwrap().1, format!("https://{pond}/index.html"));
        let (_, url) = kind_url(r"my walls\sub dir\page.htm").unwrap().unwrap();
        assert_eq!(url, format!("https://{}/sub%20dir/page.htm", site("my walls")));
        assert_eq!(kind_url("page.html").unwrap().unwrap().1, format!("https://{}/page.html", site("page.html")));
    }

    #[test]
    fn files_map_to_the_right_kind() {
        assert!(kind("a/index.HTML") == Some(Kind::Web));
        assert!(kind("photo.jpeg") == Some(Kind::Picture));
        assert!(kind("moving.gif") == Some(Kind::Image));
        assert!(kind("notes.txt").is_none());
        let (kind, url) = kind_url("clip.webm").unwrap().unwrap();
        assert!(kind == Kind::Video);
        assert_eq!(url, "https://player.example/player.html?src=https%3A%2F%2Fgw.example%2Fclip.webm");
        // The player decodes `src` once, so names with # or % must arrive still encoded.
        let (_, url) = kind_url("Beach #2 100%.webp").unwrap().unwrap();
        assert!(url.ends_with("src=https%3A%2F%2Fgw.example%2FBeach%2520%25232%2520100%2525.webp"));
    }

    #[test]
    fn wallpapers_that_never_finished_loading_are_known_once() {
        let dir = std::env::temp_dir().join("gitwall-test-loading");
        let _ = fs::remove_dir_all(&dir);
        let crashed = Loading::new(&dir, "crashed");
        drop(Loading::new(&dir, "loaded"));
        std::mem::forget(crashed);
        assert_eq!(Loading::unfinished(&dir), ["crashed"]);
        assert!(Loading::unfinished(&dir).is_empty());
    }

    #[test]
    fn only_https_links_with_a_host_are_websites() {
        for good in ["https://example.com", "HTTPS://Example.com:8443/a?b#c", "https://bücher.de/", "https://a-b.co?x"]
        {
            assert_eq!(https_link(good), Some(good));
        }
        for bad in [
            "http://example.com",
            "file://server/share/page.html",
            "ftp://example.com",
            "javascript:alert(1)",
            "https://",
            "https:///path",
            "https://user@example.com",
            "https://example.com@evil.example",
            r"https://evil.example\@example.com",
            "https://exa mple.com",
            "https://example.com/a b",
            "https://example.com:",
            "https://example.com:port",
            "https://example.com:99999",
            "https://example..com",
            "https://[::1]/",
            "https://127.0.0.1:8443/",
            "https://192.168.1.1/",
            "https://2130706433/",
            "https://0x7f000001/",
            "https://127.1/",
            "https://localhost/",
            "https://printer.local/",
            "https://router/",
            "https://app.internal/",
            r"\\server\share",
            "https://example.com/\n",
        ] {
            assert_eq!(https_link(bad), None, "{bad}");
        }
    }

    #[test]
    fn wallpapers_open_only_https_websites() {
        let dir = std::env::temp_dir().join("gitwall-test-websites");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("LivelyInfo.json"), r#"{"FileName": "https://example.com/wall"}"#).unwrap();
        let w = from_folder("wall", &dir).unwrap().unwrap();
        assert!(w.kind == Kind::Url && w.url == "https://example.com/wall");
        for url in ["http://example.com/wall", "file://server/share/index.html", "https://user@example.com"] {
            fs::write(dir.join("LivelyInfo.json"), format!(r#"{{"FileName": "{url}"}}"#)).unwrap();
            assert!(from_folder("wall", &dir).is_err(), "{url}");
        }
    }

    #[test]
    fn wallpapers_name_only_their_own_files() {
        let folder = Path::new(r"C:\gitwall\wallpapers\wall");
        for (good, path) in [
            ("index.html", r"C:\gitwall\wallpapers\wall\index.html"),
            ("images/sky.png", r"C:\gitwall\wallpapers\wall\images\sky.png"),
            (r"images\sky.png", r"C:\gitwall\wallpapers\wall\images\sky.png"),
            ("..hidden/a b.jpg", r"C:\gitwall\wallpapers\wall\..hidden\a b.jpg"),
            ("com10.png", r"C:\gitwall\wallpapers\wall\com10.png"),
            ("console.js", r"C:\gitwall\wallpapers\wall\console.js"),
        ] {
            assert_eq!(inside(folder, good), Some(PathBuf::from(path)), "{good}");
        }
        for bad in [
            "",
            "../other/index.html",
            r"..\other\index.html",
            "images/../../index.html",
            "./index.html",
            "images//sky.png",
            "images/",
            r"C:\Windows\win.ini",
            "C:/Windows/win.ini",
            "C:win.ini",
            r"\Windows\win.ini",
            "/Windows/win.ini",
            r"\\server\share\sky.png",
            "//server/share/sky.png",
            r"\\?\C:\Windows\win.ini",
            r"\\.\pipe\gitwall",
            "//?/C:/Windows/win.ini",
            "index.html:secret",
            "file:///C:/Windows/win.ini",
            "index.html.",
            "index.html ",
            "sky?.png",
            "sky*.png",
            "a<b.png",
            "a|b.png",
            "a\"b.png",
            "tab\tname.png",
            "con",
            "NUL.png",
            "aux .txt",
            "images/com1.png",
            "LPT9",
            "COM¹.jpg",
            "conin$",
        ] {
            assert_eq!(inside(folder, bad), None, "{bad}");
        }
    }

    #[test]
    fn a_wallpaper_naming_files_outside_its_folder_is_left_out() {
        let dir = std::env::temp_dir().join("gitwall-test-outside");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for info in [
            r#"{"FileName": "../other/index.html"}"#,
            r#"{"FileName": "index.html", "Thumbnail": "\\\\server\\share\\sky.jpg"}"#,
            r#"{"Preview": "C:/Users/Public/sky.gif"}"#,
        ] {
            fs::write(dir.join("LivelyInfo.json"), info).unwrap();
            assert!(from_folder("wall", &dir).is_err(), "{info}");
        }
    }

    #[test]
    fn websites_get_no_live_data() {
        let asks = "--system-information --system-nowplaying --audio --volume";
        assert_eq!(Feeds::new(asks, Kind::Url, Path::new("")), Feeds::default());
        assert_eq!(
            Feeds::new(asks, Kind::Web, Path::new("")),
            Feeds { system: true, music: true, audio: true, volume: true }
        );
    }

    #[test]
    fn nothing_replaces_a_built_in_wallpaper() {
        for name in ["Vinyl.zip", "vinyl..zip", "vinyl .zip", "CON.zip"] {
            assert!(import(Path::new(name)).is_err(), "{name}");
        }
    }

    #[test]
    fn titles_come_from_file_names() {
        assert_eq!(title_of("koi-pond"), "koi pond");
        assert_eq!(title_of("my_beach.mp4"), "my beach");
    }
}
