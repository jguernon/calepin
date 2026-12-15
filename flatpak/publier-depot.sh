#!/usr/bin/env bash
# Builds Calepin's Flatpak from the manifest (the calepin commit it names,
# fetched from GitHub), signs it, and publishes Calepin's own Flatpak repository
# on jonathanguernon.net (not Flathub). Same recipe as Jasette's:
#
#   https://jonathanguernon.net/calepin/flatpak/repo/                 the OSTree repo (branch « stable »)
#   https://jonathanguernon.net/calepin/flatpak/calepin.flatpakref    « flatpak install --from »
#   https://jonathanguernon.net/calepin/flatpak/calepin.flatpakrepo   adds the remote only
#   https://jonathanguernon.net/calepin/flatpak/calepin.gpg           the public signing key
#
#   flatpak/publier-depot.sh               build + export + sign + upload
#   flatpak/publier-depot.sh --sans-build  export the last build again + upload
#   flatpak/publier-depot.sh --local       build + export + sign, no upload
#
# Before running it: commit and push, and set the manifest's calepin « commit: »
# to that commit (see README.md, « Every release »).
#
# Signing key: GNUPGHOME=~/.config/calepin-flatpak/gnupg (outside git, no
# passphrase). The public key is flatpak/calepin-flatpak.gpg.
#
# Everything big stays in .cache/flatpak/. The runtimes and the SDK are Jasette's
# when its folder is next to this one (5 GB less), otherwise .cache/flatpak/user.
#
# The upload never deletes anything on the server (no rsync --delete): OSTree
# objects are named by their hash. Mutable files (summary*, config, refs/) go
# last, so a client never sees a summary that points to missing objects.
set -euo pipefail

ICI="$(cd "$(dirname "$0")" && pwd)"
PROJET="$(dirname "$ICI")"
C="$PROJET/.cache/flatpak"
ID=net.jonathanguernon.Calepin
BRANCHE=stable
ARCH="$(flatpak --default-arch)"
CALEPIN_CLE=A3CEAD505FC48D094539C61699FB6B7C8E78840F
GPG_DIR="${CALEPIN_GNUPGHOME:-$HOME/.config/calepin-flatpak/gnupg}"
HOTE=inmotion
DISTANT=jonathanguernon.net/calepin/flatpak # relative to the cPanel home
URL=https://jonathanguernon.net/calepin/flatpak
UA="Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/130 Safari/537.36"

JASETTE="$(dirname "$PROJET")/Jasette/.cache/flatpak-user"
if [[ -z "${FLATPAK_USER_DIR:-}" ]]; then
	FLATPAK_USER_DIR="$C/user"
	[[ -d "$JASETTE/runtime/org.freedesktop.Sdk" ]] && FLATPAK_USER_DIR="$JASETTE"
fi
export FLATPAK_USER_DIR
BUILD="$C/build"
REPO_BUILD="$C/repo-build"
DEPOT="$C/depot"
STAGE="$C/stage"

CONSTRUIRE=1 ENVOYER=1
case "${1:-}" in
	--sans-build) CONSTRUIRE=0 ;;
	--local) ENVOYER=0 ;;
	"") ;;
	*) echo "Usage: $0 [--sans-build|--local]" >&2; exit 2 ;;
esac

GPG=(--gpg-sign="$CALEPIN_CLE" --gpg-homedir="$GPG_DIR")
GNUPGHOME="$GPG_DIR" gpg --list-secret-keys "$CALEPIN_CLE" >/dev/null 2>&1 ||
	{ echo "❌ Signing key $CALEPIN_CLE not found in $GPG_DIR" >&2; exit 1; }

# 1. Build (sources from the manifest: the pushed calepin commit).
if [[ $CONSTRUIRE == 1 ]]; then
	if ! git -C "$PROJET" merge-base --is-ancestor "$(grep -m1 -A2 'github.com/jguernon/calepin' "$ICI/$ID.yml" | sed -n 's/.*commit: *//p')" origin/main 2>/dev/null; then
		echo "⚠️  The manifest's calepin commit is not on origin/main (push first?)" >&2
	fi
	mkdir -p "$FLATPAK_USER_DIR"
	flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
	flatpak-builder --user --install-deps-from=flathub --force-clean --ccache \
		--state-dir="$C/builder" --repo="$REPO_BUILD" --default-branch="$BRANCHE" \
		"$BUILD" "$ICI/$ID.yml"
fi

# 2. Copy the app and its translations (not the .Debug ref) into the
#    published repo, as new commits signed with Calepin's key.
if [[ ! -d "$DEPOT/objects" ]]; then
	ostree init --mode=archive-z2 --repo="$DEPOT"
fi
REFS=("app/$ID/$ARCH/$BRANCHE")
ostree --repo="$REPO_BUILD" refs | grep -qx "runtime/$ID.Locale/$ARCH/$BRANCHE" && REFS+=("runtime/$ID.Locale/$ARCH/$BRANCHE")
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$PROJET/Cargo.toml" | head -1)"
flatpak build-commit-from --no-update-summary "${GPG[@]}" --src-repo="$REPO_BUILD" \
	--subject="Calepin $VERSION" "$DEPOT" "${REFS[@]}"

# 3. Summary, AppStream branches, static deltas, pruning (3 commits kept per ref).
flatpak build-update-repo "${GPG[@]}" --gpg-import="$ICI/calepin-flatpak.gpg" \
	--title="Calepin" --comment="Calepin, notes et tâches / notes and tasks" \
	--homepage=https://jonathanguernon.net/calepin/ --icon="$URL/calepin.png" \
	--default-branch="$BRANCHE" --generate-static-deltas --prune --prune-depth=3 "$DEPOT"

