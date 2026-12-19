#!/usr/bin/env python3
"""Validate release metadata and package the already-built native interpreter.

Only Python's standard library is needed. The matrix is kept here so the
build and the final asset verification agree on the exact supported targets.
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "release-assets"
TARGETS = {
    "x86_64-unknown-linux-musl": "ubuntu-24.04",
    "aarch64-unknown-linux-musl": "ubuntu-24.04-arm",
    "x86_64-apple-darwin": "macos-15-intel",
    "aarch64-apple-darwin": "macos-15",
    "x86_64-pc-windows-msvc": "windows-2025",
}


def read_toml(path: Path) -> dict:
    with path.open("rb") as file:
        return tomllib.load(file)


def validate(root: Path, tag: str | None = None) -> str:
    version = read_toml(root / "Cargo.toml")["package"]["version"]
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", version):
        raise ValueError(f"Expected a stable version, got {version}")
    expected = f"v{version}"
    if tag is not None and tag != expected:
        raise ValueError(f"Tag {tag} does not match Cargo.toml ({expected})")
    if read_toml(root / "wasm/Cargo.toml")["package"]["version"] != version:
        raise ValueError("Native and WebAssembly versions must agree")
    for lock, names in [("Cargo.lock", {"quix"}), ("wasm/Cargo.lock", {"quix", "quix-wasm"})]:
        packages = {p["name"]: p["version"] for p in read_toml(root / lock)["package"] if p["name"] in names}
        if packages != {name: version for name in names}:
            raise ValueError(f"{lock} does not match the release version; update the lockfile")
    notes = root / "release-notes" / f"{expected}.md"
    if not notes.is_file() or not notes.read_text(encoding="utf-8").strip():
        raise ValueError(f"Missing release notes: {notes.relative_to(root)}")
    return version


def asset_name(version: str, target: str) -> str:
    extension = "zip" if "windows" in target else "tar.gz"
    return f"quix-v{version}-{target}.{extension}"


def package(root: Path, target: str, version: str) -> Path:
    if target not in TARGETS:
        raise ValueError(f"Unsupported release target: {target}")
    if validate(root) != version:
        raise ValueError("Package version does not match the manifests")
    binary_name = "quix.exe" if "windows" in target else "quix"
    binary = root / "target" / target / "release" / binary_name
    # Verify the exact executable being distributed, not another PATH entry.
    reported = subprocess.check_output([str(binary), "--version"], text=True).strip()
    if reported != f"Quix {version}":
        raise ValueError(f"Unexpected executable version: {reported}")
    if subprocess.check_output([str(binary), "run", str(root / "examples/hello.qx")], text=True) != "Hello World!\n":
        raise ValueError("Packaged executable failed the Hello World test")
    files = [(binary, binary_name), (root / "README.md", "README.md"),
             (root / "SPEC.md", "SPEC.md")]
    files.extend((path, path.relative_to(root).as_posix()) for path in sorted((root / "examples").iterdir()) if path.is_file())
    output = root / "release-assets" / asset_name(version, target)
    output.parent.mkdir(exist_ok=True)
    if output.suffix == ".zip":
        with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED) as archive:
            for path, name in files:
                archive.write(path, name)
    else:
        # tar, unlike a bare Actions artifact, preserves executable permissions.
        with tarfile.open(output, "w:gz") as archive:
            for path, name in files:
                archive.add(path, arcname=name, recursive=False)
    return output


def checksums(directory: Path, version: str) -> Path:
    expected = {asset_name(version, target) for target in TARGETS}
    actual = {path.name for path in directory.iterdir() if path.name != "SHA256SUMS"}
    if actual != expected:
        raise ValueError(f"Release assets mismatch; missing: {sorted(expected - actual)}, unexpected: {sorted(actual - expected)}")
    lines = []
    for name in sorted(expected):
        with (directory / name).open("rb") as file:
            digest = hashlib.file_digest(file, "sha256").hexdigest()
        lines.append(f"{digest}  {name}\n")
    output = directory / "SHA256SUMS"
    output.write_text("".join(lines), encoding="ascii", newline="\n")
    return output


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    check = sub.add_parser("validate")
    check.add_argument("--tag")
    sub.add_parser("matrix")
    pack = sub.add_parser("package")
    pack.add_argument("--target", required=True, choices=TARGETS)
    pack.add_argument("--version", required=True)
    digest = sub.add_parser("checksums")
    digest.add_argument("--version", required=True)
    args = parser.parse_args()
    try:
        if args.command == "validate":
            print(validate(ROOT, args.tag))
        elif args.command == "matrix":
            print(json.dumps({"include": [{"target": target, "runner": runner} for target, runner in TARGETS.items()]}, separators=(",", ":")))
        elif args.command == "package":
            print(package(ROOT, args.target, args.version))
        elif args.command == "checksums":
            print(checksums(ASSETS, args.version))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Release validation failed: {error}\n")


if __name__ == "__main__":
    main()
