#!/usr/bin/env bash
# Build or update the GPG-signed APT and RPM repositories hosted on GitHub Pages
# (gh-pages branch: https://dxsl-org.github.io/buttre or a custom CNAME such as
# https://buttre.dxsl.org).
#
# Preserves existing unrelated paths on gh-pages (such as dev/bench/ and CNAME).
#
# Layout written under --site-dir:
#   .nojekyll
#   index.html
#   buttre-archive-keyring.gpg          (binary OpenPGP key for APT signed-by=)
#   buttre-archive-keyring.asc          (armored OpenPGP key for RPM / gpg)
#   apt/
#     pool/main/*.deb
#     dists/stable/main/binary-amd64/{Packages,Packages.gz}
#     dists/stable/main/binary-all/{Packages,Packages.gz}
#     dists/stable/{Release,Release.gpg,InRelease}
#   rpm/
#     packages/*.rpm                    (signed with rpmsign)
#     repodata/{repomd.xml,repomd.xml.asc,...}
#     buttre.repo
#
# Required environment:
#   LINUX_GPG_PRIVATE_KEY  ASCII-armored OpenPGP private key (or signing subkey)
# Optional environment:
#   LINUX_GPG_PASSPHRASE   Passphrase for the private key (empty if none)
#
# Required tools: gpg, dpkg-deb, dpkg-scanpackages, apt-ftparchive, rpm, rpmsign, createrepo_c
set -euo pipefail

SITE_DIR=""
PACKAGES_DIR=""
VERSION=""
BASE_URL=""

while [ "$#" -gt 0 ]; do
    case "$1" in
        --site-dir)     SITE_DIR="$2"; shift 2 ;;
        --packages-dir) PACKAGES_DIR="$2"; shift 2 ;;
        --version)      VERSION="$2"; shift 2 ;;
        --base-url)     BASE_URL="$2"; shift 2 ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

if [ -z "$SITE_DIR" ] || [ -z "$PACKAGES_DIR" ] || [ -z "$VERSION" ]; then
    echo "Usage: $0 --site-dir DIR --packages-dir DIR --version VER [--base-url URL]" >&2
    exit 2
fi

if [ -z "${LINUX_GPG_PRIVATE_KEY:-}" ]; then
    echo "::error::LINUX_GPG_PRIVATE_KEY is empty — cannot publish signed APT/RPM repositories" >&2
    exit 1
fi

for cmd in gpg dpkg-deb apt-ftparchive rpm rpmsign createrepo_c gzip; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
        echo "::error::Required command not found: $cmd" >&2
        exit 1
    fi
done

mkdir -p "$SITE_DIR"
SITE_DIR="$(cd "$SITE_DIR" && pwd)"
PACKAGES_DIR="$(cd "$PACKAGES_DIR" && pwd)"

# Auto-detect custom domain from gh-pages CNAME when --base-url is not given.
if [ -z "$BASE_URL" ]; then
    if [ -f "$SITE_DIR/CNAME" ]; then
        CNAME_HOST="$(tr -d '\r\n ' < "$SITE_DIR/CNAME")"
        if [ -n "$CNAME_HOST" ]; then
            BASE_URL="https://${CNAME_HOST}"
        fi
    fi
fi
BASE_URL="${BASE_URL:-https://dxsl-org.github.io/buttre}"
BASE_URL="${BASE_URL%/}"

GPG_BIN="$(command -v gpg)"
WORK="$(mktemp -d)"
cleanup() {
    rm -rf "$WORK"
}
trap cleanup EXIT

export GNUPGHOME="$WORK/gnupg"
mkdir -p "$GNUPGHOME"
chmod 700 "$GNUPGHOME"

PASSFILE="$WORK/passphrase"
(umask 077 && printf '%s' "${LINUX_GPG_PASSPHRASE:-}" > "$PASSFILE")

printf '%s\n' "$LINUX_GPG_PRIVATE_KEY" | "$GPG_BIN" \
    --batch --yes --pinentry-mode loopback --passphrase-file "$PASSFILE" \
    --import >/dev/null 2>&1

KEY_INFO="$("$GPG_BIN" --batch --with-colons --list-secret-keys)"
PRIMARY_FP="$(printf '%s\n' "$KEY_INFO" | awk -F: '
    $1 == "sec" { want = 1; next }
    want && $1 == "fpr" { print $10; exit }
