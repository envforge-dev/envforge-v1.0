# Catalog freshness in EnvForge V1

Protected fetch requires a detached RSA PKCS#1 v1.5 SHA-256 signature over
the exact catalog bytes, an enrolled publisher key, a trusted sequence
checkpoint, and an unexpired catalog. Use a trusted host clock. The catalog
envelope version is independent of the EnvForge product version.

## Publish and enroll

A publisher signs the following format. Expiration is integer UTC Unix
seconds and is exclusive. Sequence starts at 1 and increases whenever any
signed byte changes, including when renewing expiration.

```text
envforge-catalog-v2 linux-x86_64
repository example.tools
sequence 42
expires 1795996800

demo 1.0.0 <64-character-sha256> https://registry.example/demo.efpkg
```

Obtain the publisher public key, current minimum sequence, and optional
catalog SHA-256 from a trusted channel. Enroll the repository for the local
platform, then use protected fetch for one or more package versions.

```sh
envforge catalog-enroll example.tools publisher.pub 42
envforge fetch-signed-protected example.tools catalog.txt catalog.sig publisher.pub demo=1.0.0
envforge catalog-rotate example.tools publisher.pub new-publisher.pub 50
```

An optional catalog digest after the sequence pins the exact checkpoint
catalog, including at initial enrollment or rotation. Enrollment cannot
replace an existing profile. Rotation requires the currently enrolled public
key, a distinct replacement key, and a trusted sequence above the recorded
high-water mark. Rotated-out keys cannot authorize legacy fetches in the
same trust store. A key shared with another existing protected profile
remains valid for that profile until it is separately rotated.

## Enforcement and recovery

Policy defaults to `~/.envforge-trust` on Unix and
`%USERPROFILE%\.envforge-trust` on Windows. An operator can set
`ENVFORGE_TRUST_DIR` to an absolute path outside the workspace. Its parent
must exist. Initial enrollment creates the trust directory. Protect the
directory and its ancestors with user-only write access and use one
consistent configuration. Unix checks the trust directory for group or
world write permissions.

The policy keys profiles by repository and platform and records the
canonical public-key fingerprint, highest sequence, and digest of the
accepted catalog. Equal sequence and identical bytes allow retry while
unexpired. Lower sequences and equal-sequence changes fail closed. Updates
are synced and atomically replaced. A process lock on the policy is held
from authorization through registry publication. The same checks apply to
cache hits. Expiration is rechecked before publishing each new package.

After an accepted catalog advances the sequence, later download or import
failure leaves the checkpoint advanced. Retry the same catalog while it is
valid or use a newer one. Keep a trusted policy backup and restore state
with a current authenticated checkpoint if the policy is lost. A missing
or corrupt policy in an existing trust directory fails closed. Protected
fetch also fails when the entire trust directory is missing. Re-enrollment
after loss needs a checkpoint obtained through a trusted channel.

The existing `fetch-signed` and `fetch-signed-many` commands support
`envforge-catalog-v1` with 2048–4096-bit RSA keys for unenrolled publishers.
Legacy catalogs have no expiration or sequence protection. The active trust
store blocks legacy fetch for enrolled or rotated-out keys. A deployment
requiring freshness should use the protected command and a consistent
operator-managed trust directory.

Rollback protection is per trust store. Restoring an old policy, changing
the policy location, or rolling back the host clock can undermine freshness.
Catalog sequence does not constrain individual package versions inside a
new catalog. Existing digest-pinned capsules keep their offline behavior.
