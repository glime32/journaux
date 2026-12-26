#!/bin/sh
# Rangement automatique des journaux, deux fois par jour (12 h 20 et 20 h 20), sans réveiller le PC :
# reprise de journald, compression, envoi vers l'archive de ~/.config/journaux/archive s'il y en a une.
#   installer-rangement.sh [--retirer]
set -e
d=$HOME/.config/systemd/user
if [ "$1" = --retirer ]; then
	systemctl --user disable --now journaux-ranger.timer
	rm "$d/journaux-ranger.service" "$d/journaux-ranger.timer"
	systemctl --user daemon-reload
	exit
fi
mkdir -p "$d"
cat > "$d/journaux-ranger.service" <<FIN
[Unit]
Description=Range les journaux des applis maison

[Service]
Type=oneshot
ExecStart=%h/.local/bin/journaux ranger
Nice=19
IOSchedulingClass=idle
TimeoutStartSec=10min
FIN
cat > "$d/journaux-ranger.timer" <<FIN
[Unit]
Description=Range les journaux des applis maison, midi et soir

[Timer]
OnCalendar=*-*-* 12,20:20:00
AccuracySec=10min
Persistent=true

[Install]
WantedBy=timers.target
FIN
systemctl --user daemon-reload
systemctl --user enable --now journaux-ranger.timer
systemctl --user list-timers journaux-ranger.timer --no-pager
