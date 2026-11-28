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

## Release gates — verified 2026-11-28
- [x] Rust compilation and unit tests on Linux, Windows and macOS
- [x] Real Pixi integration tests on all supported CI platforms
- [x] Verify lock remains unchanged during locked install/run and stale lock is rejected
- [x] Verify executable arguments and exit status propagate correctly
- [x] Review CI output and correct any failures before declaring V1 complete

## Verification evidence
- Tested source commit: `d771e25a82b36358955ff694103978a7f0812989`.
- [GitHub Actions run 46134632056, attempt 4](https://github.com/staybrokerhelp-web/envforge/actions/runs/46134632056/attempts/4).
- Windows, macOS and Ubuntu each passed 10 unit tests and 1 real Pixi integration test with ENVFORGE_TEST_PIXI=1, plus locked release compilation. Total: 33 passing test executions, zero failures.
- Integration assertions covered package addition/removal, lock freshness and integrity, plan read-only behavior, executable arguments and exit status.
- Prior CI attempts failed; their logs were unavailable. The successful rerun establishes the current result, not the root cause of historical failures.

V1 is complete against this repository's defined foundation scope. No installer binaries have been published, and no independent dependency solver, security sandbox or performance superiority is claimed. Future major iterations belong in separate repositories.

## Explicitly out of scope
AI diagnostics, repair, snapshots, containers, dashboard, team or cloud management. Those require separate repositories and approval for the next iteration. No performance superiority claim without measured benchmarks.

## Security boundaries
Only operate on trusted project files, package sources and backend binaries. Native execution is not sandboxing. Dependency changes are explicit commands; read-only plan does not invoke Pixi. Doctor checks presence, not lock freshness. Actual validation belongs to Pixi locked execution.
