#!/usr/bin/env bash
# Sign Linux release packages with the project GPG key:
#   - Every .rpm is signed in-place via `rpmsign --addsign` and verified
#     against an isolated RPM database containing the matching public key.
#   - Every file passed on the command line (.deb, .rpm, SHA256SUMS, ...)
#     receives an ASCII-armored detached signature (<file>.asc), verified
#     with `gpg --verify`.
#
# Required environment:
#   LINUX_GPG_PRIVATE_KEY  ASCII-armored OpenPGP private key (or signing subkey)
# Optional environment:
#   LINUX_GPG_PASSPHRASE   Passphrase for the private key (empty if none)
#
# Usage:
#   installers/linux/sign_packages.sh <file> [<file> ...]
set -euo pipefail

if [ "$#" -lt 1 ]; then
    echo "Usage: $0 <file> [<file> ...]" >&2
    exit 2
fi

if [ -z "${LINUX_GPG_PRIVATE_KEY:-}" ]; then
    echo "::error::LINUX_GPG_PRIVATE_KEY is empty — cannot sign Linux packages" >&2
    exit 1
fi

for f in "$@"; do
    if [ ! -f "$f" ]; then
        echo "::error::File not found: $f" >&2
        exit 1
    fi
done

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

# Import the secret key in loopback mode so passphrase-protected keys work
# non-interactively on headless CI runners.
printf '%s\n' "$LINUX_GPG_PRIVATE_KEY" | "$GPG_BIN" \
    --batch --yes --pinentry-mode loopback --passphrase-file "$PASSFILE" \
    --import >/dev/null 2>&1

# Pick the active signing key (prefer a valid signing subkey when present so
# offline-master / subkey-only exports work cleanly; otherwise fall back to
# the primary secret key).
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

echo "==> Signing Linux artifacts with OpenPGP key $PRIMARY_FP (signing key: $SIGN_FP)"

PUBKEY_ASC="$WORK/pubkey.asc"
"$GPG_BIN" --batch --armor --export "$PRIMARY_FP" > "$PUBKEY_ASC"

RPMDB="$WORK/rpmdb"
RPMDB_INIT=0
HAVE_RPM=0
for f in "$@"; do
    if [[ "$f" == *.rpm ]]; then
        HAVE_RPM=1
        break
    fi
done

if [ "$HAVE_RPM" -eq 1 ]; then
    if ! command -v rpmsign >/dev/null 2>&1; then
        echo "::error::rpmsign is required to sign .rpm packages (install the 'rpm' package)" >&2
        exit 1
    fi
    mkdir -p "$RPMDB"
    rpm --dbpath "$RPMDB" --initdb
    rpm --dbpath "$RPMDB" --import "$PUBKEY_ASC"
    RPMDB_INIT=1
fi

for f in "$@"; do
    if [[ "$f" == *.rpm ]]; then
        echo "==> rpmsign: $f"
        rpmsign \
            --define "_signature gpg" \
            --define "_gpg_path $GNUPGHOME" \
            --define "_gpg_name ${SIGN_FP}!" \
            --define "_gpg_digest_algo sha256" \
            --define "__gpg $GPG_BIN" \
            --define "_gpg_sign_cmd_extra_args --batch --pinentry-mode loopback --passphrase-file $PASSFILE" \
            --addsign "$f"

        # Verify the embedded RPM OpenPGP signature against our isolated rpmdb.
        CHECKSIG_OUT="$(rpm --dbpath "$RPMDB" --checksig --verbose "$f")"
        echo "$CHECKSIG_OUT"
        if ! rpm --dbpath "$RPMDB" --checksig "$f" | grep -q 'digests signatures OK'; then
            echo "::error::RPM signature verification failed for $f" >&2
            exit 1
        fi
    fi

    echo "==> gpg detach-sign: ${f}.asc"
    "$GPG_BIN" --batch --yes --armor --detach-sign \
        --pinentry-mode loopback --passphrase-file "$PASSFILE" \
        --digest-algo SHA256 \
        -u "${SIGN_FP}!" \
        -o "${f}.asc" "$f"

    "$GPG_BIN" --batch --verify "${f}.asc" "$f"
done

echo "==> Signed and verified $# file(s) (rpmdb_used=$RPMDB_INIT)"
