//! Les données se tiennent-elles ? Filiations, dates, et vie privée.

use crate::date::annee_du_jour;
use crate::modele::{Arbre, Origine, SEUIL_LIEN};
use std::collections::{HashMap, HashSet};

const DUREE_DE_VIE: i64 = 110; // au-delà, une personne sans décès connu n'est plus vivante

/// Où se trouve un fait : dans une vie, ou dans une union (rang dans `unions`) ; puis son rang.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Endroit {
    Vie(String, usize),
    Couple(usize, usize),
}

/// Des dates qui se contredisent, et les faits qui les donnent.
#[derive(Debug)]
pub struct Faute {
    pub qui: String,
    pub texte: String,
    pub faits: Vec<Endroit>,
}

/// Renvoie la liste des erreurs, vide si tout va bien.
pub fn controler(a: &Arbre, aujourdhui: i64) -> Vec<String> {
    let mut err = filiations(a);
    if err.is_empty() {
        err = dates(a, aujourdhui).into_iter().map(|f| format!("{} : {}", f.qui, f.texte)).collect();
        err.extend(vie_privee(a, aujourdhui));
    }
    err
}

fn filiations(a: &Arbre) -> Vec<String> {
    let mut err = vec![];
    // Une union sans score propre doit tenir par une date sûre ou par un enfant commun.
    for u in a.unions.iter().filter(|u| u.origine == Origine::Arbre && u.preuve.is_none()) {
        if u.enfants.is_empty() && !u.faits.iter().any(|f| f.preuve.score.certitude >= SEUIL_LIEN) {
            err.push(format!("union {} : sous {SEUIL_LIEN}/5 et sans enfant commun, elle doit rester une note", u.id));
        }
    }
    for i in a.personnes.keys() {
        let ps: Vec<&String> = a.parents(i).map(|(q, _)| q).collect();
        for (sexe, mot) in [("M", "pères"), ("F", "mères")] {
            if ps.iter().filter(|q| a.personnes[**q].sexe == sexe).count() > 1 {
                err.push(format!("filiation de {i} : deux {mot}"));
            }
        }
        if ps.iter().collect::<HashSet<_>>().len() != ps.len() {
            err.push(format!("filiation de {i} : parent cité deux fois"));
        }
    }
    let mut finis = HashSet::new();
    for i in a.personnes.keys() {
        visiter(a, i, &mut vec![], &mut finis, &mut err);
    }
    err
}

fn visiter<'a>(a: &'a Arbre, i: &'a str, chemin: &mut Vec<&'a str>, finis: &mut HashSet<&'a str>, err: &mut Vec<String>) {
    if finis.contains(i) {
        return;
    }
    if let Some(k) = chemin.iter().position(|j| *j == i) {
        err.push(format!("cycle : {} → {i}", chemin[k..].join(" → ")));
        return;
    }
    chemin.push(i);
    for (q, _) in a.parents(i) {
        visiter(a, q, chemin, finis, err);
    }
    chemin.pop();
    finis.insert(i);
}

/// Un nombre d'années, en jours.
fn ans(n: i64) -> i64 {
    n * 1461 / 4
}

/// Vrai si « tot » est certainement plus tard que « tard » + marge.
fn apres(tot: Option<i64>, tard: Option<i64>, marge: i64) -> bool {
    matches!((tot, tard), (Some(a), Some(b)) if a > b + marge)
}

