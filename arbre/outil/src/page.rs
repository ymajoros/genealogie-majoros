//! arbre.html et CONTRADICTIONS.md.

use crate::gedcom::{adresse, encoder};
use crate::date::SANS_DATE;
use crate::dessins::Dessins;
use crate::modele::*;
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;

/// Quand plusieurs arbres vont dans une page, chacun décale ses identifiants, ses unions et ses branches.
#[derive(Default, Clone)]
pub struct Decalage {
    pub prefixe: String,
    pub unions: usize,
    pub branches: usize,
}

impl Decalage {
    pub fn id(&self, i: &str) -> String {
        format!("{}{i}", self.prefixe)
    }

    fn ids<'a>(&self, l: impl IntoIterator<Item = &'a String>) -> Vec<String> {
        l.into_iter().map(|i| self.id(i)).collect()
    }
}

fn mettre(d: &mut Map<String, Value>, cle: &str, v: impl Into<Value>) {
    d.insert(cle.into(), v.into());
}

fn si(d: &mut Map<String, Value>, cle: &str, v: Option<impl Into<Value>>) {
    if let Some(v) = v {
        mettre(d, cle, v);
    }
}

fn preuve(a: &Arbre, d: &mut Map<String, Value>, p: Option<&Preuve>, x: &Decalage) {
    if let Some(p) = p {
        si(d, "s", (!a.du_releve(p)).then(|| p.score.to_string()));
        mettre(d, "src", x.ids(&p.sources));
        si(d, "w", p.pourquoi.clone());
    }
}

fn fait(a: &Arbre, f: &Fait, dessins: &Dessins, x: &Decalage) -> Value {
    let mut d = Map::new();
    mettre(&mut d, "k", f.genre.as_str());
    mettre(&mut d, "t", f.libelle);
    preuve(a, &mut d, Some(&f.preuve), x);
    si(&mut d, "d", f.date.as_ref().map(|d| d.fr()));
    si(&mut d, "j", f.date.as_ref().map(|d| d.milieu()));
    si(&mut d, "y", f.date.as_ref().and_then(|d| d.annees()).map(|(a, b)| if a == b { a.into() } else { Value::from(vec![a, b]) }));
    if let Some(l) = &f.lieu {
        mettre(&mut d, "l", a.lieux[l].nom.as_str());
        mettre(&mut d, "c", x.id(l));
        mettre(&mut d, "a", f.date.as_ref().map_or(String::new(), |d| d.annee()));
    }
    si(&mut d, "p", f.precision.clone());
    si(&mut d, "v", f.valeur.clone());
    let m = dessins.du_fait(f);
    si(&mut d, "m", (!m.is_empty()).then_some(m));
    Value::Object(d)
}

/// Les lieux cités, en coordonnées de la carte : voir fond-de-carte.rs.
fn lieux(a: &Arbre, x: &Decalage) -> Map<String, Value> {
    let faits = a.personnes.values().flat_map(|p| &p.faits).chain(a.unions.iter().flat_map(|u| &u.faits));
    let cites: BTreeSet<&String> = faits.filter_map(|f| f.lieu.as_ref()).collect();
    let pays = Regex::new(r" \(.*?\)|,[^,]*$").expect("motif");
    cites.into_iter().map(|k| {
        let l = &a.lieux[k];
        let mut d = Map::new();
        mettre(&mut d, "n", l.nom.as_str());
        mettre(&mut d, "t", pays.replace_all(&l.nom, ""));
        if let Some((lat, lon)) = l.position {
            let (px, py) = projeter(lon, lat);
            mettre(&mut d, "x", px);
            mettre(&mut d, "y", py);
            si(&mut d, "pr", l.probable.then_some(1));
        }
        (x.id(k), Value::Object(d))
    }).collect()
}

/// Longitude, et latitude de Mercator en degrés, au millième.
pub fn projeter(lon: f64, lat: f64) -> (i64, i64) {
    let y = (std::f64::consts::FRAC_PI_4 + lat.clamp(-80., 84.).to_radians() / 2.).tan().ln().to_degrees();
    ((lon * 1000.).round() as i64, (y * 1000.).round() as i64)
}

