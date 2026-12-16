# Calepin as a snap

A strictly confined snap named `calepin` for the Snap Store (the name is registered
to the owner's account). Same recipe as Jasette's.

| File | What it is |
| --- | --- |
| `snapcraft.yaml` | The definition: base `core26`, the `gnome` extension written out by hand. |
| `publier-snap.sh` | Packs the release binary; uploads **only** with `--envoyer`. |

```sh
snap/publier-snap.sh                       # .cache/snap/calepin_<version>_amd64.snap
snap/publier-snap.sh --envoyer edge        # build, upload, release on edge
sudo snap install calepin --edge           # try it, really confined
snapcraft release calepin <revision> stable
```

Nothing is compiled by snapcraft: `paquets/empaqueter.sh` builds on Ubuntu 26.04,
which core26 is. The work folder is on the same disk in a path without spaces
(snapcraft breaks on them) and is removed afterwards.

## What differs inside the snap (`src/snap.rs`)

- The notes live in `~/snap/calepin/common/calepin`: kept, not copied, at each update.
  A snap install starts empty even if the `.deb` was used: sync with a code, or
  export from one and import in the other.
- No server mode (a snap can't install a systemd user service): use the `.deb` or `.tar.gz`.
- Claude's and Grok's config files are out of reach, so the settings show the commands to type.
  `calepin.mcp` is the MCP server as a separate app: no window, no network.
- The app icon can't be changed; « Ouvrir au démarrage » goes through snapd's `autostart`.
- The window's app id is `calepin_calepin`, the desktop file's name under snapd.

`network-bind` is for devices on the same Wi-Fi, which find each other and sync
directly. Import and export use the file chooser portal, so `home` isn't asked for.

## The store page

The category (Productivity) and the five screenshots were set by hand on
<https://snapcraft.io/calepin/listing>. Since then the page no longer follows
`snapcraft.yaml` by itself: after changing the title, summary or description, run
`snapcraft upload-metadata .cache/snap/calepin_<version>_amd64.snap`.
