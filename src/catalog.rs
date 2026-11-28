//! Detached signatures authenticate a platform-specific package catalog against
//! a public key that the caller explicitly trusts. OpenSSL handles cryptography.
use super::{bundle, name_ok, platform, requirement, version_ok, Result};
use std::{collections::BTreeMap, fs, io::{Read, Write}, path::Path, process::{Command, Stdio}};

const MAX_CATALOG: u64 = 1024 * 1024;

struct Entry { url: String, digest: String }

fn limited(path: &Path, max: u64) -> Result<Vec<u8>> {
    let info = fs::symlink_metadata(path)?;
    if !info.file_type().is_file() || info.len() > max {
        return Err("invalid or oversized catalog input".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max { return Err("oversized catalog input".into()); }
    Ok(bytes)
}

fn parse(data: &[u8]) -> Result<BTreeMap<(String, String), Entry>> {
    let mut lines = std::str::from_utf8(data)?.lines();
    let header = format!("envforge-catalog-v1 {}", platform());
    if lines.next() != Some(header.as_str()) {
        return Err("catalog version or platform mismatch".into());
    }
    let mut entries = BTreeMap::new();
    for line in lines {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        if fields.len() != 4 || !name_ok(fields[0]) || !version_ok(fields[1])
            || !bundle::valid_digest(fields[2]) || !bundle::valid_url(fields[3]) {
            return Err("invalid signed catalog entry".into());
        }
        let key = (fields[0].to_owned(), fields[1].to_owned());
        let entry = Entry { digest: fields[2].into(), url: fields[3].into() };
        if entries.insert(key, entry).is_some() || entries.len() > 4096 {
            return Err("duplicate or excessive catalog entries".into());
        }
    }
    Ok(entries)
}

fn verify(data: &[u8], signature: &Path, key: &Path) -> Result<()> {
    // Bound input sizes, reject links, and turn paths into absolute arguments.
    limited(signature, 16384)?;
    limited(key, 65536)?;
    let signature = fs::canonicalize(signature)?;
    let key = fs::canonicalize(key)?;
    let mut child = Command::new("openssl")
        .args(["dgst", "-sha256", "-verify"]).arg(key)
        .arg("-signature").arg(signature)
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let wrote = child.stdin.take().ok_or("no signature verification input")?.write_all(data);
    let status = child.wait()?;
    wrote?;
    if !status.success() { return Err("catalog signature verification failed".into()); }
    Ok(())
}

pub fn fetch_signed(root: &Path, path: &Path, signature: &Path, key: &Path, spec: &str) -> Result<()> {
    let (name, version) = requirement(spec)?;
    if !version_ok(&version) { return Err("signed fetch requires an exact version".into()); }
    let data = limited(path, MAX_CATALOG)?;
    verify(&data, signature, key)?;
    let entries = parse(&data)?;
    let entry = entries.get(&(name, version)).ok_or("package absent from signed catalog")?;
    bundle::fetch(root, spec, &entry.url, &entry.digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_duplicate_and_invalid_entries() {
        let header = format!("envforge-catalog-v1 {}\n", platform());
        let row = format!("demo 1.0.0 {} https://example.invalid/demo.efpkg\n", "a".repeat(64));
        assert!(parse(format!("{header}{row}").as_bytes()).is_ok());
        assert!(parse(format!("{header}{row}{row}").as_bytes()).is_err());
        assert!(parse(format!("{header}{}", row.replace("https://", "http://")).as_bytes()).is_err());
        assert!(parse(b"envforge-catalog-v1 wrong-platform\n").is_err());
    }
}
