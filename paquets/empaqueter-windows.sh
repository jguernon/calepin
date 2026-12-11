#!/usr/bin/env bash
# Calepin — the Windows packages (x86_64), built from Linux, into .cache/paquets/:
#   calepin-<version>-windows-x86_64.zip         portable: one folder, to unzip
#   calepin-<version>-windows-x86_64-setup.exe   installer (Inno Setup), into the user's
#                                                account, without administrator rights
#   SHA256SUMS-windows                           the checksums of these two packages
#
#   paquets/empaqueter-windows.sh               everything
#   paquets/empaqueter-windows.sh --sans-setup  without the installer
#
# Modelled on Jasette's (paquets/empaqueter-windows.sh there). The tools (no sudo):
#   - cargo-xwin (cargo install cargo-xwin): the x86_64-pc-windows-msvc target with the
#     Windows CRT and SDK, downloaded once into .cache/xwin (Microsoft license accepted
#     by XWIN_ACCEPT_LICENSE=1); clang-cl, llvm-lib and llvm-rc from LLVM (/usr/lib/llvm-*);
#     lld-link: rust-lld from rustup (a link in .cache/xwin-bin);
#   - wine: fxc.exe (GPUI's shaders, see paquets/windows/shaders-gpui.sh) and
#     Inno Setup's ISCC.exe (downloaded once, installed in the .cache/wine prefix).
#
# Only calepin.exe: calepin-serveur (the systemd service) stays on Linux, and the
# « Serveur Calepin » mode is hidden elsewhere (calepin::server_mode::SUPPORTED).
#
# Everything compiled or downloaded stays in .cache/ (never ~/.cache or /tmp):
# .cache/target-windows (Rust), .cache/paquets-build/windows (binary, tree),
# .cache/paquets (the result).
set -euo pipefail
umask 022

ICI="$(cd "$(dirname "$0")" && pwd)"
PROJET="$(dirname "$ICI")"
C="$PROJET/.cache"
export CALEPIN_CACHE="$C"
TRAVAIL="$C/paquets-build/windows"
BIN="$TRAVAIL/bin"
SORTIE="${CALEPIN_PAQUETS:-$C/paquets}"
SETUP=1
[[ "${1:-}" == "--sans-setup" ]] && SETUP=0
CIBLE_RUST=x86_64-pc-windows-msvc

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$PROJET/Cargo.toml" | head -1)"
[[ -n "$VERSION" ]] || { echo "version introuvable dans Cargo.toml" >&2; exit 1; }
echo "== Calepin $VERSION — Windows x86_64"

mkdir -p "$BIN" "$SORTIE" "$C/xwin-bin" "$C/tmp"
cd "$PROJET"

# ---- 0. Tooling ----
LLVM="$(ls -d /usr/lib/llvm-*/bin 2>/dev/null | sort -V | tail -1)"
RUST_LLD="$(ls "$HOME"/.rustup/toolchains/stable-*/lib/rustlib/*/bin/rust-lld 2>/dev/null | head -1)"
[[ -x "$C/xwin-bin/lld-link" || -z "$RUST_LLD" ]] || ln -sf "$RUST_LLD" "$C/xwin-bin/lld-link"
export PATH="$C/xwin-bin:$HOME/.cargo/bin:${LLVM:+$LLVM:}$PATH"
export XWIN_CACHE_DIR="$C/xwin" XWIN_ACCEPT_LICENSE=1
export CARGO_TARGET_DIR="$C/target-windows"
export TMPDIR="$C/tmp"
# The Visual C++ CRT linked into the executable: nothing to install alongside (VCRUNTIME140.dll).
export RUSTFLAGS="-C target-feature=+crt-static"
export WINEPREFIX="$C/wine" WINEDEBUG="${WINEDEBUG:-fixme-all}"
for outil in cargo-xwin clang-cl llvm-lib llvm-rc lld-link wine winepath zip python3; do
	command -v "$outil" >/dev/null || { echo "outil manquant : $outil" >&2; exit 1; }
done

# ---- 1. calepin.exe (Rust) ----
# gpui_windows only precompiles its shaders on a Windows machine: we
# make them (fxc.exe under wine), then drop them into its OUT_DIR and rerun.
GPUI_V="$(awk '/^name = "gpui-pre-windows"$/{getline; gsub(/version = |"/,""); print; exit}' Cargo.lock)"
[[ -n "$GPUI_V" ]] || { cargo fetch --target "$CIBLE_RUST" >/dev/null; GPUI_V="$(awk '/^name = "gpui-pre-windows"$/{getline; gsub(/version = |"/,""); print; exit}' Cargo.lock)"; }
GPUI_SRC="$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/gpui-pre-windows-"$GPUI_V"/src 2>/dev/null | head -1 || true)"
if [[ -z "$GPUI_SRC" ]]; then
	cargo fetch --target "$CIBLE_RUST" >/dev/null
	GPUI_SRC="$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/gpui-pre-windows-"$GPUI_V"/src | head -1)"
