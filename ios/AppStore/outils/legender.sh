#!/usr/bin/env bash
# legender.sh : captions every raw screenshot (captures/<loc>/bruts/<size>/NN-name.png)
# into captures/<loc>/legendees/<size>/NN-name.png with cadrer.sh.
# The captions are Android's (android/play/FICHE.md), plus the timeline's.
set -euo pipefail
ICI="$(cd "$(dirname "$0")" && pwd)"
C="$ICI/../captures"
declare -A T S
# fr-CA
T[fr-CA/01]="Tes notes,<br>rien qu'à toi";               S[fr-CA/01]="Sans compte, sans pub, sans nuage. Tout reste sur tes appareils."
T[fr-CA/02]="Une liste devient<br>des cases à cocher";   S[fr-CA/02]="Écris une liste comme tu veux : Calepin propose d'en faire des tâches."
T[fr-CA/03]="« Demain 17 h »?<br>C'est noté.";           S[fr-CA/03]="Les dates écrites dans tes tâches deviennent des échéances."
T[fr-CA/04]="Tes mots de passe<br>à l'abri des regards"; S[fr-CA/04]="Floutés dans la note. Touche pour copier, garde le doigt pour voir."
T[fr-CA/05]="Des photos<br>dans tes notes";              S[fr-CA/05]="Ajoute des mots à une photo pour la retrouver plus tard."
T[fr-CA/06]="Toutes tes tâches<br>d'un coup d'œil";      S[fr-CA/06]="Les cases de toutes tes notes, avec ta progression."
T[fr-CA/07]="Dossiers<br>et #hashtags";                   S[fr-CA/07]="Range comme tu veux : Maison/Rénos, #famille, #chalet."
T[fr-CA/08]="Remonte le temps<br>du bout du doigt";       S[fr-CA/08]="Glisse le long du bord : la ligne du temps suit, mois par mois."
T[fr-CA/09]="Synchro chiffrée<br>de bout en bout";        S[fr-CA/09]="Avec ton propre serveur Calepin. Personne d'autre ne peut te lire."
# en-US
T[en-US/01]="Your notes,<br>yours alone";                 S[en-US/01]="No account, no ads, no cloud. Everything stays on your devices."
T[en-US/02]="Lists turn<br>into checkboxes";              S[en-US/02]="Write a list any way you like: Calepin offers to make it tasks."
T[en-US/03]="\"Tomorrow 5pm\"?<br>Noted.";                S[en-US/03]="Dates written in your tasks become due dates."
T[en-US/04]="Passwords<br>out of sight";                  S[en-US/04]="Blurred in the note. Tap to copy, touch and hold to see."
T[en-US/05]="Pictures<br>in your notes";                  S[en-US/05]="Add words to a picture to find it again later."
T[en-US/06]="Every task<br>at a glance";                  S[en-US/06]="The checkboxes of all your notes, with your progress."
T[en-US/07]="Folders<br>and #hashtags";                   S[en-US/07]="Sort it your way: Home/Renovation, #family, #cabin."
T[en-US/08]="Scroll back in time<br>with one finger";     S[en-US/08]="Slide along the edge: the timeline follows, month by month."
T[en-US/09]="End-to-end<br>encrypted sync";               S[en-US/09]="With your own Calepin server. No one else can read you."
for f in "$C"/*/bruts/*/*.png; do
	rel="${f#$C/}"; loc="${rel%%/*}"; taille="$(basename "$(dirname "$f")")"; nom="$(basename "$f")"; n="${nom:0:2}"
	case "$taille" in iphone-6.9) W=1320 H=2868 ;; iphone-6.5) W=1284 H=2778 ;; *) continue ;; esac
	"$ICI/cadrer.sh" "$f" "$C/$loc/legendees/$taille/$nom" "$W" "$H" "${T[$loc/$n]}" "${S[$loc/$n]}"
done
