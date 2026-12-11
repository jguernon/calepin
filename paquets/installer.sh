#!/usr/bin/env bash
# Calepin (the .tar.gz): installs into your account (~/.local), no sudo.
#   ./installer.sh            install (or update)
#   ./installer.sh --retirer  uninstall (your notes stay in ~/.local/share/calepin)
set -euo pipefail
ICI="$(cd "$(dirname "$0")" && pwd)"
LIB="$HOME/.local/lib/calepin"
ICONES="$HOME/.local/share/icons/hicolor"
APPS="$HOME/.local/share/applications"
if [[ "${1:-}" == "--retirer" ]]; then
    systemctl --user disable --now calepin-serveur.service 2>/dev/null || true
    rm -rf "$LIB" "$APPS/calepin.desktop" "$HOME/.config/systemd/user/calepin-serveur.service"
    find "$ICONES" -name 'calepin.*' -delete 2>/dev/null || true
    echo "Calepin retiré (tes notes restent dans ~/.local/share/calepin)."
    exit 0
fi
mkdir -p "$LIB" "$APPS"
for f in calepin calepin-serveur; do
    cp "$ICI/$f" "$LIB/$f.new" && mv -f "$LIB/$f.new" "$LIB/$f"
done
cp -r "$ICI/icons/." "$ICONES/"
sed "s|^Exec=calepin|Exec=$LIB/calepin|" "$ICI/calepin.desktop" > "$APPS/calepin.desktop"
if systemctl --user is-enabled calepin-serveur.service >/dev/null 2>&1; then
    systemctl --user restart calepin-serveur.service || true
fi
gtk-update-icon-cache -q -t "$ICONES" 2>/dev/null || true
update-desktop-database -q "$APPS" 2>/dev/null || true
echo "Calepin installé : cherche « Calepin » dans tes applications."
