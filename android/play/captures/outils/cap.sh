#!/usr/bin/env bash
# cap.sh name : full screenshot + small preview
OUTILS="$(cd "$(dirname "$0")" && pwd)"
W="$OUTILS/../../../../.cache/play-captures"; mkdir -p "$W"; cd "$W"
A="$HOME/Android/Sdk/platform-tools/adb -s emulator-5580"
mkdir -p brut
$A exec-out screencap -p > brut/$1.png && magick brut/$1.png -resize 360x brut/$1-p.png
