#!/usr/bin/env bash
# Calepin — the iOS app (SwiftUI, a client of the user's Calepin server), built
# on the Mac from this PC, as Jasette's:
#   .cache/paquets/calepin-<version>-ios.ipa   UNSIGNED .ipa, for AltStore / SideStore
#                                               (which re-sign it with the user's Apple ID)
#
#   paquets/empaqueter-ios.sh               the .ipa
#   paquets/empaqueter-ios.sh simulateur    only Calepin.app for the simulator (testing)
#   paquets/empaqueter-ios.sh tests         the unit tests on a throwaway simulator
#   paquets/empaqueter-ios.sh ecran         the screen tests (fingers on a simulator), see construire-ios.sh
#   paquets/empaqueter-ios.sh appareil      Calepin.app SIGNED for development, installed
#                                           on the iPhone plugged into the Mac
#   paquets/empaqueter-ios.sh appstore      Release archive signed for distribution, exported
#                                           for App Store Connect and SENT there with the Mac's
#                                           Xcode account (see ios/AppStore/GUIDE.md);
#                                           CALEPIN_ENVOYER=non: archive and export only
#
# 1. rsync ios/ to the Mac (~/Developer/calepin-ios/src);
# 2. wait: no build while another one is running (cargo, rustc, xcodebuild,
#    a construire.sh) — the Mac has already crashed under the load;
# 3. ssh: ios/construire-ios.sh under caffeinate -i (xcodebuild -jobs 4);
# 4. the .ipa comes back into .cache/paquets/.
# Every ssh has keep-alives (a dead connection fails within ~2 minutes instead
# of hanging), and the wait for another build gives up after 40 minutes.
# Variables: CALEPIN_VERSION (default: Cargo.toml; App Store needs a higher one than
# the last approved), CALEPIN_MAC (ssh host, default: macminitc), and those passed on
# to construire-ios.sh (CALEPIN_EQUIPE, CALEPIN_APPAREIL, CALEPIN_INSTALLER,
# CALEPIN_ENVOYER). XcodeGen must be in ~/Developer/calepin-ios/outils/xcodegen
# (see ios/README.md).
set -euo pipefail
umask 022

ICI="$(cd "$(dirname "$0")" && pwd)"
PROJET="$(dirname "$ICI")"
SORTIE="${CALEPIN_PAQUETS:-$PROJET/.cache/paquets}"
MAC="${CALEPIN_MAC:-macminitc}"
DISTANT="Developer/calepin-ios"
MODE="${1:-ipa}"
mkdir -p "$SORTIE"
cd "$PROJET"

SSH=(ssh -o ConnectTimeout=15 -o ServerAliveInterval=15 -o ServerAliveCountMax=8)

VERSION="${CALEPIN_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
[[ -n "$VERSION" ]] || { echo "version introuvable dans Cargo.toml" >&2; exit 1; }
# The build number (CFBundleVersion): the number of commits, counted here (no .git on the Mac).
BUILD="$(git rev-list --count HEAD 2>/dev/null || echo 1)"
IPA="calepin-$VERSION-ios.ipa"
echo "== Calepin iOS $VERSION ($BUILD), sur $MAC"

echo "== rsync → $MAC:~/$DISTANT/src"
"${SSH[@]}" "$MAC" "mkdir -p ~/$DISTANT/src"
rsync -a --delete -e "${SSH[*]}" --exclude Calepin.xcodeproj --exclude .DS_Store --exclude AppStore ios/ "$MAC:$DISTANT/src/"

echo "== attente d'une autre compilation sur le Mac, s'il y en a une"
"${SSH[@]}" "$MAC" 'n=0; while pgrep -x cargo >/dev/null || pgrep -x rustc >/dev/null || pgrep -f "construire[.]sh" >/dev/null || pgrep -x xcodebuild >/dev/null; do
	[ $n -eq 0 ] && echo "   une compilation tourne : on attend…"; n=$((n+1)); [ $n -gt 120 ] && { echo "   toujours occupé après 40 min : abandon" >&2; exit 1; }; sleep 20; done'

q() { printf '%q' "$1"; }
ENV="CALEPIN_VERSION=$(q "$VERSION") CALEPIN_BUILD=$(q "$BUILD") CALEPIN_IPA=$(q "$IPA")"
for v in CALEPIN_EQUIPE CALEPIN_APPAREIL CALEPIN_INSTALLER CALEPIN_ENVOYER CALEPIN_ESSAIS CALEPIN_RUNTIME; do
	[[ -n "${!v:-}" ]] && ENV+=" $v=$(q "${!v}")"
done
echo "== construction ($MODE)"
# appareil, appstore: a terminal, for the Mac's password (its keychain is locked over ssh).
TTY=()
[[ ( "$MODE" == appareil || "$MODE" == appstore ) && -t 0 ]] && TTY=(-t)
"${SSH[@]}" "${TTY[@]}" "$MAC" "cd ~/$DISTANT/src && env $ENV caffeinate -i bash construire-ios.sh $(q "$MODE")"

if [[ "$MODE" == ipa ]]; then
	echo "== rapatriement"
	rsync -a -e "${SSH[*]}" "$MAC:$DISTANT/sortie/$IPA" "$SORTIE/"
	chmod 644 "$SORTIE/$IPA"
	(cd "$SORTIE" && sha256sum "$IPA")
	ls -la "$SORTIE/$IPA"
fi
