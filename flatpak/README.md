# Calepin as a Flatpak

`net.jonathanguernon.Calepin`, published in **Calepin's own repository** on
jonathanguernon.net (nothing is on Flathub). Same recipe as Jasette's.

```sh
flatpak install --user --from https://jonathanguernon.net/calepin/flatpak/calepin.flatpakref
```

| File | What it is |
| --- | --- |
| `net.jonathanguernon.Calepin.yml` | The manifest: freedesktop runtime 26.08, offline build from a pushed commit. |
| `net.jonathanguernon.Calepin.metainfo.xml` | The store page (GNOME Software, Discover). |
| `cargo-sources.json` | Generated from `Cargo.lock` by flatpak-builder-tools' `flatpak-cargo-generator.py`. |
| `publier-depot.sh` | Builds, signs and uploads the repository (`--local`: no upload). |
| `calepin-flatpak.gpg` | The public signing key. |

**Signing key**: `A3CEAD505FC48D094539C61699FB6B7C8E78840F`, no passphrase, outside git in
`~/.config/calepin-flatpak/gnupg`. Back that folder up: without it, everyone who
installed the Flatpak has to add the repository again with a new key.

## What differs inside the Flatpak (`src/flatpak.rs`)

- The notes live in `~/.var/app/net.jonathanguernon.Calepin/data/calepin`. An install
  starts empty even if the `.deb` was used: sync with a code, or export and import.
- No server mode (a sandbox can't install a systemd user service): `.deb` or `.tar.gz`.
- The assistants' config files are out of reach, so the settings show the commands to type:
  `claude mcp add --scope user calepin -- flatpak run net.jonathanguernon.Calepin mcp`,
  the same with `grok mcp add --scope user`, `codex mcp add calepin -- …`
  and `gemini mcp add --scope user calepin flatpak run net.jonathanguernon.Calepin mcp`.
- « Ouvrir au démarrage » goes through the desktop's Background portal.
- The app icon can't be changed. Import and export use the file chooser portal.

## Every release

1. Bump `Cargo.toml`, add a `<release>` to the metainfo; if `Cargo.lock` changed
   (the version alone doesn't count), regenerate `cargo-sources.json`.
2. Commit and push, set the manifest's calepin `commit:` to that commit, commit and push.
3. `flatpak/publier-depot.sh --local`, try it, then `flatpak/publier-depot.sh --sans-build`.
4. Update the version on the website's Flatpak card.

The website's `deploy.sh` leaves `calepin/flatpak/` alone, even with `--prune`.
