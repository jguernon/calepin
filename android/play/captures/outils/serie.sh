#!/usr/bin/env bash
# serie.sh fr|en : the whole screenshot series on the capture emulator (after prep.sh).
OUTILS="$(cd "$(dirname "$0")" && pwd)"
W="$OUTILS/../../../../.cache/play-captures"; mkdir -p "$W"; cd "$W"
L=$1
A="$HOME/Android/Sdk/platform-tools/adb -s emulator-5580"; T(){ $A shell input tap $1 $2; sleep ${3:-3}; }
$A shell am force-stop ca.calepin; $A shell am start -n ca.calepin/.MainActivity >/dev/null; sleep 12
"$OUTILS/cap.sh" $L-liste
T 500 960 4; T 810 413 3; "$OUTILS/cap.sh" $L-notetaches; $A shell input keyevent 4; sleep 2
T 790 330 4; "$OUTILS/cap.sh" $L-echeances; T 290 330 2
T 500 1500 4; "$OUTILS/cap.sh" $L-motdepasse; $A shell input keyevent 4; sleep 2
T 500 1760 5; "$OUTILS/cap.sh" $L-photo; $A shell input keyevent 4; sleep 2
T 69 147 3; "$OUTILS/cap.sh" $L-tiroir
T 290 488 3; "$OUTILS/cap.sh" $L-taches
T 69 147 2; T 400 258 3; "$OUTILS/cap.sh" $L-temps
T 69 147 2; T 400 2258 3; "$OUTILS/cap.sh" $L-reglages
T 69 147 2; T 400 373 3
