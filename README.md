# EnvForge

EnvForge creates reproducible, platform-specific environments from trusted
native packages. It resolves a local registry, records exact versions and
SHA-256 fingerprints in a lock file, installs a verified environment, and can
export a digest-pinned capsule for offline transfer.

EnvForge V1 is designed for developers and operators who want a small,
auditable tool for managing native runtimes. It is not a package-ecosystem
importer or a process sandbox.

## What it does

- Resolves dependencies from a local, platform-specific registry and keeps
  resolution separate from the explicit lock and install steps.
- Verifies payloads against a trusted lock or digest, and stages environment
  generations before publishing them.
- Imports and fetches bounded native bundles; optionally authenticates package
  URLs and digests using signed publisher catalogs.
- Exports and restores locked package closures as digest-pinned offline
  capsules.
- Provides `start`, `exec`, `doctor`, and `repair` workflows for installed
  environments.

V1 supports up to 128 packages per environment. Packages contain native
executables and regular files under `lib/`, `share/`, and `include/`; there are
no install hooks, links, automatic runtime downloads, or public registry
discovery.

## Quick start

You need stable Rust and Cargo. The example also uses `rustc` to build a tiny
native package for your current platform. From an EnvForge source checkout,
install the CLI:

```sh
cargo install --locked --path .
export ENVFORGE_SOURCE="$PWD"
mkdir -p "$HOME/envforge-quickstart"
cd "$HOME/envforge-quickstart"
envforge init
sh "$ENVFORGE_SOURCE/examples/quickstart/prepare.sh"
envforge add hello=1.0.0
envforge lock
envforge install
envforge doctor
envforge exec hello --version
envforge exec hello
```

Expected output from the last two commands:

```text
hello 1.0.0
Hello from a locked EnvForge environment!
```

On Windows PowerShell, from the source checkout:

```powershell
cargo install --locked --path .
$env:ENVFORGE_SOURCE = (Get-Location).Path
$workspace = Join-Path $HOME "envforge-quickstart"
New-Item -ItemType Directory -Force $workspace | Out-Null
Set-Location $workspace
envforge init
& "$env:ENVFORGE_SOURCE\examples\quickstart\prepare.ps1"
envforge add hello=1.0.0
envforge lock
envforge install
envforge doctor
envforge exec hello --version
envforge exec hello
```

The preparation script builds the example into a local registry for the
current OS and architecture. The package is deliberately local and contains no
external dependencies or downloads. See [examples/quickstart](examples/quickstart)
for the source and scripts.

## Installation

With stable Rust and Cargo, install from a source checkout:

```sh
cargo install --locked --path .
```

Alternatively, run `sh scripts/install.sh [destination]` on Linux or macOS,
or `powershell -File scripts/install.ps1 [-Destination path]` on Windows.
These scripts install to a user-owned directory and do not require
administrator access. Release archives are prepared by the manual workflow,
but are not yet published; see [RELEASE_NOTES.md](RELEASE_NOTES.md) and
[RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md).

On macOS, use the native archive for your Mac: Intel (x86_64) uses
`envforge-v0.1.0-macos-x86_64` and supports macOS 10.13 or later; Apple Silicon
(arm64) uses `envforge-v0.1.0-macos-aarch64`. Linux x86_64 and Windows x86_64
archives are also available as workflow artifacts. All four native archives
passed checksum, architecture, packaged license/notices, and native
quick-start checks; Windows and Apple Silicon also passed offline capsule
restoration and execution checks. See [release notes](RELEASE_NOTES.md) for
artifact links and verification details. These remain workflow artifacts,
not published GitHub release downloads.

## Package and lock model

The registry is a trusted local directory with one package directory per
platform, name, and version:

```text
registry/<os>-<arch>/<name>/<version>/
├── deps.txt
└── bin/
```

For example, `registry/linux-x86_64/hello/1.0.0/`. `deps.txt` is required; it
may be empty or contain one `name=version-or-range` requirement per line.
Executables go under `bin/`; runtime files may also be placed in `lib/`,
`share/`, and `include/`. Use `hello.exe` for a Windows executable.

