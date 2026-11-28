# EnvForge

Private developer environment orchestrator. This repository is reserved exclusively for V1 (0.1.x). Future major versions require separate private repositories; no V2 features will be developed here. Not a production release until the release gates pass.

## Current capabilities

- Read-only detection of project manifests in the current directory.
- Read-only readiness plan, without installing packages or reading secret values.
- Doctor checks Pixi availability and local manifest/lock presence, not lock freshness.
- Initialize a fresh Pixi workspace.
- Explicitly add/remove Conda dependencies and update the lock without installing via `lock`.
- Install and run with a current lock file, delegating validation and dependency resolution to Pixi.
- Explicit manifest path for execution: no implicit parent workspace selection.
- Execute a program without resolving a named Pixi task using exec.

## Try it

Install stable Rust and Pixi (https://pixi.sh/), then clone this repository.

```sh
cargo test
cargo install --path .
envforge --help
```

In a new empty project directory:

```sh
envforge init
envforge add python=3.12
envforge detect
envforge plan
envforge doctor
envforge install
envforge exec python --version
```

Use envforge run for trusted Pixi tasks. V1 execution requires pixi.toml and pixi.lock in the current directory. Other manifests are detected but not automatically installed. Lock freshness is checked by Pixi --locked. Only explicit `envforge add`, `envforge remove` and `envforge lock` commands change dependency resolution; use upstream Pixi directly for advanced options. This is not a sandbox: project tasks and packages can run code with your privileges. Only use trusted projects, packages, Pixi installations and PATH settings.

## Verification

Cargo tests include synthetic workspace regression cases. Set ENVFORGE_TEST_PIXI=1 to exercise a real Pixi installation and Python environment (requires network and disk space). CI configures the external tests for macOS, Windows and Linux. Test results must be checked before release.

## Direction

See [ROADMAP.md](ROADMAP.md). AI diagnostics, recovery, containers and dashboard are outside V1 scope and belong in later repositories. Pixi is an external backend, not an independent EnvForge dependency solver. Original private project code; no open-source license selected.
