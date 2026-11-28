//! EnvForge regular-file native bundle format. No links or executable hooks.
use super::{directory, ensure_directory, payload, nonce, parse_requirements,
    platform, read_regular, requirement, version_ok, Result};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, fs::{self, OpenOptions}, io::{self, Read, Write}, path::{Path, PathBuf}, process::Command, thread};

const MAGIC: &str = "ENVFORGE-BUNDLE-1";
const MAX: usize = 128 * 1024 * 1024;
const MAX_ENTRIES: usize = payload::MAX_FILES + 1;

fn exact(spec: &str) -> Result<(String, String)> {
    let (n,v) = requirement(spec)?;
    if !version_ok(&v) { return Err("bundle requires an exact version".into()); }
    Ok((n,v))
}
fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
pub(crate) fn valid_digest(expected: &str) -> bool {
    expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub(crate) fn valid_url(url: &str) -> bool {
    url.starts_with("https://") && url.len() <= 4096
        && !url.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace() || b == b'@')
}
fn check_digest(expected: &str) -> Result<()> {
    if !valid_digest(expected) {
        return Err("expected lowercase SHA-256 hex digest".into());
    }
    Ok(())
}
fn limited(path: &Path) -> Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() || meta.len() > MAX as u64 { return Err("invalid or oversized bundle/file".into()); }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(MAX as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX { return Err("bundle too large".into()); }
    Ok(bytes)
}
fn entry_ok(name: &str) -> bool {
    name == "deps.txt" || payload::valid(name)
}
fn line<'a>(bytes: &mut &'a [u8]) -> Result<&'a str> {
    let len = bytes.iter().take(512).position(|b| *b == b'\n').ok_or("invalid bundle header")?;
    let text = std::str::from_utf8(&bytes[..len])?;
    *bytes = &bytes[len+1..];
    Ok(text)
}
fn decode<'a>(mut bytes: &'a [u8], name: &str, version: &str) -> Result<BTreeMap<String, &'a [u8]>> {
    if line(&mut bytes)? != MAGIC { return Err("invalid bundle magic".into()); }
    if line(&mut bytes)? != format!("{} {name} {version}", platform()) {
        return Err("bundle package or platform mismatch".into());
    }
    let mut entries = BTreeMap::new();
    let mut layout = payload::Layout::default();
    while !bytes.is_empty() {
        let header = line(&mut bytes)?;
        let (path, length) = header.split_once(' ').ok_or("invalid entry header")?;
        if !entry_ok(path) { return Err("unsafe archive path".into()); }
        if path != "deps.txt" { layout.add(path)?; }
        let length: usize = length.parse()?;
        if length >= bytes.len() || bytes[length] != b'\n' { return Err("truncated bundle".into()); }
        if entries.insert(path.to_owned(), &bytes[..length]).is_some() || entries.len() > MAX_ENTRIES {
            return Err("duplicate or excessive entries".into());
        }
        bytes = &bytes[length+1..];
    }
    let deps = entries.get("deps.txt").ok_or("missing dependency metadata")?;
    parse_requirements(std::str::from_utf8(deps)?)?;
    Ok(entries)
}
fn add_entry(bytes: &mut Vec<u8>, name: &str, contents: &[u8]) -> Result<()> {
    let header = format!("{name} {}\n", contents.len());
    if bytes.len().saturating_add(header.len()).saturating_add(contents.len()).saturating_add(1) > MAX {
        return Err("bundle too large".into());
    }
    bytes.extend(header.as_bytes());
    bytes.extend(contents);
    bytes.push(b'\n');
    Ok(())
}
fn registry(root: &Path, name: &str, version: &str, create: bool) -> Result<PathBuf> {
    let mut path = root.to_owned();
    for component in ["registry", &platform(), name] {
        path.push(component);
        if create { ensure_directory(&path)?; } else { directory(&path)?; }
    }
    Ok(path.join(version))
}
pub(crate) fn encode(root: &Path, spec: &str) -> Result<Vec<u8>> {
    let (name, version) = exact(spec)?;
    let package = registry(root, &name, &version, false)?;
    directory(&package)?;
    let deps = limited(&package.join("deps.txt"))?;
    let paths = payload::collect(&package)?;
    let mut bytes = format!("{MAGIC}\n{} {name} {version}\n", platform()).into_bytes();
    add_entry(&mut bytes, "deps.txt", &deps)?;
    for (n,p) in paths { add_entry(&mut bytes, &n, &limited(&p)?)?; }
    decode(&bytes, &name, &version)?;
    Ok(bytes)
}
pub fn pack(root: &Path, spec: &str, output: &Path) -> Result<()> {
    let bytes = encode(root, spec)?;
    let mut file = OpenOptions::new().write(true).create_new(true).open(output)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    println!("{}", digest(&bytes));
    Ok(())
}
pub(crate) fn import_bytes(root: &Path, spec: &str, bytes: &[u8], expected: &str) -> Result<()> {
    check_digest(expected)?;
    if bytes.len() > MAX || digest(bytes) != expected { return Err("bundle SHA-256 mismatch".into()); }
    let (name, version) = exact(spec)?;
    let entries = decode(bytes, &name, &version)?;
    let dest = registry(root, &name, &version, true)?;
    if fs::symlink_metadata(&dest).is_ok() {
        directory(&dest)?;
        let existing = payload::collect(&dest)?;
        for (n,data) in &entries {
            if n != "deps.txt" && !existing.contains_key(n) { return Err("missing existing payload".into()); }
            if read_regular(&dest.join(n))?.as_slice() != *data { return Err("existing package differs; immutable version".into()); }
        }
        if existing.len() != entries.len()-1 { return Err("existing package has unexpected payloads".into()); }
        return Ok(());
    }
    let stage = dest.with_file_name(format!("stage-{}", nonce()));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        fs::create_dir(stage.join("bin"))?;
        for (path,data) in entries {
            let target = stage.join(path);
            fs::create_dir_all(target.parent().ok_or("missing archive parent")?)?;
            let mut file = OpenOptions::new().write(true).create_new(true).open(target)?;
            file.write_all(data)?;
            file.sync_all()?;
        }
        fs::rename(&stage, &dest)?;
        Ok(())
    })();
    if result.is_err() { let _ = fs::remove_dir_all(&stage); }
    result
}
pub fn import(root: &Path, spec: &str, path: &Path, expected: &str) -> Result<()> {
    import_bytes(root, spec, &limited(path)?, expected)
}
/// Explicit shared cache is optional; the default stays workspace-local.
fn cache_dir(root: &Path) -> Result<PathBuf> {
    if let Some(value) = env::var_os("ENVFORGE_CACHE_DIR") {
        let path = PathBuf::from(value);
        if !path.is_absolute() { return Err("ENVFORGE_CACHE_DIR must be an absolute path".into()); }
        ensure_directory(&path)?;
        return Ok(path);
    }
    let store = root.join(".envforge");
    ensure_directory(&store)?;
    let cache = store.join("cache");
    ensure_directory(&cache)?;
    Ok(cache)
}

