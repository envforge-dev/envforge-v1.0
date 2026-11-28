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

Only trusted local registries and projects. No sandbox, remote downloads, archive extraction, general-purpose language runtimes, authentication, signed metadata yet. SHA-256 fingerprints cover payloads and dependency metadata. A trusted lock or expected digest is still required for authenticity. Payloads are flat native executables only; no shared-library or activation-script installation. No concurrent workspace mutations are supported. Child programs inherit the process environment and can access the host. The original external-backend tests are superseded by native-backend tests. See ROADMAP.md for current verification gates.
