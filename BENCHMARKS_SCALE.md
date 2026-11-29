# EnvForge V1 dependency graph scaling

Measured November 28, 2026 on one Linux x86-64 Codespace using the
hardened EnvForge 0.1.0 release, Pixi 0.85.0 and Hyperfine 2.0.0.
The earlier [four-package benchmark](BENCHMARKS.md) and its raw data are
preserved as a historical run. Pixi was used as an external competitor.
The measured binary predates a test-only edit to extend CA symlink
coverage. Its exact digest is in the raw results.

## Results

Median wall time in milliseconds. Each measured cell has ten successful
trials, split across two five-trial blocks with one warmup per block.
Tool order was reversed in the second block where both tools ran.

| Packages | Resolve EnvForge | Resolve Pixi | Unpacked EnvForge | Unpacked Pixi | Compressed workflow EnvForge + adapter | Compressed workflow Pixi |
|---:|---:|---:|---:|---:|---:|---:|
| 10 | 9.56 | 48.59 | 9.21 | 49.57 | 98.04 | 69.27 |
| 50 | 17.44 | 42.79 | 22.42 | 104.23 | 429.53 | 173.50 |
| 100 | 26.44 | 49.90 | 43.76 | 120.62 | 837.32 | 278.96 |
| 500 | N/A | 120.39 | N/A | 451.46 | N/A | 1,346.54 |

The 500-package EnvForge probe returned `resolver limit exceeded`. The V1
resolver caps the closure at 128 packages. The three 500-package numbers
are standalone Pixi measurements.

Median per-trial peak RSS in MiB from Hyperfine. In the adapter workload,
RSS describes the observed command and should not be interpreted as an
aggregate for all concurrent subprocesses.

| Packages | Resolve EnvForge / Pixi | Unpacked EnvForge / Pixi | Compressed workflow EnvForge + adapter / Pixi |
|---:|---:|---:|---:|
| 10 | 3.31 / 22.63 | 3.25 / 32.94 | 3.25 / 41.75 |
| 50 | 3.50 / 23.25 | 3.50 / 35.44 | 3.50 / 78.13 |
| 100 | 4.63 / 23.75 | 4.75 / 37.94 | 4.63 / 97.44 |
| 500 | N/A / 29.39 | N/A / 55.06 | N/A / 129.11 |

[Raw Hyperfine samples, per-block summaries, tool versions and binary hashes](BENCHMARKS_SCALE.json)

## Workloads and equivalence

The generated fixture is one exact-version dependency chain with one root.
Each package has an 8 KiB resource plus a unique package label. The same
resource bytes and dependency relationships are represented in the unpacked
native registry and the local Conda archives. The harness checks the complete
selected package set and each installed file against its expected SHA-256,
then checks the resource file count. Pixi's 500-package case receives the
same output checks.

- **Resolve** starts with no lockfile and primed local metadata, then writes
  the lock. EnvForge includes payload fingerprinting. This is end-to-end
  lock generation, including process and metadata costs.
- **Unpacked** starts with a locked manifest and no installed environment.
  EnvForge uses its preexisting unpacked registry. Pixi uses a primed
  extraction cache with the source channel moved away and offline mode
  enabled. Pixi hard links, reflinks and symbolic links are disabled for
  both installation workloads so the measured path materializes independent
  files. Cache priming happens outside the timed interval.
- **Compressed workflow** starts with the same local `.tar.bz2` archives and
  no extracted registry, package cache or installed environment. EnvForge's
  benchmark-only adapter verifies the archive hashes, extracts the payloads
  sequentially into a native registry, stages dependency metadata from the
  fixture, and runs locked install. All those steps are timed. Pixi consumes
  the same archives through its native installation path. Native compressed
  installation is **N/A** for EnvForge. The measured adapter path is an
  end-to-end workflow for the same source bytes and output, and includes
  shell, hash-checking and per-archive tar invocation costs.

Preparation and result verification run outside measured intervals. All
sources are local. The OS filesystem page cache remains intact. Exact-version
chains exercise increasing closure size and depth with little solver
branching. These results do not measure general resolver complexity, larger
payloads, production channels, network transfer, or the effect of enabling
Pixi's default hard-link and reflink optimizations.

## Reproduce

Build EnvForge with `cargo build --release --locked`. Supply standalone
Pixi and Hyperfine binaries. The harness uses Bash, jq, GNU tar and standard
Linux filesystem tools. It builds an isolated temporary fixture.

```bash
bash scripts/benchmark-v1-scale.sh target/release/envforge /path/to/pixi /path/to/hyperfine BENCHMARKS_SCALE.json
```
