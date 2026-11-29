# EnvForge V1 — independent backend release checklist

Exclusively V1 in this private repository. No Pixi backend or libraries, and no V2 development.
Do not claim general ecosystem parity or security isolation.

## Implementation
- [x] Own manifest, platform-specific SHA-256 lock and native local registry
- [x] Bounded native exact/comparator-range solver, transitive conflict detection and lock pins
- [x] Staged native install, locked execution, collision and drift checks
- [x] Own bounded portable bundle format, safe extraction, SHA-256 verification, HTTPS transport and offline cache
- [x] Verified staging before repair quarantine, with rollback on publish failure
- [x] Detached signed catalog verification against an explicitly trusted publisher key
- [x] Linux end-to-end test source for real TLS, signature rejection, offline cache, Node.js execution and reproducible locks
- [x] Document trust boundaries and supported package format

## Verification
- [x] Previous native backend (a298da7) passed Windows, macOS and Linux CI: https://github.com/staybrokerhelp-web/envforge/actions/runs/46176974256
- [x] Consolidated signed-catalog implementation CI succeeded on all three platforms at cecb8f6: https://github.com/staybrokerhelp-web/envforge/actions/runs/46177435529
- [x] Implement deterministic full-environment capsules, digest-pinned offline restore into a new workspace, and native/Node.js regression source
- [x] Capsule CI passed at c01621a: https://github.com/staybrokerhelp-web/envforge/actions/runs/46177746176
- [x] Implement bounded nested runtime trees, portable path checks, locked start, source install scripts and Linux CPython integration test
- [x] Nested runtime and CPython CI passed at 84feee6: https://github.com/staybrokerhelp-web/envforge/actions/runs/46178576621
- [x] Replace Python test orchestration and setup with Rust integration tests; compile and package an actual Rust executable with nested resources; retain signed TLS, offline cache and Node.js coverage.
- [x] Rust-only CI passed at de8d99b: https://github.com/staybrokerhelp-web/envforge/actions/runs/46178889693
- [x] Implement opt-in digest-addressed shared download cache, streaming integrity verification, bounded parallel signed package download and offline cache regression source.
- [x] Use reqwest with rustls for HTTPS-only download and the Rust rsa crate for detached catalog verification.
- [x] Add local regression coverage for certificate and hostname validation, redirects, size limits, retries, corrupt bodies, batch failures and repair staging failures.
- [x] Pass all 26 tests with real TLS enabled, strict Clippy, formatting checks and the locked release build in a Linux Codespace.
- [x] Require RSA publisher keys of at least 2048 bits and reject blocking special-file input for custom CA bundles.
- [x] Design signed expiration and rollback protection with explicit legacy migration. See [Catalog freshness](CATALOG_FRESHNESS.md).
- [x] Verify comparable 10-, 50-, and 100-package workloads and document the EnvForge limit at 500 packages. See [Scaling benchmark](BENCHMARKS_SCALE.md).
- [x] Pass all 29 tests with real TLS enabled, strict Clippy, and the locked release build after the RSA and custom CA hardening.
- [x] Implement protected freshness, durable sequence checkpoints, legacy downgrade prevention and publisher-key rotation.
- [x] Coordinate workspace mutations and batch publication with local interprocess locks.
- [x] Pass all 32 Linux tests with TLS enabled, strict Clippy, formatting checks, the locked release build and the source installer smoke test on the release candidate.
- [x] Verify the default Linux release meets the 10 MiB size target and record symbol-stripping and Thin LTO measurements.
- [x] Pass all 37 Linux tests with real TLS enabled, strict Clippy, formatting, and the locked release build after the final V1 fixes.
- [x] Reproduce the branching-graph comparison through the 128-package limit on the final Linux executable. See [Benchmarks](BENCHMARKS.md).
- [x] Cross-check all targets for Windows x86-64 GNU with warnings denied.
- [ ] Verify the final V1 build and source installers on native Windows and macOS.

## Scope and limits
This is a first independent package manager for trusted native executable and nested runtime
bundles, with exact and comparator ranges. It does not provide a public package
registry, automated catalog dependency discovery, arbitrary language ecosystem
compatibility, prerelease resolution, publisher key discovery, cross-host
trust state or crash-proof recovery. Native
processes are not sandboxed. A real Node.js executable is used in Linux CI to
validate the practical runtime workflow; other runtime support must be assessed
individually. No performance superiority claims or prebuilt signed installers. Source installation scripts are included.
Future major iterations require separate private repositories.

The engine and active test orchestration are Rust-first. Python is an optional managed runtime, not a build dependency. The previously verified real CPython regression is no longer a required CI test; current Rust CI covers nested runtime files and actual Rust/Node execution. OpenSSL is used by Linux integration fixtures and can still be used by publishers to sign catalogs.

TLS and detached signature verification run in process. Shared storage deduplicates downloaded bundles. The environment engine keeps independent installed payloads, and direct external changes and crash-proof recovery remain outside V1.
