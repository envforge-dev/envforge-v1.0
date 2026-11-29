//! Local publisher policy for signed catalog enrollment and monotonic checkpoints.
use crate::{atomic_write, directory, local, platform, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const POLICY: &str = "catalog-policy";
const MAX_POLICY: u64 = 1024 * 1024;
const MAX_PROFILES: usize = 1024;

pub struct Metadata<'a> {
    pub repository: &'a str,
    pub sequence: u64,
    pub expires: u64,
}

impl Metadata<'_> {
    pub fn check_expiry(&self) -> Result<()> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        if now >= self.expires {
            return Err("signed catalog has expired; obtain a fresh catalog".into());
        }
        Ok(())
    }
}

pub fn repository_ok(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && name.split('.').all(crate::name_ok)
}

pub fn number(value: &str) -> Result<u64> {
    if value.starts_with('0') || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err("expected a canonical positive integer".into());
    }
    Ok(value.parse()?)
}

#[derive(PartialEq, Eq)]
struct Profile {
    key: String,
    sequence: u64,
    digest: String,
}

#[derive(Default)]
struct Policy {
    profiles: BTreeMap<(String, String), Profile>,
    retired: BTreeSet<String>,
}

fn trust_directory(dir: &Path) -> Result<()> {
    directory(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if fs::symlink_metadata(dir)?.permissions().mode() & 0o022 != 0 {
            return Err("publisher trust directory is writable by other users".into());
        }
    }
    Ok(())
}

fn trust_dir() -> Result<Option<PathBuf>> {
    if let Some(dir) = env::var_os("ENVFORGE_TRUST_DIR") {
        let dir = PathBuf::from(dir);
        if !dir.is_absolute() || dir.file_name().is_none() {
            return Err("ENVFORGE_TRUST_DIR must be an absolute, named directory".into());
        }
        return Ok(Some(dir));
    }
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    Ok(home
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(".envforge-trust")))
}

fn location(root: &Path) -> Result<Option<PathBuf>> {
    let Some(path) = trust_dir()? else {
        return Ok(None);
    };
    let parent = match path
        .parent()
        .ok_or("trust directory requires a parent")?
        .canonicalize()
    {
        Ok(parent) => parent,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Some(path)),
        Err(error) => return Err(error.into()),
    };
    let path = parent.join(path.file_name().ok_or("trust directory requires a name")?);
    if root.join(crate::MANIFEST).exists() && path.starts_with(root.canonicalize()?) {
        return Err("publisher trust directory must be outside the workspace".into());
    }
    Ok(Some(path))
}

fn load(dir: &Path) -> Result<Policy> {
    let bytes = local::bounded(&dir.join(POLICY), MAX_POLICY)
        .map_err(|e| format!("cannot read publisher trust policy: {e}"))?;
    let mut lines = std::str::from_utf8(&bytes)?.lines();
    if lines.next() != Some("envforge-catalog-policy-v1") {
        return Err("invalid publisher trust policy header".into());
    }
    let mut policy = Policy::default();
    for line in lines {
        if let Some(key) = line.strip_prefix("retired ") {
            if !crate::bundle::valid_digest(key)
                || !policy.retired.insert(key.into())
                || policy.retired.len() > MAX_PROFILES
            {
                return Err("invalid or excessive retired publisher keys".into());
            }
            continue;
        }
        let mut fields = line.split(' ');
        let (Some(target), Some(repository), Some(key), Some(sequence), Some(digest), None) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            return Err("invalid publisher trust policy row".into());
        };
        if !repository_ok(repository)
            || !crate::bundle::valid_digest(key)
            || (digest != "-" && !crate::bundle::valid_digest(digest))
        {
            return Err("invalid publisher trust policy row".into());
        }
        if policy
            .profiles
            .insert(
                (target.into(), repository.into()),
                Profile {
                    key: key.into(),
                    sequence: number(sequence)?,
                    digest: digest.into(),
                },
            )
            .is_some()
            || policy.profiles.len() > MAX_PROFILES
        {
            return Err("duplicate or excessive publisher trust profiles".into());
        }
    }
    if policy.profiles.is_empty() {
        return Err("publisher trust policy is empty".into());
    }
    Ok(policy)
}

fn save(dir: &Path, policy: &Policy) -> Result<()> {
    use std::fmt::Write as _;
    let mut data = String::from("envforge-catalog-policy-v1\n");
    for ((target, repo), row) in &policy.profiles {
        writeln!(
            data,
            "{target} {repo} {} {} {}",
            row.key, row.sequence, row.digest
        )?;
    }
    for fingerprint in &policy.retired {
        writeln!(data, "retired {fingerprint}")?;
    }
    atomic_write(&dir.join(POLICY), data.as_bytes())?;
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    Ok(())
}

