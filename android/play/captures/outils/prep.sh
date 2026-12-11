#!/usr/bin/env bash
# prep.sh fr|en : (re)installs Calepin on the capture emulator with the made-up data and the UI language.
OUTILS="$(cd "$(dirname "$0")" && pwd)"
W="$OUTILS/../../../../.cache/play-captures"; mkdir -p "$W"; cd "$W"
A="$HOME/Android/Sdk/platform-tools/adb -s emulator-5580"
[ "$($A shell getprop ro.kernel.qemu | tr -d '\r')" = 1 ] || { echo "PAS UN EMULATEUR"; exit 1; }
$A shell 'settings put global window_animation_scale 0; settings put global transition_animation_scale 0; settings put global animator_duration_scale 0; svc power stayon true; settings put system screen_off_timeout 2147483647; settings put global sysui_demo_allowed 1'
$A uninstall ca.calepin >/dev/null 2>&1
$A install --no-incremental -r -g ../calepin-debug.apk
[ -d donnees-$1 ] || python3 "$OUTILS/demo.py" $1 donnees-$1
printf '<?xml version="1.0" encoding="utf-8" standalone="yes" ?>\n<map>\n    <string name="langue">%s</string>\n</map>\n' "$1" > reglages-$1.xml
$A shell rm -rf /data/local/tmp/cal; $A shell mkdir -p /data/local/tmp/cal/images
$A push reglages-$1.xml /data/local/tmp/cal/r.xml >/dev/null
$A push donnees-$1/calepin.db /data/local/tmp/cal/ >/dev/null
$A push donnees-$1/images/. /data/local/tmp/cal/images/ >/dev/null
$A shell 'chmod -R a+rX /data/local/tmp/cal; run-as ca.calepin sh -c "mkdir -p shared_prefs files/calepin/images; cp /data/local/tmp/cal/r.xml shared_prefs/reglages.xml; cp /data/local/tmp/cal/calepin.db files/calepin/; cp /data/local/tmp/cal/images/* files/calepin/images/"; run-as ca.calepin ls -R files'
B="$A shell am broadcast -a com.android.systemui.demo"
$B -e command enter >/dev/null; $B -e command clock -e hhmm 0941 >/dev/null; $B -e command battery -e level 100 -e plugged false >/dev/null
$B -e command network -e wifi show -e level 4 -e mobile show -e datatype none -e level 4 >/dev/null; $B -e command notifications -e visible false >/dev/null
