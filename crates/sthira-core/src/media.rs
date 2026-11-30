//! Vault-local, content-addressed media. Source files are never modified.
use crate::CoreError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub const MAX_MEDIA_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_BACKUP_MEDIA_BYTES: usize = 64 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub id: String,
    pub mime: String,
    pub kind: String,
    pub bytes: usize,
}
fn invalid(message: &str) -> CoreError {
    CoreError::InvariantViolation(message.into())
}
fn format(bytes: &[u8]) -> Result<(&'static str, &'static str, &'static str), CoreError> {
    if bytes.len() < 12 || bytes.len() > MAX_MEDIA_BYTES {
        return Err(invalid("Choose a supported media file up to 20 MiB."));
    }
    let result = if bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        && bytes.len() >= 45
        && &bytes[12..16] == b"IHDR"
        && bytes.ends_with(b"\0\0\0\0IEND\xaeB`\x82")
    {
        let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap()) as u64;
        let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap()) as u64;
        if w == 0 || h == 0 || w.saturating_mul(h) > 40_000_000 {
            return Err(invalid("This image exceeds the supported dimensions."));
        }
        ("png", "image/png", "image")
    } else if bytes.starts_with(b"\xff\xd8\xff") && bytes.ends_with(b"\xff\xd9") {
        ("jpg", "image/jpeg", "image")
    } else if bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        ("webp", "image/webp", "image")
    } else if (bytes.starts_with(b"GIF89a") || bytes.starts_with(b"GIF87a"))
        && bytes.last() == Some(&0x3b)
    {
        ("gif", "image/gif", "image")
    } else if bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WAVE" && bytes.len() >= 44 {
        ("wav", "audio/wav", "audio")
    } else if bytes.starts_with(b"OggS") {
        ("ogg", "audio/ogg", "audio")
    } else if bytes.starts_with(b"\x1aE\xdf\xa3") {
        ("webm", "audio/webm", "audio")
    } else if &bytes[4..8] == b"ftyp" {
        ("m4a", "audio/mp4", "audio")
    } else if bytes.starts_with(b"ID3") || (bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0) {
        ("mp3", "audio/mpeg", "audio")
    } else {
        return Err(invalid("Unsupported media. Choose PNG, JPEG, WebP, GIF, WAV, MP3, Ogg, WebM or M4A. SVG and executable content are not imported."));
    };
    if result.2 == "image" && bytes.len() > MAX_IMAGE_BYTES {
        return Err(invalid("Choose an image up to 10 MiB."));
    }
    Ok(result)
}
pub fn inspect(bytes: &[u8]) -> Result<MediaInfo, CoreError> {
    let (extension, mime, kind) = format(bytes)?;
    Ok(MediaInfo {
        id: format!("{:x}.{extension}", Sha256::digest(bytes)),
        mime: mime.into(),
        kind: kind.into(),
        bytes: bytes.len(),
    })
}
pub fn valid_id(id: &str) -> bool {
    id.split_once('.').is_some_and(|(hash, ext)| {
        hash.len() == 64
            && hash
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            && [
                "png", "jpg", "webp", "gif", "wav", "mp3", "ogg", "webm", "m4a",
            ]
            .contains(&ext)
    })
}
fn directory(vault: &Path, create: bool) -> Result<PathBuf, CoreError> {
    let path = vault.join("media");
    if create && !path.exists() {
        fs::create_dir(&path)?;
    }
    let meta = fs::symlink_metadata(&path)?;
    if meta.file_type().is_symlink()
        || !meta.is_dir()
        || path.canonicalize()?.parent() != Some(vault.canonicalize()?.as_path())
    {
        return Err(invalid("The media folder is unavailable or unsafe."));
    }
    Ok(path)
}
pub fn read(vault: &Path, id: &str) -> Result<(MediaInfo, Vec<u8>), CoreError> {
    if !valid_id(id) {
        return Err(invalid("Invalid media reference."));
    }
    let path = directory(vault, false)?.join(id);
    if fs::symlink_metadata(&path)?.file_type().is_symlink() {
        return Err(invalid("A media reference cannot be a symlink."));
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() || file.metadata()?.len() > MAX_MEDIA_BYTES as u64 {
        return Err(invalid("Media is missing or exceeds the supported size."));
    }
    let mut bytes = Vec::new();
    file.take(MAX_MEDIA_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    let info = inspect(&bytes)?;
    if info.id != id {
        return Err(invalid(
            "Media changed or is corrupt. The original reference was kept.",
        ));
    }
    Ok((info, bytes))
}
pub fn store(vault: &Path, bytes: &[u8]) -> Result<MediaInfo, CoreError> {
    let info = inspect(bytes)?;
    let folder = directory(vault, true)?;
    let mut staged = tempfile::NamedTempFile::new_in(&folder)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    match staged.persist_noclobber(folder.join(&info.id)) {
        Ok(_) => {}
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
            read(vault, &info.id)?;
        }
        Err(error) => return Err(error.error.into()),
    }
    Ok(info)
}
pub fn inventory(vault: &Path) -> Result<Vec<(MediaInfo, Vec<u8>)>, CoreError> {
    if !vault.join("media").exists() {
        return Ok(Vec::new());
    }
    let folder = directory(vault, false)?;
    let mut total = 0usize;
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let id = entry.file_name().to_string_lossy().into_owned();
        // Private unfinished import stages are not published media.
        if id.starts_with(".tmp") && !entry.file_type()?.is_symlink() {
            continue;
        }
        let (info, bytes) = read(vault, &id)?;
        total = total.saturating_add(bytes.len());
        if total > MAX_BACKUP_MEDIA_BYTES || files.len() >= 10_000 {
            return Err(invalid("Media exceeds the 64 MiB personal backup limit."));
        }
        files.push((info, bytes));
    }
    files.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    Ok(files)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn wav() -> Vec<u8> {
        let mut b = vec![0; 48];
        b[..4].copy_from_slice(b"RIFF");
        b[4..8].copy_from_slice(&40u32.to_le_bytes());
        b[8..12].copy_from_slice(b"WAVE");
        b
    }
    #[test]
    fn imports_deduplicates_and_detects_corruption() {
        let vault = tempfile::tempdir().unwrap();
        let b = wav();
        let info = store(vault.path(), &b).unwrap();
        assert_eq!(store(vault.path(), &b).unwrap(), info);
        assert_eq!(inventory(vault.path()).unwrap().len(), 1);
        assert_eq!(read(vault.path(), &info.id).unwrap().1, b);
        fs::write(vault.path().join("media").join(&info.id), b"tampered").unwrap();
        assert!(read(vault.path(), &info.id).is_err());
    }
    #[test]
    fn rejects_paths_active_content_and_oversize_input() {
        assert!(!valid_id("../sthira.db"));
        assert!(!valid_id("/tmp/audio.wav"));
        assert!(inspect(b"<svg onload='alert(1)'></svg>").is_err());
        assert!(inspect(&vec![0; MAX_MEDIA_BYTES + 1]).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn rejects_symlink_folder_and_files() {
        let vault = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(other.path(), vault.path().join("media")).unwrap();
        assert!(store(vault.path(), &wav()).is_err());
        fs::remove_file(vault.path().join("media")).unwrap();
        let info = store(vault.path(), &wav()).unwrap();
        let path = vault.path().join("media").join(&info.id);
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink("/dev/null", &path).unwrap();
        assert!(read(vault.path(), &info.id).is_err());
    }
}
