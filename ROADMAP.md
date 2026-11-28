# EnvForge V1 — release checklist

This private repository is exclusively for V1 (0.1.x). Each subsequent major iteration must have its own separate private GitHub repository. Do not implement V2+ here.

## Scope
V1 provides a native Rust CLI orchestrating the external Pixi backend, not an independent solver or container runtime.

## Implemented
- [x] Project manifest detection
- [x] Read-only readiness plan and doctor
- [x] Explicit workspace initialization
- [x] Explicit Conda dependency add/remove and lock refresh
- [x] Locked environment installation and execution
- [x] Explicit workspace paths and argument validation
- [x] Unit regression tests and opt-in real Pixi lifecycle test
- [x] Locked Rust build configuration and three-platform CI
- [x] Documentation of prerequisites, trust boundaries and workflow

## Release gates — not yet verified
- [ ] Rust compilation and unit tests on Linux, Windows and macOS
- [ ] Real Pixi integration tests on all supported CI platforms
- [ ] Verify lock remains unchanged during locked install/run and stale lock is rejected
- [ ] Verify executable arguments and exit status propagate correctly
- [ ] Review CI output and correct any failures before declaring V1 complete

## Explicitly out of scope
AI diagnostics, repair, snapshots, containers, dashboard, team or cloud management. Those require separate repositories and approval for the next iteration. No performance superiority claim without measured benchmarks.

## Security boundaries
Only operate on trusted project files, package sources and backend binaries. Native execution is not sandboxing. Dependency changes are explicit commands; read-only plan does not invoke Pixi. Doctor checks presence, not lock freshness. Actual validation belongs to Pixi locked execution.