# 4. The small files next to the repo.
rm -rf "$STAGE"
mkdir -p "$STAGE/repo/refs"
CLE_B64="$(base64 -w0 "$ICI/calepin-flatpak.gpg")"
cat >"$STAGE/calepin.flatpakref" <<EOF
[Flatpak Ref]
Name=$ID
Branch=$BRANCHE
Title=Calepin
Url=$URL/repo/
SuggestRemoteName=calepin
Homepage=https://jonathanguernon.net/calepin/
Icon=$URL/calepin.png
RuntimeRepo=https://dl.flathub.org/repo/flathub.flatpakrepo
IsRuntime=false
GPGKey=$CLE_B64
EOF
cat >"$STAGE/calepin.flatpakrepo" <<EOF
[Flatpak Repo]
Title=Calepin
Url=$URL/repo/
Homepage=https://jonathanguernon.net/calepin/
Comment=Calepin, notes et tâches / notes and tasks
Icon=$URL/calepin.png
DefaultBranch=$BRANCHE
GPGKey=$CLE_B64
EOF
cp "$ICI/calepin-flatpak.gpg" "$STAGE/calepin.gpg"
cp "$PROJET/assets/icon/calepin-128.png" "$STAGE/calepin.png"
# Content types for Flatpak's files; the repo's mutable files are never cached.
cat >"$STAGE/.htaccess" <<'EOF'
# Written by Calepin's flatpak/publier-depot.sh
AddType application/vnd.flatpak.ref .flatpakref
AddType application/vnd.flatpak.repo .flatpakrepo
AddType application/pgp-keys .gpg
<IfModule mod_headers.c>
  <FilesMatch "\.(flatpakref|flatpakrepo)$">
    Header set Cache-Control "no-cache"
  </FilesMatch>
</IfModule>
EOF
cat >"$STAGE/repo/.htaccess" <<'EOF'
# Written by Calepin's flatpak/publier-depot.sh: OSTree's mutable files.
<IfModule mod_headers.c>
  <FilesMatch "^(summary|summary\.sig|summary\.idx|summary\.idx\.sig|config|.*\.index)$">
    Header set Cache-Control "no-cache"
  </FilesMatch>
</IfModule>
EOF
cat >"$STAGE/repo/refs/.htaccess" <<'EOF'
# Written by Calepin's flatpak/publier-depot.sh: refs move with every publish.
<IfModule mod_headers.c>
  Header set Cache-Control "no-cache"
</IfModule>
EOF

if [[ $ENVOYER == 0 ]]; then
	echo "✅ Signed repo ready in $DEPOT (not uploaded)"
	exit 0
fi

# 5. Upload: immutable content first, then the mutable files, summary last.
#    Never --delete (see above).
RS=(rsync -rltz --chmod=D755,F644)
ssh "$HOTE" "mkdir -p ~/$DISTANT/repo"
"${RS[@]}" "$STAGE/" "$HOTE:$DISTANT/"
for d in objects deltas summaries delta-indexes; do
	[[ -d "$DEPOT/$d" ]] && "${RS[@]}" "$DEPOT/$d" "$HOTE:$DISTANT/repo/"
done
"${RS[@]}" --exclude='summary*' --exclude=objects/ --exclude=deltas/ --exclude=summaries/ \
	--exclude=delta-indexes/ --exclude=tmp/ --exclude=state/ --exclude=extensions/ "$DEPOT/" "$HOTE:$DISTANT/repo/"
"${RS[@]}" --include='summary*' --exclude='*' "$DEPOT/" "$HOTE:$DISTANT/repo/"

# 6. Purge NGINX's cache for everything that changes with a publish.
CHEMINS=(/calepin/flatpak/calepin.flatpakref /calepin/flatpak/calepin.flatpakrepo /calepin/flatpak/calepin.gpg /calepin/flatpak/calepin.png
	/calepin/flatpak/repo/config /calepin/flatpak/repo/summary /calepin/flatpak/repo/summary.sig /calepin/flatpak/repo/summary.idx /calepin/flatpak/repo/summary.idx.sig)
while read -r ref; do
	CHEMINS+=("/calepin/flatpak/repo/refs/heads/$ref")
done < <(ostree --repo="$DEPOT" refs)
for f in "$DEPOT"/delta-indexes/*/*.index; do
	[[ -e $f ]] && CHEMINS+=("/calepin/flatpak/repo/${f#"$DEPOT/"}")
done
ssh "$HOTE" bash -s -- "${CHEMINS[@]}" <<EOF
for p in "\$@"; do
  for s in http https; do ngxutil --purge "\$s://jonathanguernon.net\$p" >/dev/null 2>&1 || true; done
  for ae in "" "gzip" "gzip, deflate" "gzip, deflate, br" "gzip, deflate, br, zstd" "identity"; do
    curl -sk -o /dev/null -A "$UA" -H "Accept-Encoding: \$ae" --resolve jonathanguernon.net:443:127.0.0.1 "https://jonathanguernon.net/purge\$p" || true
  done
done
EOF
rm -rf "$STAGE"

# 7. Quick check from outside.
TYPE="$(curl -sI -A "$UA" "$URL/calepin.flatpakref" | tr -d '\r' | sed -n 's/^[Cc]ontent-[Tt]ype: *//p')"
echo "calepin.flatpakref: $TYPE"
curl -sf -A "$UA" -o /dev/null "$URL/repo/summary" && curl -sf -A "$UA" -o /dev/null "$URL/repo/summary.sig" ||
	{ echo "❌ $URL/repo/summary(.sig) unreachable" >&2; exit 1; }
echo "✅ Published: $URL/calepin.flatpakref (Calepin $VERSION, branch $BRANCHE)"
