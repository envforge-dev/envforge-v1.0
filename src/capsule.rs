//! Portable, platform-bound, digest-pinned environment capsules.
//! Deliberately contains only manifest, lock and selected native package bundles.
use super::{
    bundle, directory, install, locked_plan, manifest_text, nonce, platform, read_regular,
    requirement, version_ok, Result, LOCK, MANIFEST, MAX_METADATA,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

const MAX: usize = 256 * 1024 * 1024;
const MAX_PACKAGES: usize = 128;
const MAGIC: &str = "ENVFORGE-CAPSULE-1";

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn append(bytes: &mut Vec<u8>, label: &str, data: &[u8]) -> Result<()> {
    let header = format!("{label} {}\n", data.len());
    if bytes
        .len()
        .saturating_add(header.len())
        .saturating_add(data.len())
        .saturating_add(1)
        > MAX
    {
        return Err("capsule exceeds 256 MiB".into());
    }
    bytes.extend_from_slice(header.as_bytes());
    bytes.extend_from_slice(data);
    bytes.push(b'\n');
    Ok(())
}

fn line<'a>(bytes: &mut &'a [u8]) -> Result<&'a str> {
    let n = bytes
        .iter()
        .take(512)
        .position(|b| *b == b'\n')
        .ok_or("invalid capsule header")?;
    let value = std::str::from_utf8(&bytes[..n])?;
    *bytes = &bytes[n + 1..];
    Ok(value)
}

struct Capsule<'a> {
    manifest: &'a [u8],
    lock: &'a [u8],
    packages: BTreeMap<String, &'a [u8]>,
}

fn decode(mut bytes: &[u8]) -> Result<Capsule<'_>> {
    if bytes.len() > MAX || line(&mut bytes)? != MAGIC || line(&mut bytes)? != platform() {
        return Err("invalid capsule format or incompatible platform".into());
    }
    let mut manifest = None;
    let mut lock = None;
    let mut packages = BTreeMap::new();
    while !bytes.is_empty() {
        let header = line(&mut bytes)?;
        let (label, len) = header.rsplit_once(' ').ok_or("invalid capsule record")?;
        let len = len.parse::<usize>()?;
        if len >= bytes.len() || bytes[len] != b'\n' {
            return Err("truncated capsule".into());
        }
        let data = &bytes[..len];
        bytes = &bytes[len + 1..];
        match label {
            "manifest" if manifest.is_none() && len as u64 <= MAX_METADATA => manifest = Some(data),
            "lock" if lock.is_none() && len as u64 <= MAX_METADATA => lock = Some(data),
            _ => {
                let spec = label
                    .strip_prefix("package ")
                    .ok_or("unexpected capsule record")?;
                let (_, version) = requirement(spec)?;
                if !version_ok(&version)
                    || packages.len() >= MAX_PACKAGES
                    || packages.insert(spec.to_owned(), data).is_some()
                {
                    return Err("invalid or duplicate capsule package".into());
                }
            }
        }
    }
    Ok(Capsule {
        manifest: manifest.ok_or("missing manifest")?,
        lock: lock.ok_or("missing lock")?,
        packages,
    })
}

pub fn export(root: &Path, output: &Path) -> Result<()> {
    let plan = locked_plan(root)?;
    if plan.packages.len() > MAX_PACKAGES {
        return Err("too many capsule packages".into());
    }
    let mut bytes = format!("{MAGIC}\n{}\n", platform()).into_bytes();
    // Re-serialize only dependency requirements, excluding comments or unrelated project data.
    append(
        &mut bytes,
        "manifest",
        manifest_text(&plan.roots).as_bytes(),
    )?;
    append(&mut bytes, "lock", plan.lock_text().as_bytes())?;
    for (name, version) in &plan.packages {
        let spec = format!("{name}={version}");
        append(
            &mut bytes,
            &format!("package {spec}"),
            &bundle::encode(root, &spec)?,
        )?;
    }
    decode(&bytes)?;
    // Confirm the source still agrees with the original lock after packaging.
    if locked_plan(root)?.lock_text() != plan.lock_text() {
        return Err("workspace changed during export".into());
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(output);
        return Err(e.into());
    }
    println!("{}", digest(&bytes));
    Ok(())
}

fn absent(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        Ok(_) => Err("restore destination already exists; choose a new directory".into()),
    }
}

fn destination(path: &Path) -> Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or("restore requires a named new directory")?;
    if name
        .to_string_lossy()
        .eq_ignore_ascii_case(".envforge-restore.lock")
    {
        return Err("reserved restore destination name".into());
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = parent.canonicalize()?;
    directory(&parent)?;
    Ok(parent.join(name))
}

pub fn restore(input: &Path, expected: &str, output: &Path) -> Result<()> {
    if !bundle::valid_digest(expected) {
        return Err("expected lowercase trusted SHA-256".into());
    }
    let bytes = crate::local::bounded(input, MAX as u64)?;
    if digest(&bytes) != expected {
        return Err("capsule SHA-256 mismatch".into());
    }
    let capsule = decode(&bytes)?;
    let dest = destination(output)?;
    let _guard = crate::local::lock(&dest.with_file_name(".envforge-restore.lock"), false)?;
    absent(&dest)?;
    // Stage next to destination; never overwrite an existing project.
    let stage = dest.with_file_name(format!(".envforge-restore-{}", nonce()));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        fs::write(stage.join(MANIFEST), capsule.manifest)?;
        fs::write(stage.join(LOCK), capsule.lock)?;
        for (spec, data) in &capsule.packages {
            bundle::import_verified_bytes(&stage, spec, data)?;
        }
        let plan = locked_plan(&stage)?;
        if plan.packages.len() != capsule.packages.len()
            || !plan
                .packages
                .iter()
                .all(|(n, v)| capsule.packages.contains_key(&format!("{n}={v}")))
        {
            return Err("capsule package set differs from locked closure".into());
        }
        if read_regular(&stage.join(MANIFEST))? != manifest_text(&plan.roots).as_bytes() {
            return Err("noncanonical capsule manifest".into());
        }
        install(&stage, &plan)?;
        absent(&dest)?;
        fs::rename(&stage, &dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    result?;
    println!("Verified environment restored to {}", dest.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_lock_records_above_the_old_capsule_limit() {
        let lock = vec![b'x'; 1024 * 1024 + 1];
        let mut bytes = format!("{MAGIC}\n{}\n", platform()).into_bytes();
        append(&mut bytes, "manifest", b"[dependencies]\n").unwrap();
        append(&mut bytes, "lock", &lock).unwrap();
        assert_eq!(decode(&bytes).unwrap().lock, lock);
    }

    #[test]
    fn rejects_invalid_capsule_records() {
        let prefix = format!("{MAGIC}\n{}\n", platform());
        for suffix in [
            "../evil 1\nx\n",
            "package ../../evil=1.0.0 1\nx\n",
            "manifest 1\nx\nmanifest 1\nx\n",
            "lock 999999999999\n",
            "package demo=* 1\nx\n",
            "manifest 0\n\n",
        ] {
            assert!(
                decode(format!("{prefix}{suffix}").as_bytes()).is_err(),
                "{suffix}"
            );
        }
    }
}
