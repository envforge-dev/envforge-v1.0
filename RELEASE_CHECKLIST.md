# EnvForge v0.1.0 public release checklist

This checklist is a preparation record, not authorization to make the
repository public, push changes, run GitHub Actions, create a tag, or publish
a release.

## Before public visibility

- [x] Repository owner confirms authority to license all included work under
  Apache License 2.0 and supplies the copyright holder for the notice.
- [x] Complete the full-history audit for credentials, secrets, personal
  information, and sensitive files; see [SECURITY-REVIEW.md](SECURITY-REVIEW.md).
- [x] Rewrite the affected Git identity metadata and verify all rewritten
  trees, refs, and reachable history. The original history remains in a
  permission-restricted local backup.
- [x] Verify identity fields use valid, plain GitHub noreply mailboxes and
  retain commit ID mappings only in the permission-restricted local backup.
- [x] Update active repository links and the local origin URL to
  `envforge-dev/envforge`.
- [x] Scan documentation and benchmark history for personal paths and
  contact identifiers; none were found.
- [x] Review the full Git history and current tree for additional private
  files or unpublished materials before public exposure.
- [ ] Approve the final repository diff and explicitly authorize any
  visibility change.

## Release candidate validation

- [ ] Run CI on the final candidate; confirm Linux, Windows, and macOS test,
  build, and installer jobs all pass.
- [ ] Run the manual release-binary workflow only after explicit approval.
- [ ] Verify each binary version and architecture, archive contents, and
  SHA-256 checksum on the downloaded artifacts.
- [x] Validate the manual-only workflow with actionlint and smoke-test Linux
  archive contents, binary version, and SHA-256 locally.
- [x] On Linux, test the source installer with a fresh Cargo cache and complete
  the quick start in a clean workspace.
- [ ] Repeat clean installation and quick-start tests on Windows and macOS.
- [x] Confirm benchmark prose matches the committed raw results and retains
  the workload, host, and comparative limitations.
- [x] Review changelog, security reporting route, issue forms, install
  instructions, and release notes.

## Publishing (requires separate approval)

- [ ] Confirm the release owner, version tag (`v0.1.0`), and release notes.
- [x] Add the owner-confirmed canonical Apache-2.0 license and copyright notice.
- [x] Review dependency license metadata and package license/notice files;
  include those texts with the project license in the release archives.
- [ ] Obtain explicit approval before changing repository visibility,
  pushing, creating a tag, running workflows, or publishing assets.
- [ ] After approval, publish the verified binaries and checksum files and
  confirm the public download links.
- [ ] Announce the release only after verifying the published assets.
