//! The wallpaper library: the `wallpapers` folder next to the exe.
use serde::Serialize;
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
    [&["zip", "html", "htm"][..], VIDEO, IMAGE].concat()
}

#[derive(Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Web,
    Video,
    Image,
    Url,
}

#[derive(Serialize, Clone)]
pub struct Wallpaper {
    /// File or folder name inside `wallpapers`.
    pub id: String,
    pub title: String,
    pub kind: Kind,
    /// The address the wallpaper window loads.
    pub url: String,
    pub thumb: Option<String>,
    /// Setting definitions from `LivelyProperties.json`.
    pub props: Option<Value>,
}

/// Folder that holds the exe, its settings and the `wallpapers` folder.
pub fn root() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

pub fn walls_dir() -> PathBuf {
    root().join("wallpapers")
}

/// `https://gw.example/...` URL for a path inside the wallpapers folder.
fn local(rel: &str) -> String {
    let mut s = String::from("https://gw.example/");
    for b in rel.replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

fn ext(p: &str) -> String {
    Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// How to show a file, given its path inside `wallpapers` (or a web address).
fn kind_url(rel: &str) -> Option<(Kind, String)> {
    if rel.starts_with("http://") || rel.starts_with("https://") {
        return Some((Kind::Url, rel.to_string()));
    }
    let player = |kind| Some((kind, format!("https://app.example/player.html?src={}", local(rel))));
    match ext(rel).as_str() {
        "html" | "htm" => Some((Kind::Web, local(rel))),
        "url" => {
            let text = fs::read_to_string(walls_dir().join(rel)).ok()?;
            let url = text.lines().find_map(|l| l.trim().strip_prefix("URL="))?;
            Some((Kind::Url, url.to_string()))
        }
        e if VIDEO.contains(&e) => player(Kind::Video),
        e if IMAGE.contains(&e) => player(Kind::Image),
        _ => None,
    }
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
    ("koi-pond/index.html", include_bytes!("../wallpapers/koi-pond/index.html"), true),
    ("koi-pond/LivelyInfo.json", include_bytes!("../wallpapers/koi-pond/LivelyInfo.json"), true),
    ("koi-pond/LivelyProperties.json", include_bytes!("../wallpapers/koi-pond/LivelyProperties.json"), true),
    ("koi-pond/preview.jpg", include_bytes!("../wallpapers/koi-pond/preview.jpg"), true),
    ("koi-pond/quotes.js", include_bytes!("../wallpapers/koi-pond/quotes.js"), false),
    ("inside-the-machine/index.html", include_bytes!("../wallpapers/inside-the-machine/index.html"), true),
    ("inside-the-machine/LivelyInfo.json", include_bytes!("../wallpapers/inside-the-machine/LivelyInfo.json"), true),
    (
        "inside-the-machine/LivelyProperties.json",
        include_bytes!("../wallpapers/inside-the-machine/LivelyProperties.json"),
        true,
    ),
    ("inside-the-machine/preview.jpg", include_bytes!("../wallpapers/inside-the-machine/preview.jpg"), true),
];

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

/// A wallpaper folder: `index.html`, or whatever `LivelyInfo.json` names.
fn from_folder(name: &str, path: &Path) -> Option<Wallpaper> {
    let info = read_json(&path.join("LivelyInfo.json")).unwrap_or(json!({}));
    let file = info["FileName"].as_str().unwrap_or("index.html");
    let rel = if file.contains("://") { file.to_string() } else { format!("{name}/{file}") };
    let (kind, url) = kind_url(&rel)?;
    if kind != Kind::Url && !walls_dir().join(&rel).is_file() {
        return None;
    }
    let thumb = [info["Thumbnail"].as_str(), info["Preview"].as_str()]
        .into_iter()
        .flatten()
        .chain(THUMBNAILS.iter().copied())
        .find(|t| path.join(t).is_file())
        .map(|t| local(&format!("{name}/{t}")));
    Some(Wallpaper {
        id: name.to_string(),
        title: info["Title"].as_str().map_or_else(|| title_of(name), String::from),
        kind,
        url,
        thumb,
        props: read_json(&path.join("LivelyProperties.json")),
    })
}

fn from_file(name: &str) -> Option<Wallpaper> {
    let (kind, url) = kind_url(name)?;
    let thumb = matches!(kind, Kind::Image | Kind::Video).then(|| local(name));
    Some(Wallpaper { id: name.to_string(), title: title_of(name), kind, url, thumb, props: None })
}

pub fn scan() -> Vec<Wallpaper> {
    let dir = walls_dir();
    let _ = fs::create_dir_all(&dir);
    let mut out: Vec<Wallpaper> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if e.path().is_dir() { from_folder(&name, &e.path()) } else { from_file(&name) }
        })
        .collect();
    out.sort_by_key(|w| w.title.to_lowercase());
    out
}

/// Copy a picked file into the library; zips are unpacked into their own folder.
pub fn import(src: &Path) -> std::io::Result<()> {
    let dir = walls_dir();
    let name = src.file_name().unwrap_or_default();
    if ext(&name.to_string_lossy()) == "zip" {
        let stem = src.file_stem().unwrap_or_default();
        let target = dir.join(stem);
        zip::ZipArchive::new(fs::File::open(src)?)?.extract(&target)?;
        // A zip with one top folder inside: lift its contents up.
        let items: Vec<_> = fs::read_dir(&target)?.flatten().collect();
        if items.len() == 1 && items[0].path().is_dir() {
            let inner = items[0].path();
            for e in fs::read_dir(&inner)?.flatten() {
                fs::rename(e.path(), target.join(e.file_name()))?;
            }
            fs::remove_dir(inner)?;
        }
        Ok(())
    } else {
        fs::copy(src, dir.join(name)).map(|_| ())
    }
}

/// Save a web link as a Windows `.url` shortcut in the library.
pub fn add_url(url: &str) {
    let host = url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("website");
    let safe: String = host.chars().map(|c| if c.is_alphanumeric() || c == '.' { c } else { '-' }).collect();
    let _ = fs::write(walls_dir().join(format!("{safe}.url")), format!("[InternetShortcut]\r\nURL={url}\r\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(rel: &str) -> Option<Kind> {
        kind_url(rel).map(|(kind, _)| kind)
    }

    #[test]
    fn local_urls_are_percent_encoded() {
        assert_eq!(local("koi-pond/index.html"), "https://gw.example/koi-pond/index.html");
        assert_eq!(local(r"my walls\café.mp4"), "https://gw.example/my%20walls/caf%C3%A9.mp4");
    }

    #[test]
    fn files_map_to_the_right_kind() {
        assert!(kind("a/index.HTML") == Some(Kind::Web));
        assert!(kind("https://example.com") == Some(Kind::Url));
        assert!(kind("photo.jpeg") == Some(Kind::Image));
        assert!(kind("notes.txt").is_none());
        let (kind, url) = kind_url("clip.webm").unwrap();
        assert!(kind == Kind::Video);
        assert_eq!(url, "https://app.example/player.html?src=https://gw.example/clip.webm");
    }

    #[test]
    fn titles_come_from_file_names() {
        assert_eq!(title_of("koi-pond"), "koi pond");
        assert_eq!(title_of("my_beach.mp4"), "my beach");
    }
}
