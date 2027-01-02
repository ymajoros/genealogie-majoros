//! L'arbre, lu et vérifié dans sa forme. `Arbre::lire` renvoie toutes les fautes d'un coup.

use crate::controle::Endroit;
use crate::date::{Date, SANS_DATE};
use crate::releve::Greffe;
use crate::yaml::Noeud;
use indexmap::{IndexMap, IndexSet};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

/// Type de fait, libellé, étiquette GEDCOM.
pub const FAITS: [(&str, &str, &str); 11] = [
    ("naissance", "Naissance", "BIRT"),
    ("bapteme", "Baptême", "BAPM"),
    ("deces", "Décès", "DEAT"),
    ("inhumation", "Inhumation", "BURI"),
    ("metier", "Métier", "OCCU"),
    ("domicile", "Domicile", "RESI"),
    ("diplome", "Diplôme", "GRAD"),
    ("immigration", "Immigration", "IMMI"),
    ("nom", "Changement de nom", "EVEN"),
    ("religion", "Religion", "EVEN"),
    ("deportation", "Déportation", "EVEN"),
];
pub const FAITS_UNION: [(&str, &str, &str); 2] = [("mariage", "Mariage", "MARR"), ("divorce", "Divorce", "DIV")];

pub const SEUIL_LIEN: u8 = 3; // en dessous, une hypothèse reste une note
const SEUIL_FAIT: u8 = 2;
const SEUIL_NOTE: u8 = 1;