')"
SIGN_FP="$(printf '%s\n' "$KEY_INFO" | awk -F: '
    $1 == "ssb" { want = ($2 !~ /^[red]$/ && $12 ~ /s/); next }
    want && $1 == "fpr" { print $10; exit }
')"
if [ -z "$SIGN_FP" ]; then
    SIGN_FP="$PRIMARY_FP"
fi
if [ -z "$PRIMARY_FP" ] || [ -z "$SIGN_FP" ]; then
    echo "::error::LINUX_GPG_PRIVATE_KEY contains no usable OpenPGP secret signing key" >&2
    exit 1
fi

echo "==> Publishing APT + RPM repositories for buttre $VERSION"
echo "    Base URL:    $BASE_URL"
echo "    OpenPGP key: $PRIMARY_FP (signing: $SIGN_FP)"

# ── 1. Export public keyrings at site root ──────────────────────────────────
"$GPG_BIN" --batch --yes --armor --export "$PRIMARY_FP" > "$SITE_DIR/buttre-archive-keyring.asc"
"$GPG_BIN" --batch --yes --export "$PRIMARY_FP" > "$SITE_DIR/buttre-archive-keyring.gpg"
touch "$SITE_DIR/.nojekyll"

RPMDB="$WORK/rpmdb"
mkdir -p "$RPMDB"
rpm --dbpath "$RPMDB" --initdb
rpm --dbpath "$RPMDB" --import "$SITE_DIR/buttre-archive-keyring.asc"

# ── 2. Update APT pool + signed metadata ────────────────────────────────────
APT_DIR="$SITE_DIR/apt"
APT_POOL="$APT_DIR/pool/main"
mkdir -p "$APT_POOL"

mapfile -t INCOMING_DEBS < <(find "$PACKAGES_DIR" -type f -name '*.deb' | sort)
if [ "${#INCOMING_DEBS[@]}" -eq 0 ]; then
    echo "::error::No .deb packages found under $PACKAGES_DIR" >&2
    exit 1
fi

