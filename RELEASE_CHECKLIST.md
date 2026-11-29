# EnvForge v0.1.0 release-readiness checklist

This checklist records preparation and verification. It is not authorization
to make the repository public, create a tag, or publish a release.

## Repository privacy and approval

- [x] Current release documentation was scanned for personal email
  addresses and full obsolete commit IDs; none were found.
- [ ] Complete GitHub-side privacy cleanup, including review of hosted
  history, retained copies, and any affected old clones.
- [ ] Approve the final repository diff and explicitly authorize any
  visibility change. The repository remains private.

## Release candidate validation

- [x] Native CI passed on Linux, Windows, and macOS in
  [run 46232873426](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46232873426).
  Tests, builds, and source-installer smoke tests passed. The source code is
  unchanged since that run; later changes were limited to release workflow and
  documentation.
- [x] Intel macOS native Rust tests, release build, architecture and minimum
  supported OS checks, release-binary quick start, and archive upload passed
  in [run 46238049922](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46238049922).
- [x] The Linux x86_64, Windows x86_64, and macOS Apple Silicon artifacts were
  built and uploaded successfully in
  [run 46235527852](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46235527852).
- [x] All four downloaded archives independently passed SHA-256 verification.
  Their executable architectures, archive contents, Apache 2.0 licenses, and
  target-specific third-party notices were checked. Checksums and artifact
  links are recorded in [RELEASE_NOTES.md](RELEASE_NOTES.md).
- [x] The downloaded Linux archive executable passed version, quick-start,
  `doctor`, `exec`, and `start` checks. The Intel macOS release executable
  passed its native quick-start and version checks in workflow run 46238049922.
- [x] Windows source-installer smoke testing passed in native CI. macOS
  source-installer smoke testing passed on `macos-latest`.
- [x] Windows x86_64 and Apple Silicon release-archive smoke tests passed in
  [run 46243421058](https://github.com/envforge-dev/envforge-v1.0/actions/runs/46243421058).
  Both jobs downloaded the existing archives, verified SHA-256, native
  executable architecture and version, checked the Apache 2.0 license and
  third-party notices, then passed initialization, dependency resolution,
  locking, installation, doctor, exec, and start.
- [x] Both native jobs exported a capsule, restored it into a fresh workspace
  without network access, and passed doctor, exec, and start checks from the
  restored environment.
- [x] Apache 2.0 project license and target-filtered third-party notices are
  present in all four archives.
- [x] Release notes, platform installation guidance, security-review status,
  and benchmark limitations have been reviewed.

## Publishing (requires separate approval)

- [ ] Complete GitHub privacy cleanup and obtain explicit approval before
  changing repository visibility.
- [ ] Confirm the release owner, version tag (`v0.1.0`), and final release
  publication approval.
- [ ] Publish the verified archives and checksum files only after approval,
  then verify the public release asset links.
- [ ] Announce the release only after verifying published assets.

All four workflow artifacts are currently retained through December 29, 2026.
The workflow artifacts are not published GitHub Release assets. This
preparation did not publish a release, change repository visibility, or
rebuild any successful binary.
