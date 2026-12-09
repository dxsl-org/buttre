#!/usr/bin/env bash
# Package each Nôm font that installers/fonts/fetch_fonts.py staged in
# target/fonts/<id>/ as its own noarch package, buttre-fonts-<id>:
#   target/fonts-pkg/buttre-fonts-<id>_<version>_all.deb   (dpkg-deb)
#   target/fonts-pkg/buttre-fonts-<id>-<version>-1.noarch.rpm (rpmbuild)
# deb/rpm have no install-time UI, so the choice is which of these packages
# the user installs next to buttre. Fonts land in their own directory under
# /usr/share/fonts, so a distro copy of the same font never conflicts.
#
# Nothing staged → nothing built, exit 0: fonts are optional. rpmbuild
# missing → deb only, with a message.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

FONTS_DIR="target/fonts"
OUT_DIR="target/fonts-pkg"
MAINTAINER="buttre project <noreply@buttre.dev>"

# Cleared first: a cached target/ must not publish packages from a run
# whose fonts are now disabled.
rm -rf "$OUT_DIR"
shopt -s nullglob
METAS=("$FONTS_DIR"/*/font.meta)
if [ "${#METAS[@]}" -eq 0 ]; then
    echo "==> No Nôm fonts staged (python3 installers/fonts/fetch_fonts.py) - skipping font packages"
    exit 0
fi

mkdir -p "$OUT_DIR"
HAVE_RPMBUILD=0
if command -v rpmbuild >/dev/null 2>&1; then
    HAVE_RPMBUILD=1
else
    echo "==> rpmbuild not installed - building the font .deb packages only"
fi

meta_get() {  # <font.meta> <key>
    sed -n "s/^$2=//p" "$1"
}

for META in "${METAS[@]}"; do
    SRC="$(dirname "$META")"
    ID="$(meta_get "$META" id)"
    TITLE="$(meta_get "$META" title)"
    VERSION="$(meta_get "$META" version)"
    LICENSE="$(meta_get "$META" license)"
    HOMEPAGE="$(meta_get "$META" homepage)"
    SUMMARY="$(meta_get "$META" summary)"
    read -r -a FILES <<< "$(meta_get "$META" files)"
    # The id lands in package names, paths and the rpm spec.
    if [[ ! "$ID" =~ ^[a-z0-9]+$ ]] || [ "${#FILES[@]}" -eq 0 ]; then
        echo "Malformed $META" >&2
        exit 1
    fi
    PKG="buttre-fonts-$ID"
    FONT_DEST="usr/share/fonts/truetype/buttre-$ID"
    DESCRIPTION="$SUMMARY, for viewing Chu Nom typed with the buttre input method."

    echo "==> Building $PKG $VERSION (.deb)..."
    STAGE="$(mktemp -d)"
    # mktemp makes it 0700; it becomes the package's "./" entry.
    chmod 755 "$STAGE"
    mkdir -p "$STAGE/DEBIAN" "$STAGE/$FONT_DEST" "$STAGE/usr/share/doc/$PKG"
    for f in "${FILES[@]}"; do
        install -m 644 "$SRC/$f" "$STAGE/$FONT_DEST/$f"
    done
    {
        echo "$TITLE $VERSION - $HOMEPAGE"
        echo "License: $LICENSE"
        echo ""
        cat "$SRC/LICENSE.txt"
    } > "$STAGE/usr/share/doc/$PKG/copyright"
    chmod 644 "$STAGE/usr/share/doc/$PKG/copyright"
    # No postinst: fontconfig's dpkg trigger on /usr/share/fonts runs fc-cache.
    cat > "$STAGE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VERSION
Architecture: all
Maintainer: $MAINTAINER
Installed-Size: $(du -sk "$STAGE/usr" | cut -f1)
Section: fonts
Priority: optional
Homepage: $HOMEPAGE
Description: $TITLE font for Chu Nom (buttre)
 $DESCRIPTION
EOF
    dpkg-deb --root-owner-group --build "$STAGE" "$OUT_DIR/${PKG}_${VERSION}_all.deb" >/dev/null
    rm -rf "$STAGE"

    if [ "$HAVE_RPMBUILD" -eq 1 ]; then
        echo "==> Building $PKG $VERSION (.rpm)..."
        TOPDIR="$(mktemp -d)"
        SPEC="$TOPDIR/$PKG.spec"
        RPM_FONT_DEST="/usr/share/fonts/buttre-$ID"
        {
            echo "Name: $PKG"
            echo "Version: $VERSION"
            echo "Release: 1"
            echo "Summary: $TITLE font for Chu Nom (buttre)"
            echo "License: $LICENSE"
            echo "URL: $HOMEPAGE"
            echo "BuildArch: noarch"
            echo "%global debug_package %{nil}"
            echo ""
            echo "%description"
            echo "$DESCRIPTION"
            echo ""
            echo "%install"
            echo "mkdir -p %{buildroot}$RPM_FONT_DEST %{buildroot}%{_datadir}/licenses/%{name}"
            for f in "${FILES[@]}"; do
                echo "install -m 644 '$REPO_ROOT/$SRC/$f' %{buildroot}$RPM_FONT_DEST/"
            done
            echo "install -m 644 '$REPO_ROOT/$SRC/LICENSE.txt' %{buildroot}%{_datadir}/licenses/%{name}/LICENSE.txt"
            echo ""
            # Older distros lack fontconfig's rpm file triggers.
            echo "%post"
            echo "command -v fc-cache >/dev/null 2>&1 && fc-cache -s $RPM_FONT_DEST >/dev/null 2>&1 || :"
            echo "%postun"
            echo "command -v fc-cache >/dev/null 2>&1 && fc-cache -s >/dev/null 2>&1 || :"
            echo ""
            echo "%files"
            echo "$RPM_FONT_DEST"
            echo "%license %{_datadir}/licenses/%{name}/LICENSE.txt"
        } > "$SPEC"
        rpmbuild -bb --quiet \
            --define "_topdir $TOPDIR" \
            --define "_rpmdir $REPO_ROOT/$OUT_DIR" \
            --define "_build_name_fmt %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm" \
            "$SPEC"
        rm -rf "$TOPDIR"
    fi
done

echo "Font packages:"
ls -lh "$OUT_DIR"
