use crate::journal;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Ligne {
    pub quand: f64,
    pub appli: String,
    pub version: String,
    pub session: String,
    pub niveau: String,
    pub evenement: String,
    pub details: Map<String, Value>,
    pub heure: String,
}

impl Ligne {
    pub fn de(texte: &str) -> Option<Ligne> {
        let v: Value = serde_json::from_str(texte).ok()?;
        let c = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let heure = c("t");
        Some(Ligne {
            quand: secondes(&heure)?,
            appli: c("a"),
            version: c("v"),
            session: c("s"),
            niveau: c("n"),
            evenement: c("e"),
            details: v["d"].as_object().cloned().unwrap_or_default(),
            heure,
        })
    }

    pub fn grave(&self) -> bool {
        !self.niveau.is_empty()
    }

    /// Une ligne reprise d'un vieux journal n'a pas d'événement : son texte sans les nombres en tient lieu.
    pub fn nom(&self) -> String {
        match self.details.get("texte").and_then(Value::as_str) {
            Some(t) if self.evenement == "texte" => modele(t),
            _ => self.evenement.clone(),
        }
    }

    pub fn resume(&self, max: usize) -> String {
        let mut o = String::new();
        for (k, v) in &self.details {
            if !o.is_empty() {
                o.push(' ');
            }
            let v = v.as_str().map_or_else(|| v.to_string(), String::from);
            o += &if k == "texte" { v } else { format!("{k}={v}") };
        }
        couper(&o, max)
    }

    pub fn montrer(&self, couleurs: bool) -> String {
        let (d, f) = match self.niveau.as_str() {
            "erreur" if couleurs => ("\x1b[31m", "\x1b[0m"),
            "alerte" if couleurs => ("\x1b[33m", "\x1b[0m"),
            _ => ("", ""),
        };
        let m = match self.niveau.as_str() {
            "erreur" => "E",
            "alerte" => "!",
            _ => " ",
        };
        let e: &str = if self.evenement == "texte" { "" } else { &self.evenement };
        format!("{d}{} {m} {e}{}{}{f}", self.heure.get(5..23).unwrap_or(&self.heure).replace('T', " "), if e.is_empty() { "" } else { "  " }, self.resume(400))
    }

    pub fn brut(&self) -> String {
        let mut r = Map::new();
        for (k, v) in [("t", &self.heure), ("a", &self.appli), ("v", &self.version), ("s", &self.session), ("n", &self.niveau), ("e", &self.evenement)] {
            if !v.is_empty() {
                r.insert(k.into(), v.as_str().into());
            }
        }
        r.insert("d".into(), Value::Object(self.details.clone()));
        Value::Object(r).to_string()
    }
}

pub fn couper(t: &str, max: usize) -> String {
    if t.chars().count() <= max {
        return t.to_string();
    }
    t.chars().take(max).collect::<String>() + "…"
}

fn modele(t: &str) -> String {
    let mut o = String::new();
    let (mut cite, mut nombre) = (false, false);
    for c in t.chars() {
        match c {
            '«' => {
                cite = true;
                o.push_str("«…");
            }
            '»' => {
                cite = false;
                o.push('»');
            }
            _ if cite => {}
            '0'..='9' => {
                if !nombre {
                    o.push('#');
                }
                nombre = true;
                continue;
            }
            '.' | ',' | ':' if nombre => continue,
            _ => o.push(c),
        }
        nombre = false;
    }
    couper(o.trim(), 90)
}

/// « 2026-12-23T21:15:04.120+01:00 » en secondes depuis 1970
fn secondes(t: &str) -> Option<f64> {
    let n = |d: usize, f: usize| t.get(d..f)?.parse::<i64>().ok();
    let (a, m, j) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let a2 = if m <= 2 { a - 1 } else { a };
    let ere = a2.div_euclid(400);
    let ja = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + j - 1;
    let ae = a2 - ere * 400;
    let jours = ere * 146_097 + ae * 365 + ae / 4 - ae / 100 + ja - 719_468;
    let ms = t.get(20..23).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
    let zone = match t.get(23..29) {
        Some(z) => (z[1..3].parse::<i64>().ok()? * 60 + z[4..6].parse::<i64>().ok()?) * if z.starts_with('-') { -60 } else { 60 },
        None => 0,
    };
    Some((jours * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)? - zone) as f64 + ms / 1000.0)
}

