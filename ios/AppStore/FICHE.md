# Calepin's App Store listing

Everything to paste into App Store Connect for the iOS app (`ca.calepin`,
iPhone only, iOS 17+), French (Canada) as the primary language and English
(U.S.) as a localization. Nothing here has been sent to Apple. The
step-by-step: `GUIDE.md`.

The texts describe **the iOS app only**. Compared with Android: no
discovery of devices on the same Wi-Fi (no UDP beacons, the iPhone serves
nothing), sync only as a client of the user's own Calepin server; no ✨
(Claude), no MCP, imports only Calepin's own .zip. The desktop app is
mentioned once, as « Calepin pour ordinateur » / « Calepin for desktop »,
with the site. No other platform is named (guideline 2.3.10: no Android in
the metadata), and no third-party brand appears in the name, subtitle,
keywords or screenshots. Tailscale is named in the description only, because
pairing needs it.

## App information

| Field | FR (primary) | EN |
|---|---|---|
| Name (30) | **Calepin** (7) | **Calepin** (7) |
| Subtitle (30) | Notes et tâches, sans nuage (27) | Notes and tasks, no cloud (25) |
| Primary category | Productivity (Productivité) | |
| Secondary category | none (see below) | |
| Privacy Policy URL | https://jonathanguernon.net/calepin/confidentialite.html | https://jonathanguernon.net/calepin/privacy.html |
| Support URL | https://jonathanguernon.net/calepin/ | same |
| Marketing URL (optional) | https://jonathanguernon.net/calepin/ | same |
| Copyright | 2026 Jonathan Guernon | |
| Price | Free (Tier 0), all countries | |
| Bundle ID / SKU | `ca.calepin` / `calepin-ios` | |

If « Calepin » is already taken on the App Store (names are unique across
the store): « Calepin – notes et tâches » (25) / « Calepin – Notes & Tasks »
(23), the Play titles; then « Calepin Notes » (13). The home-screen name
stays « Calepin » (`CFBundleDisplayName`) whatever the store name.

Secondary category: **none**. Calepin is a notebook, squarely
Productivity; Utilities is for calculators, flashlights and file tools, so it
would bring almost no relevant browsing traffic and could look like category
stuffing. Apple Notes, Things and Bear list only Productivity too. Utilities
is acceptable if you want one later; it changes nothing at review.

URL checks (`curl -sI`, 2026-12-11): all three answer **HTTP/2 200**.
`confidentialite.html` is bilingual (FR/EN switch, French by browser
language) and links to `privacy.html`; `privacy.html` is English only. Use
the French page for fr-CA and the English page for en-US (the field is per
localization in App Store Connect). See « Before submitting » for what the
pages still need for iOS.

## Promotional text (170, editable any time without review)

FR (159):

> Tes notes et tes tâches, chez toi. Écris « demain 17 h » et c'est noté dans tes échéances. Pas de compte, pas de pub; synchro chiffrée avec ton propre serveur.

EN (159):

> Your notes and tasks, on your devices. Write "tomorrow 5pm" and it's on your due list. No account, no ads; encrypted sync with your own server, if you want it.

## Keywords (100, comma-separated, no spaces after commas)

Words already in the name and subtitle (calepin, notes, tâches/tasks, nuage,
cloud) are indexed anyway: not repeated here. No third-party brand
(guideline 2.3.7).

FR (90 characters, 96 bytes with the accents):

```
liste,à faire,carnet,échéances,todo,hashtags,dossiers,mot de passe,chiffré,hors ligne,mémo
```

EN (97):

```
to-do,checklist,notebook,due dates,hashtags,folders,passwords,encrypted,offline,private,memo,list
```

## Description FR (2,789 / 4,000)

