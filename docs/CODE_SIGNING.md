# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by
[SignPath Foundation](https://signpath.org/).

*Chữ ký số miễn phí do SignPath.io cung cấp, chứng chỉ của SignPath Foundation.*

## What is signed

| Platform | Files | Signed by |
|---|---|---|
| Windows | `buttre-<version>-windows-x86_64.msi`, and inside it `buttre.exe`, `buttre_platform.dll`, `buttre_platform_x86.dll`; `buttre.exe` inside `buttre-<version>-windows-x86_64-hook.zip` | SignPath Foundation (via SignPath.io) |
| macOS | `Buttre.app`, `buttre-<version>-macos.pkg` (also notarized by Apple) | The project's Apple Developer ID |
| Linux | `.rpm` (embedded `rpmsign` OpenPGP signature), detached `.asc` signatures for `.deb`, `.rpm` and `SHA256SUMS`, plus APT (`InRelease`/`Release.gpg`) and RPM (`repomd.xml.asc`) repository metadata | The project's OpenPGP release signing key (published at `buttre-archive-keyring.{gpg,asc}`) |

Only binaries built from this repository's source code are code-signed on Windows and macOS.
Third-party Nôm font files (Nom Na Tong and Jigmo) shipped in the optional font packages are
pinned by SHA-256; on Linux their `.rpm` package containers and repository metadata carry the
project's OpenPGP packaging signature so `dnf`/`zypper` (`gpgcheck=1`) and `apt` verify
transport integrity end-to-end.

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

On Linux, import the project's OpenPGP release key and verify either the detached `.asc`
signature or the embedded RPM signature:

```bash
# Detached GPG signature (.deb, .rpm, SHA256SUMS)
curl -fsSL https://dxsl-org.github.io/buttre/buttre-archive-keyring.asc | gpg --import
gpg --verify buttre-<version>-linux-x86_64.deb.asc buttre-<version>-linux-x86_64.deb
gpg --verify SHA256SUMS.asc SHA256SUMS

# Embedded RPM signature
sudo rpm --import https://dxsl-org.github.io/buttre/buttre-archive-keyring.asc
rpm --checksig --verbose buttre-<version>-linux-x86_64.rpm
```

## Linux GPG CI setup (maintainers)

`.github/workflows/release.yml` automatically runs `installers/linux/sign_packages.sh`
(`rpmsign` + detached `.asc` signatures) and `installers/linux/build_repo.sh` (publishing
the signed APT + RPM repository to `gh-pages`) whenever the `LINUX_GPG_PRIVATE_KEY`
repository secret is set. Without it, the release workflow logs a warning and publishes
unsigned Linux packages without failing.

1. Generate a dedicated OpenPGP release signing key (Ed25519 or RSA-4096):
   ```bash
   gpg --quick-generate-key "buttre Release Signing <service@dxsl.org>" ed25519 sign 2y
   ```
2. Export the ASCII-armored private key (or signing subkey) and save it to repository secrets:
   - `LINUX_GPG_PRIVATE_KEY`: output of `gpg --armor --export-secret-keys <KEY_FP>`
   - `LINUX_GPG_PASSPHRASE`: passphrase for the key (optional if empty)
3. Optional custom domain (e.g. `buttre.dxsl.org`):
   - Add a `CNAME` DNS record `buttre.dxsl.org -> dxsl-org.github.io`, set the custom domain in
     **Settings → Pages** (which writes `CNAME` on `gh-pages`), and optionally set repository
     variable `LINUX_REPO_BASE_URL=https://buttre.dxsl.org`.
   - `build_repo.sh` auto-detects `CNAME` on `gh-pages` and preserves `dev/bench/`.

## Reporting

Report a signed binary that seems malicious or tampered with to **service@dxsl.org** and to
SignPath Foundation (<https://signpath.org/>).