/// Stream bytes through SHA-256; parallel downloads do not buffer entire packages.
fn verify_cached(path: &Path, expected: &str) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() || meta.len() > MAX as u64 {
        return Err("invalid or oversized cached package".into());
    }
    let mut file = fs::File::open(path)?.take(MAX as u64 + 1);
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut total = 0usize;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 { break; }
        total += n;
        if total > MAX { return Err("cached package too large".into()); }
        hash.update(&buffer[..n]);
    }
    if format!("{:x}", hash.finalize()) != expected {
        return Err("cached package SHA-256 mismatch; review and remove the damaged cache file".into());
    }
    Ok(())
}

fn cache_hit(path: &Path, expected: &str) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => { verify_cached(path, expected)?; Ok(true) }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Fetches only to an isolated temporary file; publishes verified bytes by rename.
/// Separate workspaces can share the cache. Simultaneous writers of the same
/// digest can only publish identical verified content under the trusted-cache model.
fn download_verified(cache: &Path, url: &str, expected: &str) -> Result<PathBuf> {
    check_digest(expected)?;
    if !valid_url(url) { return Err("expected explicit HTTPS URL without credentials".into()); }
    let final_path = cache.join(format!("{expected}.efpkg"));
    if cache_hit(&final_path, expected)? { return Ok(final_path); }
    let temp = cache.join(format!("download-{}", nonce()));
    OpenOptions::new().write(true).create_new(true).open(&temp)?;
    let result = (|| -> Result<()> {
        let status = Command::new("curl").args(["--disable", "--globoff", "--fail", "--silent", "--show-error",
            "--proto", "=https", "--tlsv1.2", "--connect-timeout", "15", "--max-time", "120",
            "--max-filesize", "134217728", "--output"]).arg(&temp).arg("--").arg(url).status()?;
        if !status.success() { return Err("HTTPS package download failed".into()); }
        verify_cached(&temp, expected)?;
        fs::File::open(&temp)?.sync_all()?;
        if cache_hit(&final_path, expected)? { return Ok(()); }
        if let Err(e) = fs::rename(&temp, &final_path) {
            // Another process may have published while this worker was downloading.
            if !cache_hit(&final_path, expected)? { return Err(e.into()); }
        }
        verify_cached(&final_path, expected)?;
        Ok(())
    })();
    // If a peer won the race or validation failed, remove only our own temp file.
    let _ = fs::remove_file(&temp);
    result?;
    Ok(final_path)
}

