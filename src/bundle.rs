//! EnvForge regular-file native bundle format. No links or executable hooks.
use super::{
    directory, ensure_directory, nonce, parse_requirements, payload, platform, requirement,
    transport::Transport, version_ok, Result, MAX_METADATA,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

const MAGIC: &str = "ENVFORGE-BUNDLE-1";
const MAX: usize = 128 * 1024 * 1024;
const MAX_ENTRIES: usize = payload::MAX_FILES + 1;

fn exact(spec: &str) -> Result<(String, String)> {
    let (n, v) = requirement(spec)?;
    if !version_ok(&v) {
        return Err("bundle requires an exact version".into());
    }
    Ok((n, v))
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(crate) fn valid_digest(expected: &str) -> bool {
    expected.len() == 64
        && expected
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub(crate) use super::transport::valid_url;
fn check_digest(expected: &str) -> Result<()> {
    if !valid_digest(expected) {
        return Err("expected lowercase SHA-256 hex digest".into());
    }
    Ok(())
}
fn limited(path: &Path) -> Result<Vec<u8>> {
    crate::local::bounded(path, MAX as u64)
}
fn entry_ok(name: &str) -> bool {
    name == "deps.txt" || payload::valid(name)
}
fn line<'a>(bytes: &mut &'a [u8]) -> Result<&'a str> {
    let len = bytes
        .iter()
        .take(512)
        .position(|b| *b == b'\n')
        .ok_or("invalid bundle header")?;
    let text = std::str::from_utf8(&bytes[..len])?;
    *bytes = &bytes[len + 1..];
    Ok(text)
}
fn decode<'a>(
    mut bytes: &'a [u8],
    name: &str,
    version: &str,
) -> Result<BTreeMap<String, &'a [u8]>> {
    if line(&mut bytes)? != MAGIC {
        return Err("invalid bundle magic".into());
    }
    if line(&mut bytes)? != format!("{} {name} {version}", platform()) {
        return Err("bundle package or platform mismatch".into());
    }
    let mut entries = BTreeMap::new();
    let mut layout = payload::Layout::default();
    while !bytes.is_empty() {
        let header = line(&mut bytes)?;
        let (path, length) = header.split_once(' ').ok_or("invalid entry header")?;
        if !entry_ok(path) {
            return Err("unsafe archive path".into());
        }
        if path != "deps.txt" {
            layout.add(path)?;
        }
        let length: usize = length.parse()?;
        if path == "deps.txt" && length as u64 > MAX_METADATA {
            return Err("bundle dependency metadata exceeds 4 MiB".into());
        }
        if length >= bytes.len() || bytes[length] != b'\n' {
            return Err("truncated bundle".into());
        }
        if entries.insert(path.to_owned(), &bytes[..length]).is_some()
            || entries.len() > MAX_ENTRIES
        {
            return Err("duplicate or excessive entries".into());
        }
        bytes = &bytes[length + 1..];
    }
    let deps = entries
        .get("deps.txt")
        .ok_or("missing dependency metadata")?;
    parse_requirements(std::str::from_utf8(deps)?)?;
    Ok(entries)
}
fn add_entry(bytes: &mut Vec<u8>, name: &str, path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() > MAX as u64 {
        return Err("invalid or oversized bundle input file".into());
    }
    let size = metadata.len() as usize;
    let header = format!("{name} {size}\n");
    if bytes
        .len()
        .saturating_add(header.len())
        .saturating_add(size)
        .saturating_add(1)
        > MAX
    {
        return Err("bundle too large".into());
    }
    bytes.extend(header.as_bytes());
    let read = crate::local::regular(path)?
        .take(size as u64 + 1)
        .read_to_end(bytes)?;
    if read != size {
        return Err(format!("bundle input changed while reading {}", path.display()).into());
    }
    bytes.push(b'\n');
    Ok(())
}
fn registry(root: &Path, name: &str, version: &str, create: bool) -> Result<PathBuf> {
    let mut path = root.to_owned();
    for component in ["registry", &platform(), name] {
        path.push(component);
        if create {
            ensure_directory(&path)?;
        } else {
            directory(&path)?;
        }
    }
    Ok(path.join(version))
}
pub(crate) fn encode(root: &Path, spec: &str) -> Result<Vec<u8>> {
    let (name, version) = exact(spec)?;
    let package = registry(root, &name, &version, false)?;
    directory(&package)?;
    let paths = payload::collect(&package)?;
    let mut bytes = format!("{MAGIC}\n{} {name} {version}\n", platform()).into_bytes();
    add_entry(&mut bytes, "deps.txt", &package.join("deps.txt"))?;
    for (n, p) in paths {
        add_entry(&mut bytes, &n, &p)?;
    }
    decode(&bytes, &name, &version)?;
    Ok(bytes)
}
pub fn pack(root: &Path, spec: &str, output: &Path) -> Result<()> {
    let bytes = encode(root, spec)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(output);
        return Err(error.into());
    }
    println!("{}", digest(&bytes));
    Ok(())
}
pub(crate) fn import_bytes(root: &Path, spec: &str, bytes: &[u8], expected: &str) -> Result<()> {
    check_digest(expected)?;
    if bytes.len() > MAX || digest(bytes) != expected {
        return Err("bundle SHA-256 mismatch".into());
    }
    import_verified_bytes(root, spec, bytes)
}

