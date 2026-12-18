# Calepin for iPhone

A native **SwiftUI** port of the Android app (`android/`), iOS 17+, iPhone only,
bundle id `ca.calepin`. Same screens, same data, same sync wire format; the
dark look of Jasette (Android's `ui/Theme.kt`, palette `P`).

## What it does

- **Notes**: list (pinned first), search, folders (`Travail/Clients`) and
  `#hashtags` in the drawer, Notes | Échéances tabs.
- **Editor**: big title, text with hashtags colored; a bullet list typed any
  way offers to become `- [ ]` tasks; a note with tasks gets a Note | Tâches
  switch; pictures (photo picker, no permission) shown under the text.
- **Archive** a note from the hourglass in the actions menu. Choose now,
  in 24 hours, in 7 days, or 24 hours after all checkboxes are checked.
  Restore it to its folder from Archive. Deleted notes have a separate view.
- **Worth remembering** shows a sparkle when a paired computer has found
  suggestions matching the current note. The menu also opens this panel.
  Done and Later (3 hours) are local to the phone.
- **Totals** (`Totaux.swift`, the port of `src/totals.rs`): several amounts offer
  a total below them, kept up to date while typing.
- **Text size** (`Taille.swift`): the settings' (tasks follow it), and a note's
  own with two fingers, kept on the device.
- **Tasks**: a box, or a row that slides (`Glisser.swift`): done one way, bottom
  of the list the other.
- **Widgets** (`CalepinWidgets/`): quick note (+, also on the lock screen), due
  tasks, open loops. The app writes what they show into the App Group
  `group.ca.calepin` (`Noyau/Partage.swift`), passwords hidden; a box ticked
  there is applied to the note when the app comes back. An unsigned .ipa has no
  App Group until it is signed again: the lists stay empty, the + works.
- **Passwords** (`Secrets.swift`): a password-looking value asks « Est-ce un
  mot de passe? », then hides behind a frosted pill (tap: copy, local only and
  expiring after 2 minutes; touch and hold: show). « Copier » pills at the end
  of credential lines. Only fingerprints are stored, as on the desktop.
- **Échéances**: dates read in task text (« demain 17h », « vendredi »,
  « 15 déc »), grouped Overdue / Today / Tomorrow / This week / Later.
- **Tâches**: tasks from active notes, À faire / Faites / Toutes, progress
  bar, « Nouvelle tâche… » goes into the « Tâches » note.
- **Ligne du temps**: notes by month and day as cards, with the **month
  scrubber** on the right edge (`GlissiereMois` in `Ecrans/Vues.swift`, as
  Android's): blue month lines (longer for busy months, a dot per year), drag
  anywhere on it, the list follows, a blue bubble with the month in white, a
  selection haptic at each new month.
- **Photos** (grid, words to find them), **Corbeille** (restore, delete for
  good, empty), **Réglages**: language (Automatique / Français / English),
  sync, export / import `.zip` (same format as the desktop's and Android's),
  app icon Sombre / Blanche (iOS alternate icons), About.
- **Score bar**: words (rolling), tasks done, short messages, sync status.

## Storage

`Application Support/calepin/calepin.db` (SQLite, the exact schema of
`src/store.rs` / Android's `Magasin.kt`, with `rev` per write) and
`images/<id>.orig.png` + `images/<id>.png`. A database made by the other
apps opens as is (that is how the screenshots get their demo data).

## Sync

If the server advertises assistant support, the app also pulls encrypted pages
from `GET /v1/<vault>/assistant?since=<cursor>`. It stores only analyses matching
the local note ID and text fingerprint. The API key stays on the computer.

Client only, with the user's **Calepin server** (`calepin-serveur`, or
`calepin mode serveur`): Réglages › Synchro, the server's address (its
Tailscale name) and the 6-digit code it shows (`POST /v1/jumeler`, accepted
by the server only over Tailscale). Then, every 20 s while the app is in
front, and right away after a change or when coming back:
`GET /v1/<vault>/hello`, `GET /v1/<vault>/changes?since=<rev>` (pages),
`POST /v1/<vault>/push`. Every record is sealed with **AES-256-GCM**
(CryptoKit) with the key derived from the vault code
(`SHA-256("calepin/key/v1" ‖ secret)`); blob = base64(nonce ‖ ciphertext ‖ tag),
byte-identical to `src/sync.rs` (checked by the unit tests with the desktop's
vectors). No LAN beacons and no server on the phone (iOS suspends apps;
`NSAllowsArbitraryLoads` because the server is reached in plain HTTP — the
payloads are sealed).

## Source layout

```
ios/
├── project.yml            XcodeGen spec (Calepin, CalepinWidgets + tests)
├── construire-ios.sh      run on the Mac by paquets/empaqueter-ios.sh
├── Calepin/
│   ├── CalepinApp.swift   entry point; Debug-only launch arguments (Essai)
│   ├── Noyau/             no UI: Analyse, Echeances, Secrets, Coffre (crypto),
│   │                      Magasin (SQLite), Synchro, Echange (.zip), Langue, Depot (state)
│   ├── Ecrans/            SwiftUI screens; Editeur.swift is the UITextView editor
│   ├── Assets.xcassets    AppIcon, AppIconBlanche (from outils/icone-ios*.svg)
│   ├── Info.plist, PrivacyInfo.xcprivacy, {fr,en}.lproj/InfoPlist.strings
├── CalepinTests/          crypto/wire vectors from the desktop, analysis, dates,
│                          secrets, zip (Android's unit tests, ported)
├── outils/                icon sources, demo-ios.py (screenshots' made-up data)
└── AppStore/              FICHE.md, GUIDE.md, captures/, outils/ (captures.sh, legender.sh, cadrer.sh)
```

## Building

From the PC (the Mac: `ssh macminitc`, Xcode 26, folder `~/Developer/calepin-ios/`):

```sh
paquets/empaqueter-ios.sh              # .cache/paquets/calepin-<version>-ios.ipa (unsigned)
paquets/empaqueter-ios.sh simulateur   # Calepin.app (Debug) for the simulator
paquets/empaqueter-ios.sh tests        # unit tests on a throwaway simulator
paquets/empaqueter-ios.sh ecran        # fingers on the real screens (CalepinUITests), screenshots in sortie/ecran/
paquets/empaqueter-ios.sh appareil     # signed (development), installed on the plugged iPhone
paquets/empaqueter-ios.sh appstore     # Release archive → App Store Connect (see AppStore/GUIDE.md)
```

The script copies `ios/` to the Mac (`~/Developer/calepin-ios/src`), waits
while another build runs there (`cargo`, `rustc`, `xcodebuild`, a
`construire.sh`: the Mac has crashed under load before), then runs
`construire-ios.sh` under `caffeinate -i` with `xcodebuild -jobs 4`. Every
ssh has keep-alives, so a dropped connection fails instead of hanging.
Version: `Cargo.toml`; build number: the number of commits.

XcodeGen (2.46, no sudo), once, in `~/Developer/calepin-ios/outils/xcodegen`:

```sh
ssh macminitc 'mkdir -p ~/Developer/calepin-ios/outils && cd ~/Developer/calepin-ios/outils &&
  curl -sSLO https://github.com/yonaskolb/XcodeGen/releases/download/2.46.0/xcodegen.zip &&
  unzip -q xcodegen.zip && rm xcodegen.zip'
```

The `.ipa` is `Payload/Calepin.app` zipped, **unsigned**: AltStore / SideStore
re-sign it with the user's Apple ID (7 days with a free Apple ID).

## Trying it in the simulator

Debug builds read launch arguments to open a screen (used for the App Store
screenshots): `-essaiVue notes|echeances|taches|temps|photos|corbeille|reglages`,
`-essaiNote "<title>"`, `-essaiTachesNote YES`, `-essaiTiroir YES`,
`-essaiGlissiere 0.4` (the scrubber held at 40 %), `-langue fr|en`.

```sh
xcrun simctl install <sim> ~/Developer/calepin-ios/derive/Build/Products/Debug-iphonesimulator/Calepin.app
xcrun simctl launch <sim> ca.calepin -essaiVue temps -essaiGlissiere 0.4
xcrun simctl io <sim> screenshot capture.png
```

Demo data: `python3 ios/outils/demo-ios.py fr <dir>` writes `calepin.db` +
`images/`; copy them into
`$(xcrun simctl get_app_container <sim> ca.calepin data)/Library/Application Support/calepin/`.
Use a simulator made for it (`xcrun simctl create`) and delete it afterwards.

## App Store screenshots

```sh
paquets/empaqueter-ios.sh simulateur          # the Debug build the screenshots use
ios/AppStore/outils/captures.sh fr en         # raw: captures/<fr-CA|en-US>/bruts/iphone-6.9|iphone-6.5/
ios/AppStore/outils/legender.sh               # captioned: captures/…/legendees/… (cadrer.sh, headless Chromium)
```

`captures.sh` makes its own simulators (iPhone 17 Pro Max for 6.9", iPhone 14
Plus for 6.5"), fills them with `outils/demo-ios.py` data, retakes a shot
if a system banner covers it, and deletes the simulators at the end.
