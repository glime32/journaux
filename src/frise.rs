//! journaux frise : tous les journaux sur une seule ligne du temps, lus avec lnav

use crate::lire::{self, Ligne};
use crate::sortir;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Une couleur par appli (style « couleurs ») : ni violet, ni le rouge et le jaune des erreurs
const PAR_APPLI: [&str; 8] = ["#7fb4ca", "#82be8c", "#e39a6f", "#6fc3b2", "#a9c46c", "#d98fa0", "#8fa9d9", "#c9b48a"];

fn maison() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// « sobre », ou « couleurs » si c'est écrit dans ~/.config/journaux/frise
fn style() -> String {
    let s = std::env::var("JOURNAUX_FRISE").ok().or_else(|| fs::read_to_string(maison().join(".config/journaux/frise")).ok()).unwrap_or_default();
    if s.trim() == "couleurs" { "couleurs" } else { "sobre" }.into()
}

/// Les mots d'heure seuls : où se placer. Une plage « 21:00-21:30 » reste dans la période.
fn decouper(mots: &[String]) -> (String, Option<String>) {
    let (mut periode, mut heure) = (Vec::new(), None);
    for m in mots.iter().flat_map(|m| m.split_whitespace()) {
        if m.starts_with(|c: char| c.is_ascii_digit()) && m.contains([':', 'h']) && !m.contains('-') {
            heure = Some(m.replace('h', ":"));
        } else if m != "à" {
            periode.push(m);
        }
    }
    if periode.is_empty() {
        periode.push("aujourd'hui");
    }
    (periode.join(" "), heure)
}

pub fn frise(mots: &[String]) {
    let style = style();
    let (quand, heure) = decouper(mots);
    let p = lire::periode(&quand, 3.0).unwrap_or_else(|e| sortir(&e));
    let fin_voulue = heure.map(|h| {
        let h = if h.ends_with(':') { h + "00" } else { h };
        let d = lire::periode(&format!("{quand} {h}"), 3.0).unwrap_or_else(|e| sortir(&e));
        crate::journal::heure(d.fin, 0)[..19].to_string()
    });
    let mut lignes = lire::tout(&p);
    if lignes.is_empty() {
        return println!("rien pour {}", p.nom);
    }
    // la dernière ligne montrée dit comment voir la suite
    if let Some(f) = &fin_voulue {
        let avant = lignes.partition_point(|l| l.heure.get(..19).is_some_and(|h| h < f.as_str()));
        if avant > 0 && avant < lignes.len() {
            let repere = json!({"t": lignes[avant - 1].heure, "a": "frise", "d": {"texte": "la suite est cachée : taper :show-lines-before-and-after puis Entrée"}, "e": "texte"});
            if let Some(l) = Ligne::de(&repere.to_string()) {
                lignes.insert(avant, l);
            }
        }
    }
    let dossier = preparer(&lignes, &style).unwrap_or_else(|e| sortir(&format!("préparation : {e}")));
    let mut c = Command::new("lnav");
    c.env("XDG_CONFIG_HOME", &dossier).arg("-q");
    // lnav part toujours du bas et ignore un :goto au démarrage : on coupe après l'heure voulue
    if let Some(f) = fin_voulue {
        c.args(["-c", &format!(":hide-lines-after {f}")]);
    }
    let fin = c.arg(dossier.join("frise.jsonl")).status();
    let _ = fs::remove_dir_all(&dossier);
    match fin {
        Err(e) => sortir(&format!("lnav ne part pas ({e}) : il faut l'installer, https://lnav.org")),
        Ok(s) => std::process::exit(s.code().unwrap_or(1)),
    }
}