pub struct Periode {
    pub nom: String,
    pub debut: i64,
    pub fin: i64,
}

fn aujourdhui() -> (i32, i32, i32) {
    let t = journal::maintenant();
    (t[..4].parse().unwrap(), t[5..7].parse().unwrap(), t[8..10].parse().unwrap())
}

pub fn jour_moins(n: i32) -> String {
    let (a, m, j) = aujourdhui();
    journal::heure(journal::epoque(a, m, j - n, 12, 0, 0), 0)[..10].to_string()
}

pub fn periode(texte: &str, marge: f64) -> Result<Periode, String> {
    let (a, m, j) = aujourdhui();
    let (mut date, mut jours, mut heures) = ((a, m, j), 1, None);
    for mot in texte.split([' ', 'T']).filter(|m| !m.is_empty() && *m != "à") {
        match mot {
            "auj" | "aujourdhui" | "aujourd'hui" => {}
            "hier" => date = (a, m, j - 1),
            "avant-hier" => date = (a, m, j - 2),
            _ if mot.contains([':', 'h']) => heures = Some(mot.replace('h', ":")),
            _ if mot.ends_with('j') => {
                jours = mot[..mot.len() - 1].parse().map_err(|_| format!("période inconnue : {mot}"))?;
                date = (a, m, j - jours + 1);
            }
            _ => {
                let p: Vec<i32> = mot.split('-').filter_map(|x| x.parse().ok()).collect();
                let [pa, pm, pj] = p[..] else { return Err(format!("période inconnue : {mot} (journaux --aide)")) };
                date = (pa, pm, pj);
            }
        }
    }
    let (a, m, j) = date;
    let (debut, fin) = match heures {
        None => (journal::epoque(a, m, j, 0, 0, 0), journal::epoque(a, m, j + jours, 0, 0, 0)),
        Some(h) => {
            let point = |t: &str| -> Result<i64, String> {
                let p: Vec<i32> = t.split(':').filter(|x| !x.is_empty()).map(|x| x.parse().map_err(|_| format!("heure inconnue : {t}"))).collect::<Result<_, _>>()?;
                Ok(journal::epoque(a, m, j, *p.first().unwrap_or(&0), *p.get(1).unwrap_or(&0), *p.get(2).unwrap_or(&0)))
            };
            match h.split_once('-') {
                Some((d, f)) => {
                    let (d, f) = (point(d)?, point(f)?);
                    (d, if f < d { f + 86_400 } else { f })
                }
                None => {
                    let c = point(&h)?;
                    (c - (marge * 60.0) as i64, c + (marge * 60.0) as i64)
                }
            }
        }
    };
    Ok(Periode { nom: texte.to_string(), debut, fin })
}

pub fn base() -> PathBuf {
    let mut b = journal::dossier("x");
    b.pop();
    b
}

/// « musique » : d'abord ce PC, puis les téléphones (@modele) ; « modele/musique » : celui-là
pub fn dossier(appli: &str) -> PathBuf {
    if let Some((machine, nom)) = appli.split_once('/') {
        return base().join(format!("@{machine}")).join(nom);
    }
    let ici = base().join(appli);
    if ici.exists() || source_service(appli).is_some() {
        return ici;
    }
    machines().into_iter().map(|m| m.join(appli)).find(|d| d.exists()).unwrap_or(ici)
}

fn machines() -> Vec<PathBuf> {
    noms(&base()).into_iter().filter(|n| n.starts_with('@')).map(|n| base().join(n)).collect()
}

pub fn noms(d: &Path) -> Vec<String> {
    let mut l: Vec<String> = fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    l.sort();
    l
}

/// Lignes « service NOM UNITE » de sources.conf
pub fn services() -> Vec<(String, String)> {
    let perso = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/journaux/sources.conf");
    let texte = fs::read_to_string(perso).unwrap_or_else(|_| include_str!("../sources.conf").to_string());
    let deux = |l: &str| l.strip_prefix("service ")?.trim().split_once(' ').map(|(n, u)| (n.to_string(), u.trim().to_string()));
    texte.lines().filter_map(deux).collect()
}

