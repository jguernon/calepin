#!/usr/bin/env bash
# Installs Calepin for the current user (no sudo), like Jasette:
#   - the release binary  → ~/.local/lib/calepin/calepin
#   - the icon (all sizes) → ~/.local/share/icons/hicolor/<size>/apps/calepin.png (+ scalable svg)
#   - the launcher         → ~/.local/share/applications/calepin.desktop
#
#   ./installer-linux.sh                 install here
#   ./installer-linux.sh --vers <hôte>   build here, install on another Linux
#                                        computer over ssh (e.g. the server)
set -euo pipefail
ICI="$(cd "$(dirname "$0")" && pwd)"
cd "$ICI"

if [ "${1:-}" = "--vers" ]; then
    HOTE="${2:?hôte ssh}"
    export PATH="$HOME/.cargo/bin:$PATH"
    cargo build --release --offline
    PAQUET=.cache/paquet
    rm -rf "$PAQUET" && mkdir -p "$PAQUET/.cache/target/release" "$PAQUET/assets"
    cp .cache/target/release/calepin .cache/target/release/calepin-serveur "$PAQUET/.cache/target/release/"
    cp -r assets/icon "$PAQUET/assets/"
    cp installer-linux.sh "$PAQUET/"
    ssh "$HOTE" 'rm -rf ~/.local/lib/calepin/paquet && mkdir -p ~/.local/lib/calepin'
    scp -q -r "$PAQUET" "$HOTE:.local/lib/calepin/paquet"
    ssh "$HOTE" 'bash ~/.local/lib/calepin/paquet/installer-linux.sh --deja-compile && rm -rf ~/.local/lib/calepin/paquet'
    rm -rf "$PAQUET"
    exit 0
fi

# Builds the release binaries first (into .cache/target, see .cargo/config.toml).
if [ "${1:-}" != "--deja-compile" ]; then
    export PATH="$HOME/.cargo/bin:$PATH"
    cargo build --release --offline
fi

LIB="$HOME/.local/lib/calepin"
ICONES="$HOME/.local/share/icons/hicolor"
APPS="$HOME/.local/share/applications"
mkdir -p "$LIB" "$APPS" "$ICONES/scalable/apps"

# Copy to a temp name then rename: works even while Calepin is running.
cp .cache/target/release/calepin "$LIB/calepin.new"
mv -f "$LIB/calepin.new" "$LIB/calepin"
cp .cache/target/release/calepin-serveur "$LIB/calepin-serveur.new"
mv -f "$LIB/calepin-serveur.new" "$LIB/calepin-serveur"
# Server mode on: restart the service on the new version.
if systemctl --user is-enabled calepin-serveur.service >/dev/null 2>&1; then
    systemctl --user restart calepin-serveur.service || true
fi

for t in 16 32 48 64 128 256 512; do
    mkdir -p "$ICONES/${t}x${t}/apps"
    cp "assets/icon/calepin-$t.png" "$ICONES/${t}x${t}/apps/calepin.png"
done
cp assets/icon/calepin.svg "$ICONES/scalable/apps/calepin.svg"

cat > "$APPS/calepin.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Calepin
GenericName=Notes and tasks
GenericName[fr]=Notes et tâches
Comment=Notes and tasks, synced between your devices with a code
Comment[fr]=Notes et tâches, synchronisées entre tes appareils avec un code
Exec=$LIB/calepin %u
MimeType=x-scheme-handler/calepin;
Icon=calepin
Terminal=false
Categories=Office;
Keywords=notes;tasks;todo;memo;notes;tâches;
StartupWMClass=calepin
StartupNotify=true
EOF

touch "$ICONES"
gtk-update-icon-cache -q -t "$ICONES" 2>/dev/null || true
update-desktop-database -q "$APPS" 2>/dev/null || true
echo "Calepin installé : $APPS/calepin.desktop"
