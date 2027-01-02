//! arbre.ged, au format GEDCOM 5.5.1.

use crate::modele::*;
use regex::Regex;

const LONGUEUR: usize = 200; // la norme permet 255 caractères par ligne

/// QUAY du GEDCOM : 3 = preuve directe, 2 = seconde main, 1 = douteux, 0 = non fiable.
fn quay(s: Score) -> u8 {
    match (s.qualite, s.certitude) {
        (_, 0..=1) => 0,
        (_, 2) | ('E', _) => 1,
        ('A' | 'B', 5) => 3,
        _ => 2,
    }
}

fn majuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |p| p.to_uppercase().collect::<String>() + c.as_str())
}

fn explication(a: &Arbre, p: &Preuve) -> String {
    if a.du_releve(p) {
        return p.pourquoi.as_ref().map_or(String::new(), |r| format!("{}.", majuscule(r)));
    }
    let raison = p.pourquoi.as_ref().map_or(String::new(), |r| format!(" {}.", majuscule(r)));
    format!("Qualité {}, certitude {}/5.{raison}", p.score.qualite, p.score.certitude)
}

/// L'adresse d'une fiche dans le dépôt.
pub fn adresse(a: &Arbre, fiche: &str) -> String {
    format!("{}/blob/main/{}", a.meta.depot, encoder(fiche))
}

