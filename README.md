# EnvForge V1 — independent native backend

Private V1 repository. EnvForge no longer delegates to Pixi or requires it to be installed. This is an early independent package manager, not yet a general-purpose replacement for mature package ecosystems.

## Supported workflow

Build with stable Rust:

    cargo test --locked
    cargo install --path . --locked

In a new workspace:

    envforge init
    envforge add demo=1.0.0
    envforge plan
    envforge lock
    envforge install
    envforge doctor
    envforge exec demo --version

Before adding demo, populate the workspace's trusted local registry:

    registry/<os>-<arch>/demo/1.0.0/deps.txt
    registry/<os>-<arch>/demo/1.0.0/bin/demo

Use the Rust target OS and architecture names (for example linux-x86_64, macos-aarch64, windows-x86_64); use demo.exe for a Windows executable. deps.txt is required; leave it empty or put one name=1.2.3 requirement per line. Copy a trusted, platform-compatible executable into bin. This is a local package format, not a Conda or PyPI package importer.

envforge.toml supports a single dependencies table with quoted three-part numeric versions, '*' or comma-separated comparator ranges (e.g. >=1.0.0,<2.0.0). envforge.lock records platform, direct/transitive versions and payload fingerprints deterministically. add/remove edit the manifest; lock is an explicit separate step. Installation and execution reject stale locks. An environment generation is staged before publishing. The registry must remain available for locked validation and execution. Old generations are not automatically deleted.

## Trust and limitations

Only trusted local registries and projects. No sandbox, general-purpose language runtimes, automatic public registry discovery or a bundled trust store. SHA-256 fingerprints cover payloads and dependency metadata. A trusted lock or expected digest is still required for authenticity. Payloads are flat native executables only; no shared-library or activation-script installation. No concurrent workspace mutations are supported. Child programs inherit the process environment and can access the host. The original external-backend tests are superseded by native-backend tests. See ROADMAP.md for current verification gates.


## Native bundles and repair

Create a portable bundle for the current platform with envforge pack demo=1.0.0 demo.efpkg.
The command prints the SHA-256 digest. Publish the bundle and communicate its digest via a trusted channel. Consumers can run:

    envforge import demo=1.0.0 demo.efpkg <trusted-sha256>
    envforge fetch demo=1.0.0 https://your-registry.example/demo.efpkg <trusted-sha256>

Fetch uses a trusted curl executable available on PATH for HTTPS transport, with no redirect following. Package resolution, cache, archive parsing and installation remain EnvForge's own. Cached bundles are checked against the expected digest. Fetch does not discover dependencies or package URLs automatically. Import checks the digest and validates all flat paths before publishing a package. Bundles are capped at 128 MiB and 1024 entries. No compression or nested paths. Registry versions are treated as immutable by import. A detached signed catalog can authenticate the package URL and digest against an explicitly trusted publisher key; see below.

Run envforge repair explicitly to quarantine a corrupted environment and rebuild from the still-verified local registry. This is not automatic rollback after arbitrary application failures. Do not run concurrent mutations. Existing old lock files using FNV-1a must be regenerated with envforge lock after reviewing the local registry.

Version ranges accept * or comma-separated comparisons such as >=1.0.0,<2.0.0; no prerelease, caret, tilde or OR syntax. The solver selects the highest compatible numeric version via bounded backtracking. Locked execution pins previously chosen versions even if newer versions become available.


## Signed catalog and runtime example

For trusted publishers, create a UTF-8 catalog with an exact platform header
and one line per package (name, version, lowercase SHA-256, HTTPS URL):

    envforge-catalog-v1 linux-x86_64
    node 22.0.0 <64-character-sha256> https://registry.example/node.efpkg

The above is an illustrative entry, not a hosted package. Use the actual version,
URL and digest emitted by your packaging workflow. Generate and protect a signing
key outside the repository; distribute its public key through a trusted channel.
For example, a publisher can sign a catalog with:

    openssl dgst -sha256 -sign publisher.key -out catalog.sig catalog.txt

Consumers explicitly supply the trusted public key:

    envforge fetch-signed catalog.txt catalog.sig publisher.pub node=22.0.0

The catalog signature is checked before any download, including cache reuse.
OpenSSL is used solely for detached signature verification, and curl for TLS
transport. Neither is a package-management backend. Signed catalogs authenticate
only the selected package URL and digest, not the trustworthiness of its code.
There is no automatic key discovery, revocation, expiry, downgrade prevention
or enforcement on manually imported local packages. Do not reuse untrusted keys.
Private publisher keys must never be committed.

The Linux CI integration packages the runner's installed Node.js executable,
serves it through a real localhost TLS server with a temporary trusted certificate,
verifies a publisher signature, tests offline cache restoration, executes actual
JavaScript and compares locks across workspaces. This demonstrates a real flat
runtime executable, not support for arbitrary Python/Conda distributions, npm
packages or runtimes requiring nested directories. Such ecosystem coverage is
outside this initial native format. The catalog, runtime and TLS tests require
Python 3, Node.js, curl and OpenSSL in the Linux CI runner.


## Environment Capsules — portable verified workspaces

A capsule is a deterministic, platform-specific file containing the complete
locked native package closure, canonical dependency manifest and lock.
It excludes unrelated source files, manifest comments, environment files,
cache and credentials; packages themselves must still be reviewed for secrets.
No network, curl, OpenSSL or external registry is required to restore a capsule.

    envforge capsule-export team.efcap
    envforge capsule-restore team.efcap <trusted-sha256> ./new-workspace

Export prints a SHA-256 digest; share that digest through a trusted channel.
Restore requires a new directory under an existing parent. It validates the
digest, record names, platform, package closure and lock, installs in a staging
directory and publishes only after successful validation. It never intentionally
overwrites an existing project. Use matching OS and CPU architecture, compatible
host ABI and trusted package payloads. The capsule is not a sandbox, encrypted
backup, OS image or application-source bundle. Cap: 256 MiB, 128 packages,
128 MiB per package. No concurrent mutation support or guarantee of recovery
after power loss. Existing registry metadata is still needed for export.
