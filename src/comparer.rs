use crate::lire::{couper, Ligne, Periode};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Cote<'a> = (&'a Periode, &'a Vec<Ligne>);

pub fn comparer(a: Cote, b: Cote, pas_a_pas: bool) {
    println!("A = {} : {}", a.0.nom, en_tete(a.1));
    println!("B = {} : {}", b.0.nom, en_tete(b.1));
    if a.1.is_empty() || b.1.is_empty() {
        println!("\nRien à comparer : un des deux côtés est vide.");
        return;
    }
    let (va, vb) = (versions(a.1), versions(b.1));
    if va != vb {
        println!("\nVERSION différente : A {va}, B {vb}");
    }
    let mut trouve = evenements(a, b);
    trouve |= nombres(a.1, b.1);
    trouve |= valeurs(a.1, b.1);
    if pas_a_pas {
        trouve |= suite(a.1, b.1);
    }
    if !trouve {
        println!("\nAucune différence nette : mêmes événements, mêmes durées, mêmes valeurs.");
    }
}

fn en_tete(l: &[Ligne]) -> String {
    let lancements: BTreeSet<&str> = l.iter().map(|x| x.session.as_str()).filter(|s| !s.is_empty()).collect();
    let e = l.iter().filter(|x| x.niveau == "erreur").count();
    format!("{} lignes, {} lancements, {e} erreurs", l.len(), lancements.len())
}

fn versions(l: &[Ligne]) -> String {
    let v: BTreeSet<&str> = l.iter().map(|x| x.version.as_str()).filter(|v| !v.is_empty()).collect();
    if v.is_empty() { "?".into() } else { v.into_iter().collect::<Vec<_>>().join(", ") }
}

fn par_nom(l: &[Ligne]) -> BTreeMap<String, Vec<&Ligne>> {
    let mut m: BTreeMap<String, Vec<&Ligne>> = BTreeMap::new();
    for x in l {
        m.entry(x.nom()).or_default().push(x);
    }
    m
}

fn evenements(a: Cote, b: Cote) -> bool {
    let (ma, mb) = (par_nom(a.1), par_nom(b.1));
    let duree = |p: &Periode| (p.fin.min(maintenant()) - p.debut).max(1) as f64;
    let echelle = duree(a.0) / duree(b.0);
    let seulement = |titre: &str, x: &BTreeMap<String, Vec<&Ligne>>, y: &BTreeMap<String, Vec<&Ligne>>| {
        let mut l: Vec<_> = x.iter().filter(|(n, _)| !y.contains_key(*n)).collect();
        l.sort_by_key(|(_, v)| (!v.iter().any(|z| z.grave()), std::cmp::Reverse(v.len())));
        if !l.is_empty() {
            println!("\n{titre}");
        }
        for (n, v) in l.iter().take(25) {
            let z = v.iter().find(|z| z.grave()).unwrap_or(&v[0]);
            println!("  {} {n}  ×{}  ({} : {})", marque(z), v.len(), z.heure.get(11..19).unwrap_or(""), z.resume(160));
        }
        if l.len() > 25 {
            println!("  … et {} autres", l.len() - 25);
        }
        !l.is_empty()
    };
    let mut trouve = seulement("SEULEMENT DANS A", &ma, &mb);
    trouve |= seulement("MANQUE DANS A (présent dans B)", &mb, &ma);
    let mut ecarts: Vec<(f64, String)> = ma
        .iter()
        .filter_map(|(n, v)| {
            let (ca, cb) = (v.len() as f64, mb.get(n)?.len() as f64);
            let r = ca / (cb * echelle);
            (ca.max(cb) >= 5.0 && !(0.4..=2.5).contains(&r)).then(|| (r.ln().abs(), format!("  {} {n}  {ca} contre {cb}  ({})", marque(v[0]), fois(r))))
        })
        .collect();
    ecarts.sort_by(|x, y| y.0.total_cmp(&x.0));
    if !ecarts.is_empty() {
        trouve = true;
        println!("\nBIEN PLUS OU MOINS SOUVENT{}", if (echelle - 1.0).abs() > 0.05 { " (ramené à la même durée)" } else { "" });
        ecarts.iter().take(20).for_each(|(_, t)| println!("{t}"));
    }
    trouve
}

