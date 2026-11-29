# EnvForge v0.1.0 release candidate

EnvForge manages locked environments made of trusted native packages. V1
supports platform-specific local registries, SHA-256-pinned downloads,
protected publisher catalogs, and digest-pinned capsules for offline transfer.

## Upgrade notes

- EnvForge accepts RSA publisher keys from 2048 to 4096 bits. Replace smaller
  publisher keys through a trusted distribution channel.
- Migrate protected publishers with `catalog-enroll` and
  `fetch-signed-protected`. Legacy signed catalogs still work for unenrolled
  publisher keys. Back up the operator-managed catalog trust policy.
- The engine creates persistent lock files for workspace coordination and
  capsule publication. Keep those files in place while operations may be
  active. Lock contention fails with a retryable message.
- Existing V1 manifests, lockfiles, bundles, and capsules retain their
  formats. Lock, install, and offline restore keep their previous entry points.
- Unix installs check file permissions during verification. Run
  `envforge repair` if an installed generation reports permission drift.
- Import rejects oversized dependency metadata and runtime trees before
  publishing. The resolver can try a smaller closure when a candidate would
  exceed the 128-package limit.

See [README](README.md) for supported workflows, [Security](SECURITY.md) for
trust and interruption boundaries, and [Benchmarks](BENCHMARKS.md) for local
methodology and results. EnvForge is intended for trusted, native,
platform-specific tools. Language ecosystem importers, process isolation, and
Internet-scale dependency resolution are outside the V1 scope.

## Native platform builds

All four native release builds and uploads passed. The release archives are
workflow artifacts, not published GitHub Release assets:

| Platform | Archive | SHA-256 | Artifact |
| --- | --- | --- | --- |
| Linux x86_64 | `envforge-v0.1.0-linux-x86_64.tar.gz` | `24e9a9e84a12fe36e9dd02f5309bc6e12f982c9da1cdf88e0d58b5c35cc325b8` | [Download](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46235527852/artifacts/15300110526) |
| Windows x86_64 | `envforge-v0.1.0-windows-x86_64.zip` | `e6aac915a1736a7ca1913591372879556c332064ef936e71758225bbc91c1963` | [Download](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46235527852/artifacts/15300051396) |
| macOS Apple Silicon (arm64) | `envforge-v0.1.0-macos-aarch64.tar.gz` | `9d7d839ab726020d0bb3d9c597ea666393daea4a5aefbbb65b7187d71ac3f81b` | [Download](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46235527852/artifacts/15299374516) |
| macOS Intel (x86_64) | `envforge-v0.1.0-macos-x86_64.tar.gz` | `07ec95106d6b1fd8ad1c920fb0ba6b7710e5fd3c0b25249018d2dee4f76a4033` | [Download](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46238049922/artifacts/15300609251) |

Each archive has a sibling `.sha256` file. The values above are SHA-256
digests of the archive files, independently recomputed after downloading all
four artifacts. Each archive contains the native executable, the Apache 2.0
`LICENSE`, and target-specific `THIRD_PARTY_NOTICES.txt`. All executable
architectures, archive member lists, licenses, and target labels in the notices
were independently checked. The Intel macOS binary is x86_64-only and supports
macOS 10.13 or later.

## Verification

- Release workflow [46235527852](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46235527852)
  built and uploaded Linux x86_64, Windows x86_64, and macOS Apple Silicon.
- Intel-only workflow
  [46238049922](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46238049922)
  passed native Rust tests, binary architecture and minimum-version checks,
  release binary quick-start tests, version verification, packaging, and upload
  on `macos-15-intel`.
- Native CI
  [46232873426](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46232873426)
  passed tests, builds, and source-installer smoke tests on Linux, Windows, and
  macOS. Its source code is identical to this release candidate; later changes
  were limited to release workflow and documentation.
- Windows x86_64 and macOS Apple Silicon release-archive smoke tests both
  passed in [run 46243421058](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46243421058).
  The native runners downloaded the existing archives, verified their
  checksums, executable architectures and `envforge 0.1.0` version, and
  confirmed the packaged Apache 2.0 license and third-party notices.
- On both platforms, the release executable passed initialization,
  dependency resolution, locking, installation, doctor, exec and start tests.
  Capsule export and offline restoration into a fresh workspace also passed;
  doctor, exec and start succeeded from each restored environment.
- The downloaded Linux archive executable was run locally through `--version`,
  `init`, the documented quick start, `doctor`, `exec`, and `start`. The
  downloaded Intel archive was previously exercised through its native
  quick-start workflow.

All four release platforms are therefore validated: Linux x86_64, Windows
x86_64, macOS Apple Silicon (arm64), and macOS Intel (x86_64). Linux and Intel
macOS archive quick starts were run on their respective native environments;
Windows and Apple Silicon archive checks and capsule-restoration tests passed
on their respective native runners. The earlier failed smoke attempt
[46242504379](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46242504379)
stopped at artifact download after the repository rename and did not reach
tests; it was superseded by successful run 46243421058.

The three artifacts from run 46235527852 and the Intel artifact from run
46238049922 are retained until December 29, 2026. No GitHub Release or public
download page has been created. Repository privacy cleanup and explicit
publication approval remain pending; see [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md).

The Linux TLS fixture coverage is platform-specific; passing the native matrix
does not imply identical TLS fixture coverage on all systems. See
[BENCHMARKS.md](BENCHMARKS.md), [BENCHMARKS_SCALE.md](BENCHMARKS_SCALE.md),
and the checked-in raw result files for local measurements and their
limitations. See [SECURITY-REVIEW.md](SECURITY-REVIEW.md) for the current
privacy-review status.
