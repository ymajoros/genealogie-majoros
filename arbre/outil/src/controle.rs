//! Les données se tiennent-elles ? Filiations, dates, et vie privée.

use crate::date::annee_du_jour;
use crate::modele::{Arbre, SEUIL_LIEN};
use std::collections::{HashMap, HashSet};

const DUREE_DE_VIE: i64 = 110; // au-delà, une personne sans décès connu n'est plus vivante

/// Renvoie la liste des erreurs, vide si tout va bien.
pub fn controler(a: &Arbre, aujourdhui: i64) -> Vec<String> {
    let mut err = filiations(a);
    if err.is_empty() {
        err = dates(a, aujourdhui);
        err.extend(vie_privee(a, aujourdhui));
    }
    err
}

fn filiations(a: &Arbre) -> Vec<String> {
    let mut err = vec![];
    // Une union sans score propre doit tenir par une date sûre ou par un enfant commun.
    for u in a.unions.iter().filter(|u| !u.deduite && u.preuve.is_none()) {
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
fn dates(a: &Arbre, aujourdhui: i64) -> Vec<String> {
    let mut err = vec![];
    let bornes = |types: &[&str]| -> HashMap<&str, (Option<i64>, Option<i64>)> {
        a.personnes.keys().map(|i| {
            let date = a.faits(i, types).find_map(|f| f.date.as_ref());
            (i.as_str(), date.map_or((None, None), |d| d.intervalle()))
        }).collect()
    };
    let (nes, morts) = (bornes(&["naissance", "bapteme"]), bornes(&["deces"]));
    let trop_jeune = |parent: &str, jour: Option<i64>| matches!((jour, nes[parent].0), (Some(j), Some(n)) if j < n + ans(13));

    for (i, p) in &a.personnes {
        let (ne, mort) = (nes[i.as_str()], morts[i.as_str()]);
        for f in &p.faits {
            let Some(d) = &f.date else { continue };
            let (debut, fin) = d.intervalle();
            if debut.is_some_and(|j| j > aujourdhui) {
                err.push(format!("{i} : {} dans le futur, {}", f.genre, d.texte));
            }
            if f.genre != "naissance" && apres(ne.0, fin, 0) {
                err.push(format!("{i} : {} {} avant la naissance", f.genre, d.texte));
            }
            if !["deces", "inhumation"].contains(&f.genre.as_str()) && apres(debut, mort.1, 0) {
                err.push(format!("{i} : {} {} après le décès", f.genre, d.texte));
            }
        }
        if apres(mort.0, ne.1, ans(112)) {
            err.push(format!("{i} : plus de 112 ans à son décès"));
        }
        for (q, _) in a.parents(i) {
            let mere = a.personnes[q].sexe == "F";
            if trop_jeune(q, ne.1) {
                err.push(format!("{i} : {q} aurait moins de 13 ans à sa naissance"));
            }
            if apres(ne.0, nes[q.as_str()].1, ans(if mere { 55 } else { 85 })) {
                err.push(format!("{i} : {q} serait trop âgé{} à sa naissance", if mere { "e" } else { "" }));
            }
            // Un père peut mourir avant la naissance, pas une mère.
            if apres(ne.0, morts[q.as_str()].1, if mere { 0 } else { 300 }) {
                err.push(format!("{i} : naissance après la mort de {q}"));
            }
        }
    }
    for u in &a.unions {
        let mut mariage = None;
        for f in &u.faits {
            let Some(d) = &f.date else { continue };
            let (debut, fin) = d.intervalle();
            if debut.is_some_and(|j| j > aujourdhui) {
                err.push(format!("union {} : {} dans le futur, {}", u.id, f.genre, d.texte));
            }
            for e in &u.epoux {
                if trop_jeune(e, fin) {
                    err.push(format!("union {} : {e} aurait moins de 13 ans au {}", u.id, f.genre));
                }
                if apres(debut, morts[e.as_str()].1, 0) {
                    err.push(format!("union {} : {} après la mort de {e}", u.id, f.genre));
                }
            }
            if f.genre == "mariage" {
                mariage = debut;
            } else if apres(mariage, fin, 0) {
                err.push(format!("union {} : divorce avant le mariage", u.id));
            }
        }
    }
    err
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
    while change { // un parent a au moins 13 ans de plus que son enfant
        change = false;
        for i in a.personnes.keys() {
            let Some(&an) = nee.get(i.as_str()) else { continue };
            for (q, _) in a.parents(i) {
                change |= baisser(&mut nee, q, an - 13);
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