/// Certitude au plus, toutes sources réunies.
fn plafond(qualite: char) -> u8 {
    match qualite {
        'A' | 'B' => 5,
        'C' | 'D' => 4,
        _ => 2,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Score {
    pub qualite: char,
    pub certitude: u8,
}

impl std::fmt::Display for Score {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {}/5", self.qualite, self.certitude)
    }
}

#[derive(Debug, Clone)]
pub struct Preuve {
    pub sources: Vec<String>,
    pub score: Score,
    pub pourquoi: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Fait {
    pub genre: String,
    pub libelle: &'static str,
    pub etiquette: &'static str,
    pub date: Option<Date>,
    pub lieu: Option<String>,
    pub precision: Option<String>,
    pub valeur: Option<String>,
    pub preuve: Preuve,
}

/// Sans preuve, la filiation est celle d'une personne vivante (« protege »).
#[derive(Debug, Clone)]
pub struct Filiation {
    pub qui: Vec<String>,
    pub preuve: Option<Preuve>,
}

#[derive(Debug, Clone)]
pub struct Lien {
    pub a: String,
    pub lien: String,
    pub preuve: Preuve,
}

#[derive(Debug, Clone)]
pub struct Note {
    pub texte: String,
    pub preuve: Option<Preuve>,
    pub voir: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Personne {
    pub nom: Option<String>,
    pub prenom: Option<String>,
    pub sexe: String,
    pub autres_noms: Vec<String>,
    pub vivant: bool,
    pub mort_presumee: bool,
    pub parents: Vec<Filiation>,
    pub liens: Vec<Lien>,
    pub faits: Vec<Fait>,
    pub notes: Vec<Note>,
}

/// Une union vient d'arbre.yaml, d'un relevé, ou de ce que deux personnes ont un enfant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origine {
    Arbre,
    Releve,
    Deduite,
}

#[derive(Debug, Clone)]
pub struct Union {
    pub id: String,
    pub epoux: Vec<String>,
    pub faits: Vec<Fait>,
    pub preuve: Option<Preuve>,
    pub enfants: Vec<String>,
    pub origine: Origine,
}

#[derive(Debug, Clone)]
pub struct Lieu {
    pub nom: String,
    pub position: Option<(f64, f64)>,
    pub probable: bool,
}

#[derive(Debug, Clone)]
pub struct Source {
    pub titre: String,
    pub fiche: String,
    pub lien: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Contradiction {
    pub sujet: String,
    pub personnes: Vec<String>,
    pub versions: Vec<String>,
    pub retenu: String,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Branche {
    pub nom: String,
    pub tetes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Meta {
    pub titre: String,
    pub depart: String,
    pub jour: Date,
    pub depot: String,
    pub branches: Vec<Branche>,
}

#[derive(Debug, Clone)]
pub struct Arbre {
    pub meta: Meta,
    pub lieux: IndexMap<String, Lieu>,
    pub sources: IndexMap<String, Source>,
    pub personnes: IndexMap<String, Personne>,
    pub contradictions: Vec<Contradiction>,
    pub unions: Vec<Union>,
    /// L'union des parents de chacun, et ses propres unions, par rang dans `unions`.
    pub famille_de: HashMap<String, usize>,
    pub unions_de: HashMap<String, Vec<usize>>,
    /// Les relevés à greffer après la lecture : voir releve.rs.
    pub releves: Vec<Greffe>,
}

/// Place d'un ancêtre : certitude du maillon le plus faible jusqu'au départ, et ce maillon.
#[derive(Debug, Clone, Default)]
pub struct Place {
    pub generation: u32,
    pub sosa: u64,
    pub force: Option<u8>,
    pub maillon: Option<(String, String)>,
}

/// Parent de sang hors ancêtres : par quel ancêtre, et le maillon le plus faible.
#[derive(Debug, Clone)]
pub struct Parente {
    pub via: String,
    pub force: Option<u8>,
    pub maillon: Option<(String, String)>,
}

// ---------------------------------------------------------------- lecture

struct Lecture {
    err: Vec<String>,
    sources: HashSet<String>,
    lieux: HashSet<String>,
    personnes: HashSet<String>,
}

impl Lecture {
    fn non(&mut self, ou: &str, quoi: impl std::fmt::Display) {
        self.err.push(format!("{ou} : {quoi}"));
    }

    fn cles(&mut self, n: &Noeud, permises: &[&str], ou: &str) {
        if !matches!(n, Noeud::Table(_)) {
            self.non(ou, "il faut des clés et des valeurs");
        }
        for (k, _) in n.entrees() {
            if !permises.contains(&k.as_str()) {
                self.non(ou, format!("clé inconnue « {k} »"));
            }
        }
    }

    fn exiger(&mut self, n: &Noeud, cle: &str, ou: &str) -> String {
        n.mot(cle).unwrap_or_else(|| {
            self.non(ou, format!("pas de {cle}"));
            String::new()
        })
    }

    fn sources(&mut self, n: &Noeud, ou: &str) -> Vec<String> {
        let ss = n.mots("source");
        if ss.is_empty() {
            self.non(ou, "pas de source");
        }
        for s in &ss {
            if !self.sources.contains(s) {
                self.non(ou, format!("source inconnue « {s} »"));
            }
        }
        ss
    }

    fn preuve(&mut self, n: &Noeud, ou: &str, seuil: u8) -> Preuve {
        let sources = self.sources(n, ou);
        Preuve { sources, score: self.score(n, ou, seuil), pourquoi: n.mot("pourquoi") }
    }

    fn score(&mut self, n: &Noeud, ou: &str, seuil: u8) -> Score {
        let nul = Score { qualite: 'E', certitude: 0 };
        let Some(t) = n.mot("score") else {
            self.non(ou, "pas de score");
            return nul;
        };
        let &[q @ b'A'..=b'E', b' ', c @ b'0'..=b'5', b'/', b'5'] = t.as_bytes() else {
            self.non(ou, format!("score mal écrit « {t} » (attendu : « A 5/5 »)"));
            return nul;
        };
        let s = Score { qualite: q as char, certitude: c - b'0' };
        let haut = plafond(s.qualite);
        if s.certitude > haut {
            self.non(ou, format!("{s} dépasse le plafond de la qualité {} ({haut}/5)", s.qualite));
        } else if s.certitude < seuil {
            self.non(ou, format!("{s} est trop faible ; une hypothèse sous {seuil}/5 s'écrit dans les notes"));
        }
        s
    }

    fn personne(&mut self, i: &str, ou: &str) {
        if !self.personnes.contains(i) {
            self.non(ou, format!("personne inconnue « {i} »"));
        }
    }

    fn qui(&mut self, n: &Noeud, cle: &str, ou: &str) -> Vec<String> {
        let ids = n.mots(cle);
        for i in &ids {
            self.personne(i, ou);
        }
        ids
    }

    fn faits(&mut self, n: &Noeud, types: &'static [(&'static str, &'static str, &'static str)], ou: &str) -> Vec<Fait> {
        n.liste("faits").iter().map(|f| self.fait(f, types, ou)).collect()
    }

    fn fait(&mut self, n: &Noeud, types: &'static [(&'static str, &'static str, &'static str)], ou: &str) -> Fait {
        self.cles(n, &["type", "date", "lieu", "precision", "valeur", "source", "score", "pourquoi"], ou);
        let genre = n.mot("type").unwrap_or_default();
        let connu = types.iter().find(|t| t.0 == genre);
        if connu.is_none() {
            self.non(ou, format!("type de fait inconnu « {genre} »"));
        }
        let ou = &format!("{ou}, {genre}");
        let preuve = self.preuve(n, ou, SEUIL_FAIT);
        let lieu = n.mot("lieu");
        if let Some(l) = lieu.as_ref().filter(|l| !self.lieux.contains(*l)) {
            self.non(ou, format!("lieu absent de la table « {l} »"));
        }
        let date = n.mot("date").and_then(|t| Date::lire(&t).map_err(|e| self.non(ou, e)).ok());
        let (_, libelle, etiquette) = connu.copied().unwrap_or_default();
        Fait { genre, libelle, etiquette, date, lieu, precision: n.mot("precision"), valeur: n.mot("valeur"), preuve }
    }

    fn lieu(&mut self, n: &Noeud, ou: &str) -> Lieu {
        if let Some(t) = n.texte() {
            return Lieu { nom: t.into(), position: None, probable: false };
        }
        self.cles(n, &["nom", "position", "position_probable"], ou);
        let (sure, probable) = (n.get("position"), n.get("position_probable"));
        if sure.is_some() && probable.is_some() {
            self.non(ou, "« position » ou « position_probable », pas les deux");
        }
        let position = sure.or(probable).and_then(|p| {
            let lue = lire_position(p);
            if lue.is_none() {
                self.non(ou, "position illisible, écrire [latitude, longitude] en degrés");
            }
            lue
        });
        Lieu { nom: self.exiger(n, "nom", ou), position, probable: probable.is_some() }
    }

    fn ligne(&mut self, n: &Noeud, i: &str) -> Personne {
        let vivant = n.mot("vivant").is_some();
        let (nom, prenom) = (n.mot("nom"), n.mot("prenom"));
        if vivant {
            // Dépôt public : d'une personne vivante, le nom seul, et un identifiant qui ne dit rien.
            self.cles(n, &["id", "vivant", "nom", "prenom", "sexe", "parents"], &format!("{i} (personne vivante)"));
            if nom.is_some() != prenom.is_some() {
                self.non(i, "le nom et le prénom d'une personne vivante vont ensemble, ou pas du tout");
            }
            if !i.strip_prefix("vivant-").is_some_and(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())) {
                self.non(i, "l'identifiant d'une personne vivante est « vivant-N »");
            }
        } else {
            self.cles(n, &["id", "nom", "prenom", "sexe", "autres_noms", "vivant", "parents", "liens", "faits", "notes", "mort_presumee"], i);
            for (cle, v) in [("nom", &nom), ("prenom", &prenom)] {
                if v.is_none() {
                    self.non(i, format!("pas de {cle} (« ? » s'il est inconnu)"));
                }
            }
            if !matches!(n.mot("sexe").as_deref(), Some("M" | "F")) {
                self.non(i, "sexe à remplir (M ou F)");
            }
        }
        let ou = &format!("filiation de {i}");
        let parents = n.liste("parents").iter().map(|f| {
            self.cles(f, &["qui", "source", "score", "pourquoi", "protege"], ou);
            let qui = self.qui(f, "qui", ou);
            if qui.is_empty() {
                self.non(ou, "aucun parent nommé");
            }
            let protege = f.mot("protege").is_some();
            if protege && !vivant {
                self.non(ou, "« protege » est réservé aux personnes vivantes, il faut un score");
            }
            Filiation { qui, preuve: (!protege).then(|| self.preuve(f, ou, SEUIL_LIEN)) }
        }).collect();
        let ou = &format!("lien de {i}");
        let liens = n.liste("liens").iter().map(|l| {
            self.cles(l, &["a", "lien", "source", "score", "pourquoi"], ou);
            let a = self.exiger(l, "a", ou);
            self.personne(&a, ou);
            Lien { a, lien: self.exiger(l, "lien", ou), preuve: self.preuve(l, ou, SEUIL_LIEN) }
        }).collect();
        let ou = &format!("note de {i}");
        let notes = n.liste("notes").iter().map(|t| {
            if let Some(t) = t.texte() {
                return Note { texte: t.into(), preuve: None, voir: vec![] };
            }
            self.cles(t, &["texte", "source", "score", "pourquoi", "voir"], ou);
            let preuve = Some(self.preuve(t, ou, SEUIL_NOTE));
            Note { texte: self.exiger(t, "texte", ou), preuve, voir: self.qui(t, "voir", ou) }
        }).collect();
        Personne {
            nom, prenom, vivant, parents, liens, notes,
            sexe: n.mot("sexe").unwrap_or_default(),
            autres_noms: n.mots("autres_noms"),
            mort_presumee: n.mot("mort_presumee").is_some(),
            faits: self.faits(n, &FAITS, i),
        }
    }
}

