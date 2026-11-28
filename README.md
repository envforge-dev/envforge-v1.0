# EnvForge

A lightweight developer environment orchestrator inspired by Pixi. Private early-stage prototype, not a production release.

## Current capabilities

- Detect common project manifests without modifying the project.
- Check whether Pixi is installed.
- Initialize Pixi workspaces.
- Install and run with an up-to-date lock file, delegating package resolution and execution to Pixi.
- Reject invalid command arguments and propagate backend exit status.

## Try it

Install stable Rust and Pixi (https://pixi.sh/), then clone this repository.

```sh
cargo test
cargo install --path .
envforge --help
envforge detect
envforge doctor
```

In a new project directory:

```sh
envforge init
pixi add python
envforge install
envforge run python --version
```

The initial version requires Pixi; it is not a separate dependency solver. Project detection does not install dependencies for non-Pixi projects. Use only trusted workspaces: Pixi tasks can execute project-defined commands, and EnvForge is not a sandbox. Run and install require a current lock file; use Pixi explicitly to update dependencies.

## Direction

See [ROADMAP.md](ROADMAP.md) for diagnostics, recovery, security, optional container integration and desktop interface milestones. These are planned, not implemented. Cross-platform CI is configured; successful builds and real backend integration must be verified before release.

## License

Original private project code; no open-source license has been selected. Pixi is an external dependency governed by its own license.