pub(crate) fn import_verified_bytes(root: &Path, spec: &str, bytes: &[u8]) -> Result<()> {
    if let Some(package) = prepare(root, spec, bytes)? {
        package.publish()?;
    }
    Ok(())
}

struct PreparedPackage {
    stage: PathBuf,
    dest: PathBuf,
}

impl PreparedPackage {
    fn publish(&self) -> Result<()> {
        fs::rename(&self.stage, &self.dest)
            .map_err(|error| format!("cannot publish {}: {error}", self.dest.display()).into())
    }
}

impl Drop for PreparedPackage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.stage);
    }
}

fn prepare(root: &Path, spec: &str, bytes: &[u8]) -> Result<Option<PreparedPackage>> {
    if bytes.len() > MAX {
        return Err("bundle too large".into());
    }
    let (name, version) = exact(spec)?;
    let entries = decode(bytes, &name, &version)?;
    let dest = registry(root, &name, &version, true)?;
    match fs::symlink_metadata(&dest) {
        Ok(metadata) => {
            if !metadata.is_dir() || !crate::local::plain(&metadata) {
                return Err(
                    format!("existing package is not a directory: {}", dest.display()).into(),
                );
            }
            let existing = payload::collect(&dest)?;
            for (n, data) in &entries {
                if n != "deps.txt" && !existing.contains_key(n) {
                    return Err(format!("existing package {spec} is missing {n}").into());
                }
                compare_existing(&dest.join(n), data)?;
            }
            if existing.len() != entries.len() - 1 {
                return Err(format!("existing package {spec} has unexpected payloads").into());
            }
            return Ok(None);
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let stage = dest.with_file_name(format!("stage-{}", nonce()));
    fs::create_dir(&stage)?;
    let package = PreparedPackage { stage, dest };
    fs::create_dir(package.stage.join("bin"))?;
    for (path, data) in entries {
        let target = package.stage.join(&path);
        if !path.starts_with("bin/") && path != "deps.txt" {
            fs::create_dir_all(target.parent().ok_or("missing archive parent")?)?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(target)?;
        file.write_all(data)?;
        file.sync_all()?;
    }
    Ok(Some(package))
}

fn publish_batch(staged: &[PreparedPackage], check: impl Fn() -> Result<()>) -> Result<()> {
    for (index, package) in staged.iter().enumerate() {
        if let Err(error) = check().and_then(|()| package.publish()) {
            let failures: Vec<_> = staged[..index]
                .iter()
                .rev()
                .filter_map(|published| {
                    fs::rename(&published.dest, &published.stage)
                        .err()
                        .map(|error| format!("{}: {error}", published.dest.display()))
                })
                .collect();
            return if failures.is_empty() {
                Err(error)
            } else {
                Err(format!(
                    "{error}; batch rollback incomplete: {}; retry the same batch",
                    failures.join(", ")
                )
                .into())
            };
        }
    }
    Ok(())
}

fn compare_existing(path: &Path, expected: &[u8]) -> Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    let differs = || {
        format!(
            "existing package differs at {}; immutable version",
            path.display()
        )
    };
    if !metadata.is_file() || metadata.len() != expected.len() as u64 {
        return Err(differs().into());
    }
    let mut file = crate::local::regular(path)?;
    let mut buffer = [0; 64 * 1024];
    for chunk in expected.chunks(buffer.len()) {
        let actual = &mut buffer[..chunk.len()];
        file.read_exact(actual)?;
        if actual != chunk {
            return Err(differs().into());
        }
    }
    if file.read(&mut buffer[..1])? != 0 {
        return Err(differs().into());
    }
    Ok(())
}
pub fn import(root: &Path, spec: &str, path: &Path, expected: &str) -> Result<()> {
    import_bytes(root, spec, &limited(path)?, expected)
}
/// Explicit shared cache is optional; the default stays workspace-local.
fn cache_dir(root: &Path) -> Result<PathBuf> {
    if let Some(value) = env::var_os("ENVFORGE_CACHE_DIR") {
        let path = PathBuf::from(value);
        if !path.is_absolute() {
            return Err("ENVFORGE_CACHE_DIR must be an absolute path".into());
        }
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
    let mut file = crate::local::regular(path)?.take(MAX as u64 + 1);
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut total = 0usize;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        total += n;
        if total > MAX {
            return Err("cached package too large".into());
        }
        hash.update(&buffer[..n]);
    }
    if format!("{:x}", hash.finalize()) != expected {
        return Err(
            "cached package SHA-256 mismatch; review and remove the damaged cache file".into(),
        );
    }
    Ok(())
}

fn cache_hit(path: &Path, expected: &str) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => {
            verify_cached(path, expected)?;
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Publish verified bytes atomically, preferring no-clobber publication.
fn download_verified(
    transport: &Transport,
    cache: &Path,
    url: &str,
    expected: &str,
) -> Result<PathBuf> {
    let final_path = cache.join(format!("{expected}.efpkg"));
    if cache_hit(&final_path, expected)? {
        return Ok(final_path);
    }
    let temp = cache.join(format!("download-{}", nonce()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = transport.download(url, expected, MAX, &mut file);
    drop(file);
    let result = result.and_then(|()| {
        if fs::hard_link(&temp, &final_path).is_ok() || cache_hit(&final_path, expected)? {
            return Ok(());
        }
        // Filesystems without hard links can still publish by rename. A peer
        // that races this fallback can publish only the same verified digest.
        if let Err(error) = fs::rename(&temp, &final_path) {
            if !cache_hit(&final_path, expected)? {
                return Err(format!(
                    "cannot publish package in cache {}: {error}",
                    cache.display()
                )
                .into());
            }
        }
        Ok(())
    });
    let _ = fs::remove_file(&temp);
    result?;
    Ok(final_path)
}

pub fn fetch(root: &Path, spec: &str, url: &str, expected: &str) -> Result<()> {
    fetch_checked(root, spec, url, expected, || Ok(()))
}

pub fn fetch_checked(
    root: &Path,
    spec: &str,
    url: &str,
    expected: &str,
    check: impl Fn() -> Result<()>,
) -> Result<()> {
    exact(spec)?;
    check_digest(expected)?;
    if !valid_url(url) {
        return Err("expected explicit HTTPS URL without credentials or fragment".into());
    }
    let cache = cache_dir(root)?;
    let cached = cache.join(format!("{expected}.efpkg"));
    let path = match fs::symlink_metadata(&cached) {
        Ok(_) => cached, // Import checks these bytes before using them.
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            download_verified(&Transport::default(), &cache, url, expected)?
        }
        Err(e) => return Err(e.into()),
    };
    let bytes = limited(&path)?;
    if digest(&bytes) != expected {
        return Err(
            "cached package SHA-256 mismatch; review and remove the damaged cache file".into(),
        );
    }
    let package = prepare(root, spec, &bytes)?;
    check()?;
    if let Some(package) = package {
        package.publish()?;
    }
    Ok(())
}

pub const MAX_BATCH: usize = 32;
const MAX_WORKERS: usize = 4;

/// Keep workers busy as downloads finish. Only start importing after all
/// downloads and cache checks succeed.
pub fn fetch_many(
    root: &Path,
    requests: &[(String, String, String)],
    check: impl Fn() -> Result<()>,
) -> Result<()> {
    if requests.is_empty() || requests.len() > MAX_BATCH {
        return Err("expected 1 to 32 signed package requests".into());
    }
    for (spec, url, digest) in requests {
        exact(spec)?;
        check_digest(digest)?;
        if !valid_url(url) {
            return Err("invalid HTTPS package URL".into());
        }
    }
    let cache = cache_dir(root)?;
    let transport = Transport::default();
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        let workers: Vec<_> = (0..MAX_WORKERS.min(requests.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut errors = Vec::new();
                    while let Some((spec, url, digest)) =
                        requests.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        if let Err(error) = download_verified(&transport, &cache, url, digest) {
                            errors.push(format!("{spec}: {error}"));
                            next.store(requests.len(), Ordering::Relaxed);
                            break;
                        }
                    }
                    errors
                })
            })
            .collect();
        let mut errors = Vec::new();
        for worker in workers {
            match worker.join() {
                Ok(failures) => errors.extend(failures),
                Err(_) => errors.push("download worker panicked".into()),
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            errors.sort();
            Err(errors.join("; "))
        }
    })?;
    let mut staged = Vec::new();
    for (spec, _, digest) in requests {
        let bytes = limited(&cache.join(format!("{digest}.efpkg")))?;
        if self::digest(&bytes) != *digest {
            return Err(format!("{spec}: cached package SHA-256 mismatch").into());
        }
        if let Some(package) = prepare(root, spec, &bytes)? {
            staged.push(package);
        }
    }
    check()?;
    publish_batch(&staged, check)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_publication_rolls_back_already_published_packages() {
        let root = env::temp_dir().join(format!("envforge-batch-{}", nonce()));
        fs::create_dir(&root).unwrap();
        let make = |name| {
            let bytes = format!("{MAGIC}\n{} {name} 1.0.0\ndeps.txt 0\n\n", platform());
            prepare(&root, &format!("{name}=1.0.0"), bytes.as_bytes())
                .unwrap()
                .unwrap()
        };
        let staged = [make("first"), make("second")];
        fs::remove_dir_all(&staged[1].stage).unwrap();
        assert!(publish_batch(&staged, || Ok(())).is_err());
        assert!(staged.iter().all(|p| !p.dest.exists()));
        drop(staged);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    #[test]
    fn archive_paths_and_duplicates_are_rejected() {
        let prefix = format!("{MAGIC}\n{} demo 1.0.0\n", platform());
        for entries in [
            "../evil 1\nx\n",
            "bin/../evil 1\nx\n",
            "bin/con.exe 1\nx\n",
            "deps.txt 0\n\ndeps.txt 0\n\n",
            "deps.txt 9999999999\n",
        ] {
            assert!(decode(format!("{prefix}{entries}").as_bytes(), "demo", "1.0.0").is_err());
        }
    }
}