```
Calepin, c'est un carnet de notes et de tâches qui reste chez toi. Pas de compte à créer, pas de publicité, pas de pistage : tes notes vivent sur ton iPhone, et si tu le veux, elles se synchronisent avec ton propre serveur, chiffrées de bout en bout. Le code est ouvert (AGPL-3.0) : chacun peut vérifier ce qu'il fait.

ÉCRIS, CALEPIN CLASSE
• Des #hashtags pour classer en écrivant, et des dossiers (avec sous-dossiers) si tu préfères.
• Épingle les notes importantes en haut de la liste.
• Recherche dans toutes tes notes.
• La ligne du temps : toutes tes notes, par mois et par jour. Glisse le pouce sur le bord de l'écran pour remonter les mois.
• Une corbeille : une note effacée se restaure.

DES TÂCHES SANS EFFORT
• Écris une liste comme tu veux (-, *, 1.) : Calepin propose de la transformer en cases à cocher.
• Toutes les tâches de toutes tes notes dans une seule vue, avec une barre qui avance à mesure que tu coches.
• Ajoute une tâche directement, sans ouvrir de note.

LES ÉCHÉANCES, TOUTES SEULES
Écris « demain 17 h », « vendredi » ou « le 18 décembre » dans une tâche : elle apparaît dans l'onglet Échéances, classée En retard, Aujourd'hui, Demain ou Cette semaine. En français comme en anglais.

TES MOTS DE PASSE À L'ABRI DES REGARDS
Un mot de passe dans une note? Calepin te le demande, puis le cache derrière une pastille floutée. Le bouton Copier fonctionne toujours. Les noms d'utilisateur et les courriels ont aussi leur bouton Copier.

DES PHOTOS DANS TES NOTES
Ajoute une image de ta photothèque à une note (le sélecteur de photos d'iOS : aucune autorisation demandée), donne-lui quelques mots, et retrouve-la dans la vue Photos.

SYNCHRO AVEC TON PROPRE SERVEUR, SANS NUAGE
• Un ordinateur Linux toujours allumé devient ton serveur Calepin. Sur l'iPhone, écris son adresse (son nom Tailscale) et le code à six chiffres qu'il affiche. C'est tout.
• Chaque note est scellée en AES-256-GCM avant de partir. La clé ne quitte jamais tes appareils : personne d'autre, pas même le développeur, ne peut lire tes notes.
• La synchro est optionnelle : sans elle, Calepin fonctionne entièrement sur l'iPhone, sans connexion.

TES DONNÉES T'APPARTIENNENT
• Exporte une copie complète (notes, corbeille, photos) en .zip; « Importer » la relit sans doublons.
• Le même .zip s'ouvre dans Calepin pour ordinateur.

À TON GOÛT
• Le thème sombre de Jasette, avec des effets de verre.
• Interface en français ou en anglais.
• Deux icônes au choix : sombre ou blanche.

VIE PRIVÉE
Le développeur ne reçoit rien : pas de compte, pas de serveur central, pas d'analytique, pas de publicité, pas de rapport de plantage, aucune trousse de développement tierce.

Calepin pour ordinateur et serveur : jonathanguernon.net/calepin
Code source : github.com/jguernon/calepin
```

## Description EN (2,365 / 4,000)

```
Calepin is a notebook for notes and tasks that stays with you. No account to create, no ads, no tracking: your notes live on your iPhone and, if you want, sync with your own server, end-to-end encrypted. The code is open source (AGPL-3.0): anyone can check what it does.

YOU WRITE, CALEPIN FILES
• #hashtags to file as you type, and folders (with subfolders) if you prefer.
• Pin important notes to the top of the list.
• Search across all your notes.
• The timeline: every note, by month and day. Slide your thumb along the edge of the screen to go back through the months.
• A trash: a deleted note can be restored.

EFFORTLESS TASKS
• Write a list any way you like (-, *, 1.): Calepin offers to turn it into checkboxes.
• Every task of every note in one view, with a bar that fills up as you tick them off.
• Add a task directly, without opening a note.

DUE DATES, ALL BY THEMSELVES
Write "tomorrow 5pm", "friday" or "Dec 18" in a task: it shows up in the Due tab, sorted into Overdue, Today, Tomorrow or This week. In English and in French.

PASSWORDS OUT OF SIGHT
A password in a note? Calepin asks, then hides it behind a blurred pill. The Copy button still works. Usernames and email addresses get a Copy button too.

PICTURES IN YOUR NOTES
Add a picture from your library to a note (the iOS photo picker: no permission needed), give it a few words, and find it again in the Photos view.

SYNC WITH YOUR OWN SERVER, NO CLOUD
• An always-on Linux computer becomes your Calepin server. On the iPhone, type its address (its Tailscale name) and the 6-digit code it shows. That's it.
• Every note is sealed with AES-256-GCM before it leaves. The key never leaves your devices: nobody else, not even the developer, can read your notes.
• Sync is optional: without it, Calepin works entirely on the iPhone, offline.

YOUR DATA IS YOURS
• Export a full copy (notes, trash, pictures) as a .zip; "Import" reads it back without duplicates.
• The same .zip opens in Calepin for desktop.

YOUR STYLE
• Jasette's dark theme, with glass effects.
• English or French interface.
• Two icons to choose from: dark or white.

PRIVACY
The developer receives nothing: no account, no central server, no analytics, no ads, no crash reports, no third-party SDK.

Calepin for desktop and server: jonathanguernon.net/calepin
Source code: github.com/jguernon/calepin
```

