# Procedure QX-R01: Issuing a release

A release is a tagged revision of the native interpreter and the independent
WebAssembly adapter. No release may be issued solely on the grounds that
somebody has become impatient.

## 1. Complete the paperwork

- Update `version` in `Cargo.toml` and `wasm/Cargo.toml` together.
- Refresh both Cargo lockfiles (`cargo check` and
  `cargo check --manifest-path wasm/Cargo.toml`) and commit them.
- Update the README and SPEC revision where applicable. The website reads the
  native manifest version automatically.
- Write `release-notes/vX.Y.Z.md`, with `X.Y.Z` replaced by the exact version.
- Run the existing native, WebAssembly and documentation checks.

## 2. Verify before publication

Run **Release** manually from the Actions tab. This builds and tests the
release matrix, assembles the checked archives and SHA256SUMS in a downloadable
`quix-release-bundle` workflow artifact, without publishing a GitHub Release. The workflow enumerates native targets in
`scripts/release.py`. Only stable `vMAJOR.MINOR.PATCH` tags are accepted.

## 3. Issue the official authorisation

After committing and pushing your changes to `main`, tag that commit. For
example, the first official release:

```sh
git tag -a v1.0.0 -m "Quix v1.0.0: Formal authorisation to commence programming"
git push origin v1.0.0
```

The tag triggers `.github/workflows/release.yml`. The workflow validates the
version and lockfiles, tests each target in release mode, builds and checks the
actual binary, and uploads an archive with the documentation and examples.
Only after all five targets succeed does it verify the complete set of assets,
create SHA256SUMS, and publish the GitHub Release with your version's notes.
The GitHub Pages workflow remains independent and continues to deploy `main`.

| Platform            | Rust target                  | Archive   |
|---------------------|------------------------------|-----------|
| Linux x86-64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86-64      | `x86_64-pc-windows-msvc`     | `.zip`    |

The release archives are unsigned. The checksum manifest is for integrity
checking, not signatures or provenance. Unix archives preserve the executable
permission. No credentials beyond `GITHUB_TOKEN` are needed.

## 4. Handling procedural failure

If a build fails, no new public release is created. If asset upload fails, an
unfinished draft may remain. Rerunning the workflow can resume that draft.
A previously published release is never overwritten by the workflow: use a
new version for changed binaries. Do not move a public release tag.

The target matrix and packaging/checksum implementation share one Python
module; run `python -m unittest discover -s scripts -p 'test_*.py'` locally
with Python 3.11 or later to verify that tooling independently.
