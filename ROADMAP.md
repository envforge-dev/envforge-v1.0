# EnvForge roadmap

Goal: a secure, lightweight developer environment orchestrator. Superiority over existing tools must be demonstrated by measurements, not claims.

## V1 — Foundation (0.1.x pre-release)
- [x] Rust CLI source and argument validation
- [x] Read-only project detection
- [x] Pixi backend discovery and locked execution
- [ ] Compile and test on Linux, Windows and macOS
- [x] Explicit current-directory workspace and lock-presence guards
- [x] Read-only readiness plan and doctor checks
- [x] Separate task and executable execution modes
- [x] Unit and real Pixi regression test source
- [x] Three-platform CI configuration with real Pixi
- [ ] Confirm successful real Pixi integration tests and lock behavior, exit codes and argument forwarding

## 0.2 Reliable environments
- [ ] Versioned project manifest and explicit backend selection
- [ ] Plan before installation, no unapproved dependency changes
- [ ] Environment fingerprint, drift detection, actionable diagnostics
- [ ] Cross-platform lock validation and reproducibility checks

## 0.3 Recovery and security
- [ ] Metadata-only snapshots with atomic restore and integrity validation
- [ ] Advisory scanning with source and freshness reporting
- [ ] Explicit approval for repairs, installs and external commands
- [ ] No credential collection; redact secrets in diagnostic output

## 0.4 Developer experience
- [ ] Optional local Ollama diagnostics (no automatic execution of model output)
- [ ] Optional container backend and documented isolation boundaries
- [ ] Lightweight desktop dashboard after CLI stabilization
- [ ] Benchmarks for cold start, disk use and repeat installation against Pixi

## Release gates
All supported OS checks pass; documented threat model; reproducible builds; no claims of sandboxing without actual OS isolation. Track upstream licenses for redistributed components. No deployment actions without explicit target selection.
