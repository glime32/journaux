//! journal APPLI EVENEMENT [clé=valeur…]   une ligne dans le journal commun, pour les scripts
//!   -n alerte|erreur   niveau        -v 1.2   version        -s ID   session
//! Appelé par Helium (hôte natif com.glime.journaux) : reçoit les lignes des extensions.
#[path = "../../modules/journal.rs"]
mod journal;

use journal::V;
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::process::exit;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a.starts_with("chrome-extension://")) {
        return recevoir();
    }
    let (mut niveau, mut version, mut session) = (String::new(), std::env::var("JOURNAL_VERSION").unwrap_or_default(), std::env::var("JOURNAL_SESSION").unwrap_or_default());
    let mut reste = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-n" => niveau = it.next().unwrap_or_default(),
            "-v" => version = it.next().unwrap_or_default(),
            "-s" => session = it.next().unwrap_or_default(),
            _ => reste.push(a),
        }
    }
    if reste.len() < 2 || !nom_ok(&reste[0]) {
        eprintln!("usage : journal APPLI EVENEMENT [clé=valeur…] [-n alerte|erreur] [-v VERSION] [-s SESSION]");
        exit(2);
    }
    if session.is_empty() {
        session = journal::base36(std::os::unix::process::parent_id() as u64);
    }
    let details: Vec<(&str, V)> = reste[2..]
        .iter()
        .map(|p| {
            let (c, v) = p.split_once('=').unwrap_or(("texte", p));
            let v = match (v.parse::<f64>(), v) {
                (Ok(n), _) if n.is_finite() => V::N(n),
                (_, "true" | "oui") => V::B(true),
                (_, "false" | "non") => V::B(false),
                _ => V::T(v.to_string()),
            };
            (c, v)
        })
        .collect();
    journal::ajouter(&reste[0], &journal::ligne(&reste[0], &version, &session, &niveau, &reste[1], &details));
}

fn nom_ok(n: &str) -> bool {
    !n.is_empty() && n.len() <= 40 && n.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Message : {"a":"mon-extension","v":"2.2.0","lignes":[{"t":"…","e":"saut","n":"","s":"…","d":{…}}]}
fn recevoir() {
    let (mut entree, mut sortie) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut n = [0u8; 4];
    while entree.read_exact(&mut n).is_ok() {
        let taille = u32::from_ne_bytes(n) as usize;
        if taille > 8_000_000 {
            return;
        }
        let mut tampon = vec![0; taille];
        if entree.read_exact(&mut tampon).is_err() {
            return;
        }
        let ecrites = serde_json::from_slice::<Value>(&tampon).ok().map_or(0, |m| ranger(&m));
        let r = json!({ "ok": ecrites > 0, "n": ecrites }).to_string();
        let _ = sortie.write_all(&(r.len() as u32).to_ne_bytes());
        let _ = sortie.write_all(r.as_bytes());
        let _ = sortie.flush();
    }
}

fn ranger(m: &Value) -> usize {
    let appli = m["a"].as_str().unwrap_or("");
    let Some(lignes) = m["lignes"].as_array().filter(|_| nom_ok(appli)) else { return 0 };
    let mut o = String::new();
    for l in lignes {
        let mut r = Map::new();
        r.insert("t".into(), l["t"].as_str().map_or_else(journal::maintenant, String::from).into());
        r.insert("a".into(), appli.into());
        r.insert("v".into(), m["v"].clone());
        for c in ["s", "n"] {
            if let Some(v) = l[c].as_str().filter(|v| !v.is_empty()) {
                r.insert(c.into(), v.into());
            }
        }
        r.insert("e".into(), l["e"].as_str().unwrap_or("?").into());
        r.insert("d".into(), if l["d"].is_object() { propre("", &l["d"]) } else { json!({}) });
        o.push_str(&Value::Object(r).to_string());
        o.push('\n');
    }
    journal::ajouter(appli, &o);
    lignes.len()
}

fn propre(cle: &str, v: &Value) -> Value {
    match v {
        _ if journal::interdite(cle) => "(caché)".into(),
        Value::String(t) => journal::nettoyer(t).into(),
        Value::Array(l) => l.iter().map(|x| propre("", x)).collect::<Vec<_>>().into(),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), propre(k, x))).collect()),
        _ => v.clone(),
    }
}
