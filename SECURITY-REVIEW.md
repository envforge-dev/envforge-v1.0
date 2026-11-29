# Sanitized Git history review

**Review date:** 2026-11-29

## Scope and findings

The original review scanned the complete source history and current files for
credentials, secrets, personal information, and sensitive files. It found one
personal email address in Git author/committer metadata. The address and all
old-to-new commit ID mappings are intentionally omitted from this document.
The remapping record is kept only in the permission-restricted local backup.

| # | Severity | Location | Finding | Confidence |
|---|---|---|---|---:|
| 1 | Medium | Git author/committer metadata | Personal email address appeared in historical identity fields; sanitized locally. | 8/10 |

No credentials, private keys, or sensitive files were verified. Generic
credential-keyword and phone-like numeric matches were heuristic-only and
were not verified as exposed secrets or personal information.

## Local remediation and verification

- The original Git history is backed up in a mode-`0600` local bundle. The
  separate commit mapping is also stored with mode `0600`; neither is part of
  the repository.
- Fourteen commit objects were rewritten to use the owner-confirmed GitHub
  noreply identity. This includes the source history and private local
  checkpoint refs; author names and commit messages were preserved. All
  original/rewrite tree pairs and parent links were verified identical.
- No old identity or high-confidence secret marker was found in the rewritten
  main history. All author and committer fields parse as plain email mailbox
  values; the owner-confirmed noreply address is not wrapped in Markdown or
  `mailto:` syntax.
- The rewritten V1 source tree at the pre-release-preparation commit matches
  its original verified tree. Release-preparation changes are kept separately
  in the local working tree.
- A pre-existing root commit has a signature that local Git reports as
  unverifiable. That root commit was unchanged by the metadata rewrite.

The GitHub repository has not received the rewrite. Before public visibility,
the owner must approve a coordinated history replacement, credential/session
review, and cleanup of GitHub-hosted remnants and old clones. See
[RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md).
