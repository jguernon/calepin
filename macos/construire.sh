#!/bin/bash
# Calepin for macOS — builds and packages, ON THE MAC (run by
# paquets/empaqueter-macos.sh from the Linux PC, or by hand), like Jasette:
#
#   macos/construire.sh               Apple Silicon (arm64) only
#   macos/construire.sh --universel   arm64 + x86_64 (« universal » binary, lipo)
#
# The working folder is the parent of the source copy:
#   ~/Developer/calepin-macos/
#     src/       the sources (rsync from the PC)
#     outils/    rustup + cargo (RUSTUP_HOME, CARGO_HOME)
#     target/    Rust build (CARGO_TARGET_DIR)
#     sortie/    Calepin.app, the .dmg and its .sha256
#
# Only `calepin` goes in Calepin.app: calepin-serveur is Linux only (systemd).
#
# Variables:
#   CALEPIN_BUILD_MACOS   the number of commits (CFBundleVersion; given by the PC)
#   CALEPIN_IDENTITE      a « Developer ID Application: … (TEAM) » identity from the
#                         keychain: signing with hardened runtime + timestamp.
#                         Without it: ad hoc signing (codesign -s -), for testing.
#   CALEPIN_NOTARY        the name of a notarytool profile in the keychain: the
#                         .dmg is then notarized and stapled.
#   CALEPIN_JOBS          cargo jobs (default 4: go easy on the Mac)
#
# Preparing a Mac (once, no sudo, no Homebrew; Xcode installed):
#   D=~/Developer/calepin-macos; mkdir -p $D/outils && cd $D/outils
#   curl -sSf https://sh.rustup.rs -o rustup-init.sh
#   RUSTUP_HOME=$D/outils/rustup CARGO_HOME=$D/outils/cargo sh rustup-init.sh -y \
#       --no-modify-path --profile minimal -t x86_64-apple-darwin
set -euo pipefail
umask 022

ICI="$(cd "$(dirname "$0")" && pwd)"
SRC="$(dirname "$ICI")"
BASE="$(dirname "$SRC")"
OUTILS="$BASE/outils"
SORTIE="$BASE/sortie"
TRAVAIL="$SORTIE/travail"

UNIVERSEL=0
for a in "$@"; do
	case "$a" in
		--universel) UNIVERSEL=1 ;;
		*) echo "option inconnue : $a" >&2; exit 2 ;;
	esac
done

export RUSTUP_HOME="$OUTILS/rustup" CARGO_HOME="$OUTILS/cargo" CARGO_TARGET_DIR="$BASE/target"
export PATH="$OUTILS/cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export MACOSX_DEPLOYMENT_TARGET=12.0
export CARGO_BUILD_JOBS="${CALEPIN_JOBS:-4}"
[[ -x "$OUTILS/cargo/bin/cargo" ]] || { echo "Rust absent de $OUTILS (voir l'en-tête de ce script)" >&2; exit 1; }
mkdir -p "$SORTIE" "$CARGO_TARGET_DIR"
# Spotlight does not index the build folders.
touch "$CARGO_TARGET_DIR/.metadata_never_index" "$OUTILS/.metadata_never_index"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$SRC/Cargo.toml" | head -1)"
[[ -n "$VERSION" ]] || { echo "version introuvable dans Cargo.toml" >&2; exit 1; }
BUILD="${CALEPIN_BUILD_MACOS:-0}"
echo "== Calepin $VERSION ($BUILD) pour macOS"

RUST_CIBLES=(aarch64-apple-darwin)
[[ $UNIVERSEL == 1 ]] && RUST_CIBLES+=(x86_64-apple-darwin)
rustup target add "${RUST_CIBLES[@]}" >/dev/null

rm -rf "$TRAVAIL"
mkdir -p "$TRAVAIL/bin"
BIN="$TRAVAIL/bin"

# ---- 1. The app (Rust + GPUI) ----
morceaux=()
for t in "${RUST_CIBLES[@]}"; do
	echo "== calepin ($t)"
	(cd "$SRC" && cargo build --release --locked --target "$t" --bin calepin)
	morceaux+=("$CARGO_TARGET_DIR/$t/release/calepin")
