//! The wallpaper library: the `wallpapers` folder next to the exe.
use crate::consent;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

const VIDEO: &[&str] = &["mp4", "webm", "mkv", "mov", "m4v"];
const IMAGE: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "bmp", "avif"];
const THUMBNAILS: &[&str] = &["preview.jpg", "preview.png", "preview.gif", "thumbnail.jpg"];

/// File types the "Add files" dialog accepts.
pub fn importable() -> Vec<&'static str> {
    [&["zip", "html", "htm", "wgsl"][..], VIDEO, IMAGE].concat()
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
            Kind::Web => consent::fingerprint(&walls_dir().join(&self.id)),
            // A website is decided on by its address, as its pages can change at any time.
            Kind::Url => consent::sha256(self.url.as_bytes()),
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
            fs::read_to_string(file).is_ok_and(|text| text.contains(needs))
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
pub struct Loading(Option<PathBuf>);

impl Loading {
    pub fn new(dir: &Path, id: &str) -> Loading {
        let hash = consent::sha256(id.as_bytes());
        let Some(key) = hash.get(..16) else { return Loading(None) };
        let path = dir.join(key);
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(&path, id);
        Loading(Some(path))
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
        if let Some(path) = &self.0 {
            let _ = fs::remove_file(path);
        }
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
    let hash = consent::sha256(id.as_bytes());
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
    let player =
        |kind| Some((kind, format!("https://player.example/player.html?src={}", escape(&local(rel), b"-_.~"))));
    Ok(match ext(rel).as_str() {
        "html" | "htm" => Some((Kind::Web, page(rel))),
        "wgsl" => Some((Kind::Shader, walls_dir().join(rel).to_string_lossy().into_owned())),
        "json" if rel.ends_with("/scene.json") => {
            Some((Kind::Scene, walls_dir().join(rel).to_string_lossy().into_owned()))
        }
        "url" => {
            let text = fs::read_to_string(walls_dir().join(rel)).map_err(|e| e.to_string())?;
            Some((Kind::Url, website(text.lines().find_map(|l| l.trim().strip_prefix("URL=")).unwrap_or_default())?))
        }
        e if VIDEO.contains(&e) => player(Kind::Video),
        "jpg" | "jpeg" | "png" | "bmp" => Some((Kind::Picture, walls_dir().join(rel).to_string_lossy().into_owned())),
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

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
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
    (!files.is_empty()).then(|| consent::fingerprint_of(files))
}

/// Built-in wallpapers that later versions left out. `install_bundled` removes their folders, but
/// only while their `LivelyInfo.json` still says gitwall wrote them.
const RETIRED: &[&str] = &["aurora", "fireflies", "spectrum", "tide"];

pub fn install_bundled() {
    for name in RETIRED {
        let folder = walls_dir().join(name);
        if read_json(&folder.join("LivelyInfo.json")).is_some_and(|i| i["Author"] == "gitwall") {
            let _ = fs::remove_dir_all(folder);
        }
    }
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
    let info = read_json(&path.join("LivelyInfo.json")).unwrap_or(json!({}));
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

/// Copy a picked file into the library; zips are unpacked into their own folder. Returns the id
/// it gets there.
pub fn import(src: &Path) -> std::io::Result<String> {
    let name = src.file_name().unwrap_or_default().to_string_lossy();
    let zip = ext(&name) == "zip";
    let id = if zip { src.file_stem().unwrap_or_default().to_string_lossy() } else { name.clone() };
    // A built-in wallpaper comes allowed what it asks for, so nothing may take its place; `inside`
    // refuses names Windows reads as another, such as `vinyl.`.
    if bundled().iter().any(|b| id.eq_ignore_ascii_case(b)) {
        return Err(std::io::Error::other("a built-in wallpaper has that name"));
    }
    let target = inside(&walls_dir(), &id).ok_or_else(|| std::io::Error::other("a wallpaper can't have that name"))?;
    if zip {
        unpack(src, &target)?;
    } else {
        fs::copy(src, &target)?;
    }
    Ok(id.into_owned())
}

/// The most an added zip may unpack to, so that a crafted one can't fill the disk.
const ZIP_BYTES: u64 = 2 << 30;
const ZIP_FILES: usize = 10_000;
/// How many times its size in the zip a file past 1 MB may grow when unpacked: real files stay well
/// below, and a zip bomb far above.
const ZIP_GROWTH: u64 = 100;

/// Refuse a zip that would unpack to too much. Unpacking stops each file at the size the zip
/// gives for it, so those sizes can be trusted.
fn small_enough(archive: &mut zip::ZipArchive<fs::File>) -> std::io::Result<()> {
    if archive.len() > ZIP_FILES {
        return Err(std::io::Error::other(format!("it holds more than {ZIP_FILES} files")));
    }
    let mut total = 0u64;
    for i in 0..archive.len() {
        let file = archive.by_index_raw(i)?;
        if file.size() > file.compressed_size().saturating_mul(ZIP_GROWTH).max(1 << 20) {
            let why = format!(
                "{} grows more than {ZIP_GROWTH} times when unpacked, as only a damaged or crafted zip does",
                file.name()?
            );
            return Err(std::io::Error::other(why));
        }
        total = total.saturating_add(file.size());
    }
    if total > ZIP_BYTES {
        return Err(std::io::Error::other(format!("it would unpack to more than {} GB", ZIP_BYTES >> 30)));
    }
    Ok(())
}

/// Stage a zip next to its destination and unwrap a single top-level folder.
fn unpack(zip: &Path, target: &Path) -> std::io::Result<()> {
    // Only clean up a folder created by this import. A sibling with a similar name
    // may itself be a wallpaper.
    let mut temp = target.as_os_str().to_owned();
    temp.push(format!(".unpacking-{}", std::process::id()));
    let temp = PathBuf::from(temp);
    fs::create_dir(&temp)?;
    let result = (|| -> std::io::Result<()> {
        let mut archive = zip::ZipArchive::new(fs::File::open(zip)?)?;
        small_enough(&mut archive)?;
        // A link could lead a wallpaper's host out of its folder, so links aren't unpacked.
        let links = zip::read::SymlinkExtractAction::NoExtract;
        let incoming = temp.join("new");
        archive.extract_with_options(&incoming, zip::read::ExtractOptions::default().symlink_action(links))?;
        let items: Vec<_> = fs::read_dir(&incoming)?.collect::<std::io::Result<_>>()?;
        let root = match items.as_slice() {
            [only] if only.path().is_dir() => only.path(),
            _ => incoming,
        };
        if !target.try_exists()? {
            return fs::rename(root, target);
        }
        if !target.is_dir() {
            return Err(std::io::Error::other("a file has that name"));
        }
        let backup = temp.join("previous");
        fs::rename(target, &backup)?;
        if let Err(error) = fs::rename(root, target) {
            if fs::rename(&backup, target).is_err() {
                return Err(std::io::Error::other(format!("previous wallpaper saved at {}", backup.display())));
            }
            return Err(error);
        }
        fs::remove_dir_all(backup)
    })();
    if !temp.join("previous").try_exists().unwrap_or(true) {
        let _ = fs::remove_dir_all(&temp);
    }
    result
}

/// `url` if it is an https address with a host (and maybe a port), without a user name, spaces or
/// control characters. Anything else could reach the PC's own files or network shares, or hide
/// where it really goes.
fn https_link(url: &str) -> Option<&str> {
    let rest = url.get(..8).filter(|s| s.eq_ignore_ascii_case("https://")).and(url.get(8..))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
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

    /// A fresh folder for one test, and a zip in it holding `files` (name, contents).
    fn zip_with(test: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("gitwall-test-{test}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("wall.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        (dir, path)
    }

    #[test]
    fn zips_unpack_from_their_top_folder() {
        let (dir, zip) = zip_with("top-folder", &[("wall/index.html", "a"), ("wall/wall/inner.js", "b")]);
        let target = dir.join("wall");
        unpack(&zip, &target).unwrap();
        assert_eq!(fs::read_to_string(target.join("index.html")).unwrap(), "a");
        assert!(target.join("wall/inner.js").is_file());
        assert!(!dir.join(format!("wall.unpacking-{}", std::process::id())).exists());
    }

    #[test]
    fn importing_preserves_neighboring_folders() {
        let (dir, zip) = zip_with("neighbors", &[("index.html", "new")]);
        let neighbor = dir.join("wall.unpacking");
        fs::create_dir(&neighbor).unwrap();
        fs::write(neighbor.join("keep"), "mine").unwrap();
        unpack(&zip, &dir.join("wall")).unwrap();
        assert_eq!(fs::read_to_string(neighbor.join("keep")).unwrap(), "mine");
    }

    #[test]
    fn importing_again_replaces_the_old_copy() {
        let (dir, zip) = zip_with("replace", &[("index.html", "old"), ("old.js", "")]);
        let target = dir.join("wall");
        unpack(&zip, &target).unwrap();
        let (_, zip) = zip_with("replace-new", &[("wall/index.html", "new")]);
        unpack(&zip, &target).unwrap();
        assert_eq!(fs::read_to_string(target.join("index.html")).unwrap(), "new");
        assert!(!target.join("old.js").exists());
    }

    #[test]
    fn zips_cannot_write_outside_their_folder() {
        let (dir, zip) = zip_with("escape", &[("../escaped.txt", "x"), ("index.html", "a")]);
        assert!(unpack(&zip, &dir.join("wall")).is_err());
        assert!(!dir.join("escaped.txt").exists() && !dir.join("wall").exists());
    }

    #[test]
    fn zips_unpack_to_no_more_than_a_wallpaper_needs() {
        use std::io::Write;
        fn write(path: PathBuf, fill: impl FnOnce(&mut zip::ZipWriter<fs::File>)) -> PathBuf {
            let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
            fill(&mut zip);
            zip.finish().unwrap();
            path
        }
        let (dir, _) = zip_with("bomb", &[]);
        let options = zip::write::SimpleFileOptions::default();
        let bomb = write(dir.join("bomb.zip"), |z| {
            z.start_file("zeros.bin", options).unwrap();
            z.write_all(&vec![0; 4 << 20]).unwrap();
        });
        assert!(unpack(&bomb, &dir.join("bomb")).unwrap_err().to_string().contains("zeros.bin"));
        let crowd = write(dir.join("crowd.zip"), |z| {
            (0..=ZIP_FILES).for_each(|i| z.start_file(format!("{i}.txt"), options).unwrap())
        });
        assert!(unpack(&crowd, &dir.join("crowd")).unwrap_err().to_string().contains("files"));
        let linked = write(dir.join("linked.zip"), |z| {
            z.start_file("index.html", options).unwrap();
            z.add_symlink("home", "C:\\Users", options).unwrap();
        });
        unpack(&linked, &dir.join("linked")).unwrap();
        assert!(dir.join("linked/index.html").is_file() && fs::symlink_metadata(dir.join("linked/home")).is_err());
        assert!(!dir.join("bomb").exists() && !dir.join("crowd").exists());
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
    fn a_broken_zip_keeps_the_old_copy() {
        let (dir, _) = zip_with("broken", &[]);
        let target = dir.join("wall");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("index.html"), "old").unwrap();
        fs::write(dir.join("bad.zip"), "not a zip").unwrap();
        assert!(unpack(&dir.join("bad.zip"), &target).is_err());
        assert_eq!(fs::read_to_string(target.join("index.html")).unwrap(), "old");
        assert!(!dir.join(format!("wall.unpacking-{}", std::process::id())).exists());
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