`envforge.toml` has a single `[dependencies]` table. Version constraints use
numeric three-part versions, `*`, or comma-separated comparisons such as
`>=1.0.0,<2.0.0`. There is no prerelease, caret, tilde, or OR syntax. `add`
and `remove` edit the manifest; `lock` explicitly resolves and writes the
platform-specific closure and payload fingerprints. A stale lock is rejected
until regenerated and reviewed. Keep the local registry available for locked
validation and execution.

Common commands:

```text
envforge plan
envforge lock
envforge install
envforge doctor
envforge exec <program> [args...]
envforge start [program [args...]]
envforge repair
envforge pack <name>=<version> <output.efpkg>
envforge import <name>=<version> <bundle.efpkg> <trusted-sha256>
envforge capsule-export <output.efcap>
envforge capsule-restore <capsule.efcap> <trusted-sha256> <new-directory>
```

See `envforge help` for the complete command list.

## Security and trust

EnvForge verifies bytes against a trusted lock, expected digest, or explicitly
trusted publisher key; a digest alone does not establish who published a
package. Signed catalogs can bind package versions, HTTPS URLs, and digests to
publisher keys. Protected catalog mode adds signed expiry and sequence
checkpoints. See [CATALOG_FRESHNESS.md](CATALOG_FRESHNESS.md) for enrollment
and rotation.

Use trusted registries, workspaces, caches, and publisher keys. Installed
programs run with the caller's privileges, inherit the host environment, and
can access the host. EnvForge does not sandbox child processes. Filesystem
checks assume trusted local directory ownership and do not defend against an
attacker who can concurrently replace trusted ancestor directories. Review
packages before execution. For private vulnerability reporting, see
[SECURITY.md](SECURITY.md).

## Platform support

Native tests, builds, and source-installer checks passed on Linux, Windows,
and macOS in [CI run 46232873426](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46232873426).
Release archives for Linux x86_64, Windows x86_64, macOS Apple Silicon, and
macOS Intel were verified; native archive lifecycle checks passed for all four
platforms. The Windows and Apple Silicon capsule export/restore tests passed
on native runners in [smoke-test run 46243421058](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46243421058).
Linux-specific integration fixtures provide additional TLS coverage. Real
CPython runtime support is optional and is not currently verified on Windows
or macOS.

## Benchmarks

These are local measurements, not universal performance claims. The final V1
comparison used synthetic dependency graphs on one Linux Codespace; compressed
source timings use a benchmark-only EnvForge adapter, while Pixi uses its
native archive path.

| Packages | Resolve, EnvForge / Pixi (ms) | Unpacked install, EnvForge / Pixi (ms) | Compressed source, EnvForge + adapter / Pixi (ms) |
|---:|---:|---:|---:|
| 10 | 9.73 / 35.74 | 9.78 / 63.29 | 97.17 / 90.56 |
| 50 | 16.49 / 50.77 | 23.40 / 181.22 | 424.29 / 314.24 |
| 100 | 27.40 / 42.75 | 39.41 / 307.82 | 792.37 / 574.00 |
| 128 | 32.03 / 47.04 | 50.46 / 370.02 | 995.59 / 727.51 |

Each value is a median of ten trials per tool and workload. The graph is
synthetic, the run used one host, and compressed-source paths are not
equivalent implementations. Cold network performance and real public
ecosystem workloads were not measured. The 500-package Pixi fixture exceeds
EnvForge's 128-package limit and is not a like-for-like comparison. Reproduction
steps, host details, other workloads, and limitations are in
[BENCHMARKS.md](BENCHMARKS.md), [BENCHMARKS_SCALE.md](BENCHMARKS_SCALE.md),
and [BENCHMARKS_V1.json](BENCHMARKS_V1.json).

## Contributing and release

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, tests, and pull request
guidance. Read [CHANGELOG.md](CHANGELOG.md) and [RELEASE_NOTES.md](RELEASE_NOTES.md)
for V1 details. The release archives are not published yet; the
[v0.1.0 checklist](RELEASE_CHECKLIST.md) records the remaining privacy and
publication approval gates. EnvForge is licensed under the
[Apache License 2.0](LICENSE). Third-party licenses and notices are reviewed
in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and included in release
archives.
