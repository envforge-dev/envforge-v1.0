# EnvForge V1 — independent native backend

EnvForge manages trusted, platform-specific native tools and runtimes. It
resolves versions from a local registry, installs a digest-locked environment,
and exports a capsule that can restore the environment offline.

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

Use trusted registries, projects, cache directories and publisher keys. SHA-256 fingerprints cover payloads and dependency metadata. Authenticity requires a trusted lock, digest or publisher key. Payloads support native executables and regular-file runtime trees under lib, share and include. An interprocess lock coordinates EnvForge workspace readers and writers. Active conflicting operations return a retryable error. Child programs inherit the process environment and can access the host. EnvForge does not provide a process sandbox, runtime acquisition or automatic public registry discovery. See [Security](SECURITY.md) for the trust boundary and [Release notes](RELEASE_NOTES.md) for migration details.


## Native bundles and repair

Create a portable bundle for the current platform with envforge pack demo=1.0.0 demo.efpkg.
The command prints the SHA-256 digest. Publish the bundle and communicate its digest via a trusted channel. Consumers can run:

    envforge import demo=1.0.0 demo.efpkg <trusted-sha256>
    envforge fetch demo=1.0.0 https://your-registry.example/demo.efpkg <trusted-sha256>

Fetch streams bundles using reqwest and rustls. It validates certificate chains and hostnames with bundled Web PKI roots, requires TLS 1.2 or later, and rejects redirects. For a private CA, set ENVFORGE_CA_BUNDLE to a trusted PEM certificate bundle. Each request has a 10-second connect timeout and a 120-second overall timeout. Timeouts, interrupted bodies and selected temporary HTTP errors get up to three attempts with short backoff. SHA-256 and the 128 MiB download limit are checked before cache publication. Cached bundles are checked against the expected digest before import. Fetch does not discover dependencies or package URLs automatically. Import checks the digest and validates all archive paths before publishing a package. Bundles are capped at 128 MiB and 8193 entries. No compression, arbitrary paths, links or special files. Registry versions are treated as immutable by import. A detached signed catalog can authenticate the package URL and digest against an explicitly trusted publisher key; see below.

Run envforge repair to stage and verify a replacement using the local registry before quarantining a corrupted environment. If publishing fails, EnvForge attempts to restore the prior directory and reports where the quarantine is if rollback also fails. Avoid direct registry edits while EnvForge is active. Existing old lock files using FNV-1a must be regenerated with envforge lock after reviewing the local registry.

Version ranges accept * or comma-separated comparisons such as >=1.0.0,<2.0.0; no prerelease, caret, tilde or OR syntax. The solver selects the highest compatible numeric version via bounded backtracking. Locked execution pins previously chosen versions even if newer versions become available.

V1 resolves up to 128 packages per environment. It accepts native bundles up
to 128 MiB and capsules up to 256 MiB. On Unix, `doctor` and locked execution
check installed file modes as well as content. Use `envforge repair` to
restore the canonical permissions and bytes from the locked registry.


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
EnvForge verifies RSA PKCS#1 v1.5 with SHA-256 in process. It accepts PEM public keys
in SubjectPublicKeyInfo and PKCS#1 format, with RSA moduli from 2048 to 4096 bits.
Publishers using smaller keys need to distribute a replacement public key through
a trusted channel and sign their catalogs again. Signed
catalogs authenticate the selected package URL and digest. Run only trusted code.
Legacy catalogs lack expiry and sequence checks. Key distribution and publisher
identity are managed by the operator. Trust decisions for manually imported
packages use their expected digests.
Private publisher keys must never be committed.

Use protected fetch to enforce signed expiration and a persistent sequence
checkpoint. Enroll the repository with a trusted publisher key and checkpoint,
then use `fetch-signed-protected`. The active trust store rejects legacy
catalogs for enrolled and rotated-out keys. [Catalog freshness guide](CATALOG_FRESHNESS.md)

Set `ENVFORGE_CA_BUNDLE` to a regular PEM file of at most 1 MiB for private
CA trust. EnvForge rejects special files and checks the opened file again.
On Unix, the open is nonblocking so a FIFO substituted after the path check
cannot stall initialization. Local filesystem I/O is separate from the
HTTPS request timeout.

Linux TLS integration uses Rust tests and requires Node.js and the OpenSSL CLI
to generate fixtures, serve the Node bundle, and verify compatibility with an
external publisher workflow. A Rust TLS fixture exercises redirects, truncated
responses, retry exhaustion, bad digests and size limits. The integration also
covers untrusted certificates, hostname mismatch, malformed and undersized
signing keys, batch download failure and offline cache reuse. Unit tests
cover oversized CA input and Unix FIFOs. Run locally with
`ENVFORGE_TEST_TLS=1 cargo test --locked` on Linux.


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
128 MiB per package. A parent-directory lock coordinates EnvForge restore
publication. Recovery after power loss is outside the V1 guarantees. Existing registry metadata is still needed for export.


