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

Only trusted local registries and projects. No sandbox, general-purpose language runtimes, publisher authentication or signed metadata yet. SHA-256 fingerprints cover payloads and dependency metadata. A trusted lock or expected digest is still required for authenticity. Payloads are flat native executables only; no shared-library or activation-script installation. No concurrent workspace mutations are supported. Child programs inherit the process environment and can access the host. The original external-backend tests are superseded by native-backend tests. See ROADMAP.md for current verification gates.


## Native bundles and repair

Create a portable bundle for the current platform with envforge pack demo=1.0.0 demo.efpkg.
The command prints the SHA-256 digest. Publish the bundle and communicate its digest via a trusted channel. Consumers can run:

    envforge import demo=1.0.0 demo.efpkg <trusted-sha256>
    envforge fetch demo=1.0.0 https://your-registry.example/demo.efpkg <trusted-sha256>

Fetch uses a trusted curl executable available on PATH for HTTPS transport, with no redirect following. Package resolution, cache, archive parsing and installation remain EnvForge's own. Cached bundles are checked against the expected digest. Fetch does not discover dependencies or package URLs automatically. Import checks the digest and validates all flat paths before publishing a package. Bundles are capped at 128 MiB and 1024 entries. No compression or nested paths. Registry versions are treated as immutable by import. Public registry/catalog and signed publisher metadata remain unfinished.

Run envforge repair explicitly to quarantine a corrupted environment and rebuild from the still-verified local registry. This is not automatic rollback after arbitrary application failures. Do not run concurrent mutations. Existing old lock files using FNV-1a must be regenerated with envforge lock after reviewing the local registry.

Version ranges accept * or comma-separated comparisons such as >=1.0.0,<2.0.0; no prerelease, caret, tilde or OR syntax. The solver selects the highest compatible numeric version via bounded backtracking. Locked execution pins previously chosen versions even if newer versions become available.
