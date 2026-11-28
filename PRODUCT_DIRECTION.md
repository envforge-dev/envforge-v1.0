# EnvForge product direction — independent and differentiated

EnvForge is an independent native package manager and portable environment
recovery tool, not a clone or wrapper. The initial target is teams distributing
trusted command-line tools and reproducible runtimes, including offline or
restricted-network development machines.

## V1 differentiator
A single digest-pinned environment capsule carries an entire locked native
package closure. A recipient restores an installed environment without a
registry or manual dependency installation. Explicit corruption recovery and
signed publisher catalogs complement this workflow.

Acceptance: same inputs produce byte-identical capsules; tampering fails closed;
restore does not overwrite a project or include unrelated source/secret files;
locked packages and actual runtime execution survive offline transfer. Measure
cold install, warm restore, disk use and failure recovery before making any
comparative claim. No claim of feature uniqueness or superiority over Pixi.

## Future product experiments (not authorized for implementation here)
- Shared content-addressed package store and transactional environment switching.
- Native nested runtime packages with platform/ABI compatibility metadata.
- Structured conflict explanations, policy enforcement and approval-based repair.
- Team-signed environment distribution and auditable provenance.
- Benchmark real developer workflows against existing tools, with public methodology.

V1 remains in this private repository; each future major iteration requires a
separate private repository and user authorization. No automatic development or
extra CI runs for roadmap discussion.
