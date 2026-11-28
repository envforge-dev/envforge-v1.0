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
- [ ] Verify actual compilation and all native tests on Linux, Windows and macOS
- [ ] Improve integrity with reviewed cryptographic hashing and registry verification
- [ ] Add authenticated package download, caching, safe archive extraction and practical runtime package support
- [ ] Define version-range semantics and implement a general dependency solver
- [ ] Verify reproducibility and failure recovery; document operational limits

V1 remains in development until independent-backend release requirements are met. No external Pixi process or libraries. General-purpose package compatibility and ecosystem coverage are not implemented. Future major iterations require separate private repositories.