done
if [[ ${#morceaux[@]} == 1 ]]; then cp "${morceaux[0]}" "$BIN/calepin"; else lipo -create "${morceaux[@]}" -output "$BIN/calepin"; fi
chmod 755 "$BIN/calepin"
strip -x "$BIN/calepin" 2>/dev/null || true

# ---- 2. Calepin.app ----
echo "== Calepin.app"
APP="$TRAVAIL/Calepin.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
install -m755 "$BIN/calepin" "$APP/Contents/MacOS/calepin"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@BUILD@/$BUILD/g" "$ICI/Info.plist" > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null
printf 'APPL????' > "$APP/Contents/PkgInfo"
cp "$SRC/LICENSE" "$APP/Contents/Resources/LICENSE.txt"

# The icon: an .iconset from the PNGs in assets/icon, then iconutil.
ICONES="$TRAVAIL/calepin.iconset"
mkdir -p "$ICONES"
P="$SRC/assets/icon"
cp "$P/calepin-16.png" "$ICONES/icon_16x16.png"
cp "$P/calepin-32.png" "$ICONES/icon_16x16@2x.png"
cp "$P/calepin-32.png" "$ICONES/icon_32x32.png"
cp "$P/calepin-64.png" "$ICONES/icon_32x32@2x.png"
cp "$P/calepin-128.png" "$ICONES/icon_128x128.png"
cp "$P/calepin-256.png" "$ICONES/icon_128x128@2x.png"
cp "$P/calepin-256.png" "$ICONES/icon_256x256.png"
cp "$P/calepin-512.png" "$ICONES/icon_256x256@2x.png"
cp "$P/calepin-512.png" "$ICONES/icon_512x512.png"
cp "$P/calepin-1024.png" "$ICONES/icon_512x512@2x.png"
iconutil -c icns "$ICONES" -o "$APP/Contents/Resources/calepin.icns"

# ---- 3. Signing ----
if [[ -n "${CALEPIN_IDENTITE:-}" ]]; then
	echo "== signature : $CALEPIN_IDENTITE"
	SIGNE=(codesign --force --timestamp --options runtime --entitlements "$ICI/calepin.entitlements" -s "$CALEPIN_IDENTITE")
else
	echo "== signature ad hoc (essais seulement : Gatekeeper refusera l'app téléchargée)"
	SIGNE=(codesign --force --options runtime --entitlements "$ICI/calepin.entitlements" -s -)
fi
"${SIGNE[@]}" "$APP/Contents/MacOS/calepin"
"${SIGNE[@]}" "$APP"
codesign --verify --strict --verbose=1 "$APP"

# ---- 4. The .dmg (drag Calepin into Applications) ----
ARCH_NOM="arm64"
[[ $UNIVERSEL == 1 ]] && ARCH_NOM="universel"
DMG="$SORTIE/calepin-$VERSION-macos-$ARCH_NOM.dmg"
echo "== $(basename "$DMG")"
SCENE="$TRAVAIL/dmg"
mkdir -p "$SCENE"
cp -R "$APP" "$SCENE/"
ln -s /Applications "$SCENE/Applications"
rm -f "$DMG"
hdiutil create -quiet -volname "Calepin" -srcfolder "$SCENE" -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$DMG"
if [[ -n "${CALEPIN_IDENTITE:-}" ]]; then
	codesign --force --timestamp -s "$CALEPIN_IDENTITE" "$DMG"
fi
if [[ -n "${CALEPIN_NOTARY:-}" ]]; then
	[[ -n "${CALEPIN_IDENTITE:-}" ]] || { echo "CALEPIN_NOTARY demande CALEPIN_IDENTITE (Developer ID)" >&2; exit 1; }
	echo "== notarisation (profil $CALEPIN_NOTARY)"
	xcrun notarytool submit "$DMG" --keychain-profile "$CALEPIN_NOTARY" --wait
	xcrun stapler staple "$DMG"
	xcrun stapler validate "$DMG"
fi
(cd "$SORTIE" && shasum -a 256 "$(basename "$DMG")" > "$(basename "$DMG").sha256")
# Also keep the app outside the .dmg (testing on this Mac).
rm -rf "$SORTIE/Calepin.app"
cp -R "$APP" "$SORTIE/"
"$SORTIE/Calepin.app/Contents/MacOS/calepin" --version
rm -rf "$TRAVAIL"
echo "== fini"
ls -la "$DMG" "$DMG.sha256"
