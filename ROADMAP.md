# EnvForge V1 — independent backend release checklist

Exclusively V1 in this private repository. No Pixi backend or libraries, and no V2 development.
Do not claim general ecosystem parity or security isolation.

## Implementation
- [x] Own manifest, platform-specific SHA-256 lock and native local registry
- [x] Bounded native exact/comparator-range solver, transitive conflict detection and lock pins
- [x] Staged native install, locked execution, collision and drift checks
- [x] Own bounded flat bundle format, safe extraction, SHA-256 verification, HTTPS transport and offline cache
- [x] Explicit repair, quarantine and rollback attempt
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
- [ ] Verify the shared cache and batch download regressions in consolidated CI.
- [ ] Inspect failures if any; do not mark V1 complete without successful final CI.

## Scope and limits
This is a first independent package manager for trusted native executable and nested runtime
bundles, with exact and comparator ranges. It does not provide a public package
registry, automated catalog dependency discovery, arbitrary language ecosystem
compatibility, prerelease resolution, publisher key
revocation/expiry, concurrent mutation safety or crash-proof recovery. Native
processes are not sandboxed. A real Node.js executable is used in Linux CI to
validate the practical runtime workflow; other runtime support must be assessed
individually. No performance superiority claims or prebuilt signed installers. Source installation scripts are included.
Future major iterations require separate private repositories.

The engine and active test orchestration are Rust-first. Python is an optional managed runtime, not a build dependency. The previously verified real CPython regression is no longer a required CI test; current Rust CI covers nested runtime files and actual Rust/Node execution. curl and OpenSSL remain transport/signature utilities, not external package manager backends.

Native in-process TLS and signature libraries remain planned. They require regenerated Cargo.lock and verified cross-platform builds; current fetch still uses curl and publisher verification still uses OpenSSL. Shared storage currently deduplicates downloaded bundles, not installed runtime payloads.