fn lire_position(n: &Noeud) -> Option<(f64, f64)> {
    let Noeud::Liste(l) = n else { return None };
    let [lat, lon] = l.as_slice() else { return None };
    let (lat, lon) = (lat.texte()?.parse().ok()?, lon.texte()?.parse().ok()?);
    ((-80. ..=84.).contains(&lat) && (-180. ..=180.).contains(&lon)).then_some((lat, lon))
}

impl Arbre {
    /// `racine` : le dépôt, où chaque source doit avoir sa fiche.
    pub fn lire(texte: &str, racine: &Path) -> Result<Arbre, Vec<String>> {
        let d = Noeud::lire(texte).map_err(|e| vec![format!("arbre.yaml est illisible : {e}")])?;
        let table = |cle: &str| d.get(cle).map_or(&[][..], Noeud::entrees);
        let ids = d.liste("personnes").iter().filter_map(|p| p.mot("id"));
        let mut l = Lecture {
            err: vec![],
            sources: table("sources").iter().map(|(k, _)| k.clone()).collect(),
            lieux: table("lieux").iter().map(|(k, _)| k.clone()).collect(),
            personnes: ids.collect(),
        };
        l.cles(&d, &["meta", "lieux", "sources", "personnes", "unions", "contradictions", "releves"], "arbre.yaml");

        let vide = Noeud::Table(vec![]);
        let m = d.get("meta").unwrap_or(&vide);
        l.cles(m, &["titre", "depart", "jour", "depot", "branches"], "meta");
        let jour = l.exiger(m, "jour", "meta");
        let meta = Meta {
            titre: l.exiger(m, "titre", "meta"),
            depart: l.exiger(m, "depart", "meta"),
            jour: Date::lire(&jour).or_else(|e| { l.non("meta", e); Date::lire("1970") }).expect("date fixe"),
            depot: l.exiger(m, "depot", "meta"),
            branches: m.liste("branches").iter().map(|b| {
                l.cles(b, &["tete", "aussi", "nom"], "meta, branches");
                let tetes = [l.qui(b, "tete", "meta, branches"), l.qui(b, "aussi", "meta, branches")].concat();
                Branche { nom: l.exiger(b, "nom", "meta, branches"), tetes }
            }).collect(),
        };
        l.personne(&meta.depart, "meta, depart");

        let sources = table("sources").iter().map(|(k, s)| {
            let ou = &format!("source {k}");
            l.cles(s, &["titre", "fiche", "lien"], ou);
            let (titre, fiche, lien) = (l.exiger(s, "titre", ou), l.exiger(s, "fiche", ou), s.mot("lien"));
            if !fiche.is_empty() && !racine.join(&fiche).is_file() {
                l.non(ou, format!("fiche introuvable « {fiche} »"));
            }
            if let Some(u) = lien.as_ref().filter(|u| !u.starts_with("https://")) {
                l.non(ou, format!("lien qui n'est pas en https « {u} »"));
            }
            (k.clone(), Source { titre, fiche, lien })
        }).collect();
        let lieux = table("lieux").iter().map(|(k, n)| (k.clone(), l.lieu(n, &format!("lieu {k}")))).collect();

        let mut personnes = IndexMap::new();
        for n in d.liste("personnes") {
            let Some(i) = n.mot("id") else {
                l.err.push("personne sans identifiant".into());
                continue;
            };
            let p = l.ligne(n, &i);
            if personnes.insert(i.clone(), p).is_some() {
                l.err.push(format!("personne en double : « {i} »"));
            }
        }
        let mut unions: Vec<Union> = vec![];
        for n in d.liste("unions") {
            let id = n.mot("id").unwrap_or_default();
            let ou = &format!("union {id}");
            if id.is_empty() || unions.iter().any(|u| u.id == id) {
                l.non(ou, "sans identifiant ou en double");
            }
            l.cles(n, &["id", "epoux", "faits", "source", "score", "pourquoi"], ou);
            let epoux = l.qui(n, "epoux", ou);
            if epoux.len() != 2 {
                l.non(ou, "il faut deux personnes");
            }
            for e in epoux.iter().filter(|e| personnes.get(*e).is_some_and(|p| p.vivant)) {
                l.non(ou, format!("{e} est une personne vivante, son union ne se publie pas"));
            }
            let faits = l.faits(n, &FAITS_UNION, ou);
            let preuve = (n.get("score").is_some() || faits.is_empty()).then(|| l.preuve(n, ou, SEUIL_LIEN));
            unions.push(Union { id, epoux, faits, preuve, enfants: vec![], origine: Origine::Arbre });
        }
        let contradictions = d.liste("contradictions").iter().map(|n| {
            let ou = &format!("contradiction « {} »", n.mot("sujet").unwrap_or_default());
            l.cles(n, &["sujet", "personnes", "versions", "retenu", "source"], ou);
            let versions = n.mots("versions");
            if versions.len() < 2 {
                l.non(ou, "il faut au moins deux versions");
            }
            Contradiction {
                sujet: l.exiger(n, "sujet", ou), personnes: l.qui(n, "personnes", ou), versions,
                retenu: l.exiger(n, "retenu", ou), sources: l.sources(n, ou),
            }
        }).collect();

        let releves = d.liste("releves").iter().filter_map(|n| Greffe::lire(n, racine).map_err(|e| l.err.push(e)).ok()).collect();

        if !l.err.is_empty() {
            return Err(l.err); // la suite suppose des données bien formées
        }
        let mut a = Arbre { meta, lieux, sources, personnes, contradictions, unions, famille_de: HashMap::new(), unions_de: HashMap::new(), releves };
        a.familles();
        Ok(a)
    }

