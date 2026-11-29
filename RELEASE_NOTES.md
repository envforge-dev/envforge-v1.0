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

Linux x86-64 is the local verification platform. The source installer was
exercised offline with the locked dependency cache. Its installed binary
matched the locked release build byte for byte. The default optimized
Linux executable is 5,550,720 bytes (5.29 MiB).

All 37 Linux tests passed with real TLS enabled. Formatting, strict Clippy,
the locked release build, and whitespace checks also passed.

All targets in the Windows x86-64 GNU cross-check compiled with warnings
denied. The macOS x86-64 cross-check was blocked by missing SDK headers
for the TLS dependency. Native Windows and macOS runtime and installer
verification remain release gates.
