# Calepin's Google Play listing

The listing texts and images are laid out the way `fastlane supply` expects
them: copy-paste them by hand into the Play Console, or upload them later
with `fastlane supply` (not required).

```
android/play/metadata/android/
├── fr-CA/                       French (Canada): default language
│   ├── title.txt                title (30 chars max)           25
│   ├── short_description.txt    short description (80 max)     74
│   ├── full_description.txt     full description (4000 max)    ~3,000
│   ├── changelogs/100.txt       release notes, versionCode 100 (500 max)  ~400
│   └── images/
│       ├── icon.png             512 × 512, 24-bit PNG, no transparency
│       ├── featureGraphic.png   1024 × 500 (banner), French tagline
│       └── phoneScreenshots/    8 × 1080 × 1920, framed, French captions
└── en-US/                       English (United States), same structure
    (title 23, short 73, full ~2,600, changelog ~330)
```

The descriptions describe **the Android app only**: Android has no ✨
(Claude) button, no MCP connector and imports only Calepin's own .zip. The
desktop's extras are mentioned once, as « Calepin pour ordinateur », with
the imports it handles (Google Keep, Evernote…), because the same .zip
carries the notes over. No other brand appears in the title, icon, banner
or screenshots.

## Contact details and categorization (Play Console › Store settings)

| Field | Value |
|---|---|
| App name | Calepin |
| Default language | French (Canada) – fr-CA; translation: English (United States) – en-US |
| Type | App (not a game) |
| Category | **Productivity** |
| Tags | Note taking, To-do list, Productivity (pick from the proposed list, up to 5) |
| Contact email (public, required) | **TO FILL IN** (an address you are willing to show publicly; the same as Jasette's is fine) |
| Phone | (leave empty) |
| Website | https://jonathanguernon.net/calepin/ |
| Privacy policy | https://jonathanguernon.net/calepin/confidentialite.html (Play takes one URL per app: make the French page link to `privacy.html` for English) |
| Price | Free (a free app can never become paid) |
| Countries | All, or at least Canada, the United States and France |

## Graphics

- `icon.png`: Calepin's icon as a **full square** (the notebook and the
  pen on the dark gradient, enlarged 12 % so the glyph fills the square
  like Jasette's). Play rounds the corners itself: no rounded corners or
  shadow in the file. Made from `assets/icon/calepin.svg` (tile replaced
  by a full square), rendered with librsvg (`.cache/icon/render.py`), then
  flattened (no alpha channel).
- `featureGraphic.png`: the banner, one per language, in Jasette's style:
  the icon, « Calepin » in Unbounded with a salmon → blue gradient (the
  icon's two colors), the tagline, and a row of colored pills.
  - fr-CA: « Tes notes et tes tâches. Chez toi, pas dans un nuage. »
  - en-US: « Your notes and tasks. On your devices, not a cloud. »
  Sources (HTML, headless Chromium): `.cache/play-visuels/` (outside git).

## Phone screenshots (taken 2026-12-11)

Ready to upload, in `metadata/android/<language>/images/phoneScreenshots/`.
1080 × 1920 (9:16, what Play recommends to be featured), no transparency.
Each one: a real screen of the Android app (debug build of 0.1.0), in a
phone frame on a dark background, with a caption.

| # | fr-CA | en-US | Screen | Caption (fr / en) |
|---|---|---|---|---|
| 1 | `01-notes` | `01-notes` | Note list, pinned notes | Tes notes, rien qu'à toi / Your notes, yours alone |
| 2 | `02-taches-note` | `02-note-tasks` | A note's Tasks tab (checkboxes, date chips) | Une liste devient des cases à cocher / Lists turn into checkboxes |
| 3 | `03-echeances` | `03-due` | Due tab: Today, Tomorrow, This week | « Demain 17 h »? C'est noté. / "Tomorrow 5pm"? Noted. |
| 4 | `04-mots-de-passe` | `04-passwords` | Note with a blurred password and Copy buttons | Tes mots de passe à l'abri des regards / Passwords out of sight |
| 5 | `05-photos` | `05-pictures` | Note with a picture | Des photos dans tes notes / Pictures in your notes |
| 6 | `06-taches` | `06-tasks` | Tasks view (all notes, progress bar) | Toutes tes tâches d'un coup d'œil / Every task at a glance |
| 7 | `07-dossiers` | `07-folders` | Drawer: folders and hashtags | Dossiers et #hashtags / Folders and #hashtags |
| 8 | `08-synchro` | `08-sync` | Settings › Sync (server pairing) | Synchro chiffrée de bout en bout / End-to-end encrypted sync |

All the data is made up (Épicerie, Party de Noël, Wi-Fi du chalet with a
fake password, a lake-sunset picture that is AI-generated with no real
person). How they were made and how to redo them: `captures/README.md`.

Play's rules, for later re-takes: PNG or JPEG, no transparency, each side
320 to 3840 px, long side at most 2 × the short side (a raw 1080 × 2400
phone capture is too elongated: frame or crop it), 2 to 8 per device type.
Tablets (`sevenInchScreenshots/`, `tenInchScreenshots/`) are optional.