(Check the final wording against the built app before pasting: if a
feature listed here did not make it into 0.1.0, remove its line; guideline
2.3.1 rejects descriptions that promise absent features.)

## What's New (version 0.1.10)

FR:

```
• Si deux appareils modifient la même note à la même milliseconde, ils choisissent désormais la même version lors de la synchronisation. Mets Calepin à jour sur tous tes appareils.
```

EN:

```
• When two devices edit the same note in the same millisecond, they now agree on which version to keep during sync. Update Calepin on all your devices.
```

## What's New (version 0.1.9)

FR:

```
• En haut d'une note : Σ additionne les montants, un bouton transforme une liste en tâches, et les ciseaux séparent la note par sujet (ou le passage sélectionné), même après un « Non merci ».
```

EN:

```
• At the top of a note: Σ adds up the amounts, a button turns a list into tasks, and the scissors split the note by topic (or the selected passage), even after a “No thanks”.
```

## What's New (version 0.1.8)

Same text as 0.1.7, which never went to the App Store: the phones have no
assistant, so the change since 0.1.5, the last store build, is the same.

FR:

```
• En haut d'une note : Σ additionne les montants, et un bouton transforme une liste en tâches, même après un « Non merci ».
```

EN:

```
• At the top of a note: Σ adds up the amounts, and a button turns a list into tasks, even after a “No thanks”.
```

## What's New (version 0.1.7)

One short text per language, without naming another platform. The phones
have no assistant: this is the change since 0.1.5, the last store build.

FR:

```
• En haut d'une note : Σ additionne les montants, et un bouton transforme une liste en tâches, même après un « Non merci ».
```

EN:

```
• At the top of a note: Σ adds up the amounts, and a button turns a list into tasks, even after a “No thanks”.
```

## What's New (version 0.1.5)

One short text per language, without naming another platform.

FR:

```
• Trois widgets : note rapide (+), échéances et boucles ouvertes. Coche une tâche directement sur l'écran d'accueil.
• Plusieurs montants dans une note? Calepin offre un total, tenu à jour.
• Tâches : case à cocher, ou glisser (fait / au bas de la liste), dans le sens de ton choix.
• Grosseur du texte : une de départ dans Réglages, et une par note avec deux doigts.
• Réglages et glissière des dates : tout reste au-dessus de la barre du bas.
```

EN:

```
• Three widgets: quick note (+), due tasks and open loops. Check a task right on the home screen.
• Several amounts in a note? Calepin offers a total and keeps it up to date.
• Tasks: a checkbox, or slide them (done / bottom of the list), whichever way you like.
• Text size: a starting one in Settings, and one per note with two fingers.
• Settings and the date scrubber: everything stays above the bottom bar.
```

## Screenshots

```
ios/AppStore/captures/
├── fr-CA/
│   ├── bruts/iphone-6.9/       raw simulator screenshots, 1320 × 2868 (6.9")
│   ├── bruts/iphone-6.5/       raw, 1284 × 2778 (6.5")
│   ├── legendees/iphone-6.9/   captioned, 1320 × 2868: these go into App Store Connect
│   └── legendees/iphone-6.5/   captioned, 1284 × 2778
└── en-US/                      same structure
```

App Store Connect › the version › Previews and Screenshots › iPhone: the
**6.9"** set is the one Apple requires (it is scaled down for smaller
phones); the 6.5" set is optional when 6.9" is there, upload it anyway so
older-iPhone listings show pixel-exact images. PNG, no transparency, 1 to 10
per size, the first three show in search results. iPhone only
(`TARGETED_DEVICE_FAMILY = 1`): no iPad set is asked.

