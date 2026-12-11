#!/usr/bin/env bash
# Calepin — the macOS package, built on the Mac from this Linux PC (as Jasette):
#   .cache/paquets/calepin-<version>-macos-<arch>.dmg          Calepin.app to drag into Applications
#   .cache/paquets/calepin-<version>-macos-<arch>.dmg.sha256   its SHA-256
#
#   paquets/empaqueter-macos.sh               Apple Silicon (arm64)
#   paquets/empaqueter-macos.sh --universel   arm64 + x86_64 (Intel Macs too)
#
# 1. rsync the sources to the Mac (~/Developer/calepin-macos/src, without .git,
#    .cache, android or signing);
# 2. ssh: macos/construire.sh (cargo, iconutil, codesign, hdiutil);
# 3. the .dmg and its .sha256 come back into .cache/paquets/.
#
# Variables (passed on to the Mac):
#   CALEPIN_MAC        the ssh host (an ssh alias from ~/.ssh/config; default: mac)
#   CALEPIN_IDENTITE   « Developer ID Application: Name (TEAM) »: real signature
#                      (otherwise ad hoc, for testing only)
#   CALEPIN_NOTARY     notarytool profile in the Mac's keychain: notarization and
#                      stapling of the .dmg
# The Mac needs Xcode; Rust (rustup) is in ~/Developer/calepin-macos/outils
# (installed without sudo: see the header of macos/construire.sh).
set -euo pipefail
umask 022

ICI="$(cd "$(dirname "$0")" && pwd)"
PROJET="$(dirname "$ICI")"
SORTIE="${CALEPIN_PAQUETS:-$PROJET/.cache/paquets}"
MAC="${CALEPIN_MAC:-mac}"
DISTANT="Developer/calepin-macos"
mkdir -p "$SORTIE"
cd "$PROJET"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
[[ -n "$VERSION" ]] || { echo "version introuvable dans Cargo.toml" >&2; exit 1; }
# The build number (CFBundleVersion): the number of commits, counted here (no .git on the Mac).
BUILD="$(git rev-list --count HEAD 2>/dev/null || echo 0)"
ARCH_NOM="arm64"
for a in "$@"; do [[ "$a" == --universel ]] && ARCH_NOM="universel"; done
echo "== Calepin $VERSION ($BUILD) pour macOS ($ARCH_NOM), sur $MAC"

echo "== rsync → $MAC:~/$DISTANT/src"
ssh "$MAC" "mkdir -p ~/$DISTANT/src"
rsync -a --delete \
	--exclude .git --exclude .cache --exclude target --exclude android --exclude signing \
	--exclude '*.tmp' \
	./ "$MAC:$DISTANT/src/"

q() { printf '%q' "$1"; }
ENV="CALEPIN_BUILD_MACOS=$(q "$BUILD")"
[[ -n "${CALEPIN_IDENTITE:-}" ]] && ENV+=" CALEPIN_IDENTITE=$(q "$CALEPIN_IDENTITE")"
[[ -n "${CALEPIN_NOTARY:-}" ]] && ENV+=" CALEPIN_NOTARY=$(q "$CALEPIN_NOTARY")"
[[ -n "${CALEPIN_JOBS:-}" ]] && ENV+=" CALEPIN_JOBS=$(q "$CALEPIN_JOBS")"
ARGS=""
for a in "$@"; do ARGS+=" $(q "$a")"; done

echo "== construction sur le Mac"
# caffeinate -i: the Mac does not go to sleep during the build. Keep-alives: a
# dropped connection fails here instead of hanging forever; the Mac also keeps
# the log in sortie/construire.log.
ssh -o ServerAliveInterval=30 -o ServerAliveCountMax=10 "$MAC" \
	"set -o pipefail; mkdir -p ~/$DISTANT/sortie && cd ~/$DISTANT/src && env $ENV caffeinate -i bash macos/construire.sh$ARGS 2>&1 | tee ~/$DISTANT/sortie/construire.log"

echo "== rapatriement"
DMG="calepin-$VERSION-macos-$ARCH_NOM.dmg"
rsync -a "$MAC:$DISTANT/sortie/$DMG" "$MAC:$DISTANT/sortie/$DMG.sha256" "$SORTIE/"
chmod 644 "$SORTIE/$DMG" "$SORTIE/$DMG.sha256"
(cd "$SORTIE" && sha256sum -c "$DMG.sha256")
ls -la "$SORTIE/$DMG" "$SORTIE/$DMG.sha256"