    /// Remplace des lieux par ceux d'un autre fichier, qui a leurs positions.
    pub fn situer(&mut self, texte: &str) -> Result<(), String> {
        Noeud::lire(texte)?.entrees().iter().try_for_each(|(k, n)| self.ajouter_lieu(k, n))
    }

    pub fn ajouter_lieu(&mut self, cle: &str, n: &Noeud) -> Result<(), String> {
        let mut l = Lecture { err: vec![], sources: HashSet::new(), lieux: HashSet::new(), personnes: HashSet::new() };
        let lieu = l.lieu(n, &format!("lieu {cle}"));
        self.lieux.insert(cle.into(), lieu);
        if l.err.is_empty() { Ok(()) } else { Err(l.err.join("\n")) }
    }

    /// Cette preuve ne vient-elle que d'un arbre de famille en ligne ? La page nomme alors sa source, sans score.
    pub fn du_releve(&self, p: &Preuve) -> bool {
        p.sources.iter().all(|s| self.releves.iter().any(|g| g.source == *s))
    }

    /// Le fait qui se trouve là.
    pub fn fait_a(&self, e: &Endroit) -> Option<&Fait> {
        match e {
            Endroit::Vie(i, k) => self.personnes[i].faits.get(*k),
            Endroit::Couple(u, k) => self.unions[*u].faits.get(*k),
        }
    }