| # | fr-CA | en-US | Screen | Caption FR | Caption EN |
|---|---|---|---|---|---|
| 1 | `01-notes` | `01-notes` | Note list, pinned notes | Tes notes, rien qu'à toi | Your notes, yours alone |
| 2 | `02-taches-note` | `02-note-tasks` | A note with checkbox tasks | Une liste devient des cases à cocher | Lists turn into checkboxes |
| 3 | `03-echeances` | `03-due` | Due tab: Today, Tomorrow, This week | « Demain 17 h »? C'est noté. | "Tomorrow 5pm"? Noted. |
| 4 | `04-mots-de-passe` | `04-passwords` | Note with a blurred password and Copy buttons | Tes mots de passe à l'abri des regards | Passwords out of sight |
| 5 | `05-photos` | `05-pictures` | Note with a picture | Des photos dans tes notes | Pictures in your notes |
| 6 | `06-taches` | `06-tasks` | Tasks view (all notes, progress bar) | Toutes tes tâches d'un coup d'œil | Every task at a glance |
| 7 | `07-dossiers` | `07-folders` | Folders and hashtags | Dossiers et #hashtags | Folders and #hashtags |
| 8 | `08-ligne-du-temps` | `08-timeline` | Timeline, month scrubber with its blue bubble | Remonte le temps du bout du doigt | Scroll back in time with one finger |
| 9 | `09-synchro` | `09-sync` | Settings › Sync (server address and code) | Synchro chiffrée de bout en bout | End-to-end encrypted sync |

Captions 1 to 7 and 9 are the Android ones (`android/play/FICHE.md`).
All the demo data is invented, in Québec French (Épicerie, Party de Noël,
Wi-Fi du chalet with a fake password…); the lake-sunset picture is
AI-generated, with no real person. Screenshot 9 shows a made-up server
name, not a real Tailscale address. No status-bar carrier name, no other
app's logo.

## App Privacy (App Store Connect › App Privacy)

**Answer: « No, we do not collect data from this app ».** The label shows
**Data Not Collected**.

Apple's definition: data is « collected » when it is transmitted off the
device in a way that lets **you (the developer) and/or your third-party
partners** access it for longer than needed to service the request in real
time. What leaves the iPhone, checked against the Android answers
(`android/play/FORMULAIRES.md` § 2, « no data collected »):

| What leaves the iPhone | Where to | Verdict |
|---|---|---|
| Notes, tasks, folders, pictures (sync records) | The user's own Calepin server, then their other devices | Not collected: sealed AES-256-GCM before leaving, with a key derived from the vault code that only the user's devices have; the server stores ciphertext it cannot read. The server is the user's own computer, not the developer and not a « third-party partner » of the developer |
| 6-digit pairing code (`POST /v1/jumeler`) | The user's server, over Tailscale only | A one-time code the user types, sent to their own machine |
| Vault code | User's server → iPhone, over Tailscale (WireGuard) | Comes in, not out; a key, not user data |
| Device id, revision numbers | The user's server | Random per-install id generated by Calepin, used only by the user's own server |
| Anything to the developer or a third party | none | **Nothing**: no developer server, no analytics, no crash reporting, no ads, no third-party SDK |

Unlike Android, the iPhone sends no beacon on the local network and serves
nothing, so the Android fallback about the device id does not even arise.
Pictures come through `PhotosPicker` (out of process: the app only receives
what the user picks; no photo-library permission). Tracking: **No** (no
IDFA, no App Tracking Transparency prompt). The privacy manifest
(`PrivacyInfo.xcprivacy`) must say the same: `NSPrivacyTracking` false,
`NSPrivacyCollectedDataTypes` empty.

## Age rating (App Store Connect › App Information › Age Rating)

Apple's questionnaire was rebuilt in 2025 (new 13+, 16+, 18+ tiers, extra
questions on in-app controls and capabilities); the wording below is as far
as known in December 2026. Answer **None / No** everywhere:

| Question | Answer |
|---|---|
| Violence (cartoon, realistic, prolonged, graphic) | None |
| Sexual content, nudity, mature or suggestive themes | None |
| Profanity or crude humor | None |
| Horror / fear themes | None |
| Alcohol, tobacco or drug use or references | None |
| Medical or treatment information; health or wellness topics | None |
| Simulated gambling; contests | None / No |
| Gambling (real money); loot boxes | No |
| Unrestricted web access | **No** (no web view, no in-app browser) |
| User-generated content shared with other users | **No**: notes are private, they only go to the user's own devices; nothing is published or sent to other people |
| Messaging and chat | No |
| Advertising | No |
| Parental controls / age assurance (in-app) | No (not applicable) |
| Made for Kids | No |

Expected result: **4+** (all regions).

## Export compliance (encryption)

Calepin **uses encryption**: AES-256-GCM through **Apple CryptoKit** (part
of iOS) to seal sync records, and a key derivation from the vault code. No
HTTPS (the sync is plain HTTP to the user's server, payloads already
sealed), no proprietary algorithm, no crypto library of its own.

