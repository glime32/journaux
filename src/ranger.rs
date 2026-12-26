use crate::journal::{self, V};
use crate::lire::{self, base, jour_moins, noms, services};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const GARDE_ICI: i32 = 7;
const GARDE_SANS_ARCHIVE: i32 = 60;
/// Une ligne : un dossier (/mnt/disque/journaux) ou une machine en SSH (serveur:journaux). Absent : tout reste ici.
const ARCHIVE: &str = ".config/journaux/archive";

pub fn ranger() {
    let t = Instant::now();
    journal::ouvrir("journaux", env!("CARGO_PKG_VERSION"));
    let reprises = importer();
    // un essai a son propre dossier : il ne prend pas le téléphone
    if std::env::var_os("JOURNAUX_DOSSIER").is_none() {
        telephones(false);
    }
    let compresses = compresser();
    let (archives, ou) = archiver();
    let effaces = oublier();
    println!("{reprises} lignes reprises de journald, {compresses} fichiers compressés, {archives} envoyés ({ou}), {effaces} trop vieux effacés");
    journal::noter(
        "rangement",
        &[("lignes", reprises.into()), ("compresses", compresses.into()), ("archives", archives.into()), ("disque", ou.into()), ("effaces", effaces.into()), ("ms", V::N(t.elapsed().as_millis() as f64))],
    );
}

fn jour_de(nom: &str) -> Option<&str> {
    let j = nom.get(..10)?;
    let ok = j.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    (ok && (nom.ends_with(".jsonl") || nom.ends_with(".jsonl.zst"))).then_some(j)
}

fn importer() -> usize {
    let marque = base().join(".importe");
    let fait = fs::read_to_string(&marque).unwrap_or_default();
    let services = services();
    let mut total = 0;
    for n in (1..=GARDE_ICI).rev() {
        let jour = jour_moins(n);
        if jour.as_str() <= fait.trim() {
            continue;
        }
        let p = lire::periode(&jour, 0.0).unwrap();
        let mut par_appli: BTreeMap<String, String> = BTreeMap::new();
        for l in lire::journald(&services, p.debut, p.fin).iter().chain(&lire::journald_bureau(p.debut, p.fin)) {
            let o = par_appli.entry(l.appli.clone()).or_default();
            *o += &l.brut();
            o.push('\n');
            total += 1;
        }
        for (a, texte) in par_appli {
            let d = base().join(a);
            let _ = fs::create_dir_all(&d);
            let _ = fs::write(d.join(format!("{jour}.journald.jsonl")), texte);
        }
        let _ = fs::create_dir_all(base());
        let _ = fs::write(&marque, jour);
    }
    total
}

/// Chemins relatifs à la base, téléphones compris
fn fichiers() -> Vec<PathBuf> {
    let mut l = Vec::new();
    for a in noms(&base()).into_iter().filter(|a| !a.starts_with('.')) {
        let d = PathBuf::from(&a);
        if a.starts_with('@') {
            for b in noms(&base().join(&d)) {
                l.extend(noms(&base().join(&d).join(&b)).into_iter().map(|f| d.join(&b).join(f)));
            }
        } else {
            l.extend(noms(&base().join(&d)).into_iter().map(|f| d.join(f)));
        }
    }
    l.retain(|f| jour_de(&f.file_name().unwrap().to_string_lossy()).is_some());
    l
}

fn avant(f: &Path, limite: &str) -> bool {
    jour_de(&f.file_name().unwrap().to_string_lossy()).is_some_and(|j| j < limite)
}

fn compresser() -> usize {
    let auj = jour_moins(0);
    let l: Vec<PathBuf> = fichiers().into_iter().filter(|f| avant(f, &auj) && f.extension().is_some_and(|e| e == "jsonl")).collect();
    for lot in l.chunks(200) {
        let _ = Command::new("zstd").args(["-q", "-f", "--rm", "-9"]).args(lot).current_dir(base()).status();
    }
    l.len()
}

fn maison() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

