//! Detached signatures authenticate a platform-specific package catalog against
//! a public key that the caller explicitly trusts.
use super::{bundle, freshness, local, name_ok, platform, requirement, version_ok, Result};
use rsa::{
    pkcs1::DecodeRsaPublicKey,
    pkcs1v15::{Signature, VerifyingKey},
    pkcs8::{DecodePublicKey, EncodePublicKey},
    signature::Verifier,
    traits::PublicKeyParts,
    RsaPublicKey,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const MAX_CATALOG: u64 = 1024 * 1024;

struct Catalog<'a> {
    metadata: Option<freshness::Metadata<'a>>,
    entries: BTreeMap<(&'a str, &'a str), (&'a str, &'a str)>,
}

fn parse(data: &[u8]) -> Result<Catalog<'_>> {
    let mut lines = std::str::from_utf8(data)?.lines();
    let target = platform();
    let header = lines.next().and_then(|line| line.split_once(' '));
    let metadata = match header {
        Some(("envforge-catalog-v1", p)) if p == target => None,
        Some(("envforge-catalog-v2", p)) if p == target => {
            let mut field = |prefix| {
                lines
                    .next()
                    .and_then(|line| line.strip_prefix(prefix))
                    .ok_or("invalid signed freshness metadata")
            };
            let repository = field("repository ")?;
            let sequence = freshness::number(field("sequence ")?)?;
            let expires = freshness::number(field("expires ")?)?;
            if !freshness::repository_ok(repository) || lines.next() != Some("") {
                return Err("invalid signed freshness metadata".into());
            }
            Some(freshness::Metadata {
                repository,
                sequence,
                expires,
            })
        }
        _ => return Err("catalog version or platform mismatch".into()),
    };
    let mut entries = BTreeMap::new();
    for line in lines {
        let mut fields = line.split_ascii_whitespace();
        let (Some(name), Some(version), Some(digest), Some(url), None) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            return Err("invalid signed catalog entry".into());
        };
        if !name_ok(name)
            || !version_ok(version)
            || !bundle::valid_digest(digest)
            || !bundle::valid_url(url)
        {
            return Err("invalid signed catalog entry".into());
        }
        if entries.insert((name, version), (url, digest)).is_some() || entries.len() > 4096 {
            return Err("duplicate or excessive catalog entries".into());
        }
    }
    Ok(Catalog { metadata, entries })
}

fn public_key(path: &Path) -> Result<RsaPublicKey> {
    let bytes = local::bounded(path, 65536)?;
    let pem = std::str::from_utf8(&bytes).map_err(|_| "invalid RSA public key PEM")?;
    let key = RsaPublicKey::from_public_key_pem(pem)
        .or_else(|_| RsaPublicKey::from_pkcs1_pem(pem))
        .map_err(|_| "invalid RSA public key PEM")?;
    if key.n().bits() < 2048 {
        return Err("RSA publisher key must be at least 2048 bits".into());
    }
    Ok(key)
}

fn key_digest(key: &RsaPublicKey) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(key.to_public_key_der()?.as_bytes())
    ))
}

pub fn fingerprint(path: &Path) -> Result<String> {
    key_digest(&public_key(path)?)
}

fn fetch(
    root: &Path,
    repository: Option<&str>,
    path: &Path,
    signature: &Path,
    key: &Path,
    specs: &[&str],
) -> Result<()> {
    if specs.is_empty() || specs.len() > bundle::MAX_BATCH {
        return Err("expected 1 to 32 signed package requests".into());
    }
    let data = local::bounded(path, MAX_CATALOG)?;
    let key = public_key(key)?;
    let fingerprint = key_digest(&key)?;
    let signature = local::bounded(signature, 16384)?;
    if signature.len() != key.size() {
        return Err("invalid RSA signature length".into());
    }
    let signature =
        Signature::try_from(signature.as_slice()).map_err(|_| "invalid RSA signature encoding")?;
    VerifyingKey::<Sha256>::new(key)
        .verify(&data, &signature)
        .map_err(|_| "catalog signature verification failed")?;
    let catalog = parse(&data)?;
    let mut seen = BTreeSet::new();
    let mut requests = Vec::with_capacity(specs.len());
    for &spec in specs {
        let (name, version) = requirement(spec)?;
        if !version_ok(&version) {
            return Err("signed fetch requires an exact version".into());
        }
        if !seen.insert(spec) {
            return Err("duplicate package request".into());
        }
        let &(url, digest) = catalog
            .entries
            .get(&(name.as_str(), version.as_str()))
            .ok_or("package absent from signed catalog")?;
        requests.push((spec.to_owned(), url.to_owned(), digest.to_owned()));
    }
    let digest = format!("{:x}", Sha256::digest(&data));
    let _policy = freshness::authorize(
        root,
        repository,
        catalog.metadata.as_ref(),
        &fingerprint,
        &digest,
    )?;
    let check_expiry = || match &catalog.metadata {
        Some(metadata) => metadata.check_expiry(),
        None => Ok(()),
    };
    if let [(spec, url, digest)] = requests.as_slice() {
        bundle::fetch_checked(root, spec, url, digest, check_expiry)
    } else {
        bundle::fetch_many(root, &requests, check_expiry)
    }
}

pub fn fetch_signed(
    root: &Path,
    path: &Path,
    signature: &Path,
    key: &Path,
    spec: &str,
) -> Result<()> {
    fetch(root, None, path, signature, key, &[spec])
}

pub fn fetch_signed_many(
    root: &Path,
    path: &Path,
    signature: &Path,
    key: &Path,
    specs: &[&str],
) -> Result<()> {
    fetch(root, None, path, signature, key, specs)
}

pub fn fetch_protected(
    root: &Path,
    repository: &str,
    path: &Path,
    signature: &Path,
    key: &Path,
    specs: &[&str],
) -> Result<()> {
    fetch(root, Some(repository), path, signature, key, specs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_duplicate_and_invalid_entries() {
        let header = format!("envforge-catalog-v1 {}\n", platform());
        let row = format!(
            "demo 1.0.0 {} https://example.invalid/demo.efpkg\n",
            "a".repeat(64)
        );
        assert!(parse(format!("{header}{row}").as_bytes()).is_ok());
        assert!(parse(format!("{header}{row}{row}").as_bytes()).is_err());
        assert!(
            parse(format!("{header}{}", row.replace("https://", "http://")).as_bytes()).is_err()
        );
        assert!(parse(b"envforge-catalog-v1 wrong-platform\n").is_err());
    }
}
