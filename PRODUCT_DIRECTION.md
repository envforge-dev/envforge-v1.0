# EnvForge product direction — independent and differentiated

EnvForge is an independent native package manager and portable environment
recovery tool. The initial target is teams distributing
trusted command-line tools and reproducible runtimes, including offline or
restricted-network development machines.

## V1 differentiator
A single digest-pinned environment capsule carries an entire locked native
package closure. A recipient restores an installed environment without a
registry or manual dependency installation. Explicit corruption recovery and
signed publisher catalogs complement this workflow. V1 validates HTTPS and
detached RSA SHA-256 signatures in process,
and can share verified download bytes across workspaces. EnvForge owns the
solver, registry, installer, lock, bundle and capsule formats.

Acceptance: same inputs produce byte-identical capsules; tampering fails closed;
restore does not overwrite a project or include unrelated source/secret files;
locked packages and actual runtime execution survive offline transfer. Measure
cold install, warm restore, disk use and failure recovery before making any
comparative claim. No claim of feature uniqueness or superiority over Pixi.

## V1 verification

Local Linux coverage exercises real HTTPS, publisher signature compatibility,
certificate and hostname rejection, streaming limits, retry behavior, interrupted
transfers, parallel download failures, offline cache reuse and recovery staging.
Deterministic offline restore and compatibility with existing native locks,
bundles and capsules remain release criteria.
Publisher signatures require 2048–4096-bit RSA keys. Protected repositories
use explicit enrollment, signed expiration, key rotation and monotonic
sequence state. Workspace coordination and staged publication protect local
operations from competing EnvForge processes.
[Catalog freshness guide](CATALOG_FRESHNESS.md)

## Future product experiments (not authorized for implementation here)
- A shared store for installed payloads and atomic switching between generations.
- Platform and ABI compatibility metadata for nested runtime packages.
- Structured conflict explanations, policy enforcement and approval-based repair.
- Team-signed environment distribution and auditable provenance.
- Benchmark real developer workflows against existing tools, with public methodology.

V1 remains in this private repository; each future major iteration requires a
separate private repository and user authorization. No automatic development or
extra CI runs for roadmap discussion.
