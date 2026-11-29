# EnvForge V1 compared with Pixi

Local measurement on November 28, 2026. EnvForge 0.1.0 is the optimized, locked
release from this V1 working tree, based on `024600a`. Pixi 0.85.0 and Hyperfine
2.0.0 are official Linux x86-64 releases. Their downloaded assets matched the
SHA-256 digests published in GitHub release metadata. Pixi was installed in a
temporary directory and ran solely as an external competitor.
[Pixi release](https://github.com/prefix-dev/pixi/releases/tag/v0.85.0) ·
[Hyperfine release](https://github.com/sharkdp/hyperfine/releases/tag/v2.0.0)

## Results

| Workload | EnvForge ms [min–max] | Pixi ms [min–max] | EnvForge peak RSS MiB | Pixi peak RSS MiB |
|---|---:|---:|---:|---:|
| CLI startup | 1.67 [1.57–2.58] | 8.25 [5.95–21.34] | 3.19 | 9.88 |
| Resolve and write lock | 12.11 [6.66–29.97] | 38.92 [28.75–53.64] | 3.31 | 22.81 |
| Cold local install | 11.98 [8.55–21.35] | 128.22 [108.69–395.23] | 3.31 | 40.69 |
| Warm install | 8.70 [6.92–19.87] | 37.62 [27.72–67.17] | 3.31 | 27.88 |
| Portable offline restore | 25.56 [19.28–53.81] | N/A | 4.25 | N/A |
| Cold network install | N/A | N/A | N/A | N/A |

Each reported time is the median of 24 Hyperfine trials. The brackets show
the observed minimum and maximum. Peak RSS is the median of the 24 per-run
peak resident-memory readings reported by Hyperfine. Raw samples, exit codes,
per-block summaries, tool hashes and host details are in
[BENCHMARKS.json](BENCHMARKS.json).

## Workloads and equivalence

- **Startup** executes each binary directly with `--version`. Both exited
  successfully and reported the recorded version.
- **Resolve and lock** deletes both lockfiles before each run. Both solvers
  see seven candidate versions and the same range constraint. The highest
  app candidate requires a core version outside the allowed range. The selected
  closure is app 1.0.0, core 2.0.0, helper 1.0.0 and runtime 1.0.0. EnvForge
  includes registry payload fingerprinting in its lock command. Pixi reads
  package metadata from its local Conda channel, with repodata primed before
  timing. This measures end-to-end lock generation.
- **Cold local install** starts with the verified lock and an absent
  environment. Pixi's isolated caches and project state are cleared. EnvForge
  reads its unpacked workspace registry. Pixi reads compressed archives from
  a `file://` channel and populates its extraction cache. The output is
  equivalent. The source representations and installation steps differ.
  Cold network installation is **N/A** for this comparison.
- **Warm install** runs locked installation again with an existing environment
  and populated caches. EnvForge verifies registry and installed payload
  fingerprints. The result does not imply equal validation work by both tools.
- **Portable offline restore** uses a digest-pinned EnvForge capsule, hides the
  source registry, and restores into a new directory for every trial. The
  resulting lock matches the original byte-for-byte. Pixi is **N/A** for this
  single-artifact workflow. Restoring from an already populated Pixi cache
  would require a different initial state.

The harness verifies exact package versions, compares all four managed payload
files byte-for-byte, checks executable permissions, and runs the installed
fixture in both prefixes to compare output. The payload includes the host Bash
executable as an inert packaged runtime, a small fixture executable and two
resource files. Only the shared fixture executable is run for equivalence.

## Disk and executable size

| Storage | EnvForge bytes | Pixi bytes |
|---|---:|---:|
| Installed environment, allocated | 1,482,752 | 1,519,616 |
| Environment and local repository, plus any extraction cache, allocated | 3,080,192 | 2,334,720 |
| Standalone executable, logical size | 5,454,272 | 73,453,472 |
| Portable restore artifact, logical size | 1,447,750 | N/A |

Allocated disk is GNU `du -B1`. The prefix-only figure includes each tool's
installed metadata. The repository-inclusive figure also counts unselected
candidates, and Pixi's figure includes its extraction cache. Each combined
measurement deduplicates hard links within that measurement. The archive and
unpacked registry representations differ. The standalone executable sizes
are byte lengths of the actual builds tested. Build flags, linked features
and supported ecosystems differ between them.

## Reproduction and limitations

Build EnvForge with `cargo build --release --locked`. Supply the external
Pixi and Hyperfine binaries to the harness. It uses Bash, jq, and standard
Linux archive and filesystem tools. It creates and deletes only its isolated
temporary fixture, and writes the requested results JSON.

```bash
bash scripts/benchmark-v1.sh target/release/envforge /path/to/pixi /path/to/hyperfine BENCHMARKS.json
```

The run used one Linux Codespace with two visible logical CPUs on an AMD EPYC
7763. Hyperfine ran two 12-trial blocks per tool and workload, each with three
warmups. The first tool was reversed between blocks. Commands used Hyperfine's
shell-free mode. Workspace workloads include the same small launcher for
both tools, which changes directory and executes the binary. Cleanup and
output checks run outside the timed interval. Cold refers to application
state. The operating system's filesystem page cache was left intact.

This intentionally small, synthetic dependency graph exercises a conflict,
file installation, and an offline capsule. The results do not establish
large-graph scaling, network performance, or comparative performance on real
Conda and PyPI environments. Codespace scheduling can affect short runs and
the reported ranges are descriptive.

## Historical transport and signature review

This review describes the build used for the four-package measurements.
See the [current security review](SECURITY.md) for the release behavior.

All four runtime integration tests passed on a fresh run with
`ENVFORGE_TEST_TLS=1 cargo test --locked --test rust_runtime`.

- Reviewed the locked HTTPS and signature call paths. HTTPS-only URLs and
  disabled redirects are enforced before requests. Chain and hostname
  validation remain active with a configured CA bundle. Response limits
  apply even without a usable content length. Digest failures prevent cache
  publication. Signed fetch verifies the exact catalog bytes before selecting
  URLs or consulting the cache.
- **Publisher key strength.** The measured build accepted 1024-bit RSA
  keys. A local check using an ephemeral 1024-bit key reached catalog lookup
  with a valid signature and rejected a modified catalog. V1 now requires
  at least 2048 bits. The Rust decoder also imposes a 4096-bit upper bound.
  Publishers using larger keys that previously worked with OpenSSL need a
  compatible key.
- **Local availability.** The measured build opened `ENVFORGE_CA_BUNDLE`
  before checking whether the file was regular. V1 now rejects special files
  before opening and uses a nonblocking Unix open to guard against FIFO
  substitution.
  Catalog, key and cache paths also rely on trusted directories while
  checking and opening files. An untrusted process with write access to an
  ancestor can race a path check. These paths are outside the documented
  trusted local-directory model.
- **Publisher trust limits.** The measured build lacked catalog expiration
  and rollback protection. V1 offers both through protected catalog fetch.
  The HTTPS client
  also permits trusted catalog URLs on private hosts. That is useful for
  private registries and means a trusted signer can direct outbound requests.
- **Dependency advisories.** RustSec flags locked `rsa` 0.9.10 for the
  Marvin timing issue. EnvForge uses only public-key verification and does
  not handle publisher private keys, so the private-key leakage described
  by the advisory is outside this call path.
  [RUSTSEC-2023-0071](https://rustsec.org/advisories/RUSTSEC-2023-0071.html)
- Checked the locked TLS stack against selected relevant RustSec advisories.
  `rustls-webpki` 0.103.17 and `webpki-roots` 1.0.12 include the emSign
  distrust fixes. `rustls` 0.23.46 includes the certificate decompression
  fix, and Tokio 1.54.1 includes the interval race fix. This was a targeted
  advisory review.
  [RUSTSEC-2026-0382](https://rustsec.org/advisories/RUSTSEC-2026-0382.html) ·
  [RUSTSEC-2026-0381](https://rustsec.org/advisories/RUSTSEC-2026-0381.html) ·
  [RUSTSEC-2026-0348](https://rustsec.org/advisories/RUSTSEC-2026-0348.html) ·
  [RUSTSEC-2026-0384](https://rustsec.org/advisories/RUSTSEC-2026-0384.html)

## V1 release candidate dependency graph results

The preceding four-package measurements and security observations refer to
their original build. The current code and its trust boundaries are covered
in [Security](SECURITY.md). The earlier [chain benchmark](BENCHMARKS_SCALE.md)
remains reproducible, including Pixi-only results at 500 packages.

The release candidate adds a branching directed acyclic graph in which
multiple packages share a dependency. The rendered numbers are median wall
milliseconds from ten Hyperfine trials per tool and cell, in alternating
five-trial blocks. Both tools selected the expected complete package set and
installed files matching the fixture SHA-256 digests.

| Packages | Resolve EnvForge / Pixi | Unpacked install EnvForge / Pixi | Compressed source EnvForge + adapter / Pixi |
|---:|---:|---:|---:|
| 10 | 11.00 / 41.26 | 11.65 / 51.96 | 98.53 / 59.00 |
| 50 | 16.91 / 50.74 | 31.68 / 83.89 | 486.14 / 197.54 |
| 100 | 29.63 / 62.79 | 38.09 / 135.63 | 950.20 / 284.23 |

At 100 packages, median peak RSS for unpacked install was 3.25 MiB for
EnvForge and 38.31 MiB for Pixi. Unpacked runs start with equivalent
unpacked inputs, no installed prefix, and copy-based installation. Pixi
runs offline with the source channel removed. Compressed-source runs
start from the same local archives. EnvForge uses a timed benchmark-only
adapter that hashes and extracts them sequentially, while Pixi uses its
native archive path. Native compressed install is N/A for EnvForge. These
timings cover exact-version synthetic graphs on one Linux Codespace.
They do not estimate cold network performance or public-ecosystem throughput.

```bash
ENVFORGE_BENCH_GRAPH=dag bash scripts/benchmark-v1-scale.sh \
  target/release/envforge /path/to/pixi /path/to/hyperfine BENCHMARKS_RELEASE.json
```

[Release benchmark raw results](BENCHMARKS_RELEASE.json)

### Release size evaluation

| Linux x86-64 variant | Bytes | MiB |
|---|---:|---:|
| Default locked release | 5,553,320 | 5.30 |
| Default release, externally stripped | 4,144,528 | 3.95 |
| Thin LTO with Cargo symbol stripping | 4,139,176 | 3.95 |

Both alternative binaries passed a CLI version smoke test. The standard
release profile is retained because it meets the 10 MiB target and retains
symbols for diagnosis. No runtime speed claim is based on the size variants.

The November 29 build measured 5,550,720 bytes (5.29 MiB) with the default
profile, 4,142,584 bytes (3.95 MiB) after external stripping, and
4,137,424 bytes (3.95 MiB) with Cargo Thin LTO and symbol stripping.
Both smaller builds passed a version check. The default build is the
release artifact used for the final workload measurements.

## Final V1 verification run

The November 29 run used the default locked Linux x86-64 release, extending
the same branching fixture to the 128-package resolver limit. All 240
timed trials exited successfully. The harness verified the selected
packages and installed payload digests for both tools.

Median wall time in milliseconds over ten trials per tool and workload.

| Packages | Resolve EnvForge / Pixi | Unpacked install EnvForge / Pixi | Compressed source EnvForge + adapter / Pixi |
|---:|---:|---:|---:|
| 10 | 9.73 / 35.74 | 9.78 / 63.29 | 97.17 / 90.56 |
| 50 | 16.49 / 50.77 | 23.40 / 181.22 | 424.29 / 314.24 |
| 100 | 27.40 / 42.75 | 39.41 / 307.82 | 792.37 / 574.00 |
| 128 | 32.03 / 47.04 | 50.46 / 370.02 | 995.59 / 727.51 |

At 128 packages, median peak RSS for unpacked install was 3.25 MiB for
EnvForge and 37.50 MiB for Pixi. The graph models branching and shared
dependencies using synthetic exact-version packages. The compressed
workflow times EnvForge with the benchmark adapter and Pixi with native
archive support. Cold network timing remains unavailable. Treat the
results as measurements of these local workflows on this host.

```bash
ENVFORGE_BENCH_GRAPH=dag bash scripts/benchmark-v1-scale.sh \
  target/release/envforge /path/to/pixi /path/to/hyperfine BENCHMARKS_V1.json
```

[Final V1 raw samples and binary hashes](BENCHMARKS_V1.json)
