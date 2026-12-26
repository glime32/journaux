#!/bin/sh
# Pose « journal » et « journaux » dans ~/.local/bin et déclare l'hôte natif des extensions du navigateur.
#   installer.sh             compile puis pose
#   installer.sh --hote      seulement la liste des extensions (après en avoir ajouté une)
#   installer.sh --retirer   enlève tout, garde les journaux déjà écrits
# NAVIGATEUR : dossier du profil, ~/.config/chromium si rien n'est dit (~/.config/net.imput.helium pour Helium)
set -e
cd "$(dirname "$(readlink -f "$0")")"
hote=${NAVIGATEUR:-$HOME/.config/chromium}/NativeMessagingHosts/com.glime.journaux.json

if [ "$1" = --retirer ]; then
	systemctl --user disable --now journaux-ranger.timer 2>/dev/null || true
	for f in "$HOME/.local/bin/journal" "$HOME/.local/bin/journaux" "$hote" \
		"$HOME/.config/systemd/user/journaux-ranger.service" "$HOME/.config/systemd/user/journaux-ranger.timer"; do
		[ -e "$f" ] && rm "$f"
	done
	echo "retiré ; journaux gardés dans ~/.local/state/journaux"
	exit
fi

if [ "$1" != --hote ]; then
	cargo build --release --locked
	install -Dm755 target/release/journal "$HOME/.local/bin/journal"
	install -Dm755 target/release/journaux "$HOME/.local/bin/journaux"
fi

origines=$(sed -n 's/#.*//; s/^\([a-p]\{32\}\).*/    "chrome-extension:\/\/\1\/"/p' extensions.conf | paste -sd, | sed 's/,/,\n/g')
mkdir -p "$(dirname "$hote")"
cat > "$hote" <<FIN
{
  "name": "com.glime.journaux",
  "description": "Journaux des extensions maison (~/.local/state/journaux)",
  "path": "$HOME/.local/bin/journal",
  "type": "stdio",
  "allowed_origins": [
$origines
  ]
}
FIN
echo "hôte posé pour $(grep -c chrome-extension "$hote") extensions"