/// Dossier en mémoire, lisible par lui seul, effacé à la fermeture : lignes, format, thème, et rien d'ancien de lnav
fn preparer(lignes: &[Ligne], style: &str) -> std::io::Result<PathBuf> {
    let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or_else(|| std::io::Error::other("XDG_RUNTIME_DIR absent"))?;
    effacer_restes(&base);
    let d = base.join(format!("journaux-frise-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&d)?;
    let formats = d.join("lnav/formats/installed");
    let configs = d.join("lnav/configs/installed");
    fs::create_dir_all(&formats)?;
    fs::create_dir_all(&configs)?;
    let mut f = std::io::BufWriter::new(fs::File::create(d.join("frise.jsonl"))?);
    for l in lignes {
        let e = if l.evenement == "texte" { "" } else { &l.evenement };
        let n = match l.niveau.as_str() {
            "" => "info",
            n => n,
        };
        let texte = l.resume(1000).replace(['\n', '\r'], " ");
        writeln!(f, "{}", json!({"t": l.heure, "n": n, "a": l.appli, "e": e, "texte": texte}))?;
    }
    f.flush()?;
    let applis: BTreeSet<&str> = lignes.iter().map(|l| l.appli.as_str()).collect();
    fs::write(formats.join("glime.json"), format_lnav(&applis, style).to_string())?;
    let couleurs = fs::read_to_string(maison().join(".config/couleurs-glime.json")).unwrap_or_default();
    fs::write(configs.join("theme.json"), theme(&serde_json::from_str(&couleurs).unwrap_or_default()).to_string())?;
    Ok(d)
}

fn effacer_restes(base: &Path) {
    for n in lire::noms(base) {
        if let Some(pid) = n.strip_prefix("journaux-frise-") {
            if !Path::new("/proc").join(pid).exists() {
                let _ = fs::remove_dir_all(base.join(&n));
            }
        }
    }
}

fn format_lnav(applis: &BTreeSet<&str>, style: &str) -> Value {
    let mut marques = Map::new();
    if style == "couleurs" {
        for (i, a) in applis.iter().enumerate() {
            let motif = format!(" {} ", a.replace('.', "\\."));
            marques.insert(format!("appli{i}"), json!({"pattern": motif, "color": PAR_APPLI[i % PAR_APPLI.len()]}));
        }
    }
    json!({
        "$schema": "https://lnav.org/schemas/format-v1.schema.json",
        "glime_journaux": {
            "title": "Journaux communs",
            "json": true,
            "hide-extra": true,
            "timestamp-field": "t",
            "level-field": "n",
            "level": {"error": "erreur", "warning": "alerte", "info": "info"},
            "highlights": marques,
            "value": {
                "n": {"kind": "string", "hidden": true},
                "a": {"kind": "string"},
                "e": {"kind": "string"},
                "texte": {"kind": "string"}
            },
            "line-format": [
                {"field": "__timestamp__", "timestamp-format": "%H:%M:%S.%L"},
                "  ",
                {"field": "a", "min-width": 18, "max-width": 18, "overflow": "truncate"},
                " ",
                {"field": "e", "default-value": ""},
                "  ",
                {"field": "texte", "default-value": ""}
            ]
        }
    })
}

fn theme(c: &Value) -> Value {
    let v = |cle: &str, sinon: &str| c[cle].as_str().unwrap_or(sinon).to_string();
    let (fond, haut, haut2, trait_) = (v("fond", "#0b0b0c"), v("haut", "#151517"), v("haut2", "#1b1b1e"), v("trait", "#2e2e33"));
    let (texte, gris, accent) = (v("texte", "#ededed"), v("texte2", "#8c8c91"), v("accent", "#ededed"));
    let (rouge, jaune, vert, sur) = (v("alerte", "#e2574c"), v("attention", "#d6b464"), v("succes", "#82be8c"), v("surAccent", "#0b0b0c"));
    let s = |f: &str, b: &str, gras: bool| json!({"color": f, "background-color": b, "bold": gras});
    json!({
        "$schema": "https://lnav.org/schemas/config-v1.schema.json",
        "ui": {
            "theme": "glime",
            "theme-defs": {"glime": {
                "styles": {
                    "text": s(&texte, &fond, false),
                    "identifier": s(&texte, "", false),
                    "alt-text": s(&texte, "", false),
                    "selected-text": s(&sur, &accent, false),
                    "cursor-line": s("", &haut2, true),
                    "disabled-cursor-line": s("", &haut, false),
                    "error": s(&rouge, "", true),
                    "warning": s(&jaune, "", true),
                    "ok": s(&vert, "", false),
                    "info": s(&texte, "", false),
                    "hidden": s(&gris, "", false),
                    "time-column": s(&gris, "", false),
                    "offset-time": s(&gris, "", false),
                    "adjusted-time": s(&gris, "", false),
                    "file-offset": s(&gris, "", false),
                    "popup": s(&texte, &haut, false),
                    "popup-border": s(&trait_, &haut, false),
                    "focused": s(&sur, &accent, false),
                    "scrollbar": s(&gris, &haut, false),
                    "breadcrumb": s(&texte, &haut, false),
                    "table-border": s(&trait_, "", false),
                    "h1": s(&accent, "", true),
                    "h2": s(&accent, "", true)
                },
                "status-styles": {
                    "text": s(&texte, &haut, false),
                    "title": s(&sur, &accent, true),
                    "disabled-title": s(&gris, &haut2, false),
                    "subtitle": s(&texte, &haut2, false),
                    "hotkey": s(&accent, &haut, true),
                    "title-hotkey": s(&sur, &accent, true),
                    "warn": s(&jaune, &haut, false),
                    "alert": s(&rouge, &haut, true),
                    "alert-title": s(&sur, &rouge, true),
                    "active": s(&vert, &haut, false),
                    "inactive": s(&gris, &haut, false),
                    "inactive-warn": s(&jaune, &haut, false),
                    "inactive-alert": s(&rouge, &haut, false),
                    "info": s(&texte, &haut, false),
                    "suggestion": s(&gris, &haut, false)
                },
                "log-level-styles": {
                    "warning": s(&jaune, "", false),
                    "error": s(&rouge, "", false),
                    "info": s(&texte, "", false)
                },
                "syntax-styles": {
                    "number": s(&texte, "", false),
                    "string": s(&texte, "", false),
                    "keyword": s(&texte, "", false),
                    "symbol": s(&texte, "", false),
                    "variable": s(&texte, "", false),
                    "object-key": s(&gris, "", false),
                    "separators-references-accessors": s(&gris, "", false),
                    "file": s(&texte, "", false)
                }
            }}
        }
    })
}
