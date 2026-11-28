//! EnvForge flat native bundle format. No links, nested paths or executable hooks.
use super::{directory, ensure_directory, file_ok, nonce, parse_requirements,
    platform, read_regular, requirement, version_ok, Result};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs::{self, OpenOptions}, io::{Read, Write}, path::{Path, PathBuf}, process::Command};

const MAGIC: &str = "ENVFORGE-BUNDLE-1";
const MAX: usize = 128 * 1024 * 1024;
const MAX_ENTRIES: usize = 1024;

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
    name == "deps.txt" || name.strip_prefix("bin/").map_or(false, file_ok)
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
    while !bytes.is_empty() {
        let header = line(&mut bytes)?;
        let (path, length) = header.split_once(' ').ok_or("invalid entry header")?;
        if !entry_ok(path) { return Err("unsafe archive path".into()); }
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
    let bin = package.join("bin");
    directory(&bin)?;
    let mut paths = BTreeMap::new();
    for entry in fs::read_dir(bin)? {
        let entry = entry?;
        let n = entry.file_name().into_string().map_err(|_| "non UTF-8 name")?;
        if !file_ok(&n) || paths.len() >= MAX_ENTRIES - 1 { return Err("invalid package payload".into()); }
        paths.insert(n, entry.path());
    }
    let mut bytes = format!("{MAGIC}\n{} {name} {version}\n", platform()).into_bytes();
    add_entry(&mut bytes, "deps.txt", &deps)?;
    for (n,p) in paths { add_entry(&mut bytes, &format!("bin/{n}"), &limited(&p)?)?; }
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
        directory(&dest.join("bin"))?;
        for (n,data) in &entries {
            if read_regular(&dest.join(n))?.as_slice() != *data { return Err("existing package differs; immutable version".into()); }
        }
        if fs::read_dir(dest.join("bin"))?.count() != entries.len()-1 { return Err("existing package has unexpected payloads".into()); }
        return Ok(());
    }
    let stage = dest.with_file_name(format!("stage-{}", nonce()));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        fs::create_dir(stage.join("bin"))?;
        for (path,data) in entries {
            let mut file = OpenOptions::new().write(true).create_new(true).open(stage.join(path))?;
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
pub fn fetch(root: &Path, spec: &str, url: &str, expected: &str) -> Result<()> {
    exact(spec)?;
    check_digest(expected)?;
    if !valid_url(url) {
        return Err("expected explicit HTTPS URL without credentials".into());
    }
    let store = root.join(".envforge");
    ensure_directory(&store)?;
    let cache = store.join("cache");
    ensure_directory(&cache)?;
    let final_path = cache.join(format!("{expected}.efpkg"));
    if fs::symlink_metadata(&final_path).is_ok() {
        return import(root, spec, &final_path, expected);
    }
    let temp = cache.join(format!("download-{}", nonce()));
    OpenOptions::new().write(true).create_new(true).open(&temp)?;
    let result = (|| -> Result<()> {
        // curl is a transport utility only. No shell, config file, redirects or credential flags.
        let status = Command::new("curl").args(["--disable", "--globoff", "--fail", "--silent", "--show-error",
            "--proto", "=https", "--tlsv1.2", "--connect-timeout", "15", "--max-time", "120",
            "--max-filesize", "134217728", "--output"]).arg(&temp).arg("--").arg(url).status()?;
        if !status.success() { return Err("HTTPS package download failed".into()); }
        import(root, spec, &temp, expected)?;
        fs::rename(&temp, &final_path)?;
        Ok(())
    })();
    if result.is_err() { let _ = fs::remove_file(&temp); }
    result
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
