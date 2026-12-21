# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by
[SignPath Foundation](https://signpath.org/).

*Chữ ký số miễn phí do SignPath.io cung cấp, chứng chỉ của SignPath Foundation.*

## What is signed

| Platform | Files | Signed by |
|---|---|---|
| Windows | `buttre-<version>-windows-x86_64.msi`, and inside it `buttre.exe`, `buttre_platform.dll`, `buttre_platform_x86.dll`; `buttre.exe` inside `buttre-<version>-windows-x86_64-hook.zip` | SignPath Foundation (via SignPath.io) |
| macOS | `Buttre.app`, `buttre-<version>-macos.pkg` (also notarized by Apple) | The project's Apple Developer ID |
| Linux | `.deb`, `.rpm` | Not signed; verify with `SHA256SUMS` and the build attestation below |

Only binaries built from this repository's source code are signed. Third-party files shipped
in the installers (the optional Nôm fonts Nom Na Tong and Jigmo) are not signed.

Every release binary is built by GitHub Actions on GitHub-hosted runners from a tagged commit
of this repository ([`.github/workflows/release.yml`](../.github/workflows/release.yml)). The
Windows packages are submitted to SignPath from that same workflow run, and each signing
request is approved manually by a project approver.

## Team roles

- Committers and reviewers: [members of the dxsl-org organization](https://github.com/orgs/dxsl-org/people)
  with write access to this repository. Changes from anyone else (pull requests) are reviewed by
  a committer before they are merged.
- Approvers: [owners of the dxsl-org organization](https://github.com/orgs/dxsl-org/people?query=role%3Aowner).

All team members use multi-factor authentication for GitHub and SignPath.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically
requested by the user or the person installing or operating it.

buttre processes every keystroke locally. It has no telemetry, no update check and no network
code; settings, macros and learned words stay in the user's profile folder.

## Uninstall

- Windows (MSI): Settings → Apps → Installed apps → **buttre** → Uninstall. The hook ZIP has
  nothing installed: quit `buttre.exe` and delete its folder.
- macOS: see [MACOS_README.md](../MACOS_README.md).
- Linux: `sudo apt remove buttre` or `sudo dnf remove buttre`.

## Verify a download

Every release has a `SHA256SUMS` file and a GitHub build-provenance attestation for every
package.

```bash
sha256sum -c SHA256SUMS --ignore-missing                  # Linux / Git Bash
gh attestation verify buttre-<file> --repo dxsl-org/buttre  # any OS, GitHub CLI
```

On Windows, the signature can also be checked in the file's Properties → Digital Signatures,
or with PowerShell: `Get-AuthenticodeSignature .\buttre-<version>-windows-x86_64.msi`.

## Reporting

Report a signed binary that seems malicious or tampered with to **service@dxsl.org** and to
SignPath Foundation (<https://signpath.org/>).
