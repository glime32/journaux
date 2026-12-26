//! journaux : lire, comparer et ranger les journaux de toutes mes applis

#[path = "../modules/journal.rs"]
mod journal;
mod comparer;
mod frise;
mod lire;
mod ranger;

use lire::{periode, Ligne, Periode};
use std::io::IsTerminal;
use std::process::{exit, Command};

const AIDE: &str = "\
journaux                                        toutes les applis : lignes et erreurs du jour
journaux APPLI [QUAND] [-n 80] [-e EVENEMENT] [--erreurs] [--json]
journaux APPLI --hier --contre avant-hier       ce qui diffère entre deux périodes
journaux APPLI --bug \"hier 21:15\" --normal \"hier 20:50\" [--marge 3]   deux moments, pas à pas
journaux APPLI --suivre                         en direct
journaux frise [QUAND]                          toutes les applis sur une frise (« frise hier 21:15 ») : q sort, e erreur suivante
journaux ranger                                 reprise de journald, compression, envoi vers l'archive
journaux tel                                    relève les journaux des téléphones reliés par adb

QUAND : aujourd'hui, hier, avant-hier, 7j, AAAA-MM-JJ, « hier 21:15 » (à 3 min près), « hier 21:00-21:30 »
APPLI : musique, ou modele/musique pour celle d'un téléphone";

fn main() {
    let mut appli = None;
    let (mut quand, mut contre, mut evenement) = (None, None, None);
    let (mut n, mut marge) = (80usize, 3.0f64);
    let (mut erreurs, mut json, mut suivre, mut pas_a_pas) = (false, false, false, false);
    let tous: Vec<String> = std::env::args().skip(1).collect();
    if tous.first().is_some_and(|a| a == "frise") {
        return frise::frise(&tous[1..]);
    }
    let mut args = tous.into_iter().peekable();
    while let Some(a) = args.next() {
        let mut valeur = || args.next().unwrap_or_else(|| sortir(&format!("il manque une valeur après {a}")));
        match a.as_str() {
            "-h" | "--help" | "--aide" => return println!("{AIDE}"),
            "-n" => n = valeur().parse().unwrap_or(80),
            "-e" | "--evenement" => evenement = Some(valeur()),
            "--marge" => marge = valeur().parse().unwrap_or(3.0),
            "--le" => quand = Some(valeur()),
            "--contre" => contre = Some(valeur()),
            "--bug" => (quand, pas_a_pas) = (Some(valeur()), true),
            "--normal" => (contre, pas_a_pas) = (Some(valeur()), true),
            "--erreurs" => erreurs = true,
            "--json" => json = true,
            "--suivre" => suivre = true,
            _ if a.starts_with("--") => quand = Some(a[2..].to_string()),
            _ if appli.is_none() => appli = Some(a),
            _ => quand = Some(quand.map_or(a.clone(), |q: String| format!("{q} {a}"))),
        }
    }
    let Some(appli) = appli else { return lire::liste() };
    match appli.as_str() {
        "ranger" => return ranger::ranger(),
        "tel" => return ranger::telephones(true),
        _ => {}
    }
    if suivre {
        return en_direct(&appli);
    }
    let lues = |q: &str| -> (Periode, Vec<Ligne>) {
        let p = periode(q, marge).unwrap_or_else(|e| sortir(&e));
        let mut l = lire::charger(&appli, &p);
        l.retain(|x| (!erreurs || x.grave()) && evenement.as_ref().map_or(true, |e| x.nom().contains(e.as_str())));
        (p, l)
    };
    let (p, l) = lues(quand.as_deref().unwrap_or("aujourd'hui"));
    if let Some(c) = contre {
        let (pb, lb) = lues(&c);
        return comparer::comparer((&p, &l), (&pb, &lb), pas_a_pas);
    }
    if json {
        for x in &l {
            println!("{}", x.brut());
        }
        return;
    }
    if l.is_empty() {
        println!("{appli} : rien pour {}", p.nom);
        return lire::jours(&appli);
    }
    if l.len() > n {
        println!("… {} lignes avant (-n pour en voir plus)", l.len() - n);
    }
    let couleurs = std::io::stdout().is_terminal();
    for x in &l[l.len().saturating_sub(n)..] {
        println!("{}", x.montrer(couleurs));
    }
}

fn en_direct(appli: &str) {
    let f = lire::dossier(appli).join(format!("{}.jsonl", &journal::maintenant()[..10]));
    let mut c = if let Some(u) = lire::source_service(appli).filter(|_| !f.exists()) {
        let mut c = Command::new("journalctl");
        c.args(["--user", "-f", "-n", "20", "-o", "short-precise", "-u", u.as_str()]);
        c
    } else {
        let mut c = Command::new("tail");
        c.args(["-n", "20", "-F"]).arg(f);
        c
    };
    use std::os::unix::process::CommandExt;
    sortir(&format!("{}", c.exec()));
}

pub fn sortir(texte: &str) -> ! {
    eprintln!("journaux : {texte}");
    exit(2)
}
