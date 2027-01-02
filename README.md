# journaux

English · [Français](README.fr.md)

When one of my apps has a bug, I compare the moment of the bug with a moment when it worked. `journaux` shows what differs.

*One JSON log format for all my apps (Rust, browser extensions, Android, shell), and a tool that compares a buggy moment with a normal one. The interface is in French.*

<p align="center"><img src="docs/comparaison.png" width="800" alt="journaux compares two moments of a music app: different version, a failed next track, playback from the network instead of the folder (made-up example)"></p>

Each app writes one line per decision in `~/.local/state/journaux/APP/`, one file per day:

```json
{"t":"2026-12-25T21:16:04.000+01:00","a":"musique","v":"2.1","s":"k3f9a1","n":"erreur","e":"suivant_rate","d":{"cause":"fichier absent"}}
```

## Reading

Commands and arguments are French words (`hier` = yesterday, `contre` = against, `suivre` = follow).

```sh
journaux                                    # all apps, today's lines and errors
journaux musique hier 21:15                 # around that time
journaux musique --bug "hier 21:15" --normal "avant-hier 20:50"
journaux musique --hier --contre avant-hier # two whole days
journaux musique --suivre                   # live
journaux frise hier 21:15                   # all apps mixed, in lnav
```

## Writing

- **Script**: `journal musique saut de=12 a=95`
- **Rust, browser extension, Android**: copy the file from `modules/`. It needs nothing else, except the Android version, which uses what is already in the system.
- **Systemd service**: one line in `~/.config/journaux/sources.conf`, and its messages are taken from journald.

The modules hide passwords, tokens, e-mail addresses and page titles, and cut web addresses after the site name. They rely on the field name: a title written in a `cause` field will get through. Nothing is sent online.

## Install

**Download:** [latest release](https://github.com/glime32/journaux/releases/latest), already built for Linux x86-64.

```sh
git clone https://github.com/glime32/journaux
cd journaux
sh installer.sh                 # --retirer to remove it
sh installer-rangement.sh       # optional: tidies up twice a day
```

You need Linux, Rust, `zstd` and `rsync`, plus `lnav` for the timeline.

Tidying up compresses past days and collects the logs of phones connected by adb. It keeps everything for 60 days. With a folder or an SSH machine in `~/.config/journaux/archive` (for example `/mnt/disk/journaux`), it moves anything older than a week there.

For a browser extension, add its ID to `extensions.conf`, then run `sh installer.sh --hote`.

MIT license.