    /// Ôte un fait, et garde ce qu'il disait dans une note. Renvoie ces mots.
    pub fn changer_en_note(&mut self, e: &Endroit, raison: &str) -> String {
        let (f, qui, avec) = match e {
            Endroit::Vie(i, k) => (self.personnes[i].faits.remove(*k), i.clone(), String::new()),
            Endroit::Couple(u, k) => {
                let u = &mut self.unions[*u];
                let f = u.faits.remove(*k);
                if u.faits.is_empty() {
                    u.preuve.get_or_insert(f.preuve.clone());
                }
                let (qui, conjoint) = (u.epoux[0].clone(), u.epoux[1].clone());
                (f, qui, format!(" avec {}", self.nom(&conjoint)))
            }
        };
        let quand = [f.date.as_ref().map(|d| d.fr()), f.lieu.as_ref().map(|l| self.lieux[l].nom.clone())].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let texte = format!("{}{avec} : {quand}, selon cette source. Mais ces dates ne vont pas ensemble. {raison}.", f.libelle);
        self.personnes[&qui].notes.push(Note { texte: texte.clone(), preuve: Some(Preuve { pourquoi: None, ..f.preuve }), voir: vec![] });
        format!("{} : {texte}", self.nom(&qui))
    }

    /// Ôte ce que « familles » a déduit, avant de changer des filiations.
    pub fn defaire_familles(&mut self) {
        self.unions.retain(|u| u.origine != Origine::Deduite);
        self.unions.iter_mut().for_each(|u| u.enfants.clear());
        self.famille_de.clear();
        self.unions_de.clear();
    }

