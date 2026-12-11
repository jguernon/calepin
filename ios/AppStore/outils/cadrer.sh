#!/usr/bin/env bash
# cadrer.sh <capture.png> <sortie.png> <largeur> <hauteur> "<titre>" "<sous-titre>"
# An App Store screenshot: the simulator capture in an iPhone frame on Calepin's
# dark background, with a caption (the recipe of android/play/captures/outils/
# cadrer.sh: salmon and blue halos, Unbounded + Manrope), rendered by headless
# Chromium, then flattened (no alpha: App Store Connect refuses transparency).
# Sizes: 1320 2868 (6.9"), 1284 2778 (6.5"). Work files in .cache/appstore-ios/.
set -euo pipefail
PROJET="$(cd "$(dirname "$0")/../../.." && pwd)"
ICI="$PROJET/.cache/appstore-ios/cadres"; mkdir -p "$ICI"
SRC="$(realpath "$1")"; OUT="$(realpath -m "$2")"; W="$3"; H="$4"; T="$5"; S="$6"
NOM="$(basename "$OUT" .png)-${W}"
HT="$ICI/$NOM.html"
# Everything is laid out for 1320 wide, then scaled (k).
K="$(python3 -c "print($W/1320)")"
cat > "$HT" <<HTML
<!doctype html><html><head><meta charset="utf-8">
<link href="https://fonts.googleapis.com/css2?family=Unbounded:wght@700;800;900&family=Manrope:wght@600;800&display=block" rel="stylesheet">
<style>
html,body{margin:0;width:${W}px;height:${H}px;overflow:hidden;background:#09090b}
.k{position:absolute;left:0;top:0;width:1320px;height:calc(${H}px / $K);transform:scale($K);transform-origin:0 0;font-family:Manrope,sans-serif;color:#f4f2ef;overflow:hidden}
.halo{position:absolute;border-radius:50%;filter:blur(110px);opacity:.42}
.h1{width:760px;height:760px;left:-270px;top:-320px;background:#f08a6c}
.h2{width:860px;height:860px;right:-320px;bottom:-240px;background:#2f6bff}
.h3{width:520px;height:520px;left:690px;top:120px;background:#f0b46c;opacity:.18}
.grain{position:absolute;inset:0;background-image:radial-gradient(rgba(255,255,255,.04) 1px,transparent 1px);background-size:7px 7px}
.t{position:absolute;left:80px;right:80px;top:96px;text-align:center}
h1{font-family:Unbounded,sans-serif;font-weight:800;font-size:80px;line-height:1.1;margin:0;letter-spacing:-2px}
p{font-size:42px;font-weight:600;color:#c9c3bd;margin:30px 0 0;line-height:1.3}
.tel{position:absolute;left:50%;bottom:80px;transform:translateX(-50%);width:1000px;height:2173px;border-radius:146px;background:#16161a;padding:26px;
 box-shadow:0 50px 150px rgba(0,0,0,.55),0 0 0 3px rgba(255,255,255,.14),inset 0 0 0 2px rgba(255,255,255,.06)}
.tel img{display:block;width:1000px;height:2173px;border-radius:120px;object-fit:cover;object-position:top}
</style></head><body><div class="k">
<div class="halo h1"></div><div class="halo h2"></div><div class="halo h3"></div><div class="grain"></div>
<div class="t"><h1>$T</h1><p>$S</p></div>
<div class="tel"><img src="file://$SRC"></div>
</div></body></html>
HTML
mkdir -p "$(dirname "$OUT")"
/snap/bin/chromium --headless=new --disable-gpu --hide-scrollbars --allow-file-access-from-files --force-device-scale-factor=1 \
	--window-size="$W,$H" --virtual-time-budget=8000 --screenshot="$ICI/$NOM.png" "file://$HT" 2>/dev/null
magick "$ICI/$NOM.png" -alpha off "$OUT"
identify -format '%f %wx%h\n' "$OUT"
