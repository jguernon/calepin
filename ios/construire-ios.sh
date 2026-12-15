#!/usr/bin/env bash
# Calepin iOS — builds on the Mac (run by paquets/empaqueter-ios.sh):
#   construire-ios.sh ipa          unsigned .ipa → ~/Developer/calepin-ios/sortie/
#   construire-ios.sh simulateur   Calepin.app (Debug) for the iOS simulator
#   construire-ios.sh tests        the unit tests, on a simulator made for the run
#                                  and deleted afterwards
#   construire-ios.sh ecran        the screen tests (swipe, pinch, total, widgets), on a
#                                  simulator made for the run; screenshots in sortie/ecran/
#   construire-ios.sh appareil     Calepin.app (Debug) SIGNED for development (team
#                                  424VAJ2F8A, automatic signing), installed on the
#                                  iPhone plugged into the Mac
#   construire-ios.sh appstore     Release archive signed for distribution, exported
#                                  for App Store Connect (method app-store-connect),
#                                  then sent to App Store Connect with the Xcode
#                                  account of the Mac
# Variables: CALEPIN_VERSION (0.1.0), CALEPIN_BUILD (number of commits),
#            CALEPIN_IPA (name of the .ipa file);
#            appareil: CALEPIN_EQUIPE (Team ID, 424VAJ2F8A), CALEPIN_APPAREIL
#            (devicectl identifier or name; default: the only iPhone available),
#            CALEPIN_INSTALLER=non (build only);
#            appstore: CALEPIN_EQUIPE, CALEPIN_ENVOYER=non (archive and export
#            only, nothing sent to Apple).
# Everything stays in ~/Developer/calepin-ios (XcodeGen in outils/, DerivedData
# in derive/, results in sortie/). Gentle build: -jobs 4.
set -euo pipefail
ICI="$(cd "$(dirname "$0")" && pwd)"
RACINE="$HOME/Developer/calepin-ios"
XG="$RACINE/outils/xcodegen/bin/xcodegen"
VERSION="${CALEPIN_VERSION:?version}"
BUILD="${CALEPIN_BUILD:?build}"
MODE="${1:-ipa}"
DERIVE="$RACINE/derive"
SORTIE="$RACINE/sortie"
mkdir -p "$SORTIE"

[[ -x "$XG" ]] || { echo "XcodeGen absent : $XG (voir ios/README.md)" >&2; exit 1; }
cd "$ICI"
"$XG" generate --spec project.yml --quiet

COMMUN=(-project Calepin.xcodeproj -scheme Calepin -derivedDataPath "$DERIVE" -jobs 4
	MARKETING_VERSION="$VERSION" CURRENT_PROJECT_VERSION="$BUILD")

# Over ssh the login keychain is locked (codesign: errSecInternalComponent):
# it is unlocked first, with the Mac's password typed by the user (ssh -t).
deverrouiller() {
	if [[ -n "${SSH_CONNECTION:-}" ]] && ! security show-keychain-info "$HOME/Library/Keychains/login.keychain-db" >/dev/null 2>&1; then
		echo "== trousseau du Mac verrouillé (ssh) : mot de passe de session du Mac"
		security unlock-keychain "$HOME/Library/Keychains/login.keychain-db"
	fi
}

case "$MODE" in
ipa)
	ARCHIVE="$SORTIE/Calepin.xcarchive"
	rm -rf "$ARCHIVE"
	xcodebuild "${COMMUN[@]}" -configuration Release -destination 'generic/platform=iOS' \
		-archivePath "$ARCHIVE" archive \
		CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY="" -quiet
	APP="$ARCHIVE/Products/Applications/Calepin.app"
	[[ -d "$APP" ]] || { echo "Calepin.app absent de l'archive" >&2; exit 1; }
	T="$SORTIE/ipa"
	rm -rf "$T"
	mkdir -p "$T/Payload"
	cp -R "$APP" "$T/Payload/"
	IPA="${CALEPIN_IPA:-Calepin.ipa}"
	rm -f "$SORTIE/$IPA"
	(cd "$T" && zip -qry "$SORTIE/$IPA" Payload)
	/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' -c 'Print :CFBundleVersion' "$APP/Info.plist" 2>/dev/null || true
	rm -rf "$T" "$ARCHIVE"
	ls -la "$SORTIE/$IPA"
	;;
simulateur)
	xcodebuild "${COMMUN[@]}" -configuration Debug -destination 'generic/platform=iOS Simulator' build -quiet
	ls -d "$DERIVE/Build/Products/Debug-iphonesimulator/Calepin.app"
	;;