shopt -s nullglob
for deb in "${INCOMING_DEBS[@]}"; do
    pkg_name="$(dpkg-deb -f "$deb" Package)"
    base_name="$(basename "$deb")"
    dest="$APT_POOL/$base_name"

    # Remove older versions of the same Debian package while keeping other
    # packages (e.g. font packages when a run skips fonts) intact.
    for existing in "$APT_POOL"/*.deb; do
        existing_name="$(dpkg-deb -f "$existing" Package)"
        if [ "$existing_name" = "$pkg_name" ] && [ "$(basename "$existing")" != "$base_name" ]; then
            echo "    APT replace: removing old $(basename "$existing")"
            rm -f "$existing"
        fi
    done

    if [ -f "$dest" ] && cmp -s "$deb" "$dest"; then
        echo "    APT keep unchanged: $base_name"
    else
        echo "    APT stage: $base_name ($pkg_name)"
        cp "$deb" "$dest"
    fi
done

DIST_DIR="$APT_DIR/dists/stable"
BIN_AMD64="$DIST_DIR/main/binary-amd64"
BIN_ALL="$DIST_DIR/main/binary-all"
mkdir -p "$BIN_AMD64" "$BIN_ALL"

(
    cd "$APT_DIR"
    # Use apt-ftparchive (not `dpkg-scanpackages --arch`) because our release
    # .deb filenames end in `-linux-x86_64.deb` rather than `_amd64.deb`.
    # Filter by the real Architecture field from each package's control stanza:
    # binary-amd64 gets amd64 + all so a single `[arch=amd64]` sources entry
    # exposes buttre, fcitx5-buttre and the optional noarch font packages.
    ALL_STANZAS="$WORK/Packages.all-stanzas"
    apt-ftparchive packages pool/main > "$ALL_STANZAS"

    awk 'BEGIN{RS=""; ORS="\n\n"} /(^|\n)Architecture: (amd64|all)(\n|$)/' "$ALL_STANZAS" > "$BIN_AMD64/Packages"
    gzip -9 -k -f -n "$BIN_AMD64/Packages"

    awk 'BEGIN{RS=""; ORS="\n\n"} /(^|\n)Architecture: all(\n|$)/' "$ALL_STANZAS" > "$BIN_ALL/Packages"
    gzip -9 -k -f -n "$BIN_ALL/Packages"
)

rm -f "$DIST_DIR/Release" "$DIST_DIR/Release.gpg" "$DIST_DIR/InRelease"

apt-ftparchive \
    -o "APT::FTPArchive::Release::Origin=buttre" \
    -o "APT::FTPArchive::Release::Label=buttre" \
    -o "APT::FTPArchive::Release::Suite=stable" \
    -o "APT::FTPArchive::Release::Codename=stable" \
    -o "APT::FTPArchive::Release::Architectures=amd64 all" \
    -o "APT::FTPArchive::Release::Components=main" \
    -o "APT::FTPArchive::Release::Description=Official APT repository for the buttre Vietnamese input method" \
    release "$DIST_DIR" > "$WORK/Release"
mv "$WORK/Release" "$DIST_DIR/Release"

"$GPG_BIN" --batch --yes --armor --detach-sign \
    --pinentry-mode loopback --passphrase-file "$PASSFILE" \
    --digest-algo SHA256 \
    -u "${SIGN_FP}!" \
    -o "$DIST_DIR/Release.gpg" "$DIST_DIR/Release"

"$GPG_BIN" --batch --yes --clearsign \
    --pinentry-mode loopback --passphrase-file "$PASSFILE" \
    --digest-algo SHA256 \
    -u "${SIGN_FP}!" \
    -o "$DIST_DIR/InRelease" "$DIST_DIR/Release"

"$GPG_BIN" --batch --verify "$DIST_DIR/Release.gpg" "$DIST_DIR/Release"
"$GPG_BIN" --batch --verify "$DIST_DIR/InRelease"

# ── 3. Update RPM packages + signed repodata ────────────────────────────────
RPM_DIR="$SITE_DIR/rpm"
RPM_PKGS="$RPM_DIR/packages"
mkdir -p "$RPM_PKGS"

mapfile -t INCOMING_RPMS < <(find "$PACKAGES_DIR" -type f -name '*.rpm' | sort)
if [ "${#INCOMING_RPMS[@]}" -eq 0 ]; then
    echo "::error::No .rpm packages found under $PACKAGES_DIR" >&2
    exit 1
fi

for rpm_file in "${INCOMING_RPMS[@]}"; do
    pkg_name="$(rpm -qp --nosignature --qf '%{NAME}' "$rpm_file")"
    pkg_vr="$(rpm -qp --nosignature --qf '%{VERSION}-%{RELEASE}' "$rpm_file")"
    base_name="$(basename "$rpm_file")"
    dest="$RPM_PKGS/$base_name"

    # For large third-party font RPMs whose version hasn't changed, keep the
    # existing signed RPM byte-for-byte if it already verifies against the
    # active signing key — avoids committing 45+ MB of duplicate blobs on
    # every release.
    if [[ "$pkg_name" == buttre-fonts-* ]] && [ -f "$dest" ]; then
        existing_vr="$(rpm -qp --nosignature --qf '%{VERSION}-%{RELEASE}' "$dest")"
        if [ "$existing_vr" = "$pkg_vr" ] \
            && rpm --dbpath "$RPMDB" --checksig "$dest" 2>/dev/null | grep -q 'digests signatures OK'; then
            echo "    RPM keep unchanged (valid sig): $base_name"
            continue
        fi
    fi

    # Remove older versions of the same RPM package.
    for existing in "$RPM_PKGS"/*.rpm; do
        existing_name="$(rpm -qp --nosignature --qf '%{NAME}' "$existing")"
        if [ "$existing_name" = "$pkg_name" ] && [ "$(basename "$existing")" != "$base_name" ]; then
            echo "    RPM replace: removing old $(basename "$existing")"
            rm -f "$existing"
        fi
    done

    echo "    RPM stage: $base_name ($pkg_name $pkg_vr)"
    cp "$rpm_file" "$dest"

    # Sign on the fly if the incoming RPM is not already signed by this key.
    if ! rpm --dbpath "$RPMDB" --checksig "$dest" 2>/dev/null | grep -q 'digests signatures OK'; then
        echo "    RPM signing in-place: $base_name"
        rpmsign \
            --define "_signature gpg" \
            --define "_gpg_path $GNUPGHOME" \
            --define "_gpg_name ${SIGN_FP}!" \
            --define "_gpg_digest_algo sha256" \
            --define "__gpg $GPG_BIN" \
            --define "_gpg_sign_cmd_extra_args --batch --pinentry-mode loopback --passphrase-file $PASSFILE" \
            --addsign "$dest"
    fi

    if ! rpm --dbpath "$RPMDB" --checksig "$dest" | grep -q 'digests signatures OK'; then
        echo "::error::RPM signature verification failed for $dest" >&2
        exit 1
    fi
done

rm -rf "$RPM_DIR/repodata"
createrepo_c "$RPM_DIR"

"$GPG_BIN" --batch --yes --armor --detach-sign \
    --pinentry-mode loopback --passphrase-file "$PASSFILE" \
    --digest-algo SHA256 \
    -u "${SIGN_FP}!" \
    -o "$RPM_DIR/repodata/repomd.xml.asc" "$RPM_DIR/repodata/repomd.xml"

"$GPG_BIN" --batch --verify "$RPM_DIR/repodata/repomd.xml.asc" "$RPM_DIR/repodata/repomd.xml"

cat > "$RPM_DIR/buttre.repo" <<EOF
[buttre]
name=buttre Vietnamese Input Method
baseurl=${BASE_URL}/rpm
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=${BASE_URL}/buttre-archive-keyring.asc
EOF

# ── 4. Generate landing page (never touches dev/bench/ or CNAME) ────────────
FORMATTED_FP="$(printf '%s' "$PRIMARY_FP" | sed 's/.\{4\}/& /g; s/ $//')"
UPDATED_UTC="$(date -u '+%Y-%m-%d %H:%M UTC')"

cat > "$SITE_DIR/index.html" <<EOF
<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>buttre — Linux Package Repository (APT &amp; RPM)</title>
  <style>
    :root { color-scheme: light dark; }
    body { font-family: system-ui, -apple-system, sans-serif; max-width: 820px; margin: 2rem auto; padding: 0 1.25rem; line-height: 1.6; }
    h1, h2 { line-height: 1.25; }
    pre { padding: 0.9rem 1rem; border-radius: 6px; overflow-x: auto; background: rgba(127,127,127,0.12); }
    code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.92em; }
    .meta { opacity: 0.8; font-size: 0.95rem; }
  </style>
</head>
<body>
  <h1>buttre Linux Package Repository</h1>
  <p class="meta">
    Latest release: <strong>v${VERSION}</strong> &middot; Updated ${UPDATED_UTC}<br>
    OpenPGP fingerprint: <code>${FORMATTED_FP}</code><br>
    Keys: <a href="./buttre-archive-keyring.gpg">buttre-archive-keyring.gpg</a> &middot;
    <a href="./buttre-archive-keyring.asc">buttre-archive-keyring.asc</a> &middot;
    <a href="./rpm/buttre.repo">buttre.repo</a>
  </p>

  <h2>Debian / Ubuntu / Linux Mint / Pop!_OS (APT)</h2>
  <pre><code>curl -fsSL ${BASE_URL}/buttre-archive-keyring.gpg | sudo tee /usr/share/keyrings/buttre-archive-keyring.gpg &gt;/dev/null
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/buttre-archive-keyring.gpg] ${BASE_URL}/apt stable main" | sudo tee /etc/apt/sources.list.d/buttre.list &gt;/dev/null
sudo apt update
sudo apt install buttre
# Optional: sudo apt install fcitx5-buttre buttre-fonts-nomnatong</code></pre>

  <h2>Fedora / RHEL (DNF)</h2>
  <pre><code>sudo curl -fsSL ${BASE_URL}/rpm/buttre.repo -o /etc/yum.repos.d/buttre.repo
sudo dnf install buttre
# Optional: sudo dnf install buttre-fonts-nomnatong</code></pre>

  <h2>openSUSE (Zypper)</h2>
  <pre><code>sudo zypper addrepo -f ${BASE_URL}/rpm/buttre.repo
sudo zypper --gpg-auto-import-keys refresh
sudo zypper install buttre
# Optional: sudo zypper install buttre-fonts-nomnatong</code></pre>

  <p>
    <a href="https://github.com/dxsl-org/buttre">GitHub</a> &middot;
    <a href="https://github.com/dxsl-org/buttre/releases">Releases</a> &middot;
    <a href="https://github.com/dxsl-org/buttre/blob/main/docs/CODE_SIGNING.md">Code signing policy</a> &middot;
    <a href="./dev/bench/">Benchmarks</a>
  </p>
</body>
</html>
EOF

echo "==> APT + RPM repository built cleanly in $SITE_DIR"