fi
SHADERS="$C/gpui-shaders/$GPUI_V/shaders_bytes.rs"
[[ -s "$SHADERS" ]] || "$ICI/windows/shaders-gpui.sh" "$GPUI_SRC" "$SHADERS"

echo "== calepin.exe (cargo xwin build --release)"
compiler() {
	local r=0
	cargo xwin build --release --target "$CIBLE_RUST" --bin calepin > "$TRAVAIL/cargo.log" 2>&1 || r=$?
	grep -E '^error' -A6 "$TRAVAIL/cargo.log" | grep -v shaders_bytes || true
	return $r
}
if ! compiler; then
	if grep -q 'shaders_bytes.rs' "$TRAVAIL/cargo.log"; then
		for d in "$CARGO_TARGET_DIR/$CIBLE_RUST"/release/build/gpui-pre-windows-*/out; do cp "$SHADERS" "$d/"; done
		compiler || { tail -30 "$TRAVAIL/cargo.log" >&2; exit 1; }
	else
		tail -30 "$TRAVAIL/cargo.log" >&2; exit 1
	fi
fi
grep -q 'Windows resources not compiled' "$TRAVAIL/cargo.log" && echo "attention : calepin.exe sans icône (llvm-rc)" >&2
cp "$CARGO_TARGET_DIR/$CIBLE_RUST/release/calepin.exe" "$BIN/calepin.exe"

# ---- 2. The portable zip ----
echo "== .zip"
NOM="calepin-$VERSION-windows-x86_64"
ARBRE="$TRAVAIL/arbre/$NOM"
rm -rf "$TRAVAIL/arbre"
mkdir -p "$ARBRE"
install -m644 "$BIN/calepin.exe" "$ARBRE/calepin.exe"
install -m644 LICENSE "$ARBRE/LICENSE.txt"
sed 's/$/\r/' > "$ARBRE/LISEZMOI.txt" <<EOF
Calepin $VERSION — Windows 10 et 11 (x86_64)
Notes et tâches, avec connecteur MCP pour Claude.

Lancer : calepin.exe (rien à installer).

Tes données : %APPDATA%\\calepin

Claude Desktop : le bouton « Brancher à Claude » (Réglages) ajoute Calepin à
%APPDATA%\\Claude\\claude_desktop_config.json (commande : calepin.exe mcp).

Il faut : Windows 10 (1809) ou 11, 64 bits, DirectX 11.

Pas sous Windows : le mode « Serveur Calepin » (un service systemd : installe-le
sur une machine Linux et synchronise-toi avec elle comme client).

Code source (AGPL-3.0) : https://github.com/jguernon/calepin
EOF
ZIP="$SORTIE/$NOM.zip"
rm -f "$ZIP"
# No Unix attributes (-X), folders included.
(cd "$TRAVAIL/arbre" && TZ=UTC zip -X -9 -q -r "$ZIP" "$NOM")

# ---- 3. The installer (Inno Setup under wine) ----
SETUP_EXE=""
if [[ $SETUP == 1 ]]; then
	echo "== installateur (Inno Setup)"
	ISCC="$WINEPREFIX/drive_c/InnoSetup/ISCC.exe"
	if [[ ! -f "$ISCC" ]]; then
		IS_V=6.7.4
		mkdir -p "$C/telechargements/inno"
		INNO="$C/telechargements/inno/innosetup-$IS_V.exe"
		[[ -f "$INNO" ]] || curl -fsSL -o "$INNO" "https://github.com/jrsoftware/issrc/releases/download/is-${IS_V//./_}/innosetup-$IS_V.exe"
		wine "$INNO" /VERYSILENT /SUPPRESSMSGBOXES /CURRENTUSER /NOICONS '/DIR=C:\InnoSetup' >/dev/null 2>&1
	fi
	SETUP_EXE="$SORTIE/$NOM-setup.exe"
	rm -f "$SETUP_EXE"
	(cd "$ICI/windows" && wine "$ISCC" /Q "/DVersion=$VERSION" \
		"/DArbre=$(winepath -w "$ARBRE")" "/DSortie=$(winepath -w "$SORTIE")" calepin.iss 2>&1 \
		| grep -v -i 'fixme\|radv' || true)
	[[ -f "$SETUP_EXE" ]] || { echo "l'installateur n'a pas été produit" >&2; exit 1; }
fi
chmod 644 "$ZIP" ${SETUP_EXE:+"$SETUP_EXE"}

# ---- 4. The Windows package checksums ----
cd "$SORTIE"
sha256sum -- "$(basename "$ZIP")" ${SETUP_EXE:+"$(basename "$SETUP_EXE")"} > SHA256SUMS-windows
chmod 644 SHA256SUMS-windows
echo "== $SORTIE"
ls -la "$ZIP" ${SETUP_EXE:+"$SETUP_EXE"} SHA256SUMS-windows
cat SHA256SUMS-windows