/// Les faits situés d'une vie, dans l'ordre : [rang du fait] ou [rang du fait, rang de l'union].
///
/// Puis ceux qu'on ne sait pas ranger : sans date, ou l'inhumation, qui n'est pas un déplacement de la vie.
fn trajet(a: &Arbre, i: &str, x: &Decalage) -> (Vec<Value>, Vec<Value>) {
    let (mut suite, mut hors) = (vec![], vec![]);
    let des_unions = a.unions_de(i).iter().map(|&k| (&a.unions[k].faits, Some(k + x.unions)));
    for (faits, union) in std::iter::once((&a.personnes[i].faits, None)).chain(des_unions) {
        for (k, f) in faits.iter().enumerate().filter(|(_, f)| f.lieu.is_some()) {
            let rang = union.map_or(json!([k]), |u| json!([k, u]));
            let jour = match (f.genre.as_str(), &f.date) {
                ("naissance", _) => i64::MIN,
                ("deces", _) => SANS_DATE,
                ("inhumation", _) | (_, None) => {
                    hors.push(rang);
                    continue;
                }
                (_, Some(d)) => d.milieu(),
            };
            suite.push((jour, rang));
        }
    }
    suite.sort_by_key(|(jour, _)| *jour);
    (suite.into_iter().map(|(_, r)| r).collect(), hors)
}

/// Ce que la page affiche, déjà mis en français ; les clés courtes gardent le fichier léger.
pub fn donnees(a: &Arbre, dessins: &Dessins, x: &Decalage) -> Map<String, Value> {
    let asc = a.ascendance();
    let (sang, branche, groupes) = (a.parente(&asc), a.branches(), a.groupes());
    let annee = |i: &str, types: &[&str]| a.faits(i, types).find_map(|f| f.date.as_ref()).map_or(String::new(), |d| d.annee());

    let mut personnes = Map::new();
    for (i, p) in &a.personnes {
        let mut d = Map::new();
        mettre(&mut d, "s", p.sexe.as_str());
        si(&mut d, "b", branche.get(i).map(|b| b + x.branches));
        let (mut force, mut maillon) = (None, None);
        if let Some(place) = asc.get(i) {
            mettre(&mut d, "gen", place.generation);
            mettre(&mut d, "sosa", place.sosa);
            (force, maillon) = (place.force, place.maillon.as_ref());
        } else if let Some(s) = sang.get(i) {
            mettre(&mut d, "via", x.id(&s.via));
            (force, maillon) = (s.force, s.maillon.as_ref());
        }
        // Par un relevé, la parenté n'a pas de score.
        let force = force.filter(|f| *f >= SEUIL_LIEN);
        si(&mut d, "force", force);
        si(&mut d, "maillon", maillon.filter(|_| force.is_some()).map(|(enfant, parent)| format!("{} → {}", a.nom(enfant), a.nom(parent))));
        if !p.parents.is_empty() {
            mettre(&mut d, "par", p.parents.iter().map(|f| {
                let mut o = Map::new();
                mettre(&mut o, "q", x.ids(&f.qui));
                preuve(a, &mut o, f.preuve.as_ref(), x);
                Value::Object(o)
            }).collect::<Vec<_>>());
        }
        if p.vivant {
            mettre(&mut d, "vivant", 1);
        }
        si(&mut d, "n", p.nom.clone());
        si(&mut d, "p", p.prenom.clone());
        if p.vivant {
            personnes.insert(x.id(i), d.into());
            continue;
        }
        let mort = annee(i, &["deces"]);
        let sans_date = mort.is_empty() && a.faits(i, &["deces", "inhumation"]).next().is_some();
        mettre(&mut d, "ne", annee(i, &["naissance", "bapteme"]));
        mettre(&mut d, "mort", if sans_date { "?".into() } else { mort });
        si(&mut d, "lieu", a.faits(i, &["naissance", "bapteme", "domicile", "metier", "deces"]).find_map(|f| f.lieu.clone()));
        let (suite, hors) = trajet(a, i, x);
        for (cle, l) in [("e", suite), ("h", hors)] {
            si(&mut d, cle, (!l.is_empty()).then_some(l));
        }
        si(&mut d, "an", (!p.autres_noms.is_empty()).then(|| p.autres_noms.clone()));
        si(&mut d, "liens", (!p.liens.is_empty()).then(|| p.liens.iter().map(|l| {
            let mut o = Map::new();
            mettre(&mut o, "a", x.id(&l.a));
            mettre(&mut o, "t", l.lien.as_str());
            preuve(a, &mut o, Some(&l.preuve), x);
            Value::Object(o)
        }).collect::<Vec<_>>()));
        si(&mut d, "f", (!p.faits.is_empty()).then(|| p.faits.iter().map(|f| fait(a, f, dessins, x)).collect::<Vec<_>>()));
        si(&mut d, "no", (!p.notes.is_empty()).then(|| p.notes.iter().map(|n| {
            let mut o = Map::new();
            mettre(&mut o, "t", n.texte.as_str());
            preuve(a, &mut o, n.preuve.as_ref(), x);
            si(&mut o, "voir", (!n.voir.is_empty()).then(|| x.ids(&n.voir)));
            Value::Object(o)
        }).collect::<Vec<_>>()));
        personnes.insert(x.id(i), d.into());
    }

    let unions: Vec<Value> = a.unions.iter().map(|u| {
        let mut d = Map::new();
        mettre(&mut d, "e", x.ids(&u.epoux));
        mettre(&mut d, "c", x.ids(&u.enfants));
        preuve(a, &mut d, u.preuve.as_ref(), x);
        si(&mut d, "f", (!u.faits.is_empty()).then(|| u.faits.iter().map(|f| fait(a, f, dessins, x)).collect::<Vec<_>>()));
        d.into()
    }).collect();
    let ordre: Map<String, Value> = a.personnes.keys().filter(|i| !a.unions_de(i).is_empty())
        .map(|i| (x.id(i), a.unions_de(i).iter().map(|k| k + x.unions).collect::<Vec<_>>().into())).collect();
    let sources: Map<String, Value> = a.sources.iter().map(|(k, s)| {
        let mut d = Map::new();
        mettre(&mut d, "t", s.titre.as_str());
        mettre(&mut d, "u", adresse(a, &s.fiche));
        si(&mut d, "l", s.lien.clone());
        (x.id(k), d.into())
    }).collect();
    let contradictions: Vec<Value> = a.contradictions.iter().map(|c| {
        json!({"t": c.sujet, "q": x.ids(&c.personnes), "v": c.versions, "r": c.retenu, "src": x.ids(&c.sources)})
    }).collect();

    let faits = a.personnes.values().flat_map(|p| &p.faits).chain(a.unions.iter().flat_map(|u| &u.faits));
    let utiles: BTreeSet<String> = faits.flat_map(|f| dessins.du_fait(f)).collect();
    let Value::Object(d) = json!({
        "titre": a.meta.titre, "depart": x.id(&a.meta.depart), "jour": a.meta.jour.fr(), "depot": a.meta.depot,
        "branches": a.meta.branches.iter().map(|b| &b.nom).collect::<Vec<_>>(),
        "lieux": lieux(a, x), "personnes": personnes, "unions": unions, "ordre": ordre, "sources": sources,
        "contradictions": contradictions, "dessins": dessins.choisis(&utiles),
        "isoles": groupes[1..].iter().map(|g| x.ids(g)).collect::<Vec<_>>(),
    }) else { unreachable!() };
    d
}