    /// Range chaque enfant dans l'union de ses parents ; en crée une quand arbre.yaml n'en dit rien.
    pub fn familles(&mut self) {
        let cle = |ids: &[String]| ids.iter().cloned().collect::<std::collections::BTreeSet<_>>();
        let mut par_couple = HashMap::new();
        for (k, u) in self.unions.iter().enumerate() {
            par_couple.entry(cle(&u.epoux)).or_insert(k);
        }
        for i in self.personnes.keys() {
            let couple: Vec<String> = self.parents(i).map(|(q, _)| q.clone()).collect();
            if couple.is_empty() {
                continue;
            }
            let k = *par_couple.entry(cle(&couple)).or_insert(self.unions.len());
            if k == self.unions.len() {
                let id = format!("f-{}", couple.join("-x-"));
                self.unions.push(Union { id, epoux: couple, faits: vec![], preuve: None, enfants: vec![], origine: Origine::Deduite });
            }
            self.unions[k].enfants.push(i.clone());
            self.famille_de.insert(i.clone(), k);
        }
        for k in 0..self.unions.len() {
            let mut enfants = std::mem::take(&mut self.unions[k].enfants);
            enfants.sort_by_cached_key(|e| (self.naissance(e), e.clone()));
            self.unions[k].enfants = enfants;
        }
        for (k, u) in self.unions.iter().enumerate() {
            for e in &u.epoux {
                self.unions_de.entry(e.clone()).or_default().push(k);
            }
        }
        let mut unions_de = std::mem::take(&mut self.unions_de);
        for us in unions_de.values_mut() {
            us.sort_by_cached_key(|&k| (self.debut_union(&self.unions[k]), self.unions[k].id.clone()));
        }
        self.unions_de = unions_de;
    }

    pub fn parents(&self, i: &str) -> impl Iterator<Item = (&String, &Filiation)> {
        self.personnes[i].parents.iter().flat_map(|f| f.qui.iter().map(move |q| (q, f)))
    }

    pub fn unions_de(&self, i: &str) -> &[usize] {
        self.unions_de.get(i).map_or(&[], Vec::as_slice)
    }

    pub fn faits<'a>(&'a self, i: &str, types: &'a [&str]) -> impl Iterator<Item = &'a Fait> {
        self.personnes[i].faits.iter().filter(|f| types.contains(&f.genre.as_str()))
    }

    /// Jour de naissance ou de baptême, pour trier.
    fn naissance(&self, i: &str) -> i64 {
        self.faits(i, &["naissance", "bapteme"]).find_map(|f| f.date.as_ref()).map_or(SANS_DATE, Date::milieu)
    }

    fn debut_union(&self, u: &Union) -> i64 {
        let mariage = u.faits.iter().filter(|f| f.genre == "mariage").find_map(|f| f.date.as_ref()).map(Date::milieu);
        // Sans date de mariage, le premier enfant.
        mariage.or_else(|| u.enfants.first().map(|e| self.naissance(e))).unwrap_or(SANS_DATE)
    }

    pub fn nom(&self, i: &str) -> String {
        let p = &self.personnes[i];
        if p.vivant && p.nom.is_none() {
            return "Vivant".into();
        }
        [&p.prenom, &p.nom].into_iter().flatten().filter(|x| *x != "?").cloned().collect::<Vec<_>>().join(" ")
    }

    // ---- place de chacun par rapport à la personne de départ

    fn maillon(&self, enfant: &str, parent: &str, f: &Filiation, force: Option<u8>, avant: &Option<(String, String)>) -> (Option<u8>, Option<(String, String)>) {
        match f.preuve.as_ref().map(|p| p.score.certitude) {
            Some(s) if force.is_none_or(|x| s < x) => (Some(s), Some((enfant.into(), parent.into()))),
            _ => (force, avant.clone()),
        }
    }

