# Calepin

Notes and tasks, for Linux, Android, Windows, macOS and iPhone — with the dark
look of [Jasette](https://jasette.net/).

A free, open-source (AGPL-3.0) notebook with no account and no ads: your notes
live on your own devices, and sync between them through your own always-on
computer.

Overview page and downloads: https://jonathanguernon.net/calepin/

- iPhone: [App Store](https://apps.apple.com/ca/app/calepin-notes-tasks/id6846209533)
- Android: [Google Play](https://play.google.com/store/apps/details?id=ca.calepin), or the APK on the page above

## What it does on its own

- **Hashtags**: type `#` and your tags complete; the rail lists them.
- **Tasks**: write a list any way you like and it offers to turn it into
  checkboxes; tasks from active notes in one view, with a score bar. Check
  them with a box, or slide them: done one way, bottom of the list the other.
- **Archive** a note from **… → ⏳ Archive settings**. The top bar shows shortcuts for suggested actions. Choose now, in 24 hours,
  in 7 days, or 24 hours after checking the last task. Calepin can suggest
  this last option for a one-time list. Unchecking a task during the countdown
  resets it. Open **Archive** to search or restore a note to its original
  folder. Only notes you delete go to **Deleted notes**.
- **Totals**: several amounts in a note (`900 $`, `+50`, `12,50 CAD`…)? It offers
  a total below them and keeps it up to date.
- **Text size**: one to start from in Settings, and one per note (Ctrl + wheel,
  or two fingers on a phone).
- **Widgets** (phones): a quick note, due tasks, open loops.
- **Due dates**: « demain 17h », « vendredi », « le 3 décembre » in a task go
  to the Due tab.
- **Passwords**: a password in a note? It asks, then hides it behind a
  blurred pill (Copy keeps working).
- **Pictures**: paste a screenshot and scribble on it; all pictures in Photos.
- **Timeline**: every note by month and day.
- **✨ (optional)**: with your own Claude, ChatGPT, Gemini or Grok API key, the
  assistant reads the open note and lights up when there are appointments or
  promises to remember. On Android or iPhone, open **… → Worth remembering**
  to check for results from a paired computer. An updated Calepin server
  can relay suggestions when the two devices are on different networks. The phone caches matching suggestions
  for offline use. **Done** and **Later** (3 hours) apply on that phone.
  The API key stays on the computer.
- **MCP connector**: `calepin mcp` lets Claude (Desktop or Code), Grok, Codex
  (ChatGPT), the Gemini command line and Antigravity search, read, write and
  tick your notes and tasks.
- **Import**: Standard Notes, Google Keep, Evernote, Simplenote, Obsidian,
  Joplin, Bear, Notion, Notesnook, Markdown folders. Re-importing never
  duplicates.

## Sync, as in Jasette

One computer that stays on (Linux) is the **Calepin server**: in Settings →
Sync, pick « Calepin server », then « Pair a device ». It shows a 6-digit code
valid for 10 minutes. On the phone or another computer, type the server's
address (its Tailscale name) and that code. Done: every device syncs through
the server, from anywhere.

- Notes are sealed end to end with AES-256-GCM; the vault key never leaves your
  devices (pairing hands it over Tailscale only, never in the clear on a LAN).
- The server is `calepin-serveur`, a small headless program run by systemd
  (`calepin mode serveur` does the same from a terminal).
- On the same Wi-Fi, devices also find each other without a server.

## Build

Desktop (Rust + GPUI):

```bash
cargo build --release          # calepin, calepin-serveur
./installer-linux.sh           # into ~/.local (menu entry, icon)
```

Android (Kotlin + Compose):

```bash
android/compiler.sh            # debug APK into .cache/
```

Everything generated stays in `.cache/` (see `.cargo/config.toml`).

## License

AGPL-3.0-or-later. © Jonathan Guernon.
