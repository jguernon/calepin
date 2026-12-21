#!/bin/bash
# Dedicated Calepin host only. Caddy manages certificates.
set -eu
cd "$(dirname "$0")"
dest=${1:?SSH destination}
ssh ${SSH_OPTIONS:-} "$dest" 'mkdir -p /opt/calepin'
rsync -e "ssh ${SSH_OPTIONS:-}" -rt --chmod=D755,F644 server.py Caddyfile calepin.service web "$dest:/opt/calepin/"
ssh ${SSH_OPTIONS:-} "$dest" 'set -e
cd /opt/calepin
caddy fmt --overwrite Caddyfile
caddy validate --config /opt/calepin/Caddyfile
install -m644 calepin.service /etc/systemd/system/
systemctl daemon-reload
systemctl enable --now calepin
systemctl restart calepin
cp -n /etc/caddy/Caddyfile /etc/caddy/Caddyfile.orig
install -m644 Caddyfile /etc/caddy/Caddyfile
systemctl reload caddy
systemctl is-active calepin caddy'
