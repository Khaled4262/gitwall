//! Unpacking an added zip into the library, safely: a crafted zip can't fill the disk, write outside
//! its folder or leave a half-replaced wallpaper.
use crate::library::{IMAGE, VIDEO, ext};
use std::fs;
use std::path::{Path, PathBuf};

/// The files a wallpaper is made of, besides videos and animations. Anything else in a zip, such
/// as a program or a shortcut, is left out.
const PARTS: &[&str] = &[
    "html", "htm", "js", "mjs", "css", "json", "wgsl", "glsl", "frag", "vert", "wasm", "data", "unityweb", "br", "gz",
    "bin", "map", "txt", "md", "xml", "csv", "svg", "jpg", "jpeg", "png", "bmp", "ico", "cur", "mp3", "ogg", "wav",
    "flac", "m4a", "vtt", "woff", "woff2", "ttf", "otf", "glb", "gltf", "obj", "mtl", "atlas", "skel", "hdr", "exr",
    "ktx2", "basis", "dds",
];
/// Parts that Windows would run when double-clicked: they are marked as downloaded, so it warns.
const SCRIPTS: &[&str] = &["js", "html", "htm", "svg"];

/// Delete everything under `folder` that isn't part of a wallpaper, and return how many files that
/// was. A folder named like `name.{class id}` is one Windows opens as something else, so it goes too.
fn keep_parts(folder: &Path) -> std::io::Result<usize> {
    let mut left_out = 0;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if entry.file_type()?.is_dir() {
            if name.contains(".{") {
                fs::remove_dir_all(&path)?;
                left_out += 1;
            } else {
                left_out += keep_parts(&path)?;
            }
            continue;
        }
        let kind = ext(&name);
        let kind = kind.as_str();
        if !(PARTS.contains(&kind) || VIDEO.contains(&kind) || IMAGE.contains(&kind)) {
            fs::remove_file(&path)?;
            left_out += 1;
        } else if SCRIPTS.contains(&kind) {
            // Only NTFS holds the mark; on other drives there is nowhere to put it.
            let mut mark = path.into_os_string();
            mark.push(":Zone.Identifier");
            let _ = fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n");
        }
    }
    Ok(left_out)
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

/// Stage a zip next to its destination and unwrap a single top-level folder. Returns how many of
/// its files were left out as no part of a wallpaper.
pub fn unpack(zip: &Path, target: &Path) -> std::io::Result<usize> {
    // Only clean up a folder created by this import. A sibling with a similar name
    // may itself be a wallpaper.
    let mut temp = target.as_os_str().to_owned();
    temp.push(format!(".unpacking-{}", std::process::id()));
    let temp = PathBuf::from(temp);
    fs::create_dir(&temp)?;
    let result = (|| -> std::io::Result<usize> {
        let mut archive = zip::ZipArchive::new(fs::File::open(zip)?)?;
        small_enough(&mut archive)?;
        // A link could lead a wallpaper's host out of its folder, so links aren't unpacked.
        let links = zip::read::SymlinkExtractAction::NoExtract;
        let incoming = temp.join("new");
        archive.extract_with_options(&incoming, zip::read::ExtractOptions::default().symlink_action(links))?;
        let left_out = keep_parts(&incoming)?;
        let items: Vec<_> = fs::read_dir(&incoming)?.collect::<std::io::Result<_>>()?;
        let root = match items.as_slice() {
            [only] if only.path().is_dir() => only.path(),
            _ => incoming,
        };
        if !target.try_exists()? {
            fs::rename(root, target)?;
            return Ok(left_out);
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
        fs::remove_dir_all(backup)?;
        Ok(left_out)
    })();
    if !temp.join("previous").try_exists().unwrap_or(true) {
        let _ = fs::remove_dir_all(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn only_the_parts_of_a_wallpaper_are_unpacked() {
        let files = [
            ("wall/index.html", "a"),
            ("wall/run.exe", "b"),
            ("wall/desktop.ini", "c"),
            ("wall/assets/go.lnk", "d"),
            ("wall/assets/app.JS", "e"),
            ("wall/tools.{20D04FE0-3AEA-1069-A2D8-08002B30309D}/x.txt", "f"),
        ];
        let (dir, zip) = zip_with("parts", &files);
        let target = dir.join("wall");
        assert_eq!(unpack(&zip, &target).unwrap(), 4);
        assert!(target.join("index.html").is_file() && target.join("assets/app.JS").is_file());
        for gone in ["run.exe", "desktop.ini", "assets/go.lnk"] {
            assert!(!target.join(gone).exists(), "{gone}");
        }
        assert!(fs::read_to_string(target.join("assets/app.JS:Zone.Identifier")).unwrap().contains("ZoneId=3"));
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
}