## Practical runtimes and one-command start

Native packages can include regular files under bin/ (flat), lib/, share/ and
include/. Case-insensitive collisions, unsafe paths and file/directory conflicts
are rejected. No symlinks or arbitrary install hooks. Nested files are covered
by the lock and capsules. Bounds: 128 MiB per bundle, 8192 files, 16 path
components; 256 MiB per capsule. Existing flat locks stay compatible; older
EnvForge builds cannot read nested bundles.

    envforge start python app.py
    envforge start node index.js
    envforge start

With no arguments start selects a single conventional app.py, main.py, index.js
or app.js, otherwise fails with guidance. Start requires an existing valid lock
and locally available packages; it never downloads or rewrites the lock. It
installs the locked generation if needed and launches the selected executable.
A damaged generation requires explicit repair. Only execute trusted projects.

For a CPython package named python, provide a compatible interpreter in
bin/python (or bin/python.exe) and its relocatable standard library and native
libraries. Direct Python launches set PYTHONHOME to the installed generation,
clear PYTHONPATH, disable user-site packages and bytecode writes. Compatible
host ABI and dynamic libraries are still required. Previous Linux CI verified CPython execution, standard-library imports, SQLite and capsule transfer at 84feee6. Python remains an optional supported package runtime, but the active Rust-only CI does not retest real CPython. Windows/macOS real Python support is not verified. This does not implement PyPI wheels, pip/venv, npm
resolution, automatic runtime acquisition or universal portability.

## Install from this private repository

With stable Rust/Cargo installed, use cargo install --locked --path . from
a trusted clone, or sh scripts/install.sh (Unix) and
powershell -File scripts/install.ps1 (Windows). Scripts install to a
user-owned directory (optional destination argument); no administrator access
is needed. Prebuilt signed binaries are not yet published.


## Rust-first development

All EnvForge engine source and test orchestration is Rust. No Python scripts or
Python installation steps are needed to build, install or test the engine.
A cross-platform integration test compiles a standalone Rust executable with
rustc, packages its nested resources, verifies exact child exit status and
restores it offline from a capsule. Linux additionally checks a signed package
catalog, real HTTPS transfer, cache recovery and Node.js execution from Rust
tests. HTTPS transport and catalog verification run inside EnvForge. Publishers and
Linux integration fixtures can continue using OpenSSL.


## Shared package cache and signed batch downloads

By default verified downloaded bundles are cached under the current project's
.envforge/cache. To opt into reuse across projects, set ENVFORGE_CACHE_DIR
to an absolute, trusted, user-owned directory (its parent must exist).
The engine verifies every cache hit against its expected SHA-256 digest.
This shares downloaded bundle bytes, not installed runtime files; installed
environments and registry trees remain workspace-local. An invalid cache entry
fails closed rather than silently overwriting it. Review and remove the damaged
file before retrying. No automatic eviction or multi-user isolation is provided.

Examples on Unix:

    export ENVFORGE_CACHE_DIR="$HOME/.envforge-cache"
    envforge fetch-signed-many catalog.txt catalog.sig publisher.pub node=22.0.0 helper=1.0.0

On Windows PowerShell set $env:ENVFORGE_CACHE_DIR to an absolute directory.
Use actual package versions and a trusted signed catalog. The batch command
verifies the catalog and every requested entry before network access, rejects
duplicate requests and accepts up to 32 exact package versions. Downloads run with up to four workers sharing one HTTPS client and stream
verification with 64 KiB buffers. Import is serial and processes one bounded
bundle at a time. A failed download prevents all registry imports, but already verified
cache files remain reusable. All new packages stage successfully before publication starts. EnvForge rolls
back new publications on ordinary batch failure where the filesystem permits.
A killed process can leave a verified subset or orphan stages. Retry the same
batch to verify and complete it. The shared cache assumes trusted processes
and directory ownership. Locked
resolution looks up pinned versions directly. Start verifies the generation
once before launch. Installed payloads remain workspace-local so modifying a
registry file cannot change installed bytes through a shared hard link.

### Local V1 measurements

On one Linux Codespace, optimized builds ran nine alternating timed trials per
version after warm-up. The fixture used one locked package with a 64 MiB
payload, 4,000 other version directories, an installed generation and a
populated cache. Against the preceding EnvForge baseline (`3b514a3`), median
warm `start` fell from 354 ms to 240 ms and median offline `fetch` into an
already-populated registry fell from 648 ms to 357 ms. The fixture produced
byte-identical bundles and capsules across both builds. These timings cover
local workloads on one host. Network throughput and cold-install performance
remain unmeasured.

The [Pixi comparison](BENCHMARKS.md) and [dependency graph scaling benchmark](BENCHMARKS_SCALE.md)
include raw Hyperfine results and reproduction commands. The scaling run
compares equivalent 10-, 50-, and 100-package outputs. Pixi also completed
the 500-package fixture, which exceeds EnvForge's 128-package resolver cap.