tests)
	# A simulator of our own (the newest iPhone runtime), deleted afterwards:
	# the simulators already on the Mac are never touched.
	RUNTIME="$(xcrun simctl list runtimes iOS -j | /usr/bin/python3 -c 'import json,sys; r=[x for x in json.load(sys.stdin)["runtimes"] if x.get("isAvailable")]; print(r[-1]["identifier"] if r else "")')"
	[[ -n "$RUNTIME" ]] || { echo "aucun runtime iOS" >&2; exit 1; }
	SIM="$(xcrun simctl create calepin-essais-$$ com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro "$RUNTIME")"
	trap 'xcrun simctl shutdown "$SIM" >/dev/null 2>&1 || true; xcrun simctl delete "$SIM" >/dev/null 2>&1 || true' EXIT
	echo "== tests sur le simulateur $SIM ($RUNTIME)"
	JOURNAL="$SORTIE/tests.log"
	set +e
	xcodebuild "${COMMUN[@]}" -configuration Debug -destination "platform=iOS Simulator,id=$SIM" test >"$JOURNAL" 2>&1
	R=$?
	set -e
	grep -E "Test Case .*(passed|failed)|error:|BLOB_SWIFT=|Executed [0-9]+ test|\*\* TEST" "$JOURNAL" | tail -60
	exit $R
	;;
ecran)
	# The screen tests (CalepinUITests) on a simulator of our own; their
	# screenshots go to sortie/ecran/. CALEPIN_ESSAIS: one test's name.
	RUNTIME="${CALEPIN_RUNTIME:-com.apple.CoreSimulator.SimRuntime.iOS-26-2}"
	TYPE=com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro
	[[ "$RUNTIME" == *iOS-18* ]] && TYPE=com.apple.CoreSimulator.SimDeviceType.iPhone-16-Pro
	SIM="$(xcrun simctl create "calepin-ecran-$$" "$TYPE" "$RUNTIME")"
	trap 'xcrun simctl shutdown "$SIM" >/dev/null 2>&1 || true; xcrun simctl delete "$SIM" >/dev/null 2>&1 || true' EXIT
	rm -rf "$SORTIE/ecran" "$SORTIE/ecran.xcresult"
	SEUL=()
	for e in ${CALEPIN_ESSAIS:-}; do SEUL+=("-only-testing:CalepinUITests/EcranTests/$e"); done
	COMMUN[3]=CalepinEcran
	set +e
	xcodebuild "${COMMUN[@]}" -configuration Debug -destination "platform=iOS Simulator,id=$SIM" ${SEUL[@]+"${SEUL[@]}"} \
		-resultBundlePath "$SORTIE/ecran.xcresult" test >"$SORTIE/ecran.log" 2>&1
	R=$?
	set -e
	xcrun xcresulttool export attachments --path "$SORTIE/ecran.xcresult" --output-path "$SORTIE/ecran" >/dev/null 2>&1 || true
	grep -E "Test Case .*(passed|failed)|error:|Executed [0-9]+ test|\*\* TEST" "$SORTIE/ecran.log" | tail -60
	exit $R
	;;
appareil)
	# Signed: Xcode's account (Settings > Accounts) creates or updates the
	# development certificate and profile (App ID ca.calepin, no capabilities).
	deverrouiller
	xcodebuild "${COMMUN[@]}" -configuration Debug -destination 'generic/platform=iOS' build -quiet \
		-allowProvisioningUpdates DEVELOPMENT_TEAM="${CALEPIN_EQUIPE:-424VAJ2F8A}" \
		CODE_SIGN_STYLE=Automatic CODE_SIGN_IDENTITY="Apple Development"
	APP="$DERIVE/Build/Products/Debug-iphoneos/Calepin.app"
	[[ -d "$APP" ]] || { echo "Calepin.app absent : $APP" >&2; exit 1; }
	if [[ "${CALEPIN_INSTALLER:-oui}" == non ]]; then
		ls -d "$APP"
		exit 0
	fi
	J="$(mktemp -t calepin-appareils)"
	trap 'rm -f "$J"' EXIT
	xcrun devicectl list devices --quiet --json-output "$J" >/dev/null
	ID="$(/usr/bin/python3 - "$J" "${CALEPIN_APPAREIL:-}" <<'PY'