pub fn fetch(root: &Path, spec: &str, url: &str, expected: &str) -> Result<()> {
    exact(spec)?;
    check_digest(expected)?;
    if !valid_url(url) { return Err("expected explicit HTTPS URL without credentials".into()); }
    let path = download_verified(&cache_dir(root)?, url, expected)?;
    import(root, spec, &path, expected)
}

pub const MAX_BATCH: usize = 32;
const MAX_WORKERS: usize = 4;

/// Download independently in bounded batches, then import serially. A download
/// failure never starts registry imports. Successful cache files remain reusable.
/// Registry import itself is not a cross-package transaction.
pub fn fetch_many(root: &Path, requests: &[(String, String, String)]) -> Result<()> {
    if requests.is_empty() || requests.len() > MAX_BATCH {
        return Err("expected 1 to 32 signed package requests".into());
    }
    for (spec, url, digest) in requests {
        exact(spec)?;
        check_digest(digest)?;
        if !valid_url(url) { return Err("invalid HTTPS package URL".into()); }
    }
    let cache = cache_dir(root)?;
    let mut downloaded = Vec::with_capacity(requests.len());
    for chunk in requests.chunks(MAX_WORKERS) {
        let paths = thread::scope(|scope| {
            let handles: Vec<_> = chunk.iter().map(|(_, url, digest)| {
                let cache = &cache;
                scope.spawn(move || download_verified(cache, url, digest).map_err(|e| e.to_string()))
            }).collect();
            let results: Vec<_> = handles.into_iter().map(|h| {
                h.join().unwrap_or_else(|_| Err("download worker panicked".into()))
            }).collect();
            results.into_iter().collect::<std::result::Result<Vec<_>, String>>()
        })?;
        downloaded.extend(paths);
    }
    for ((spec, _, digest), path) in requests.iter().zip(downloaded) {
        import(root, spec, &path, digest)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sha256_known_vector() {
        assert_eq!(digest(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]
    fn archive_paths_and_duplicates_are_rejected() {
        let prefix = format!("{MAGIC}\n{} demo 1.0.0\n", platform());
        for entries in ["../evil 1\nx\n", "bin/../evil 1\nx\n", "bin/con.exe 1\nx\n",
            "deps.txt 0\n\ndeps.txt 0\n\n", "deps.txt 9999999999\n"] {
            assert!(decode(format!("{prefix}{entries}").as_bytes(), "demo", "1.0.0").is_err());
        }
    }
}
