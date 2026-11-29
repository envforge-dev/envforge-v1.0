# EnvForge V1 security boundaries

## Reporting a vulnerability

Please report suspected security vulnerabilities privately. Use GitHub's
**Report a vulnerability** option on the repository Security tab (or the
[private advisory form](https://github.com/envforge-dev/envforge-v1.0/security/advisories/new)
if it is enabled). Do not open a public issue or discussion, and do not include
working exploit details in public comments. If private vulnerability reporting
is unavailable, contact the repository owner through a private channel listed
on their GitHub profile and include only the information needed to investigate.

Please describe the affected version or commit, impact, prerequisites, and a
minimal reproduction. Redact tokens, credentials, personal information, and
customer data. The maintainers will acknowledge a report within five business
days where possible and coordinate a fix and disclosure timeline with the
reporter. Do not test against systems you do not own or have permission to test.

Use EnvForge in a trusted user-owned workspace, registry, cache, and publisher
trust directory. The workspace lock coordinates EnvForge processes. Other
tools that write these directories need separate coordination. Installed
programs run with the caller's privileges and inherit their environment.
Keep untrusted writers out of these directories and their ancestors.
The path checks assume trusted local ownership and do not isolate access
from a process that can concurrently replace ancestor directories.

## Release review

- HTTP transport uses reqwest with rustls, standard certificate and hostname
  validation, TLS 1.2 or later, and redirects disabled. A configured custom
  CA augments Web PKI roots. The path and opened file are checked, reads are
  capped at 1 MiB, and Unix opens are nonblocking for FIFO substitution.
  Regular files on stalled storage can still block local I/O.
- Connection and per-attempt HTTP deadlines are 10 and 120 seconds.
  Interrupted bodies, timeouts, and selected transient HTTP responses get
  up to three attempts. TLS validation failures and digest mismatches are
  terminal. Response limits cover declared and streamed sizes.
- Publishers use detached RSA PKCS#1 v1.5 SHA-256 signatures with 2048–4096-bit
  keys. Protected catalog mode binds a repository, platform, trusted key,
  sequence and expiration before consulting the cache or publishing an import.
  Signed URLs may point to private registry hosts. Trust the publisher
  and its URLs. Freshness depends on a trusted host clock and preserving
  the current trust store. Unenrolled legacy catalogs have no freshness
  guarantee. [Catalog freshness](CATALOG_FRESHNESS.md)
- Downloads stage under unique names and are pinned to SHA-256 before
  publication. Cache hits and bytes consumed by import are verified. The
  extraction format allows bounded, validated regular-file records. Absolute
  paths, traversal components, links, case aliases, reserved names, and
  excessive entries are rejected. Unix input opens reject final symlinks
  and blocking special-file substitutions. Windows workspace directory and
  regular-file checks reject reparse points.
- Bundles are capped at 128 MiB, capsules at 256 MiB, and the resolver at
  128 packages, 1,024 matching versions per family, and 10,000 search
  steps. Package metadata and project lock records are bounded to 4 MiB.
  Managed payload trees are limited to 8,192 files and 16,384 entries
  below the runtime areas, including directories. Signed batches accept
  up to 32 packages with four concurrent downloads. A maximum-size batch
  can use up to 4 GiB of new cache files plus up to 4 GiB of extracted
  file contents, before filesystem overhead. Registry families are limited
  to 16,384 scanned entries. The trusted local registry can contain large
  unpacked files. Filesystem quotas and free space remain the operator's
  responsibility.
- On a normal batch publication failure, EnvForge rolls back newly published
  packages where the filesystem permits and reports rollback failures. A
  killed process can leave an immutable, verified subset or staging
  directories. Retrying the same batch revalidates existing versions.
  Atomic multi-directory publication and power-loss durability across the
  entire workspace are outside the V1 guarantees.

The November 29, 2026 dependency review submitted all 164 locked crates.io package
versions to OSV. The response identified only RUSTSEC-2023-0071 in `rsa`
0.9.10. It describes private-key timing leakage. EnvForge's publisher
path parses public keys and verifies signatures, and never loads or uses a
publisher private key. The locked TLS stack also includes the relevant
emSign distrust and certificate-decompression fixes. This is a
version-based advisory check and a focused implementation review.
[Marvin advisory](https://rustsec.org/advisories/RUSTSEC-2023-0071.html) ·
[WebPKI distrust](https://rustsec.org/advisories/RUSTSEC-2026-0382.html) ·
[Root set distrust](https://rustsec.org/advisories/RUSTSEC-2026-0381.html) ·
[Rustls decompression](https://rustsec.org/advisories/RUSTSEC-2026-0348.html)
