//! SHA-256 (from Windows) of a wallpaper's files. The fingerprint is saved with the user's choices
//! and names a web wallpaper's host, so its bytes must never change.
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;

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

/// A token that only this Windows account can make for `text`: its hash, encrypted with DPAPI.
pub fn seal(text: &str) -> String {
    dpapi(sha256(text.as_bytes()).as_bytes(), true).iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `token` is what `seal` made of `text` here.
pub fn sealed(token: &str, text: &str) -> bool {
    let bytes = (0..token.len()).step_by(2).map(|i| u8::from_str_radix(token.get(i..i + 2)?, 16).ok());
    bytes.collect::<Option<Vec<u8>>>().is_some_and(|b| dpapi(&b, false) == sha256(text.as_bytes()).as_bytes())
}

/// Encrypt or decrypt `data` for this Windows account; empty if Windows won't.
fn dpapi(data: &[u8], encrypt: bool) -> Vec<u8> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: `input` is only read, and `output` is Windows' to fill and ours to free.
    unsafe {
        let done = if encrypt {
            CryptProtectData(&input, None, None, None, None, flags, &mut output)
        } else {
            CryptUnprotectData(&input, None, None, None, None, flags, &mut output)
        };
        if done.is_err() || output.pbData.is_null() {
            return Vec::new();
        }
        let out = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(output.pbData.cast())));
        out
    }
}

/// The names, sizes and times of the files at `path`: a quick sign that they changed.
pub fn stamp(path: &Path) -> String {
    let mut text = String::new();
    let mut folders = vec![path.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let files = match std::fs::read_dir(&folder) {
            Ok(entries) => entries.flatten().map(|e| e.path()).collect(),
            // A page that is a single file.
            Err(_) => vec![folder],
        };
        for file in files {
            let Ok(m) = std::fs::symlink_metadata(&file) else { continue };
            if m.is_dir() {
                folders.push(file);
            } else {
                text += &format!("{}|{}|{:?}\n", file.display(), m.len(), m.modified().ok());
            }
        }
    }
    let mut lines: Vec<_> = text.lines().collect();
    lines.sort_unstable();
    sha256(lines.join("\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_files_have_no_digest() {
        for size in [1, 3] {
            assert!(digest(std::iter::once(Some(("x".into(), size, &b"ab"[..])))).is_none());
        }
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
