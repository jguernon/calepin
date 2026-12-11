#!/usr/bin/env bash
# cadrer.sh <capture.png> <sortie.png> "<titre>" "<sous-titre>" : 1080x1920 frame with a caption (Jasette's cadrer.sh, Calepin colors).
set -e
ICI="$(cd "$(dirname "$0")/../../../.." && pwd)/.cache/play-captures"; mkdir -p "$ICI/cadres"
SRC="$(realpath "$1")"; OUT="$(realpath -m "$2")"; T="$3"; S="$4"
H="$ICI/cadres/$(basename "$OUT" .png).html"
cat > "$H" <<HT
<!doctype html><html><head><meta charset="utf-8">
<link href="https://fonts.googleapis.com/css2?family=Unbounded:wght@700;800;900&family=Manrope:wght@600;800&display=block" rel="stylesheet">
<style>
html,body{margin:0;width:1080px;height:1920px;overflow:hidden;background:#09090b}
body{position:relative;font-family:Manrope,sans-serif;color:#f4f2ef}
.halo{position:absolute;border-radius:50%;filter:blur(90px);opacity:.42}
.h1{width:620px;height:620px;left:-220px;top:-260px;background:#f08a6c}
.h2{width:700px;height:700px;right:-260px;bottom:-200px;background:#2f6bff}
.h3{width:420px;height:420px;left:560px;top:100px;background:#f0b46c;opacity:.18}
.grain{position:absolute;inset:0;background-image:radial-gradient(rgba(255,255,255,.04) 1px,transparent 1px);background-size:6px 6px}
.t{position:absolute;left:70px;right:70px;top:78px;text-align:center}
h1{font-family:Unbounded,sans-serif;font-weight:800;font-size:56px;line-height:1.12;margin:0;letter-spacing:-1.5px}
p{font-size:31px;font-weight:600;color:#c9c3bd;margin:22px 0 0;line-height:1.3}
.tel{position:absolute;left:50%;bottom:24px;transform:translateX(-50%);width:600px;height:1333px;border-radius:68px;background:#111;padding:18px;box-shadow:0 40px 120px rgba(0,0,0,.5),0 0 0 2px rgba(255,255,255,.12)}
.tel img{display:block;width:600px;height:1333px;border-radius:52px;object-fit:cover;object-position:top}
</style></head><body>
<div class="halo h1"></div><div class="halo h2"></div><div class="halo h3"></div><div class="grain"></div>
<div class="t"><h1>$T</h1><p>$S</p></div>
<div class="tel"><img src="file://$SRC"></div>
</body></html>
HT
mkdir -p "$(dirname "$OUT")"
/snap/bin/chromium --headless=new --disable-gpu --hide-scrollbars --allow-file-access-from-files --window-size=1080,1920 --virtual-time-budget=8000 --screenshot="$ICI/cadres/$(basename "$OUT")" "file://$H" 2>/dev/null
magick "$ICI/cadres/$(basename "$OUT")" -alpha off "$OUT"
