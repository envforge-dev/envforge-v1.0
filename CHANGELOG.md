# Changelog

## 0.1.0 — V1 release candidate

- Native Rust HTTPS downloads with certificate and hostname validation,
  streaming SHA-256 verification, bounded retries, and shared caching.
- In-process detached RSA SHA-256 verification, 2048-bit minimum publisher
  keys, and bounded custom CA input that rejects special files.
- Protected catalog enrollment and rotation, signed expiry, persistent rollback
  checkpoints, and legacy compatibility for unenrolled publisher keys.
- Cross-process workspace coordination, staged batch import with rollback
  on ordinary publication failure, and verified environment repair.
- More useful dependency conflict errors and lower backtracking allocation.
- Continue resolving after a candidate exceeds the closure limit, and
  detect Unix permission drift before running an installed executable.
- Align capsule and bundle metadata limits with the runtime, and enforce
  the extracted tree limit before publishing packages.
- Deterministic, offline environments with existing lock, bundle, and capsule
  formats.
- Reproducible local benchmarks with standalone Pixi, including identical
  payload checks and separate unpacked and compressed-source workloads.