    pub fn ascendance(&self) -> IndexMap<String, Place> {
        let depart = self.meta.depart.clone();
        let mut vus = IndexMap::from([(depart.clone(), Place { sosa: 1, ..Place::default() })]);
        let mut file = VecDeque::from([depart]);
        while let Some(i) = file.pop_front() {
            let ici = vus[&i].clone();
            for (q, f) in self.parents(&i) {
                if vus.contains_key(q) {
                    continue;
                }
                let (force, maillon) = self.maillon(&i, q, f, ici.force, &ici.maillon);
                let sosa = 2 * ici.sosa + u64::from(self.personnes[q].sexe == "F");
                vus.insert(q.clone(), Place { generation: ici.generation + 1, sosa, force, maillon });
                file.push_back(q.clone());
            }
        }
        vus
    }

    pub fn parente(&self, asc: &IndexMap<String, Place>) -> HashMap<String, Parente> {
        let mut meilleur: HashMap<String, Parente> = HashMap::new();
        for (a, place) in asc {
            let mut file = VecDeque::from([(a.clone(), place.force, place.maillon.clone())]);
            while let Some((i, force0, maillon0)) = file.pop_front() {
                for e in self.unions_de(&i).iter().flat_map(|&k| &self.unions[k].enfants) {
                    let Some((_, f)) = self.parents(e).find(|(q, _)| **q == i) else { continue };
                    let (force, maillon) = self.maillon(e, &i, f, force0, &maillon0);
                    if asc.contains_key(e) || meilleur.get(e).is_some_and(|m| m.force.unwrap_or(9) >= force.unwrap_or(9)) {
                        continue;
                    }
                    meilleur.insert(e.clone(), Parente { via: a.clone(), force, maillon: maillon.clone() });
                    file.push_back((e.clone(), force, maillon));
                }
            }
        }
        meilleur
    }

    /// Graphe des liens affichés (filiations, unions, liens) ; avec les pistes des notes si demandé.
    fn voisins(&self, pistes: bool) -> IndexMap<&str, IndexSet<&str>> {
        let mut v: IndexMap<&str, IndexSet<&str>> = self.personnes.keys().map(|i| (i.as_str(), IndexSet::new())).collect();
        let mut relier = |a: &'_ str, b: &'_ str| {
            let (a, b) = (self.cle(a), self.cle(b));
            if a != b {
                v[a].insert(b);
                v[b].insert(a);
            }
        };
        for (i, p) in &self.personnes {
            self.parents(i).for_each(|(q, _)| relier(i, q));
            p.liens.iter().for_each(|l| relier(i, &l.a));
            if pistes {
                p.notes.iter().flat_map(|n| &n.voir).for_each(|j| relier(i, j));
            }
        }
        for u in &self.unions {
            u.epoux.iter().skip(1).for_each(|b| relier(&u.epoux[0], b));
        }
        v
    }

    fn cle(&self, i: &str) -> &str {
        self.personnes.get_key_value(i).expect("personne connue").0
    }

    /// Les ensembles de personnes reliées entre elles ; le premier contient la personne de départ.
    pub fn groupes(&self) -> Vec<Vec<String>> {
        let v = self.voisins(false);
        let mut vus = HashSet::new();
        let mut sortie = vec![];
        for debut in std::iter::once(&self.meta.depart).chain(self.personnes.keys()) {
            if !vus.insert(debut.as_str()) {
                continue;
            }
            let (mut groupe, mut file) = (HashSet::from([debut.as_str()]), vec![debut.as_str()]);
            while let Some(i) = file.pop() {
                for j in &v[i] {
                    if vus.insert(j) {
                        groupe.insert(j);
                        file.push(j);
                    }
                }
            }
            sortie.push(self.personnes.keys().filter(|i| groupe.contains(i.as_str())).cloned().collect());
        }
        sortie
    }

    /// Le rang de la branche de chacun : la tête de branche la plus proche.
    pub fn branches(&self) -> HashMap<String, usize> {
        let v = self.voisins(true);
        let tetes = self.meta.branches.iter().enumerate().flat_map(|(k, b)| b.tetes.iter().map(move |t| (self.cle(t), k)));
        let mut rang: IndexMap<&str, usize> = tetes.collect();
        let mut file: VecDeque<&str> = rang.keys().copied().collect();
        while let Some(i) = file.pop_front() {
            for j in &v[i] {
                if !rang.contains_key(j) && !self.personnes[*j].vivant {
                    rang.insert(j, rang[i]);
                    file.push_back(j);
                }
            }
        }
        rang.into_iter().map(|(i, k)| (i.to_string(), k)).collect()
    }
}
