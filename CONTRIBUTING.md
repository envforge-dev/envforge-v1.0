# Contributing to EnvForge

Thank you for helping improve EnvForge. V1 is intentionally a small native
backend; contributions should preserve its documented trust boundaries and
avoid expanding the product beyond the V1 scope.

## Before you start

- Read [README.md](README.md), [SECURITY.md](SECURITY.md), and the relevant
  design and release notes.
- For a substantial change, open an issue first so the intended scope can be
  discussed before implementation.
- Do not include credentials, private keys, personal data, or untrusted
  executable payloads in commits, fixtures, logs, or issue reports.
- Report security issues privately as described in [SECURITY.md](SECURITY.md);
  do not open a public issue for an undisclosed vulnerability.

## Development setup

Install stable Rust and Cargo, then run these commands from the repository
root:

```sh
cargo test --locked
cargo build --release --locked
```

On Linux, the optional HTTPS integration tests also need Node.js and OpenSSL:

```sh
ENVFORGE_TEST_TLS=1 cargo test --locked
```

Before submitting Rust changes, format and lint them:

```sh
cargo fmt -- --check
cargo clippy --locked --all-targets -- -D warnings
```

The GitHub Actions CI matrix tests and builds on Linux, macOS, and Windows.
Some network/TLS fixture coverage is Linux-specific.

## Pull requests

- Keep changes focused and explain the user-visible behavior and motivation.
- Add or update tests for behavior changes; keep fixtures deterministic and
  local.
- Update the README or directly related documentation when behavior, limits,
  trust assumptions, or installation steps change.
- Preserve existing manifest, lock, bundle, and capsule compatibility unless
  an explicitly reviewed V1 change requires otherwise.
- Include test commands and results in the pull request description. Be clear
  about platforms or workflows you could not verify.
- Do not include generated build output, benchmark scratch files, secrets, or
  unrelated formatting changes.

## Benchmark contributions

Keep the workload, host details, raw samples, and limitations alongside any
new claim. Do not compare unlike workflows as if they were equivalent. Follow
the reproduction instructions in [BENCHMARKS.md](BENCHMARKS.md) and
[BENCHMARKS_SCALE.md](BENCHMARKS_SCALE.md).
