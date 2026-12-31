//! Canonical record paths, atomic replacement and interoperable revisions.
use crate::{fail, require};
use anyhow::Result;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};
use unicode_normalization::UnicodeNormalization;

pub fn revision(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn identifier(id: &str) -> Result<()> {
    require(
        (1..=64).contains(&id.len())
            && id.as_bytes()[0].is_ascii_alphanumeric()
            && id
                .bytes()
                .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || matches!(x, b'-' | b'_')),
        "invalid_id",
        "Use a lowercase identifier with letters, digits, hyphens or underscores.",
    )
}
pub fn inside(root: &Path, relative: &str) -> Result<PathBuf> {
    let mut path = root.to_owned();
    for part in relative.split('/') {
        require(
            !matches!(part, "" | "." | "..") && !part.contains('\0'),
            "invalid_path",
            "Use a canonical relative path.",
        )?;
        path.push(part);
        require(
            !path.is_symlink(),
            "invalid_path",
            "Record paths cannot contain symlinks.",
        )?;
    }
    Ok(path)
}
pub fn mkdir(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    Ok(())
}
pub fn lock(root: &Path, key: &str) -> Result<File> {
    let dir = root.join(".locks");
    mkdir(&dir)?;
    let name: String = key.nfc().flat_map(char::to_lowercase).collect();
    let handle = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(dir.join(revision(name.as_bytes())))?;
    handle.lock()?;
    Ok(handle)
}
pub fn write(path: &Path, data: &[u8], mode: u32) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| fail("invalid_path", "Missing parent directory."))?;
    mkdir(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    temp.write_all(data)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    File::open(dir)?.sync_all()?;
    Ok(())
}
pub fn read_json(path: &Path) -> Result<Value> {
    serde_json::from_slice(&fs::read(path)?).map_err(|e| {
        fail(
            "invalid_json",
            format!("Invalid JSON in {}. {e}", path.display()),
        )
    })
}
pub fn write_json(path: &Path, value: &Value) -> Result<()> {
    let mut data = serde_json::to_vec_pretty(value)?;
    data.push(b'\n');
    write(path, &data, 0o600)
}
pub fn put_document(
    root: &Path,
    relative: &str,
    content: &str,
    expected: Option<&str>,
) -> Result<Value> {
    let path = inside(root, relative)?;
    let text = format!("{}\n", content.replace("\r\n", "\n").trim());
    require(
        text.lines()
            .next()
            .is_some_and(|line| line.starts_with("# ") && line.len() > 2)
            && !text.contains('\0')
            && text.len() <= 262144,
        "invalid_document",
        "Use Markdown up to 256 KiB with a level-one title.",
    )?;
    let _lock = lock(root, relative)?;
    let previous = if path.try_exists()? {
        Some(revision(&fs::read(&path)?))
    } else {
        None
    };
    require(
        previous.as_deref() == expected,
        "conflict",
        "The record changed or already exists. Read its current revision before writing.",
    )?;
    write(&path, text.as_bytes(), 0o600)?;
    Ok(json!({"path":relative,"revision":revision(text.as_bytes())}))
}

pub fn absolute(path: &Path) -> Result<PathBuf> {
    let path = if let Ok(rest) = path.strip_prefix("~") {
        PathBuf::from(
            std::env::var_os("HOME")
                .ok_or_else(|| fail("invalid_path", "Set HOME or use an absolute path."))?,
        )
        .join(rest)
    } else {
        path.to_path_buf()
    };
    let mut parent = std::path::absolute(&path)?;
    let mut tail = Vec::new();
    while !parent.try_exists()? {
        let part = parent
            .file_name()
            .ok_or_else(|| fail("invalid_path", "Invalid local path."))?;
        tail.push(part.to_owned());
        parent.pop();
    }
    let mut resolved = parent.canonicalize()?;
    resolved.extend(tail.into_iter().rev());
    Ok(resolved)
}