pub fn encoder(t: &str) -> String {
    t.bytes().map(|b| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' | b'/' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

#[derive(Default)]
struct Prenoms {
    prenom: String,
    autres: Vec<String>,
    suffixe: String,
    remarques: Vec<String>,
}

/// « Ármin (Hermán) » -> Ármin, [Hermán] ; « Camille (fils) » -> Camille, suffixe « fils ».
fn prenoms(texte: &str) -> Prenoms {
    let mut r = Prenoms::default();
    let parentheses = Regex::new(r"\(([^)]*)\)([^(]*)").expect("motif");
    for m in parentheses.captures_iter(texte) {
        let (dit, suite) = (&m[1], m[2].trim_end());
        if ["père", "fils"].contains(&dit) {
            r.suffixe = dit.into();
        } else if dit.chars().all(|c| c.is_ascii_digit()) {
            // Une année qui distingue deux homonymes : la date de naissance la donne déjà.
        } else if dit.starts_with(char::is_lowercase) {
            r.remarques.push(majuscule(dit) + ".");
        } else {
            // « Anne (Jeanne) Marie » : l'autre forme est « Jeanne Marie ».
            r.autres.extend(dit.split(", ").map(|x| format!("{x}{suite}")));
        }
    }
    let seul = Regex::new(r"\([^)]*\)").expect("motif").replace_all(texte, "").split_whitespace().collect::<Vec<_>>().join(" ");
    r.prenom = if seul == "?" { String::new() } else { seul };
    r
}

pub fn gedcom(a: &Arbre) -> String {
    let mut g = Gedcom { a, lignes: vec![] };
    g.tout();
    g.lignes.join("\n") + "\n"
}

struct Gedcom<'a> {
    a: &'a Arbre,
    lignes: Vec<String>,
}

impl Gedcom<'_> {
    fn ind(&self, i: &str) -> String {
        format!("@I{}@", self.a.personnes.get_index_of(i).expect("personne connue") + 1)
    }

    fn src(&self, s: &str) -> String {
        format!("@S{}@", self.a.sources.get_index_of(s).expect("source connue") + 1)
    }

    /// Écrit une ligne ; coupe les textes longs en CONC, jamais à côté d'une espace.
    fn l(&mut self, niveau: u8, etiquette: &str, valeur: &str) {
        let renvoi = valeur.starts_with('@') && !valeur.contains(' ');
        let valeur = if renvoi { valeur.to_string() } else { valeur.replace('@', "@@") };
        let lettres: Vec<char> = valeur.chars().collect();
        let mut reste = lettres.as_slice();
        let mut morceaux: Vec<String> = vec![];
        while reste.len() > LONGUEUR {
            let mauvais = |n: usize| reste[n - 1] == ' ' || reste[n] == ' ' || (reste[n - 1] == '@' && reste[n] == '@');
            let n = (1..=LONGUEUR).rev().find(|&n| n == 1 || !mauvais(n)).unwrap_or(1);
            morceaux.push(reste[..n].iter().collect());
            reste = &reste[n..];
        }
        morceaux.push(reste.iter().collect());
        self.lignes.push(format!("{niveau} {etiquette} {}", morceaux[0]).trim_end().to_string());
        self.lignes.extend(morceaux[1..].iter().map(|m| format!("{} CONC {m}", niveau + 1)));
    }

    fn citations(&mut self, niveau: u8, p: &Preuve, page: &str) {
        for s in &p.sources {
            self.l(niveau, "SOUR", &self.src(s));
            if !page.is_empty() {
                self.l(niveau + 1, "PAGE", page);
            }
            let dit = explication(self.a, p);
            if !dit.is_empty() {
                self.l(niveau + 1, "NOTE", &dit);
            }
            if !self.a.du_releve(p) {
                self.l(niveau + 1, "QUAY", &quay(p.score).to_string());
            }
        }
    }

    fn fait(&mut self, f: &Fait) {
        let valeur = f.valeur.as_deref().unwrap_or("");
        match f.etiquette {
            "OCCU" => self.l(1, "OCCU", valeur),
            "DEAT" if f.date.is_none() && f.lieu.is_none() => self.l(1, "DEAT", "Y"),
            "EVEN" => {
                self.l(1, "EVEN", "");
                self.l(2, "TYPE", f.libelle);
            }
            autre => self.l(1, autre, ""),
        }
        if let Some(d) = &f.date {
            self.l(2, "DATE", &d.ged());
        }
        if let Some(l) = &f.lieu {
            self.l(2, "PLAC", &self.a.lieux[l].nom);
        }
        let dite = f.valeur.as_ref().filter(|_| f.etiquette != "OCCU");
        let reste: Vec<&str> = [f.precision.as_ref(), dite].into_iter().flatten().map(String::as_str).collect();
        if !reste.is_empty() {
            self.l(2, "NOTE", &reste.join(" ; "));
        }
        self.citations(2, &f.preuve, "");
    }

    fn noms(&mut self, p: &Personne) {
        let (Some(nom), Some(prenom)) = (&p.nom, &p.prenom) else { return self.l(1, "NAME", "Vivant") };
        if p.vivant {
            self.l(1, "NAME", &format!("{prenom} /{nom}/"));
            self.l(2, "GIVN", prenom);
            self.l(2, "SURN", nom);
            return;
        }
        let pr = prenoms(prenom);
        let sur = if nom == "?" { "" } else { nom.trim_end_matches(" (?)") };
        self.l(1, "NAME", format!("{} /{sur}/ {}", pr.prenom, pr.suffixe).trim());
        for (etiquette, valeur) in [("GIVN", pr.prenom.as_str()), ("SURN", sur), ("NSFX", &pr.suffixe)] {
            if !valeur.is_empty() {
                self.l(2, etiquette, valeur);
            }
        }
        let remarque = Regex::new(r" \(.*\)$").expect("motif");
        let mut autres: Vec<String> = pr.autres.iter().map(|x| format!("{x} /{sur}/")).collect();
        for autre in &p.autres_noms {
            // Écrits « Nom Prénom » dans arbre.yaml ; un seul mot est une autre forme du nom.
            let autre = remarque.replace(autre, "").into_owned();
            let autre = autre.strip_prefix("veuve ").unwrap_or(&autre);
            let (famille, reste) = autre.split_once(' ').filter(|_| !autre.starts_with(char::is_lowercase)).unwrap_or((autre, ""));
            autres.push(format!("{} /{famille}/", if reste.is_empty() { &pr.prenom } else { reste }).trim().to_string());
        }
        for autre in autres {
            self.l(1, "NAME", &autre);
            self.l(2, "TYPE", "aka");
        }
    }

    fn personne(&mut self, i: &str, p: &Personne) {
        let a = self.a;
        self.l(0, &self.ind(i), "INDI");
        if p.vivant {
            self.l(1, "RESN", "privacy");
        }
        self.noms(p);
        self.l(1, "SEX", if p.sexe.is_empty() { "U" } else { &p.sexe });
        for f in &p.faits {
            self.fait(f);
        }
        if let Some(prenom) = p.prenom.as_ref().filter(|_| !p.vivant) {
            for r in prenoms(prenom).remarques {
                self.l(1, "NOTE", &r);
            }
            if p.nom.as_ref().is_some_and(|n| n.ends_with(" (?)")) {
                self.l(1, "NOTE", "Nom de lecture incertaine.");
            }
        }
        if let Some(k) = a.famille_de.get(i) {
            self.l(1, "FAMC", &format!("@F{}@", k + 1));
            if !p.vivant {
                self.l(2, "PEDI", "birth");
            }
            for f in &p.parents {
                if let Some(pr) = &f.preuve {
                    let qui = f.qui.iter().map(|q| a.nom(q)).collect::<Vec<_>>().join(" et ");
                    self.l(2, "NOTE", &format!("Filiation ({qui}). {}", explication(a, pr)));
                }
            }
        }
        for k in a.unions_de(i) {
            self.l(1, "FAMS", &format!("@F{}@", k + 1));
        }
        for l in &p.liens {
            self.l(1, "ASSO", &self.ind(&l.a));
            self.l(2, "RELA", &l.lien.chars().take(25).collect::<String>());
            self.l(2, "NOTE", &format!("{} de {}. {}", l.lien, a.nom(&l.a), explication(a, &l.preuve)));
            self.citations(2, &l.preuve, "");
        }
        for n in &p.notes {
            let suite = n.preuve.as_ref().map_or(String::new(), |p| format!(" {}", explication(a, p)));
            self.l(1, "NOTE", &format!("{}{suite}", n.texte));
        }
        for c in a.contradictions.iter().filter(|c| c.personnes.iter().any(|j| j == i)) {
            self.l(1, "NOTE", &format!("Contradiction. {} : {}. Retenu : {}", c.sujet, c.versions.join(" / "), c.retenu));
        }
        for pr in p.parents.iter().filter_map(|f| f.preuve.as_ref()) {
            self.citations(1, pr, "Filiation");
        }
    }

    fn tout(&mut self) {
        let a = self.a;
        self.l(0, "HEAD", "");
        self.l(1, "SOUR", "GENEALOGIE-MAJOROS");
        self.l(2, "NAME", &a.meta.titre);
        self.l(1, "DATE", &a.meta.jour.ged());
        self.l(1, "SUBM", "@U1@");
        self.l(1, "FILE", "arbre.ged");
        self.l(1, "GEDC", "");
        self.l(2, "VERS", "5.5.1");
        self.l(2, "FORM", "LINEAGE-LINKED");
        self.l(1, "CHAR", "UTF-8");
        self.l(1, "LANG", "French");
        self.l(1, "NOTE", "Fichier produit par arbre/outil à partir de arbre/arbre.yaml. Qualité des sources de A à E, \
                           certitude de 0/5 à 5/5. Les personnes vivantes n'ont ni date ni lieu.");
        self.l(0, "@U1@", "SUBM");
        self.l(1, "NAME", "Dépôt genealogie-majoros");
        self.l(1, "WWW", &a.meta.depot);
        for (i, p) in &a.personnes {
            self.personne(i, p);
        }
        for (k, u) in a.unions.iter().enumerate() {
            self.l(0, &format!("@F{}@", k + 1), "FAM");
            for e in &u.epoux {
                // Un conjoint vivant a aussi son sexe : sans lui, la famille n'aurait ni mari ni femme.
                self.l(1, if a.personnes[e].sexe == "F" { "WIFE" } else { "HUSB" }, &self.ind(e));
            }
            for e in &u.enfants {
                self.l(1, "CHIL", &self.ind(e));
            }
            for f in &u.faits {
                self.fait(f);
            }
            if let Some(p) = &u.preuve {
                self.l(1, "NOTE", &format!("Union sans date connue. {}", explication(a, p)));
                self.citations(1, p, "");
            }
        }
        for (k, s) in &a.sources {
            self.l(0, &self.src(k), "SOUR");
            self.l(1, "TITL", &s.titre);
            self.l(1, "REPO", "@R1@");
            self.l(2, "CALN", &s.fiche);
            self.l(1, "NOTE", &format!("Fiche : {}", adresse(a, &s.fiche)));
            if let Some(u) = &s.lien {
                self.l(1, "NOTE", &format!("En ligne : {u}"));
            }
        }
        self.l(0, "@R1@", "REPO");
        self.l(1, "NAME", "Dépôt genealogie-majoros");
        self.l(1, "WWW", &a.meta.depot);
        self.l(0, "TRLR", "");
    }
}