/// Assemble la page : le squelette, le style, les scripts, puis les données et le fond de carte. `dossier` : celui d'arbre.yaml.
pub fn page(donnees: Map<String, Value>, dossier: &Path) -> Result<String, String> {
    let lire = |nom: &str| std::fs::read_to_string(dossier.join(nom)).map_err(|e| format!("{nom} : {e}"));
    let fond = lire("fond-de-carte.json")?;
    let titre = donnees["titre"].as_str().unwrap_or_default().replace('&', "&amp;").replace('<', "&lt;");
    let scripts = ["arbre", "geo", "migrations", "fiche"].map(|n| lire(&format!("page/{n}.js")));
    let script = scripts.into_iter().collect::<Result<Vec<_>, _>>()?.join("\n")
        .replace("/*DONNEES*/null", &Value::Object(donnees).to_string().replace("</", "<\\/"))
        .replace("/*FOND*/null", &fond.trim().replace("</", "<\\/"));
    // Le script en dernier : rien de ce qu'il contient n'est alors pris pour un emplacement.
    Ok(lire("page/modele.html")?
        .replace("/*TITRE*/", &titre)
        .replace("/*STYLE*/", lire("page/style.css")?.trim())
        .replace("/*SCRIPT*/", script.trim()))
}

pub fn contradictions_md(a: &Arbre) -> String {
    let mut t = String::from(
        "# Contradictions entre les fiches\n\n\
         Liste produite par `arbre/outil` ; elle se modifie dans [arbre.yaml](arbre.yaml), section `contradictions`.\n\
         Rien n'est tranché en silence : « retenu » dit ce que l'arbre affiche, et pourquoi.\n");
    for (n, c) in a.contradictions.iter().enumerate() {
        let versions: String = c.versions.iter().map(|v| format!("- {v}\n")).collect();
        let mut fiches: IndexMap<&str, &str> = IndexMap::new();
        for s in &c.sources {
            fiches.entry(&a.sources[s].fiche).or_insert(&a.sources[s].titre);
        }
        let fiches = fiches.iter().map(|(f, titre)| format!("[{titre}](../{})", encoder(f))).collect::<Vec<_>>().join(" ; ");
        t += &format!("\n## {}. {}\n\n{versions}\n**Retenu** : {}\n\nSources : {fiches}.\n", n + 1, c.sujet, c.retenu);
    }
    t
}
