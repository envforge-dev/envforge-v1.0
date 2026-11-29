#!/usr/bin/env python3
"""Collect license and notice files for registry dependencies in a native build."""

import argparse
import json
import re
import subprocess
from pathlib import Path


LICENSE_NAME = re.compile(r"^(license|licence|copying|notice|notices)(?:[-_.].*)?$", re.I)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--target", required=True, help="Rust target triple")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()

    metadata = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--locked",
                "--format-version",
                "1",
                "--filter-platform",
                args.target,
            ],
            text=True,
        )
    )
    packages = [
        package
        for package in metadata["packages"]
        if (package.get("source") or "").startswith("registry+")
    ]
    sections = [
        "THIRD-PARTY LICENSES AND NOTICES",
        f"Generated from Cargo.lock for Rust target {args.target}.",
        f"Registry packages included in the resolved target graph: {len(packages)}.",
        "EnvForge is separately licensed under the Apache License 2.0; see LICENSE.",
        "",
    ]

    missing = []
    for package in sorted(packages, key=lambda item: (item["name"], item["version"])):
        if not package.get("license"):
            missing.append(f"{package['name']} {package['version']}: missing SPDX license metadata")
            continue

        root = Path(package["manifest_path"]).parent.resolve()
        license_paths = set()
        for path in root.iterdir():
            if path.is_file() and LICENSE_NAME.match(path.name):
                license_paths.add(path)

        declared_file = package.get("license_file")
        if declared_file:
            source_path = root / declared_file
            path = source_path.resolve()
            if source_path.is_symlink() or root not in path.parents or not path.is_file():
                missing.append(f"{package['name']} {package['version']}: invalid license_file path")
            else:
                license_paths.add(path)

        if not license_paths:
            missing.append(f"{package['name']} {package['version']}: no packaged license/notice text")
            continue

        sections.extend(
            [
                "=" * 78,
                f"{package['name']} {package['version']} — {package['license']}",
                "=" * 78,
                "",
            ]
        )
        for path in sorted(license_paths, key=lambda item: item.name.lower()):
            if path.is_symlink():
                missing.append(f"{package['name']} {package['version']}: symlinked notice file")
                continue
            data = path.read_bytes()
            try:
                text = data.decode("utf-8")
            except UnicodeDecodeError:
                missing.append(f"{package['name']} {package['version']}: non-UTF-8 notice file")
                continue
            sections.extend(
                [
                    f"--- {path.name} ---",
                    text.rstrip(),
                    "",
                ]
            )

    if missing:
        raise SystemExit("Cannot create complete third-party notices:\n" + "\n".join(missing))

    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text("\n".join(sections).rstrip() + "\n", encoding="utf-8")
    print(f"Generated notices for {len(packages)} registry packages: {args.output}")


if __name__ == "__main__":
    main()
