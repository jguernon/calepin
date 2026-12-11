# Calepin's Play screenshots: how they were made, how to redo them

The 8 framed screenshots per language are in
`../metadata/android/<fr-CA|en-US>/images/phoneScreenshots/` (list and
captions in `../FICHE.md`). Taken on December 11, 2026.

## How they were made

- **No real phone.** The Galaxy Fold holds real notes: it was not used.
  Everything ran in the Android emulator, on Jasette's capture AVD
  (`JasetteCapturesAOSP`, Android 14 AOSP, 1080 × 2400, 420 dpi) started
  **read-only** (`-read-only -no-snapshot`): nothing it did was saved in the
  AVD, Jasette's state there is untouched.
- **App**: the debug APK (`.cache/calepin-debug.apk`, version 0.1.0, same
  screens as the AAB). Debuggable, so `run-as` can drop the data in.
- **Made-up data**: `outils/demo.py fr|en` writes a `calepin.db` (same
  schema as `Magasin.kt`) with 9 notes (Épicerie, Party de Noël, Rénos de la
  cuisine, Wi-Fi du chalet with a fake password already confirmed as hidden,
  Coucher de soleil au lac with a picture, Idées de livres, Réunion d'équipe,
  pouding chômeur, Pneus d'hiver; the same in English), dated around
  December 11, 2026 so « demain » and « vendredi » land in the Due tab. The
  picture `outils/coucher-lac.png` is AI-generated (lake sunset, dock, red
  canoe, no real person).
- **Status bar** in demo mode: 09:41, full battery, full signal, no
  notification icons.
- **Frame and caption**: `outils/cadrer.sh` builds an HTML page (dark
  background, salmon and blue halos, Unbounded + Manrope from Google Fonts,
  phone frame) and renders it with headless Chromium at 1080 × 1920, then
  removes the alpha channel. Same recipe as Jasette's.

## Redo them (after a UI change)

All work files go to `.cache/play-captures/` (outside git).

```sh
P="/media/jonathan-guernon/2TBTC/Projects CODE 2/Notes&Tasks"
android/compiler.sh                       # fresh debug APK → .cache/calepin-debug.apk
# Start the capture emulator read-only (port 5580), temp files in .cache:
mkdir -p "$P/.cache/play-emulateur/tmp"
TMPDIR="$P/.cache/play-emulateur/tmp" ANDROID_TMP="$P/.cache/play-emulateur/tmp" \
  ~/Android/Sdk/emulator/emulator -avd JasetteCapturesAOSP -read-only -no-snapshot \
  -no-window -no-audio -no-boot-anim -gpu swiftshader_indirect -port 5580 &
# When booted:
O=android/play/captures/outils
$O/prep.sh fr && $O/serie.sh fr           # raw screens → .cache/play-captures/brut/fr-*.png
$O/prep.sh en && $O/serie.sh en
```

`prep.sh` refuses anything that is not an emulator (it checks
`ro.kernel.qemu`), so it can never wipe Calepin on a real phone.
`serie.sh` taps by coordinates (1080 × 2400 screen); if the layout changed,
`outils/ui.sh` lists the visible elements and their bounds.

Then frame each one, for example:

```sh
B=.cache/play-captures/brut; M=android/play/metadata/android
$O/cadrer.sh $B/fr-liste.png $M/fr-CA/images/phoneScreenshots/01-notes.png \
  "Tes notes,<br>rien qu'à toi" "Sans compte, sans pub, sans nuage. Tout reste sur tes appareils."
```

(the 16 captions are in `../FICHE.md`; raw screen names: `liste`,
`notetaches`, `echeances`, `motdepasse`, `photo`, `taches`, `tiroir`,
`reglages`, plus `temps` for the timeline, not used.)

Stop the emulator with `adb -s emulator-5580 emu kill`, then delete
`.cache/play-emulateur/tmp` and `.cache/play-captures/brut` if you no longer
need them.

## On a real phone instead

Only on a spare phone, or in a **second Android user / guest profile** of the
Fold (Settings › Accounts › Users), never in the main user where the real
Calepin lives: install the APK there, import a .zip exported from a demo
Calepin, take the screenshots (Power + Volume down), then delete that user.
Crop to at most 1:2 before framing (a 1080 × 2400 capture is too elongated
for Play on its own).