fn marque(l: &Ligne) -> &'static str {
    match l.niveau.as_str() {
        "erreur" => "E",
        "alerte" => "!",
        _ => " ",
    }
}

fn fois(r: f64) -> String {
    if r >= 1.0 { format!("{r:.1} fois plus") } else { format!("{:.1} fois moins", 1.0 / r) }
}

fn maintenant() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn champs(l: &[Ligne]) -> BTreeMap<(String, String), Vec<&Value>> {
    let mut m: BTreeMap<(String, String), Vec<&Value>> = BTreeMap::new();
    for x in l.iter().filter(|x| x.evenement != "texte") {
        let nom = x.nom();
        for (k, v) in &x.details {
            m.entry((nom.clone(), k.clone())).or_default().push(v);
        }
    }
    m
}

fn nombres(a: &[Ligne], b: &[Ligne]) -> bool {
    let (ma, mb) = (champs(a), champs(b));
    let tri = |v: &[&Value]| {
        let mut n: Vec<f64> = v.iter().filter_map(|x| x.as_f64()).collect();
        n.sort_by(f64::total_cmp);
        n
    };
    let part = |v: &[f64], q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    let mut l = Vec::new();
    for (cle, va) in &ma {
        let Some(vb) = mb.get(cle) else { continue };
        let (na, nb) = (tri(va), tri(vb));
        if na.len() < 3 || nb.len() < 3 {
            continue;
        }
        let (a5, b5, a9, b9) = (part(&na, 0.5), part(&nb, 0.5), part(&na, 0.95), part(&nb, 0.95));
        // la médiane d'abord ; sinon la queue, qui montre les ratés rares
        let r = |x: f64, y: f64| if x == y { 1.0 } else if y.abs() < 1e-9 || x / y <= 0.0 { 99.0 } else { x / y };
        let (r5, r9) = (r(a5, b5), r(a9, b9));
        let fort = r5.ln().abs().max(r9.ln().abs() * 0.7);
        if fort > 0.45 {
            l.push((fort, format!("  {}.{}  milieu {} contre {}, pire {} contre {}  ({} et {} valeurs)", cle.0, cle.1, court(a5), court(b5), court(a9), court(b9), na.len(), nb.len())));
        }
    }
    l.sort_by(|x, y| y.0.total_cmp(&x.0));
    if !l.is_empty() {
        println!("\nNOMBRES ET DURÉES QUI CHANGENT (A contre B)");
        l.iter().take(20).for_each(|(_, t)| println!("{t}"));
    }
    !l.is_empty()
}

fn court(n: f64) -> String {
    if n.abs() >= 100.0 || n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.2}") }
}

