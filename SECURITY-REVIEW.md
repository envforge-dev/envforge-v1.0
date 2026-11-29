# Sanitized Git history and release privacy review

**Review date:** 2026-11-29

## Current documentation and release artifacts

The tracked Markdown documentation was scanned for personal email addresses
and full obsolete commit IDs. No matches were found. No email addresses or
old-to-new commit mappings are included in this report.

The four v0.1.0 workflow artifacts were downloaded and independently checked
for archive SHA-256, expected executable architecture, archive contents, the
Apache 2.0 project license, and target-specific third-party notices. The
checksums, platform verification, and remaining untested cases are documented
in [RELEASE_NOTES.md](RELEASE_NOTES.md).

## History remediation status

The current release branch uses the previously sanitized history snapshot.
Historical identity remediation details and any old-to-new commit mappings
remain out of the repository documentation. This release-preparation work did
not rewrite Git history or alter source files.

GitHub privacy cleanup is still pending. Before any visibility change, the
repository owner must review hosted history and retained copies, decide on any
coordinated cleanup required, and review possible effects on existing clones.
The repository remains private. This report does not claim that all GitHub
retained copies, external clones, or cached references have been removed.

## Scope and limitations

This update verifies release archive packaging and scans the tracked Markdown
documentation. It is not a new full-history secret scan, credentials
rotation, hosted-data removal, or authorization to publish. No GitHub Release
was created and repository visibility was not changed.

See [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) for outstanding release and
privacy approvals, and [SECURITY.md](SECURITY.md) for EnvForge's software
security reporting route and trust boundaries.