import json, sys
voulu = sys.argv[2]
l = []
for d in json.load(open(sys.argv[1]))["result"]["devices"]:
    nom = d.get("deviceProperties", {}).get("name", "")
    if voulu:
        if voulu in (d.get("identifier"), nom):
            l.append(d)
    elif d.get("hardwareProperties", {}).get("platform") == "iOS" and d.get("connectionProperties", {}).get("pairingState") == "paired":
        l.append(d)
for d in l:
    print(d["identifier"], d.get("deviceProperties", {}).get("name", ""), file=sys.stderr)
if len(l) == 1:
    print(l[0]["identifier"])
PY
)"
	[[ -n "$ID" ]] || { echo "appareil introuvable ou ambigu : CALEPIN_APPAREIL=<identifiant> (xcrun devicectl list devices)" >&2; exit 1; }
	echo "== installation sur $ID"
	xcrun devicectl device install app --device "$ID" "$APP"
	;;
appstore)
	# Automatic signing: the archive is signed for development (Xcode's rule),
	# then -exportArchive re-signs it for distribution with the App Store
	# profile that Xcode's account creates. The export is made locally first,
	# its version checked, and only then sent to App Store Connect.
	EQUIPE="${CALEPIN_EQUIPE:-424VAJ2F8A}"
	deverrouiller
	ARCHIVE="$SORTIE/Calepin-$VERSION-$BUILD.xcarchive"
	EXPORT="$SORTIE/appstore"
	rm -rf "$ARCHIVE" "$EXPORT"
	echo "== archive (Release, $VERSION ($BUILD), équipe $EQUIPE)"
	xcodebuild "${COMMUN[@]}" -configuration Release -destination 'generic/platform=iOS' \
		-archivePath "$ARCHIVE" archive -quiet \
		-allowProvisioningUpdates DEVELOPMENT_TEAM="$EQUIPE" \
		CODE_SIGN_STYLE=Automatic CODE_SIGN_IDENTITY="Apple Development"
	[[ -d "$ARCHIVE/Products/Applications/Calepin.app" ]] || { echo "Calepin.app absent de l'archive" >&2; exit 1; }
	options() { # $1: export | upload
		cat >"$SORTIE/ExportOptions-$1.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>method</key>
	<string>app-store-connect</string>
	<key>destination</key>
	<string>$1</string>
	<key>signingStyle</key>
	<string>automatic</string>
	<key>teamID</key>
	<string>$EQUIPE</string>
	<key>uploadSymbols</key>
	<true/>
	<key>manageAppVersionAndBuildNumber</key>
	<false/>
</dict>
</plist>
PLIST
		echo "$SORTIE/ExportOptions-$1.plist"
	}
	echo "== export App Store (local)"
	xcodebuild -exportArchive -archivePath "$ARCHIVE" -exportPath "$EXPORT" \
		-exportOptionsPlist "$(options export)" -allowProvisioningUpdates -quiet
	IPA="$EXPORT/Calepin.ipa"
	[[ -f "$IPA" ]] || { echo "Calepin.ipa absent : $EXPORT" >&2; exit 1; }
	T="$(mktemp -d -t calepin-appstore)"
	trap 'rm -rf "$T"' EXIT
	(cd "$T" && unzip -q "$IPA")
	APP="$T/Payload/Calepin.app"
	V="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Info.plist")"
	B="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$APP/Info.plist")"
	echo "   version $V ($B), signée par : $(codesign -dv "$APP" 2>&1 | sed -n 's/^Authority=//p' | head -1)"
	[[ "$V" == "$VERSION" && "$B" == "$BUILD" ]] || { echo "version inattendue ($V ($B) au lieu de $VERSION ($BUILD))" >&2; exit 1; }
	ls -la "$IPA"
	if [[ "${CALEPIN_ENVOYER:-oui}" == non ]]; then
		echo "== CALEPIN_ENVOYER=non : rien n'est envoyé à Apple ($ARCHIVE, $IPA)"
		exit 0
	fi
	echo "== envoi à App Store Connect (compte Xcode du Mac)"
	xcodebuild -exportArchive -archivePath "$ARCHIVE" -exportPath "$SORTIE/appstore-envoi" \
		-exportOptionsPlist "$(options upload)" -allowProvisioningUpdates
	rm -rf "$SORTIE/appstore-envoi"
	echo "== envoyé : $VERSION ($BUILD). Le build apparaît dans App Store Connect > TestFlight après son traitement."
	;;
*)
	echo "usage : construire-ios.sh ipa|simulateur|tests|appareil|appstore" >&2
	exit 2
	;;
esac
