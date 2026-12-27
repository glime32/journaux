# journaux

Quand une de mes applis a un bug, je compare le moment du bug avec un moment où elle marchait. `journaux` montre ce qui diffère.

*One JSON log format for all my apps (Rust, browser extensions, Android, shell), and a tool that compares a buggy moment with a normal one. The interface is in French.*

<p align="center"><img src="docs/comparaison.png" width="800" alt="journaux compare deux moments d'une appli de musique : version différente, un titre suivant raté, lecture par le réseau au lieu du dossier (exemple inventé)"></p>

Chaque appli écrit une ligne par décision dans `~/.local/state/journaux/APPLI/`, un fichier par jour :

```json
{"t":"2026-12-25T21:16:04.000+01:00","a":"musique","v":"2.1","s":"k3f9a1","n":"erreur","e":"suivant_rate","d":{"cause":"fichier absent"}}
```

## Lire

```sh
journaux                                    # toutes les applis, lignes et erreurs du jour
journaux musique hier 21:15                 # autour de cette heure-là
journaux musique --bug "hier 21:15" --normal "avant-hier 20:50"
journaux musique --hier --contre avant-hier # deux jours entiers
journaux musique --suivre                   # en direct
journaux frise hier 21:15                   # toutes les applis mêlées, dans lnav
```

## Écrire

- **Script** : `journal musique saut de=12 a=95`
- **Rust, extension de navigateur, Android** : copier le fichier de `modules/`. Il n'a besoin de rien d'autre, sauf la version Android qui se sert de ce qui est déjà dans le système.
- **Service systemd** : une ligne dans `~/.config/journaux/sources.conf`, et ses messages sont repris de journald.

Les modules cachent les mots de passe, jetons, adresses e-mail et titres de page, et coupent les adresses web après le nom du site. Ils se fient au nom du champ : un titre écrit dans un champ `cause` passera. Rien n'est envoyé en ligne.

## Installer

**Télécharger :** [dernière version](https://github.com/glime32/journaux/releases/latest), déjà compilé pour Linux x86-64.

```sh
git clone https://github.com/glime32/journaux
cd journaux
sh installer.sh                 # --retirer pour l'enlever
sh installer-rangement.sh       # facultatif : range deux fois par jour
```

Il faut Linux, Rust, `zstd` et `rsync`, et `lnav` pour la frise.

Le rangement compresse les jours passés et relève les journaux des téléphones reliés par adb. Il garde tout 60 jours. Avec un dossier ou une machine SSH dans `~/.config/journaux/archive` (par exemple `/mnt/disque/journaux`), il y déplace ce qui a plus d'une semaine.

Pour une extension de navigateur, ajouter son identifiant dans `extensions.conf`, puis `sh installer.sh --hote`.

Licence MIT.