pub fn source_service(appli: &str) -> Option<String> {
    services().into_iter().find(|s| s.0 == appli).map(|s| s.1)
}

fn contenu(f: &Path) -> String {
    if f.extension().is_some_and(|e| e == "zst") {
        let o = Command::new("zstd").args(["-dcq"]).arg(f).output();
        return o.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    }
    String::from_utf8_lossy(&fs::read(f).unwrap_or_default()).into_owned()
}

fn des_fichiers(d: &Path, p: &Periode) -> Vec<Ligne> {
    // une ligne d'extension peut arriver un peu après minuit, dans le fichier du lendemain
    let (premier, dernier) = (journal::heure(p.debut, 0), journal::heure(p.fin + 86_400, 0));
    noms(d)
        .into_iter()
        .filter(|n| n.len() > 10 && n.contains(".jsonl") && n.is_char_boundary(10) && n[..10] >= premier[..10] && n[..10] <= dernier[..10])
        .flat_map(|n| contenu(&d.join(n)).lines().filter_map(Ligne::de).collect::<Vec<_>>())
        .collect()
}

/// Les jours déjà repris de journald sont dans les fichiers : journald ne sert qu'après
fn debut_journald(p: &Periode) -> i64 {
    let importe = fs::read_to_string(base().join(".importe")).unwrap_or_default();
    match importe.trim().get(..10) {
        Some(j) if j >= &journal::heure(p.debut, 0)[..10] => {
            let n = |a: usize, b: usize| j[a..b].parse().unwrap_or(1);
            journal::epoque(n(0, 4), n(5, 7), n(8, 10) + 1, 0, 0, 0).max(p.debut)
        }
        _ => p.debut,
    }
}

/// Toutes les applis mêlées, dans l'ordre du temps ; celles des téléphones s'appellent modele/appli
pub fn tout(p: &Periode) -> Vec<Ligne> {
    let mut l = Vec::new();
    for a in noms(&base()).into_iter().filter(|a| !a.starts_with(['.', '@'])) {
        l.extend(des_fichiers(&base().join(a), p));
    }
    for m in machines() {
        let tel = m.file_name().unwrap().to_string_lossy().trim_start_matches('@').to_string();
        for a in noms(&m).into_iter().filter(|a| !a.starts_with('.')) {
            l.extend(des_fichiers(&m.join(a), p).into_iter().map(|mut x| {
                x.appli = format!("{tel}/{}", x.appli);
                x
            }));
        }
    }
    let debut = debut_journald(p);
    if debut < p.fin {
        l.extend(journald(&services(), debut, p.fin));
        l.extend(journald_bureau(debut, p.fin));
    }
    l.retain(|x| x.quand >= p.debut as f64 && x.quand < p.fin as f64);
    l.sort_by(|a, b| a.quand.total_cmp(&b.quand));
    l
}

pub fn charger(appli: &str, p: &Periode) -> Vec<Ligne> {
    let mut l = des_fichiers(&dossier(appli), p);
    if !appli.contains('/') {
        let debut = debut_journald(p);
        if debut < p.fin {
            let service = source_service(appli);
            let directes = match service {
                Some(u) => journald(&[(appli.to_string(), u)], debut, p.fin),
                None if l.is_empty() => journald_bureau(debut, p.fin),
                None => Vec::new(),
            };
            l.extend(directes.into_iter().filter(|x| x.appli == appli));
        }
    }
    l.retain(|x| x.quand >= p.debut as f64 && x.quand < p.fin as f64);
    l.sort_by(|a, b| a.quand.total_cmp(&b.quand));
    l
}

pub fn journald(services: &[(String, String)], debut: i64, fin: i64) -> Vec<Ligne> {
    let mut c = Command::new("journalctl");
    c.args(["--user", "-q", "-o", "json", "--output-fields=MESSAGE,PRIORITY,SYSLOG_IDENTIFIER,_SYSTEMD_USER_UNIT,USER_UNIT,_PID"]);
    c.args([format!("--since=@{debut}"), format!("--until=@{fin}")]);
    let par_unite: BTreeMap<&str, &str> = services.iter().map(|(a, u)| (u.as_str(), a.as_str())).collect();
    for u in par_unite.keys() {
        c.args(["-u", *u]);
    }
    lancer(c).lines().filter_map(|t| de_journald(t, &par_unite)).collect()
}