Why it is exempt from export documentation: the only encryption is a
standard algorithm provided by Apple's operating system, used to protect the
user's own data; it is not the app's primary function (a notebook) and is
not a communication/VPN product. Under the U.S. EAR this falls under the
exclusions for items whose primary function is not information security
(Category 5 Part 2, Note 4 / mass-market), which is what Apple calls
« exempt ».

- `Info.plist`: `ITSAppUsesNonExemptEncryption` = **NO**. With it, App
  Store Connect asks **no question per build**; TestFlight builds are ready
  as soon as processing ends.
- If App Store Connect still asks (key missing, or on the version page), its
  current flow (since 2023): « What type of encryption algorithms does your
  app implement? » → **« None of the algorithms mentioned above »**: that
  option means « only the encryption within Apple's operating system », as
  CryptoKit is. Do **not** pick « Standard encryption algorithms instead of,
  or in addition to, using or accessing the encryption within Apple's
  operating system »: that branch asks about distribution in France and can
  require the French encryption declaration. In the older wording (« Does
  your app use encryption? » → Yes → « Does your app qualify for any of the
  exemptions provided in Category 5, Part 2 of the EAR? » → **Yes**), the
  matching exemption is « limited to … encryption within Apple's OS / not
  primarily for information security ».
- No ERN (BIS dropped them in 2016) and, for an app using only the OS's
  encryption this way, **no annual self-classification report** and no
  document to upload. ⚠ I am fairly confident but not certain of the exact
  current labels in App Store Connect and of the self-classification point:
  if a screen asks for a document upload or a CCATS, stop and re-read
  Apple's « Complying with encryption export regulations » page before
  answering.

## App Review Information

| Field | Value |
|---|---|
| Sign-in required | **No** |
| Contact | Jonathan Guernon, email guernon@gmail.com (or another), phone: **TO FILL IN** |
| Attachment | none |

Notes (paste as is, English):

```
Calepin is a notebook for notes and tasks. It has no account, no login and no server of ours: everything works offline on the iPhone, so every feature can be tested without any setup.

Things to try:
- Write a note with #tags; folders and tags are in the side list.
- Write a list ("- milk", "- bread"): the app offers to turn it into checkboxes.
- Write a task with a date, e.g. "- call Marie tomorrow 5pm" or "- dentist friday": it appears in the Due tab.
- Write "Password: Abc123!xyz" in a note: the app asks, then hides it behind a blurred pill with a Copy button.
- Add a picture from the photo library (PhotosPicker, no permission needed); it shows in Photos.
- Tasks view, Timeline (drag the right edge to scrub through months), Trash, Settings (language, app icon Dark/White, export/import .zip).

Sync (Settings > Sync) is OPTIONAL. It only connects the user's own devices through the user's own self-hosted "Calepin server": a Linux computer they own, running the free calepin-serveur program, reached through their private Tailscale network, and paired with a 6-digit code shown on that computer. We do not operate any server and receive no data. Without a Calepin server the app is fully functional; we cannot provide a test server because the server is, by design, the user's own machine on their private network.

App Transport Security: the Info.plist allows plain HTTP (NSAllowsArbitraryLoads) only because the user's own server is addressed by a name or IP on their private Tailscale network (WireGuard-encrypted), where a public TLS certificate is not available. Every record is sealed end to end with AES-256-GCM (Apple CryptoKit) before it leaves the device, with a key that only the user's devices know, so nothing readable travels in clear. The app makes no other network connection.

Encryption: only Apple CryptoKit (AES-GCM) to protect the user's data; ITSAppUsesNonExemptEncryption is NO.
```

