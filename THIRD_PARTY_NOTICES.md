# Third-party dependency license review

EnvForge V1's locked dependency graph contains 164 crates.io packages across
the supported native build targets. All packages declare license metadata in
Cargo. Most use SPDX license identifiers and expressions; three crates use
the legacy `MIT/Apache-2.0` shorthand and ship both texts. The expressions
include MIT, Apache-2.0, ISC, BSD-2-Clause, BSD-3-Clause, Zlib, Unicode-3.0,
CDLA-Permissive-2.0,
Unlicense, and Apache-2.0 WITH LLVM-exception. Some packages offer multiple
license alternatives; the release archive preserves all license text shipped with
each selected crate, rather than choosing an unstated alternative.

The review found no standalone `NOTICE` files. One dependency includes
`NOTICES.md`; the release collector includes it along with package license
files. All locked crates except `r-efi` include conventional license text.
`r-efi` declares permissive alternatives as well as LGPL-2.1-or-later but is
not selected for EnvForge's Linux, Windows, or macOS target graphs. The
collector verifies the target-filtered dependency set and fails if a selected
crate lacks license metadata or a packaged license/notice text.

Before packaging, the manual release workflow runs
[`scripts/package-third-party-notices.py`](scripts/package-third-party-notices.py)
against the locked Cargo graph for that runner's native target. Each release
archive contains `LICENSE` and the generated `THIRD_PARTY_NOTICES.txt`, with
the crate name, version, declared license expression, and packaged license
and notice files. This is a package-metadata/file review, not legal advice;
maintainers should review this inventory again when dependencies change.

To reproduce the review locally:

```sh
cargo metadata --locked --format-version 1
python3 scripts/package-third-party-notices.py \
  --target "$(rustc -vV | sed -n 's/^host: //p')" \
  --output /tmp/THIRD_PARTY_NOTICES.txt
```