/// Qui peut écrire des lignes « JOURNAL {…} » dans journald : widgets, scripts KWin, Helium maison (systemd-cat -t)
const ETIQUETTES: [&str; 3] = ["plasmashell", "kwin_wayland", "helium-maison"];

pub fn journald_bureau(debut: i64, fin: i64) -> Vec<Ligne> {
    let mut c = Command::new("journalctl");
    c.args(["--user", "-q", "-o", "json", "--grep=JOURNAL [{]", "--output-fields=MESSAGE,PRIORITY"]);
    for e in ETIQUETTES {
        c.args(["-t", e]);
    }
    c.args([format!("--since=@{debut}"), format!("--until=@{fin}")]);
    lancer(c).lines().filter_map(|t| de_journald(t, &BTreeMap::new())).collect()
}

fn lancer(mut c: Command) -> String {
    let o = c.stderr(Stdio::null()).output();
    o.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// Ces lignes passent par le journal système, où d'autres scripts ont écrit des titres de pages. Un nombre passe toujours ;
/// un texte seulement sous un de ces noms, court et sans majuscule. Le reste est jeté.
const TEXTES: [&str; 10] = ["cause", "avant", "apres", "mode", "etat", "genre", "orientation", "source", "choix", "quoi"];

fn connus(d: &Value) -> Value {
    let garde = |(k, v): (&String, &Value)| {
        let cle = k.len() <= 30 && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') && !journal::interdite(k);
        let valeur = match v {
            Value::Number(_) | Value::Bool(_) => true,
            Value::String(t) => TEXTES.contains(&k.as_str()) && t.chars().count() <= 40 && !t.chars().any(char::is_uppercase) && !t.contains("://"),
            _ => false,
        };
        (cle && valeur).then(|| (k.clone(), v.clone()))
    };
    Value::Object(d.as_object().into_iter().flatten().filter_map(garde).collect())
}

fn de_journald(texte: &str, unites: &BTreeMap<&str, &str>) -> Option<Ligne> {
    let v: Value = serde_json::from_str(texte).ok()?;
    let us: i64 = v["__REALTIME_TIMESTAMP"].as_str()?.parse().ok()?;
    let heure = journal::heure(us / 1_000_000, (us / 1000 % 1000) as u32);
    let message = match &v["MESSAGE"] {
        Value::String(t) => t.clone(),
        Value::Array(o) => String::from_utf8_lossy(&o.iter().filter_map(|x| x.as_u64().map(|n| n as u8)).collect::<Vec<_>>()).into_owned(),
        _ => return None,
    };
    let c = |k: &str| v[k].as_str().unwrap_or("");
    let appli = unites.get(c("_SYSTEMD_USER_UNIT")).or_else(|| unites.get(c("USER_UNIT"))).copied();
    if let Some(j) = message.find("JOURNAL {").and_then(|p| serde_json::from_str::<Value>(&message[p + 8..]).ok()) {
        let mot = |v: &Value| v.as_str().filter(|t| !t.is_empty() && t.len() <= 40 && t.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_.".contains(&b))).map(String::from);
        let r = json!({
            "t": heure, "a": mot(&j["a"]).or(appli.map(String::from))?, "v": mot(&j["v"]), "s": mot(&j["s"]),
            "n": mot(&j["n"]).filter(|n| n == "alerte" || n == "erreur"), "e": mot(&j["e"])?, "d": connus(&j["d"]),
        });
        return Ligne::de(&r.to_string());
    }
    let systemd = c("SYSLOG_IDENTIFIER") == "systemd";
    // un minuteur qui se passe bien écrit trois lignes à chaque tour
    let banale = ["Starting ", "Finished ", "Stopping "].iter().any(|m| message.starts_with(m)) || message.contains(": Consumed ") || message.contains(": Deactivated successfully");
    if c("SYSLOG_IDENTIFIER") == "sudo" || message.trim().is_empty() || systemd && banale {
        return None;
    }
    let niveau = match c("PRIORITY").parse::<u8>().unwrap_or(6) {
        0..=3 => "erreur",
        4 => "alerte",
        _ => niveau_du_texte(&message),
    };
    let mut details = Map::new();
    details.insert("texte".into(), masquer(&journal::nettoyer(message.trim())).into());
    Some(Ligne {
        quand: us as f64 / 1e6,
        appli: appli?.to_string(),
        version: String::new(),
        session: if systemd { String::new() } else { c("_PID").to_string() },
        niveau: niveau.into(),
        evenement: "texte".into(),
        details,
        heure,
    })
}

/// Les vieux textes citent entre « » des noms de Wi-Fi, de titres ou de fenêtres : un numéro dit si c'est le même, pas ce que c'est.
pub fn masquer(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    let mut reste = t;
    while let Some(d) = reste.find('«') {
        let suite = &reste[d + '«'.len_utf8()..];
        let Some(f) = suite.find('»') else { break };
        let n = suite[..f].trim().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        o += &format!("{}«{}»", &reste[..d], &journal::base36(n)[..4]);
        reste = &suite[f + '»'.len_utf8()..];
    }
    o + reste
}

pub fn liste() {
    let p = periode("aujourd'hui", 0.0).unwrap();
    let services = services();
    let mut compte: BTreeMap<String, (usize, usize, String)> = BTreeMap::new();
    fn ajoute(c: &mut (usize, usize, String), l: &Ligne) {
        c.0 += 1;
        c.1 += (l.niveau == "erreur") as usize;
        if l.heure > c.2 {
            c.2 = l.heure.clone();
        }
    }
    for l in journald(&services, p.debut, p.fin).iter().chain(&journald_bureau(p.debut, p.fin)) {
        ajoute(compte.entry(l.appli.clone()).or_default(), l);
    }
    let jour = jour_moins(0);
    let mut dossiers = vec![(String::new(), base())];
    dossiers.extend(machines().into_iter().map(|m| (format!("{}/", m.file_name().unwrap().to_string_lossy().trim_start_matches('@')), m)));
    let mut taille = 0;
    for (prefixe, d) in &dossiers {
        for a in noms(d).into_iter().filter(|a| !a.starts_with(['.', '@'])) {
            let c = compte.entry(format!("{prefixe}{a}")).or_default();
            for f in noms(&d.join(&a)) {
                let f = d.join(&a).join(f);
                taille += f.metadata().map_or(0, |m| m.len());
                if f.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&jour)) {
                    contenu(&f).lines().filter_map(Ligne::de).for_each(|l| ajoute(c, &l));
                }
            }
        }
    }
    println!("{:<26}{:>8}{:>9}  dernière ligne", "aujourd'hui", "lignes", "erreurs");
    for (a, (n, e, h)) in &compte {
        println!("{a:<26}{n:>8}{:>9}  {}", if *e > 0 { e.to_string() } else { "-".into() }, h.get(11..19).unwrap_or("-"));
    }
    println!("{} applis, {:.1} Mo gardés ici ({})", compte.len(), taille as f64 / 1e6, base().display());
}

pub fn jours(appli: &str) {
    let mut l: Vec<String> = noms(&dossier(appli)).into_iter().filter_map(|n| n.get(..10).map(String::from)).collect();
    l.dedup();
    if l.is_empty() {
        println!("aucun jour gardé ici");
    } else {
        println!("jours gardés ici : {}", l.join(", "));
    }
}

pub fn niveau_du_texte(t: &str) -> &'static str {
    let t = t.to_lowercase();
    let dit = |mots: &[&str]| mots.iter().any(|m| t.contains(m));
    if dit(&["0 erreur", "aucune erreur", "sans erreur"]) {
        ""
    } else if dit(&["erreur", "error", "panicked", "failed", "exception"]) {
        "erreur"
    } else if dit(&["raté", "échec", "impossible", "refusé", "no route to host", "timed out"]) {
        "alerte"
    } else {
        ""
    }
}