fn valeurs(a: &[Ligne], b: &[Ligne]) -> bool {
    let (ma, mb) = (champs(a), champs(b));
    let parts = |v: &[&Value]| {
        let mut m: BTreeMap<String, f64> = BTreeMap::new();
        for x in v.iter().filter(|x| x.is_string() || x.is_boolean()) {
            *m.entry(x.as_str().map_or_else(|| x.to_string(), String::from)).or_default() += 1.0 / v.len() as f64;
        }
        m
    };
    let mut l = Vec::new();
    for (cle, va) in &ma {
        let Some(vb) = mb.get(cle) else { continue };
        let (pa, pb) = (parts(va), parts(vb));
        // au-delà d'une douzaine de valeurs c'est un texte libre, pas un choix
        if pa.is_empty() || pa.len() > 12 || pb.len() > 12 {
            continue;
        }
        let tout: BTreeSet<&String> = pa.keys().chain(pb.keys()).collect();
        let ecart = |v: &String| pa.get(v).unwrap_or(&0.0) - pb.get(v).unwrap_or(&0.0);
        let Some(pire) = tout.into_iter().max_by(|x, y| ecart(x).abs().total_cmp(&ecart(y).abs())) else { continue };
        if ecart(pire).abs() >= 0.25 {
            let dire = |p: &BTreeMap<String, f64>| {
                let mut v: Vec<_> = p.iter().collect();
                v.sort_by(|x, y| y.1.total_cmp(x.1));
                v.iter().take(4).map(|(k, n)| format!("{} {:.0} %", couper(k, 40), *n * 100.0)).collect::<Vec<_>>().join(", ")
            };
            l.push((ecart(pire).abs(), format!("  {}.{}  A : {}  |  B : {}", cle.0, cle.1, dire(&pa), dire(&pb))));
        }
    }
    l.sort_by(|x, y| y.0.total_cmp(&x.0));
    if !l.is_empty() {
        println!("\nCHOIX QUI CHANGENT");
        l.iter().take(20).for_each(|(_, t)| println!("{t}"));
    }
    !l.is_empty()
}

/// Les deux suites d'événements côte à côte : « + » seulement dans A (le bug), « - » seulement dans B (le normal).
fn suite(a: &[Ligne], b: &[Ligne]) -> bool {
    const MAX: usize = 1500;
    let (a, b) = (&a[..a.len().min(MAX)], &b[..b.len().min(MAX)]);
    let (na, nb): (Vec<String>, Vec<String>) = (a.iter().map(Ligne::nom).collect(), b.iter().map(Ligne::nom).collect());
    let mut t = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            t[i][j] = if na[i] == nb[j] { t[i + 1][j + 1] + 1 } else { t[i + 1][j].max(t[i][j + 1]) };
        }
    }
    let ecart = |l: &[Ligne], i: usize| format!("{:+8.2}", l[i].quand - l[0].quand);
    let (mut i, mut j, mut pareil, mut trouve) = (0, 0, 0, false);
    println!("\nPAS À PAS (secondes depuis la première ligne ; + seulement dans A, - seulement dans B, ~ valeurs différentes)");
    while i < a.len() || j < b.len() {
        let ligne = if i < a.len() && j < b.len() && na[i] == nb[j] {
            let d: Vec<String> = a[i]
                .details
                .iter()
                .filter(|(k, v)| b[j].details.get(*k).is_some_and(|w| differe(v, w)))
                .map(|(k, v)| format!("{k} {} (B : {})", v, b[j].details[k]))
                .collect();
            let l = (!d.is_empty() && a[i].evenement != "texte").then(|| format!("~ {} {}  {}", ecart(a, i), na[i], couper(&d.join(", "), 200)));
            i += 1;
            j += 1;
            l
        } else if j >= b.len() || i < a.len() && t[i + 1][j] >= t[i][j + 1] {
            i += 1;
            Some(format!("+ {}{} {}  {}", ecart(a, i - 1), marque(&a[i - 1]), na[i - 1], a[i - 1].resume(160)))
        } else {
            j += 1;
            Some(format!("- {}{} {}  {}", ecart(b, j - 1), marque(&b[j - 1]), nb[j - 1], b[j - 1].resume(160)))
        };
        match ligne {
            None => pareil += 1,
            Some(l) => {
                if pareil > 0 {
                    println!("  … {pareil} pareilles");
                }
                (pareil, trouve) = (0, true);
                println!("{l}");
            }
        }
    }
    if pareil > 0 {
        println!("  … {pareil} pareilles");
    }
    trouve
}

/// Des durées proches ne comptent pas ; un texte ou un choix différent, si.
fn differe(x: &Value, y: &Value) -> bool {
    match (x.as_f64(), y.as_f64()) {
        (Some(p), Some(q)) => (p - q).abs() > 0.3 * p.abs().max(q.abs()),
        _ => x != y,
    }
}
