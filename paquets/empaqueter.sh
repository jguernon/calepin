#!/usr/bin/env bash
# Calepin — the downloadable packages, into .cache/paquets/:
#   calepin_<version>_amd64.deb             Linux (Debian, Ubuntu…), in /usr/lib/calepin
#   calepin-<version>-linux-x86_64.tar.gz   Linux, no install needed (or ./installer.sh into ~/.local)
#   calepin-<version>.apk                   Android, release-signed (if signing/ exists)
#   calepin-<version>.aab                   Android, for Google Play (kept out of SHA256SUMS)
#   SHA256SUMS
#
#   paquets/empaqueter.sh            everything
#   paquets/empaqueter.sh --sans-apk Linux only
# Everything stays in .cache/ (.cache/paquets-build: trees; .cache/paquets: the result).
set -euo pipefail
umask 022
ICI="$(cd "$(dirname "$0")" && pwd)"
PROJET="$(dirname "$ICI")"
C="$PROJET/.cache"
TRAVAIL="$C/paquets-build"
SORTIE="$C/paquets"
APK=1
[[ "${1:-}" == "--sans-apk" ]] && APK=0
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$PROJET/Cargo.toml" | head -1)"
echo "== Calepin $VERSION"
mkdir -p "$TRAVAIL/bin" "$SORTIE"
cd "$PROJET"

# ---- 1. The binaries, release, stripped
PATH="$HOME/.cargo/bin:$PATH" cargo build --release --offline
for f in calepin calepin-serveur; do strip -o "$TRAVAIL/bin/$f" "$C/target/release/$f"; done
GLIBC="$(for f in calepin calepin-serveur; do objdump -T "$TRAVAIL/bin/$f"; done | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -Vu | tail -1)"
echo "== glibc demandée : $GLIBC"

icones() {
    local dest="$1"
    for t in 16 32 48 64 128 256 512; do
        install -Dm644 "assets/icon/calepin-$t.png" "$dest/${t}x${t}/apps/calepin.png"
    done
    install -Dm644 assets/icon/calepin.svg "$dest/scalable/apps/calepin.svg"
}

# ---- 2. The .deb
echo "== .deb"
R="$TRAVAIL/deb"
rm -rf "$R"
mkdir -p "$R/DEBIAN" "$R/usr/lib/calepin" "$R/usr/bin" "$R/usr/share/applications" "$R/usr/share/doc/calepin"
for f in calepin calepin-serveur; do install -m755 "$TRAVAIL/bin/$f" "$R/usr/lib/calepin/$f"; done
ln -s ../lib/calepin/calepin "$R/usr/bin/calepin"
ln -s ../lib/calepin/calepin-serveur "$R/usr/bin/calepin-serveur"
install -m644 "$ICI/calepin.desktop" "$R/usr/share/applications/calepin.desktop"
icones "$R/usr/share/icons/hicolor"
cat > "$R/usr/share/doc/calepin/copyright" <<EOT
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Calepin
Upstream-Contact: https://jonathanguernon.net/calepin/
Source: https://github.com/jguernon/calepin

Files: *
Copyright: 2026 Jonathan Guernon
License: AGPL-3.0-or-later
 Le texte complet de la licence : https://www.gnu.org/licenses/agpl-3.0.txt
EOT
printf 'calepin (%s) unstable; urgency=medium\n\n  * Version %s.\n\n -- Jonathan Guernon <https://jonathanguernon.net/calepin/>  %s\n' \
    "$VERSION" "$VERSION" "$(date -R)" | gzip -9n > "$R/usr/share/doc/calepin/changelog.gz"
find "$R" -type d -exec chmod 755 {} +
TAILLE="$(du -sk --exclude=DEBIAN "$R" | cut -f1)"
cat > "$R/DEBIAN/control" <<EOT
Package: calepin
Version: $VERSION
Architecture: amd64
Maintainer: Jonathan Guernon <https://jonathanguernon.net/calepin/>
Installed-Size: $TAILLE
Depends: libc6 (>= $GLIBC), libgcc-s1, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libvulkan1, libwayland-client0
Recommends: mesa-vulkan-drivers | vulkan-icd, xdg-utils
Section: editors
Priority: optional
Homepage: https://jonathanguernon.net/calepin/
Description: notes et tâches, sans compte
 Calepin garde tes notes et tes tâches : hashtags, tâches et échéances,
 mots de passe cachés, captures à gribouiller, ligne du temps, connecteur
 MCP pour Claude, ChatGPT, Gemini et Grok. La synchro passe par ton propre serveur Calepin
 (calepin-serveur), chiffrée de bout en bout.
EOT
DEB="$SORTIE/calepin_${VERSION}_amd64.deb"
rm -f "$DEB"
dpkg-deb --root-owner-group -Zxz --build "$R" "$DEB" >/dev/null

# ---- 3. The .tar.gz
echo "== .tar.gz"
NOM="calepin-$VERSION-linux-x86_64"
A="$TRAVAIL/tar/$NOM"
rm -rf "$TRAVAIL/tar"
mkdir -p "$A"
for f in calepin calepin-serveur; do install -m755 "$TRAVAIL/bin/$f" "$A/$f"; done
install -m755 "$ICI/installer.sh" "$A/installer.sh"
install -m644 "$ICI/calepin.desktop" "$A/calepin.desktop"
icones "$A/icons"
install -m644 LICENSE "$A/LICENSE"
cat > "$A/LISEZMOI.txt" <<EOT
Calepin $VERSION — Linux x86_64
https://jonathanguernon.net/calepin/

Lancer sans installer :   ./calepin
Installer dans ton compte (~/.local, sans sudo) :   ./installer.sh
Désinstaller :   ./installer.sh --retirer

Il faut : glibc $GLIBC ou plus récente (Ubuntu 26.04, Debian 14…) et Vulkan.

Serveur Calepin (un ordinateur toujours allumé) : dans Réglages > Synchro,
choisis « Serveur Calepin », puis « Jumeler un appareil ».

Code source (AGPL-3.0) : https://github.com/jguernon/calepin
EOT
find "$TRAVAIL/tar" -type d -exec chmod 755 {} +
tar --owner=0 --group=0 --numeric-owner -C "$TRAVAIL/tar" -czf "$SORTIE/$NOM.tar.gz" "$NOM"

# ---- 4. Android, release-signed
if [[ $APK == 1 ]]; then
    echo "== APK"
    "$PROJET/android/compiler.sh" --release >/dev/null
    cp "$C/calepin-$VERSION.apk" "$C/calepin-$VERSION.aab" "$SORTIE/"
fi

# ---- 5. Checksums (the AAB is for Play, not for download)
cd "$SORTIE"
ls calepin_"$VERSION"_amd64.deb "calepin-$VERSION-linux-x86_64.tar.gz" $([[ -f "calepin-$VERSION.apk" ]] && echo "calepin-$VERSION.apk") \
    | xargs sha256sum > SHA256SUMS
echo "== $SORTIE"
ls -la "$SORTIE"