fn archiver() -> (usize, &'static str) {
    let cible = fs::read_to_string(maison().join(ARCHIVE)).unwrap_or_default();
    let cible = cible.trim();
    if cible.is_empty() {
        return (0, "pas d'archive");
    }
    // disque débranché : ne pas remplir le dossier vide à sa place
    if cible.starts_with('/') && !Path::new(cible).is_dir() {
        return (0, "archive absente");
    }
    let limite = jour_moins(GARDE_ICI);
    let l: Vec<String> = fichiers().into_iter().filter(|f| avant(f, &limite) && f.extension().is_some_and(|e| e == "zst")).map(|f| f.to_string_lossy().into_owned()).collect();
    if l.is_empty() {
        return (0, "rien à envoyer");
    }
    let enfant = Command::new("rsync")
        // machine éteinte en plein envoi : abandon en 30 s ; rien n'est effacé ici avant d'être écrit là-bas
        .args(["-rt", "--fsync", "--timeout=30", "--remove-source-files", "--files-from=-", "-e", "ssh -o BatchMode=yes -o ConnectTimeout=3"])
        .arg(format!("{}/", base().display()))
        .arg(format!("{}/", cible.trim_end_matches('/')))
        .stdin(Stdio::piped())
        .spawn();
    let ok = enfant.is_ok_and(|mut e| {
        let ecrit = e.stdin.take().is_some_and(|mut s| s.write_all((l.join("\n") + "\n").as_bytes()).is_ok());
        e.wait().is_ok_and(|s| s.success()) && ecrit
    });
    if !ok {
        journal::erreur("envoi_rate", &[("fichiers", l.len().into())]);
        return (0, "envoi raté, fichiers gardés ici");
    }
    (l.len(), "archive")
}

fn oublier() -> usize {
    let limite = jour_moins(GARDE_SANS_ARCHIVE);
    fichiers().into_iter().filter(|f| avant(f, &limite)).filter(|f| fs::remove_file(base().join(f)).is_ok()).count()
}

/// Relève les téléphones déjà reliés par adb ; n'en cherche aucun.
pub fn telephones(dire: bool) {
    let parler = |t: &str| {
        if dire {
            println!("{t}");
        }
    };
    if TcpStream::connect_timeout(&([127, 0, 0, 1], 5037).into(), Duration::from_millis(200)).is_err() {
        return parler("adb ne tourne pas : aucun téléphone relié");
    }
    let mut un = false;
    for l in adb(&["devices", "-l"]).unwrap_or_default().lines().filter(|l| l.contains(" device ")) {
        let modele = l.split_whitespace().find_map(|m| m.strip_prefix("model:"));
        let (Some(serie), Some(modele)) = (l.split_whitespace().next(), modele) else { continue };
        let nom = modele.to_lowercase().replace('_', "-");
        un = true;
        let (n, r) = relever(serie, &nom);
        parler(&format!("{nom} : {n} fichiers relevés sur {r}"));
        if n > 0 {
            journal::noter("releve_tel", &[("appareil", nom.into()), ("fichiers", n.into())]);
        }
    }
    if !un {
        parler("aucun téléphone relié");
    }
}

/// None si le téléphone n'a pas répondu en 20 s ou a refusé.
fn adb(args: &[&str]) -> Option<String> {
    let o = Command::new("timeout").arg("20").arg("adb").args(args).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn relever(serie: &str, nom: &str) -> (usize, usize) {
    let racine = base().join(format!("@{nom}"));
    let _ = fs::create_dir_all(&racine);
    let memo = racine.join(".vus");
    let mut vus: Map<String, Value> = fs::read_to_string(&memo).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let cherche = "for d in /storage/????-????/Android/data/* /storage/emulated/0/Android/data/*; do find $d/files/journaux -name '*.jsonl' -exec stat -c '%s %n' {} + ; done 2>/dev/null; true";
    let liste = adb(&["-s", serie, "shell", cherche]).unwrap_or_default();
    let (mut n, mut total) = (0, 0);
    for l in liste.lines() {
        let Some((taille, chemin)) = l.trim().split_once(' ') else { continue };
        total += 1;
        if vus.get(chemin).and_then(Value::as_str) == Some(taille) {
            continue;
        }
        let morceaux: Vec<&str> = chemin.rsplit('/').collect();
        let fait = if morceaux.len() > 2 && morceaux[2] == "journaux" && jour_de(morceaux[0]).is_some() {
            let d = racine.join(morceaux[1]);
            let _ = fs::create_dir_all(&d);
            // le même jour peut exister sur la carte SD et en mémoire
            let nom = if chemin.starts_with("/storage/emulated/") { morceaux[0].replace(".jsonl", ".interne.jsonl") } else { morceaux[0].to_string() };
            let (tmp, fin) = (d.join(".releve"), d.join(&nom));
            if adb(&["-s", serie, "pull", "-a", chemin, &tmp.to_string_lossy()]).is_none() {
                // liaison tombée : la suite attendrait 20 s par fichier, le prochain passage reprendra ici
                journal::alerte("releve_coupe", &[("appareil", nom.into()), ("fichiers", n.into())]);
                break;
            }
            let ok = fs::rename(&tmp, &fin).is_ok();
            if ok {
                let _ = fs::remove_file(d.join(format!("{nom}.zst")));
            }
            ok
        } else {
            false
        };
        if fait {
            vus.insert(chemin.into(), taille.into());
            n += 1;
        }
    }
    let _ = fs::write(memo, Value::Object(vus).to_string());
    (n, total)
}