(If `Info.plist` ends up with `NSAllowsLocalNetworking` and/or an
exception domain for `ts.net` instead of `NSAllowsArbitraryLoads`, change
that paragraph's first sentence accordingly.)

## Before submitting

- [x] (done 2026-12-11) `https://jonathanguernon.net/calepin/`: the FAQ still says « Pas
  encore : la version iPhone s'en vient » (2026-12-11). Update it once the
  app is in review or out, and add a **contact email** on the page: the
  Support URL must give users a way to reach you, and there is no `mailto:`
  on it today.
- [x] (done 2026-12-11) Privacy pages: `confidentialite.html` says « Calepin pour Linux,
  Android, Windows et macOS »; `privacy.html` says « the iOS version when it
  is released ». Add iOS to both, and say what differs on iPhone: no UDP
  beacons, no local-network discovery, the iPhone only talks to the user's
  server; pictures through the iOS photo picker; data in the app's
  container. Say whether the app's data goes into the user's iCloud/computer
  **device backups** (iOS includes the app container unless files are
  marked `isExcludedFromBackup`): either is fine for « Data Not Collected »,
  but the page must not claim « backups are turned off » for iOS unless the
  app does it.
- [ ] `PrivacyInfo.xcprivacy` in the app: tracking false, no collected
  data, and a reason for each « required reason » API used (UserDefaults:
  `CA92.1`; file timestamps, if used: `C617.1`; disk space, if used:
  `E174.1`). Without it, upload fails with ITMS-91053.
- [ ] `Info.plist`: `ITSAppUsesNonExemptEncryption` NO; the ATS exception;
  `NSLocalNetworkUsageDescription` (fr + en `InfoPlist.strings`) in case a
  user types a LAN address (192.168.x.x) instead of the Tailscale name:
  iOS then shows the local-network prompt and needs that string. No
  `NSPhotoLibraryUsageDescription` needed (PhotosPicker), unless the app
  also saves to Photos.
- [ ] Alternate icons (Dark/White) both present in the build
  (`ASSETCATALOG_COMPILER_INCLUDE_ALL_APPICON_ASSETS` or
  `…_ALTERNATE_APPICON_NAMES`), all 1024 × 1024 without alpha.
- [ ] The build: `paquets/empaqueter-ios.sh appstore` (Release, signed for
  distribution), not the unsigned `.ipa`. Built with the SDK Apple
  currently requires (from April 2026: Xcode 26 / iOS 26 SDK).
- [ ] The app shows « 0.1.0 (N) » in Settings › About, no « alpha », no
  « bêta », no Android or « coming soon » wording.
- [ ] Every line of the description checked against the 0.1.0 build.
- [ ] Screenshots: 9 per language, 6.9" (and 6.5"), captioned.
- [ ] App Privacy published, age rating answered, price Free, contact
  phone in App Review Information.

## Internal notes: review risks (do not paste anywhere public)

- **4.2 (minimum functionality)**: no issue: a complete native offline app
  (editor, tasks, due-date parsing, photos, timeline, export), not a web
  wrapper.
- **2.1 (app completeness)**: the reviewer cannot test sync (no server).
  That is fine as long as the notes say it is optional and the rest works
  without it; the sync screen must not look broken when unpaired (a clear
  « address + code » form, a readable error when the address is
  unreachable, no endless spinner). If Apple insists on testing sync, the
  fallback is a demo `calepin-serveur` reachable from the public internet,
  but pairing is accepted **only over Tailscale** by design: that would
  need a demo-only server mode. Prefer explaining.
- **ATS exception (`NSAllowsArbitraryLoads`)**: allowed, but reviewers may
  ask for justification. The answer is in the review notes: the user's own
  server on a private network, no public certificate possible, payloads
  sealed with AES-GCM. Narrower and easier to defend:
  `NSAllowsLocalNetworking` (unqualified names, `.local`) plus an
  `NSExceptionDomains` entry `ts.net` with `NSIncludesSubdomains` and
  `NSExceptionAllowsInsecureHTTPLoads`, if raw IP addresses (100.x Tailscale
  IPs, LAN IPs) still connect under that setup; test it on a device before
  switching (not verified).
- **5.1.1 / 5.1.2 (privacy)**: « Data Not Collected » is accurate: nothing
  reaches the developer. Keep the privacy pages consistent with it (see the
  checklist).
- **2.3.10 (other platforms)**: no mention of Android in the listing, the
  screenshots or the app's iOS screens. « Calepin pour ordinateur » is
  fine.
- **Alternate icons**: fine, `setAlternateIconName` is a public API; iOS
  shows its own « You have changed the icon » alert, which is expected.
- **Third-party names**: Tailscale appears only in the description
  (needed to explain pairing), never in keywords, subtitle or screenshots.
  Jasette, named for the theme, is your own app.
- **AGPL-3.0 on the App Store**: as the sole copyright holder you can
  publish it; if you ever accept outside contributions, get them under a
  CLA or an App Store exception, or a contributor could object to the App
  Store terms (the VLC precedent).
- **Version 0.1.0**: fine for Apple (any version string). Each later
  upload needs a higher version than the last approved one, and a build
  number never used before.
