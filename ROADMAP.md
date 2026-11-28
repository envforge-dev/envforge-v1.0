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
- [ ] Verify capsule regressions on all three platforms and Linux real-runtime workflow in the new consolidated CI run.
- [ ] Inspect failures if any; do not mark V1 complete without successful final CI.

## Scope and limits
This is a first independent package manager for trusted flat native executable
bundles, with exact and comparator ranges. It does not provide a public package
registry, automated catalog dependency discovery, arbitrary language ecosystem
compatibility, nested runtime payloads, prerelease resolution, publisher key
revocation/expiry, concurrent mutation safety or crash-proof recovery. Native
processes are not sandboxed. A real Node.js executable is used in Linux CI to
validate the practical runtime workflow; other runtime support must be assessed
individually. No performance superiority claims or distributable installers.
Future major iterations require separate private repositories.