pub fn enroll(root: &Path, repo: &str, key: &str, sequence: u64, digest: &str) -> Result<()> {
    if !repository_ok(repo) || (digest != "-" && !crate::bundle::valid_digest(digest)) {
        return Err("invalid repository identifier or checkpoint digest".into());
    }
    let dir = location(root)?
        .ok_or("set ENVFORGE_TRUST_DIR to an absolute directory outside the workspace")?;
    let id = (platform(), repo.to_owned());
    let profile = Profile {
        key: key.into(),
        sequence,
        digest: digest.into(),
    };
    match fs::symlink_metadata(&dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let stage = dir.with_file_name(format!(".envforge-trust-{}", crate::nonce()));
            let builder = fs::DirBuilder::new();
            #[cfg(unix)]
            let builder = {
                use std::os::unix::fs::DirBuilderExt;
                let mut builder = builder;
                builder.mode(0o700);
                builder
            };
            builder.create(&stage)?;
            let published = save(
                &stage,
                &Policy {
                    profiles: BTreeMap::from([(id, profile)]),
                    ..Policy::default()
                },
            )
            .and_then(|()| Ok(fs::rename(&stage, &dir)?));
            if published.is_err() {
                let _ = fs::remove_dir_all(&stage);
            }
            published?;
            #[cfg(unix)]
            File::open(dir.parent().ok_or("trust directory requires a parent")?)?.sync_all()?;
            return Ok(());
        }
        Err(error) => return Err(error.into()),
        Ok(_) => trust_directory(&dir)?,
    }
    let _lock = local::lock(&dir.join("policy.lock"), false)?;
    let mut policy = load(&dir)?;
    if policy.retired.contains(key) {
        return Err("publisher key is retired".into());
    }
    if policy.profiles.contains_key(&id) {
        return Err("repository is already enrolled; refusing to replace its checkpoint".into());
    }
    if policy.profiles.len() >= MAX_PROFILES {
        return Err("too many publisher trust profiles".into());
    }
    policy.profiles.insert(id, profile);
    save(&dir, &policy)
}

/// The guard lives through registry publication. Playback checks run before
/// any cache access, and expiry is checked again by the publication callback.
pub fn authorize(
    root: &Path,
    repository: Option<&str>,
    metadata: Option<&Metadata<'_>>,
    key: &str,
    digest: &str,
) -> Result<Option<File>> {
    if repository.is_none() && metadata.is_some() {
        return Err(
            "freshness catalogs require envforge fetch-signed-protected REPOSITORY ...".into(),
        );
    }
    let dir = location(root)?;
    let dir = match dir {
        Some(dir) => match fs::symlink_metadata(&dir) {
            Ok(_) => {
                trust_directory(&dir)?;
                Some(dir)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        },
        None => None,
    };
    let Some(dir) = dir else {
        if repository.is_none() {
            return Ok(None);
        }
        return Err("publisher trust policy is missing; enroll using a trusted checkpoint".into());
    };
    let guard = local::lock(&dir.join("policy.lock"), false)?;
    let mut policy = load(&dir)?;
    let Some(repository) = repository else {
        if policy.profiles.values().any(|p| p.key == key) || policy.retired.contains(key) {
            return Err("legacy catalog refused for an enrolled or retired publisher key".into());
        }
        return Ok(Some(guard));
    };
    let metadata = metadata.ok_or("protected fetch requires a signed freshness catalog")?;
    if metadata.repository != repository {
        return Err("signed catalog repository differs from requested repository".into());
    }
    metadata.check_expiry()?;
    let profile = policy
        .profiles
        .get_mut(&(platform(), repository.into()))
        .ok_or("repository is not enrolled for this platform")?;
    if profile.key != key {
        return Err("catalog signing key does not match enrolled publisher".into());
    }
    if metadata.sequence < profile.sequence {
        return Err("signed catalog rollback: sequence is below the trusted checkpoint".into());
    }
    if metadata.sequence == profile.sequence && profile.digest != "-" && profile.digest != digest {
        return Err("signed catalog changed at the trusted sequence".into());
    }
    if metadata.sequence != profile.sequence || profile.digest == "-" {
        profile.sequence = metadata.sequence;
        profile.digest = digest.into();
        save(&dir, &policy)?;
    }
    Ok(Some(guard))
}

pub fn rotate(
    root: &Path,
    repo: &str,
    current: &str,
    replacement: &str,
    floor: u64,
    digest: &str,
) -> Result<()> {
    if !repository_ok(repo) || (digest != "-" && !crate::bundle::valid_digest(digest)) {
        return Err("invalid repository identifier or checkpoint digest".into());
    }
    let dir = location(root)?.ok_or("publisher trust directory is missing")?;
    trust_directory(&dir)?;
    let _guard = local::lock(&dir.join("policy.lock"), false)?;
    let mut policy = load(&dir)?;
    let profile = policy
        .profiles
        .get_mut(&(platform(), repo.into()))
        .ok_or("repository is not enrolled for this platform")?;
    if profile.key != current || current == replacement {
        return Err(
            "rotation requires the currently enrolled key and a distinct replacement key".into(),
        );
    }
    if floor <= profile.sequence {
        return Err("rotation checkpoint must be above the recorded sequence".into());
    }
    if policy.retired.contains(replacement) {
        return Err("replacement key is retired".into());
    }
    if policy.retired.len() >= MAX_PROFILES && !policy.retired.contains(current) {
        return Err("too many retired publisher keys".into());
    }
    policy.retired.insert(current.into());
    *profile = Profile {
        key: replacement.into(),
        sequence: floor,
        digest: digest.into(),
    };
    save(&dir, &policy)
}
