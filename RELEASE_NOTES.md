# EnvForge V1 release candidate

EnvForge manages locked environments made of trusted native packages.
The release supports platform-specific local registries, SHA-256-pinned
downloads, protected publisher catalogs, and digest-pinned capsules for
offline transfer.

## Upgrade notes

- EnvForge accepts RSA publisher keys from 2048 to 4096 bits. Replace
  smaller publisher keys through a trusted distribution channel.
- Migrate protected publishers with `catalog-enroll` and
  `fetch-signed-protected`. Legacy signed catalogs still work for unenrolled
  publisher keys. Back up the operator-managed catalog trust policy.
- The engine creates persistent lock files for workspace coordination and
  capsule publication. Keep those files in place while operations may be
  active. Lock contention fails with a retryable message.
- Existing V1 manifests, lockfiles, bundles, and capsules retain their
  formats. Lock, install and offline restore keep their previous entry points.
- Unix installs now check file permissions during verification. Run
  `envforge repair` if an installed generation reports permission drift.
- Import rejects oversized dependency metadata and runtime trees before
  publishing. The resolver can try a smaller closure when a candidate
  would exceed the 128-package limit.

See [README](README.md) for supported workflows, [Security](SECURITY.md)
for trust and interruption boundaries, and [Benchmarks](BENCHMARKS.md) for
local methodology and results. EnvForge is intended for trusted, native,
platform-specific tools. Language ecosystem importers, process isolation,
and Internet-scale dependency resolution are outside the V1 scope.

## Platform verification

The latest recorded native CI run before this release-preparation change
completed successfully on November 29, 2026:

- Linux (`ubuntu-latest`): tests, release build, and Unix source-installer
  smoke test passed.
- macOS (`macos-latest`): tests, release build, and Unix source-installer
  smoke test passed.
- Windows (`windows-latest`): tests, release build, and Windows source-installer
  smoke test passed.

Run: [CI #46215931824](https://github.com/envforge-dev/envforge/actions/runs/46215931824).
It verifies the native test/build/install workflows for the source tree before
the identity rewrite and release-preparation changes, not the current release
candidate.
Rerun CI on the final release candidate before tagging. The Linux TLS fixture
coverage is platform-specific; passing the matrix does not imply identical
TLS fixture coverage on all three systems.

The release binary workflow in `.github/workflows/release-build.yml` is
manual-only and uploads checksummed build artifacts. It has not been run;
the release binaries and their checksums are therefore not yet verified or
available for download. It does not publish a GitHub Release.

On Linux, the source installer and quick-start were tested from an isolated
Cargo cache and fresh workspace. Formatting, strict Clippy, and all 37 Rust
tests passed, including the TLS integration tests. Windows and macOS clean
quick-start and release-artifact tests remain pending.

The release archive builder includes the project license and the license/notice
texts for the dependencies selected for each native target. Review details are
in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

For V1 performance measurements and their workload limitations, see
[BENCHMARKS.md](BENCHMARKS.md), [BENCHMARKS_SCALE.md](BENCHMARKS_SCALE.md),
and the checked-in raw result files. Benchmark results are local measurements,
not cross-platform performance claims. See [SECURITY-REVIEW.md](SECURITY-REVIEW.md)
for the sanitized history audit and identity-metadata remediation.
