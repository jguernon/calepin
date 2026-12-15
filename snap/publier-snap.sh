#!/usr/bin/env bash
# Calepin — the snap (Snap Store name: calepin), from the release binary.
#
#   snap/publier-snap.sh                    build .cache/snap/calepin_<version>_amd64.snap
#                                           (runs paquets/empaqueter.sh --sans-apk if its
#                                           binary isn't at Cargo.toml's version)
#   snap/publier-snap.sh --envoyer [canal]  build, upload and release on <canal> (default: edge)
#
# Without --envoyer, nothing leaves this computer. No root, no LXD: this host is
# Ubuntu 26.04 like core26 (--destructive-mode).
set -euo pipefail
umask 022
PROJET="$(cd "$(dirname "$0")/.." && pwd)"
S="$PROJET/.cache/snap"
BIN="$PROJET/.cache/paquets-build/bin/calepin"
ENVOYER=0
CANAL=edge
if [[ "${1:-}" == "--envoyer" ]]; then ENVOYER=1; CANAL="${2:-edge}"
elif [[ -n "${1:-}" ]]; then echo "option inconnue : $1" >&2; exit 2; fi

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$PROJET/Cargo.toml" | head -1)"
a_jour() { [[ -x "$BIN" && "$("$BIN" --version)" == "calepin $VERSION" ]]; }
a_jour || "$PROJET/paquets/empaqueter.sh" --sans-apk
a_jour || { echo "binaire absent ou pas à la version $VERSION" >&2; exit 1; }
echo "== Calepin $VERSION"

# snapcraft breaks on a path with spaces (« Projects CODE 2 »): the work folder is
# in the deepest parent without any, on the same disk, and is removed afterwards.
base="$S"
while [[ "$base" == *" "* ]]; do base="$(dirname "$base")"; done
P="$(mktemp -d "$base/.calepin-snap-XXXXXX")"
[[ "$P" != *" "* ]] || { echo "dossier de travail avec des espaces : $P" >&2; exit 1; }
trap 'rm -rf -- "${P:?}"' EXIT
mkdir -p "$S" "$P/snap/gui" "$P/tmp" "$P/racine/usr/lib/calepin" "$P/racine/usr/share/applications"
cp "$PROJET/snap/snapcraft.yaml" "$P/snap/snapcraft.yaml"
install -m644 "$PROJET/assets/icon/calepin.svg" "$P/snap/gui/calepin.svg"
install -m755 "$BIN" "$P/racine/usr/lib/calepin/calepin"
install -m644 "$PROJET/LICENSE" "$P/racine/usr/lib/calepin/LICENSE"
echo "$VERSION" > "$P/racine/version"
# calepin_calepin: the window's app id in the snap (src/main.rs).
sed -e 's|^Icon=.*|Icon=${SNAP}/meta/gui/icon.svg|' -e 's|^StartupWMClass=.*|StartupWMClass=calepin_calepin|' \
    "$PROJET/paquets/calepin.desktop" > "$P/racine/usr/share/applications/calepin.desktop"

SORTIE="$S/calepin_${VERSION}_amd64.snap"
rm -f -- "$SORTIE"
(
    cd "$P"
    export XDG_CACHE_HOME="$S/xdg-cache" XDG_STATE_HOME="$S/xdg-state" TMPDIR="$P/tmp"
    snapcraft pack --destructive-mode --output "$P/calepin.snap"
    mv "$P/calepin.snap" "$SORTIE"
)
LISTE="$(unsquashfs -l "$SORTIE")"
for f in usr/lib/calepin/calepin usr/bin/xclip meta/snap.yaml meta/gui/icon.svg meta/gui/calepin.desktop \
    snap/command-chain/desktop-launch snap/command-chain/gpu-2604-wrapper; do
    grep -qx "squashfs-root/$f" <<<"$LISTE" || { echo "MANQUE : $f" >&2; exit 1; }
done
ls -la "$SORTIE"

if [[ $ENVOYER == 1 ]]; then
    snapcraft upload --release="$CANAL" "$SORTIE"
else
    echo "== non envoyé (--envoyer [canal] pour le Snap Store)"
fi