/// Aucune borne possible ne doit contredire l'ordre d'une vie.
pub fn dates(a: &Arbre, aujourdhui: i64) -> Vec<Faute> {
    type Bornes = ((Option<i64>, Option<i64>), Option<Endroit>);
    let mut fautes = vec![];
    let mut dire = |qui: &str, texte: String, faits: &[&Option<Endroit>]| {
        fautes.push(Faute { qui: qui.into(), texte, faits: faits.iter().filter_map(|e| (*e).clone()).collect() });
    };
    // La première date de chacun, et le fait qui la donne.
    let bornes = |types: &[&str]| -> HashMap<&str, Bornes> {
        a.personnes.iter().map(|(i, p)| {
            let fait = p.faits.iter().enumerate().filter(|(_, f)| types.contains(&f.genre.as_str())).find_map(|(k, f)| Some((k, f.date.as_ref()?)));
            (i.as_str(), fait.map_or(((None, None), None), |(k, d)| (d.intervalle(), Some(Endroit::Vie(i.clone(), k)))))
        }).collect()
    };
    let (nes, morts) = (bornes(&["naissance", "bapteme"]), bornes(&["deces"]));
    let trop_jeune = |parent: &str, jour: Option<i64>| matches!((jour, nes[parent].0.0), (Some(j), Some(n)) if j < n + ans(13));

    for (i, p) in &a.personnes {
        let ((ne, ou_ne), (mort, ou_mort)) = (&nes[i.as_str()], &morts[i.as_str()]);
        for (k, f) in p.faits.iter().enumerate() {
            let Some(d) = &f.date else { continue };
            let ((debut, fin), ici) = (d.intervalle(), &Some(Endroit::Vie(i.clone(), k)));
            if debut.is_some_and(|j| j > aujourdhui) {
                dire(i, format!("{} dans le futur, {}", f.genre, d.texte), &[ici]);
            }
            if f.genre != "naissance" && apres(ne.0, fin, 0) {
                dire(i, format!("{} {} avant la naissance", f.genre, d.texte), &[ici, ou_ne]);
            }
            if !["deces", "inhumation"].contains(&f.genre.as_str()) && apres(debut, mort.1, 0) {
                dire(i, format!("{} {} après le décès", f.genre, d.texte), &[ici, ou_mort]);
            }
        }
        if apres(mort.0, ne.1, ans(112)) {
            dire(i, "plus de 112 ans à son décès".into(), &[ou_ne, ou_mort]);
        }
        for (q, _) in a.parents(i) {
            let (mere, (ne_q, ou_ne_q), (mort_q, ou_mort_q)) = (a.personnes[q].sexe == "F", &nes[q.as_str()], &morts[q.as_str()]);
            if trop_jeune(q, ne.1) {
                dire(i, format!("{q} aurait moins de 13 ans à sa naissance"), &[ou_ne, ou_ne_q]);
            }
            if apres(ne.0, ne_q.1, ans(if mere { 55 } else { 85 })) {
                dire(i, format!("{q} serait trop âgé{} à sa naissance", if mere { "e" } else { "" }), &[ou_ne, ou_ne_q]);
            }
            // Un père peut mourir avant la naissance, pas une mère.
            if apres(ne.0, mort_q.1, if mere { 0 } else { 300 }) {
                dire(i, format!("naissance après la mort de {q}"), &[ou_ne, ou_mort_q]);
            }
        }
    }
    for (rang, u) in a.unions.iter().enumerate() {
        let (qui, mut mariage) = (format!("union {}", u.id), None);
        for (k, f) in u.faits.iter().enumerate() {
            let Some(d) = &f.date else { continue };
            let ((debut, fin), ici) = (d.intervalle(), &Some(Endroit::Couple(rang, k)));
            if debut.is_some_and(|j| j > aujourdhui) {
                dire(&qui, format!("{} dans le futur, {}", f.genre, d.texte), &[ici]);
            }
            for e in &u.epoux {
                if trop_jeune(e, fin) {
                    dire(&qui, format!("{e} aurait moins de 13 ans au {}", f.genre), &[ici, &nes[e.as_str()].1]);
                }
                if apres(debut, morts[e.as_str()].0.1, 0) {
                    dire(&qui, format!("{} après la mort de {e}", f.genre), &[ici, &morts[e.as_str()].1]);
                }
            }
            if f.genre == "mariage" {
                mariage = debut;
            } else if apres(mariage, fin, 0) {
                dire(&qui, "divorce avant le mariage".into(), &[ici]);
            }
        }
    }
    fautes
}

/// Toute personne nommée doit être morte, ou née il y a plus de DUREE_DE_VIE ans.
fn vie_privee(a: &Arbre, aujourdhui: i64) -> Vec<String> {
    let mut nee: HashMap<&str, i64> = HashMap::new(); // année de naissance au plus tard
    fn baisser<'a>(nee: &mut HashMap<&'a str, i64>, i: &'a str, an: i64) -> bool {
        let mieux = nee.get(i).is_none_or(|&x| an < x);
        if mieux {
            nee.insert(i, an);
        }
        mieux
    }
    for (i, p) in &a.personnes {
        for f in &p.faits {
            if let Some(fin) = f.date.as_ref().and_then(|d| d.intervalle().1) {
                let adulte = ["metier", "diplome"].contains(&f.genre.as_str());
                baisser(&mut nee, i, annee_du_jour(fin) - if adulte { 14 } else { 0 });
            }
        }
    }
    for u in &a.unions {
        for fin in u.faits.iter().filter_map(|f| f.date.as_ref()?.intervalle().1) {
            u.epoux.iter().for_each(|e| { baisser(&mut nee, e, annee_du_jour(fin) - 14); });
        }
    }
    let mut change = true;
    while change {
        change = false;
        // Un parent a au moins 13 ans de plus que son enfant.
        for i in a.personnes.keys() {
            let Some(&an) = nee.get(i.as_str()) else { continue };
            for (q, _) in a.parents(i) {
                change |= baisser(&mut nee, q, an - 13);
            }
        }
        // Des époux ont vécu en même temps.
        for (e, autre) in a.unions.iter().flat_map(|u| u.epoux.iter().flat_map(|e| u.epoux.iter().map(move |autre| (e, autre)))) {
            if let Some(&an) = nee.get(e.as_str()) {
                change |= baisser(&mut nee, autre, an + DUREE_DE_VIE - 14);
            }
        }
    }
    let limite = annee_du_jour(aujourdhui) - DUREE_DE_VIE;
    a.personnes.iter()
        .filter(|(i, p)| !p.vivant && !p.mort_presumee && a.faits(i, &["deces", "inhumation"]).next().is_none())
        .filter(|(i, _)| nee.get(i.as_str()).is_none_or(|&an| an > limite))
        .map(|(i, _)| {
            let quand = nee.get(i.as_str()).map_or("sans aucune date".into(), |an| format!("née au plus tard en {an}"));
            format!("{i} : sans décès connu et {quand} ; elle peut être en vie. Écrire « vivant: oui » sans date ni lieu, \
                     ou « mort_presumee: <raison> »")
        })
        .collect()
}
