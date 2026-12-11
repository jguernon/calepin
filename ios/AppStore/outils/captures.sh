#!/usr/bin/env bash
# captures.sh [fr|en]… : the App Store screenshots, raw, from the Mac's simulators.
# Needs a simulator build first (paquets/empaqueter-ios.sh simulateur, Debug: the
# -essai… launch arguments). For each language and size (6.9": iPhone 17 Pro Max,
# 1320×2868; 6.5": iPhone 14 Plus, 1284×2778) it creates a simulator of its own,
# fills the app with made-up data (ios/outils/demo-ios.py), takes the 9
# screenshots, then DELETES the simulator. Then cadrer.sh adds the captions.
# Output: ios/AppStore/captures/<fr-CA|en-US>/bruts/iphone-6.9|iphone-6.5/NN-name.png
set -euo pipefail
PROJET="$(cd "$(dirname "$0")/../../.." && pwd)"
MAC="${CALEPIN_MAC:-macminitc}"
SSH=(ssh -o ConnectTimeout=15 -o ServerAliveInterval=15 -o ServerAliveCountMax=8 "$MAC")
W="$PROJET/.cache/appstore-ios"; mkdir -p "$W"
LANGUES=("$@"); [[ ${#LANGUES[@]} -gt 0 ]] || LANGUES=(fr en)

for L in "${LANGUES[@]}"; do
	rm -rf "$W/demo-$L"
	python3 "$PROJET/ios/outils/demo-ios.py" "$L" "$W/demo-$L" >/dev/null
	# Paired with a made-up server (screenshot 9); nothing is contacted (-essaiEtat).
	python3 - "$W/demo-$L/calepin.db" <<'PY'
import sqlite3, sys
c = sqlite3.connect(sys.argv[1])
c.execute("insert or replace into meta values('sync_code','7K3M-Q9TD-X2VB-H8RN-4WPC-J6EZ')")
c.execute("insert or replace into meta values('sync_peers','serveur-maison.tail1234.ts.net')")
c.commit()
PY
done
"${SSH[@]}" "mkdir -p ~/Developer/calepin-ios/captures"
rsync -a --delete -e "${SSH[*]:0:${#SSH[@]}-1}" "$W"/demo-* "$MAC:Developer/calepin-ios/captures/"

for L in "${LANGUES[@]}"; do
	if [[ $L == fr ]]; then
		LOC=fr-CA; AL="fr"; LC="fr_CA"
		N=(01-notes 02-taches-note 03-echeances 04-mots-de-passe 05-photos 06-taches 07-dossiers 08-ligne-du-temps 09-synchro)
		FETE="Party de Noël"; WIFI="Wi-Fi du chalet"; LAC="Coucher de soleil au lac"
	else
		LOC=en-US; AL="en"; LC="en_US"
		N=(01-notes 02-note-tasks 03-due 04-passwords 05-pictures 06-tasks 07-folders 08-timeline 09-sync)
		FETE="Holiday party"; WIFI="Cabin Wi-Fi"; LAC="Sunset at the lake"
	fi
	for T in "iPhone-17-Pro-Max:iphone-6.9" "iPhone-14-Plus:iphone-6.5"; do
		TYPE=${T%%:*}; DOSSIER=${T##*:}
		echo "== $LOC $DOSSIER ($TYPE)"
		# All on the Mac in one ssh; the simulator is deleted even on failure.
		# (ssh joins its arguments into one command line: they are quoted with %q.)
		"${SSH[@]}" "bash -s -- $(printf '%q ' "$L" "$TYPE" "$AL" "$LC" "$FETE" "$WIFI" "$LAC" "${N[@]}")" <<'MAC'
set -euo pipefail
L=$1 TYPE=$2 AL=$3 LC=$4 FETE=$5 WIFI=$6 LAC=$7; shift 7; N=("$@")
R=~/Developer/calepin-ios
APP=$R/derive/Build/Products/Debug-iphonesimulator/Calepin.app
OUT=$R/captures/sortie-$L-$TYPE; rm -rf "$OUT"; mkdir -p "$OUT"
RT="$(xcrun simctl list runtimes iOS -j | /usr/bin/python3 -c 'import json,sys; r=[x for x in json.load(sys.stdin)["runtimes"] if x.get("isAvailable")]; print(r[-1]["identifier"])')"
S="$(xcrun simctl create "calepin-captures-$L-$TYPE" "com.apple.CoreSimulator.SimDeviceType.$TYPE" "$RT")"
trap 'xcrun simctl shutdown "$S" >/dev/null 2>&1 || true; xcrun simctl delete "$S" >/dev/null 2>&1 || true' EXIT
xcrun simctl boot "$S"
xcrun simctl bootstatus "$S" -b >/dev/null
xcrun simctl spawn "$S" defaults write -g AppleLanguages -array "$AL"
xcrun simctl spawn "$S" defaults write -g AppleLocale "$LC"
xcrun simctl status_bar "$S" override --time 9:41 --dataNetwork wifi --wifiMode active --wifiBars 3 \
	--cellularMode active --cellularBars 4 --operatorName "" --batteryState charged --batteryLevel 100
xcrun simctl install "$S" "$APP"
D="$(xcrun simctl get_app_container "$S" ca.calepin data)/Library/Application Support/calepin"
mkdir -p "$D"
cp -R $R/captures/demo-$L/calepin.db $R/captures/demo-$L/images "$D/"
xcrun simctl launch "$S" ca.calepin -langue "$L" >/dev/null
# A new simulator shows a system banner or two shortly after booting
# (« Ready for Apple Intelligence »…): let them come and go first.
sleep 20
cap() { # name, args…
	local nom=$1; shift
	xcrun simctl terminate "$S" ca.calepin >/dev/null 2>&1 || true
	xcrun simctl launch "$S" ca.calepin -langue "$L" "$@" >/dev/null
	sleep 4
	# A system banner (« Ready for Apple Intelligence »…) may cover the top:
	# light pixels under the status bar. Then wait and take it again.
	local essai
	for essai in 1 2 3 4 5 6 7 8; do
		xcrun simctl io "$S" screenshot --type=png "$OUT/$nom.png" >/dev/null 2>&1
		sips -s format bmp -z 287 132 "$OUT/$nom.png" --out "$OUT/petit.bmp" >/dev/null 2>&1
		/usr/bin/python3 - "$OUT/petit.bmp" <<'PY' && break
import struct, sys
b = open(sys.argv[1], "rb").read()
off, w, h, bpp = struct.unpack_from("<I", b, 10)[0], *struct.unpack_from("<ii", b, 18), struct.unpack_from("<H", b, 28)[0]
n, ligne = bpp // 8, ((w * bpp // 8) + 3) & ~3
def px(x, y):  # y from the top
    r = (h - 1 - y) if h > 0 else y
    i = off + r * ligne + x * n
    return sum(b[i:i + 3]) / 3
v = [px(x, y) for y in range(12, 30) for x in range(8, w - 8, 2)]
sys.exit(1 if sum(1 for p in v if p > 150) > len(v) * 0.25 else 0)
PY
		echo "   $nom : bannière du système, nouvel essai" >&2
		sleep 4
	done
	rm -f "$OUT/petit.bmp"
}
E="ok 1 1 9:38"
cap "${N[0]}" -essaiEtat "$E"
cap "${N[1]}" -essaiEtat "$E" -essaiNote "$FETE" -essaiTachesNote YES
cap "${N[2]}" -essaiEtat "$E" -essaiVue echeances
cap "${N[3]}" -essaiEtat "$E" -essaiNote "$WIFI"
cap "${N[4]}" -essaiEtat "$E" -essaiNote "$LAC"
cap "${N[5]}" -essaiEtat "$E" -essaiVue taches
cap "${N[6]}" -essaiEtat "$E" -essaiTiroir YES
cap "${N[7]}" -essaiEtat "$E" -essaiVue temps -essaiGlissiere 0.42
cap "${N[8]}" -essaiEtat "$E" -essaiVue reglages
ls "$OUT"
MAC
		mkdir -p "$PROJET/ios/AppStore/captures/$LOC/bruts/$DOSSIER"
		rsync -a -e "${SSH[*]:0:${#SSH[@]}-1}" "$MAC:Developer/calepin-ios/captures/sortie-$L-$TYPE/" "$PROJET/ios/AppStore/captures/$LOC/bruts/$DOSSIER/"
	done
done
"${SSH[@]}" "rm -rf ~/Developer/calepin-ios/captures"
identify -format '%d/%f %wx%h\n' "$PROJET"/ios/AppStore/captures/*/bruts/*/*.png 2>/dev/null | sed "s|$PROJET/||"
