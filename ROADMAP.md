# EnvForge V1 — independent backend release checklist

Stay exclusively in this private V1 repository. Do not start V2. The former Pixi wrapper's successful tests do not certify the replacement implementation.

## Independent foundation
- [x] Own manifest and platform-specific lock file
- [x] Local registry package format
- [x] Native exact-version transitive resolver with conflict detection
- [x] Native staged installation and locked execution
- [x] Payload collision and accidental drift checks
- [x] Read-only plan, diagnostics and project detection
- [x] Unit and native integration test source
- [x] Initial native foundation CI: all three OS jobs passed at ce41f7c ([run](https://github.com/staybrokerhelp-web/envforge/actions/runs/46175543246))
- [ ] Verify all current native tests on three OSes
- [x] Implement SHA-256 package, metadata and lock hashing via RustCrypto sha2
- [ ] Verify cryptographic integrity tests and registry authentication
- [ ] Add authenticated package download, caching, safe archive extraction and practical runtime package support
- [x] Implement bounded backtracking resolver with exact and comparator ranges, highest-first preference, and lock pins
- [ ] Verify range solver regressions and performance
- [ ] Verify reproducibility and failure recovery; document operational limits

V1 remains in development until independent-backend release requirements are met. No external Pixi process or libraries. General-purpose package compatibility and ecosystem coverage are not implemented. Future major iterations require separate private repositories.
