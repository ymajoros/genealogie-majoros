//! Les relevés : des arbres de famille en ligne, recopiés tels quels et greffés sur arbre.yaml.
//!
//! Chaque fait et chaque lien y vaut E 2/5 ; la page nomme leur source, sans score. Un relevé n'ajoute que ce qui
//! manque. Il part d'une personne d'arbre.yaml et remonte, père sur père, mère sur mère ; dès
//! qu'un ancêtre est établi dans arbre.yaml, c'est lui qui compte, et le relevé reprend derrière lui.
//! Format des fichiers : voir releves/README.md.

use crate::controle::{self, Endroit};
use crate::date::Date;
use crate::modele::*;
use crate::yaml::Noeud;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

const SCORE: Score = Score { qualite: 'E', certitude: 2 };

/// Un relevé à greffer : son fichier, sa table des lieux, la personne d'où il part, et sa source.
#[derive(Debug, Clone)]
pub struct Greffe {
    pub fichier: PathBuf,
    pub lieux: PathBuf,
    pub tete: String,
    pub source: String,
}

impl Greffe {
    /// « {fichier: a.tsv, lieux: lieux.yaml, tete: une-personne, source: une-source} », chemins depuis `dossier`.
    pub fn lire(n: &Noeud, dossier: &Path) -> Result<Greffe, String> {
        if let Some((cle, _)) = n.entrees().iter().find(|(k, _)| !["fichier", "lieux", "tete", "source"].contains(&k.as_str())) {
            return Err(format!("relevé : clé inconnue « {cle} »"));
        }
        let mot = |cle: &str| n.mot(cle).ok_or(format!("relevé : pas de {cle}"));
        Ok(Greffe { fichier: dossier.join(mot("fichier")?), lieux: dossier.join(mot("lieux")?), tete: mot("tete")?, source: mot("source")? })
    }
}

/// Ce que la greffe a fait, et ce qu'elle n'a pas su faire.
#[derive(Debug, Default)]
pub struct Bilan {
    pub ajoutees: usize,
    pub remarques: Vec<String>,
}

// ---------------------------------------------------------------- mots

/// Minuscules sans accents ; tout le reste devient une espace. Geneanet écrit ainsi ses clés.
fn plat(t: &str) -> String {
    let t: String = t.to_lowercase().chars().map(|c| match c {
        'à' | 'â' | 'ä' | 'á' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        c if c.is_alphanumeric() => c,
        _ => ' ',
    }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Le nombre de lettres à changer pour passer d'un mot à l'autre.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut ligne: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut coin = std::mem::replace(&mut ligne[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let remplacer = coin + usize::from(x != *y);
            coin = ligne[j + 1];
            ligne[j + 1] = remplacer.min(coin + 1).min(ligne[j] + 1);
        }
    }
    ligne[b.len()]
}

/// « Gheur » et « Gueur », « Vanlindt » et « Van Lindt » : deux graphies possibles d'un même nom.
fn proches(a: &str, b: &str) -> bool {
    let (a, b) = (plat(a).replace(' ', ""), plat(b).replace(' ', ""));
    let long = a.chars().count().max(b.chars().count());
    distance(&a, &b) * 5 <= long * 2
}

/// « GUEUR » -> « Gueur », « d'OUTRIVE » -> « d'Outrive », « HENNEMAN(D) » -> « Henneman(d) ». Le reste ne change pas.
fn casse(t: &str) -> String {
    t.split_inclusive([' ', '-', '\'', '’', '/']).map(|m| {
        let (hautes, basses) = (m.chars().filter(|c| c.is_uppercase()).count(), m.chars().filter(|c| c.is_lowercase()).count());
        if hautes < 2 || hautes <= basses || ["II", "III", "IV"].contains(&m.trim()) {
            return m.to_string();
        }
        let mut debut = true;
        m.chars().map(|c| {
            let c = if debut { c } else { c.to_lowercase().next().unwrap_or(c) };
            debut &= !c.is_alphabetic();
            c
        }).collect()
    }).collect()
}

fn inconnu(t: &str) -> bool {
    let t = plat(t);
    t == "x" || t.chars().all(|c| c == 'n')
}

/// Prénom, nom et autres graphies, depuis « Anne BAULDHUIN / BAUDUIN » et la clé « bauldhuin bauduin/anne/ ».
fn nommer(complet: &str, cle: &str) -> Option<(String, String, Vec<String>)> {
    let (nom_cle, prenom_cle) = cle.split_once('/').map(|(n, r)| (n, r.split('/').next().unwrap_or("")))?;
    let mots: Vec<&str> = complet.split_whitespace().collect();
    let fin_juste = |k: &usize| plat(&mots[*k..].join(" ")) == nom_cle;
    let coupe = (0..=mots.len()).filter(fin_juste).find(|&k| plat(&mots[..k].join(" ")) == prenom_cle).or_else(|| (1..mots.len()).find(fin_juste))
        .unwrap_or_else(|| prenom_cle.split_whitespace().count().max(usize::from(mots.first() == Some(&"?"))).min(mots.len()));
    // Un numéro distingue deux homonymes chez l'auteur : « Jean 2 », « Jean (2) ». Les dates les distinguent déjà.
    let numero = |m: &&&str| !m.is_empty() && m.chars().all(|c| c.is_ascii_digit() || "()*&".contains(c));
    let propre = |mots: &[&str]| casse(&mots.iter().filter(|m| !numero(m)).copied().collect::<Vec<_>>().join(" ").replace("marié 2x", "").trim_matches(['*', '-', ' ', ',']));
    let formes = |t: String| -> Vec<String> { t.split(['/', ',']).map(|x| x.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|x| !inconnu(x)).collect() };
    let (prenoms, noms) = (formes(propre(&mots[..coupe])), formes(propre(&mots[coupe..])));
    if prenoms.is_empty() && noms.is_empty() {
        return None;
    }
    let premier = |l: &[String]| l.first().cloned().unwrap_or("?".into());
    let (mut prenom, mut nom) = (premier(&prenoms), premier(&noms));
    if plat(&nom).starts_with("inconnu") {
        nom = "?".into();
    }
    // « cauchie » -> « Cauchie » ; « de Waha » et « d'Outrive » gardent leur particule.
    for (t, seul) in [(&mut prenom, true), (&mut nom, false)] {
        if let Some(c) = t.chars().next().filter(|c| c.is_lowercase() && (seul || !t.contains([' ', '\'']))) {
            *t = c.to_uppercase().collect::<String>() + &t[c.len_utf8()..];
        }
    }
    // Les autres noms s'écrivent « Nom Prénom » ; une espace insécable garde un nom en plusieurs mots d'un seul tenant.
    let entier = |t: &str| t.replace(' ', "\u{a0}");
    let autres = noms.iter().skip(1).map(|n| entier(n)).chain(prenoms.iter().skip(1).map(|p| format!("{} {p}", entier(&nom)))).collect();
    Some((prenom, nom, autres))
}

/// La date en écriture d'arbre.yaml, et ce que l'auteur en disait quand elle n'y entre pas telle quelle.
fn dater(t: &str) -> Result<(Date, Option<String>), String> {
    let une = |t: &str| -> Option<String> {
        let p: Vec<&str> = t.split('/').collect();
        let an = format!("{:0>4}", p.last()?);
        Some(p.iter().rev().skip(1).fold(an, |d, x| format!("{d}-{x}")))
    };
    let dit = Some(format!("l'arbre écrit « {t} »"));
    let (ecrite, remarque) = if let Some((a, b)) = t.split_once(" ou ") {
        (format!("entre {} et {}", une(a).unwrap_or_default(), une(b).unwrap_or_default()), dit.clone())
    } else if let Some((a, b)) = t.strip_prefix("entre ").and_then(|r| r.split_once(" et ")) {
        (format!("entre {} et {}", une(a).unwrap_or_default(), une(b).unwrap_or_default()), None)
    } else if let Some(r) = t.strip_prefix("peut-être ") {
        (une(r).unwrap_or_default(), dit.clone())
    } else if let Some((mot, r)) = t.split_once(' ') {
        (format!("{mot} {}", une(r).unwrap_or_default()), None)
    } else {
        (une(t).unwrap_or_default(), None)
    };
    // Un 31 février garde son mois.
    Date::lire(&ecrite).map(|d| (d, remarque)).or_else(|e| match ecrite.rsplit_once('-') {
        Some((mois, _)) => Date::lire(mois).map(|d| (d, dit)),
        None => Err(e),
    })
}

// ---------------------------------------------------------------- le fichier

/// Une date et un lieu, comme le relevé les écrit.
#[derive(Debug, Clone, Default)]
struct Dit {
    date: String,
    lieu: String,
}

#[derive(Debug, Clone, Default)]
struct Ligne {
    sexe: String,
    nom: String,
    naissance: Dit,
    deces: Dit,
    metier: String,
    parents: [Option<String>; 2],
    unions: Vec<(String, Dit)>,
}

/// Les personnes par clé Geneanet, et la première.
fn lire(texte: &str, remarques: &mut Vec<String>) -> Result<(HashMap<String, Ligne>, String), String> {
    let mut gens: HashMap<String, Ligne> = HashMap::new();
    let mut sosas: BTreeMap<u64, String> = BTreeMap::new();
    // Les inconnus ont tous la même clé, « // » : leur numéro les distingue.
    let propre = |cle: &str, sosa: u64| if cle.starts_with("//") { format!("//{sosa}") } else { cle.to_string() };
    let mut sosa = 0;
    let mut courant = String::new();
    for (n, l) in texte.lines().enumerate() {
        let c: Vec<&str> = l.split('\t').collect();
        let conjoint = match c[..] {
            ["P", numero, sexe, cle, nom, ne, ne_a, sexe_c, cle_c, nom_c, le, a, mort, mort_a, metier] => {
                sosa = numero.parse().map_err(|_| format!("ligne {} : numéro illisible « {numero} »", n + 1))?;
                courant = propre(cle, sosa);
                if nommer(nom, cle).is_some() {
                    sosas.insert(sosa, courant.clone());
                    let p = gens.entry(courant.clone()).or_default();
                    let unions = std::mem::take(&mut p.unions);
                    let dit = |date: &str, lieu: &str| Dit { date: date.into(), lieu: lieu.into() };
                    *p = Ligne { sexe: sexe.into(), nom: nom.into(), naissance: dit(ne, ne_a), deces: dit(mort, mort_a), metier: metier.into(), unions, ..Ligne::default() };
                }
                (sexe_c, propre(cle_c, sosa ^ 1), nom_c, le, a)
            }
            ["U", sexe, cle, nom, le, a] => (sexe, propre(cle, sosa ^ 1), nom, le, a),
            _ => return Err(format!("ligne {} : {} colonnes", n + 1, c.len())),
        };
        let (sexe, cle, nom, le, a) = conjoint;
        // Un couple du même sexe est ici un parent saisi deux fois.
        if nommer(nom, &cle).is_none() || gens.get(&courant).is_none_or(|p| p.sexe == sexe) {
            continue;
        }
        gens.entry(cle.clone()).or_insert_with(|| Ligne { sexe: sexe.into(), nom: nom.into(), ..Ligne::default() });
        let unions = &mut gens.get_mut(&courant).expect("vue").unions;
        if !unions.iter().any(|(k, _)| *k == cle) {
            unions.push((cle, Dit { date: le.into(), lieu: a.into() }));
        }
    }
    for (sosa, cle) in &sosas {
        for (k, attendu) in ["M", "F"].into_iter().enumerate() {
            let Some(parent) = sosas.get(&(2 * sosa + k as u64)) else { continue };
            if gens[parent].sexe == attendu {
                gens.get_mut(cle).expect("vue").parents[k] = Some(parent.clone());
            } else {
                remarques.push(format!("{} : deux parents du même sexe, {} est laissé de côté", gens[cle].nom, gens[parent].nom));
            }
        }
    }
    // La même épouse saisie deux fois : même nom, même jour de mariage. Celle qui est dans l'ascendance reste.
    let ancetres: HashSet<&String> = sosas.values().collect();
    let nom = |cle: &str| cle.rsplit_once('/').map(|(n, _)| n.to_string());
    for p in gens.values_mut() {
        let tous = p.unions.clone();
        p.unions.retain(|(k, d)| ancetres.contains(k) || d.date.is_empty() || !tous.iter().any(|(j, e)| j != k && nom(j) == nom(k) && e.date == d.date));
    }
    let premier = sosas.remove(&1).ok_or("pas de personne n° 1")?;
    Ok((gens, premier))
}

// ---------------------------------------------------------------- les lieux

struct Lieux {
    par_nom: HashMap<String, String>,
    precises: HashMap<String, String>,
    nouveaux: HashMap<String, Noeud>,
}

/// « Gilly, 6060, Province de Hainaut », « 7012 Jemappes Belgique », « Bordeaux (F) » : le nom seul, aplati.
fn nom_de_lieu(t: &str) -> String {
    let tete = t.split(',').next().unwrap_or("").split(['(', '"']).next().unwrap_or("");
    let lettres: String = tete.chars().filter(|c| !c.is_ascii_digit()).collect();
    let nom = plat(&lettres).split(' ').map(|m| match m { "st" => "saint", "ste" => "sainte", m => m }).collect::<Vec<_>>().join(" ");
    let seul = nom.trim_end_matches(" belgique").trim_end_matches(" belgium");
    seul.into()
}

impl Lieux {
    fn lire(texte: &str, a: &Arbre) -> Result<Lieux, String> {
        let n = Noeud::lire(texte)?;
        let table = |cle: &str| n.get(cle).map_or(&[][..], Noeud::entrees);
        let nouveaux: HashMap<String, Noeud> = table("lieux").iter().cloned().collect();
        let mut par_nom = HashMap::new();
        for (k, l) in &a.lieux {
            for t in [k, &l.nom] {
                par_nom.entry(nom_de_lieu(t)).or_insert(k.clone());
            }
        }
        for (k, _) in table("lieux") {
            par_nom.insert(nom_de_lieu(k), k.clone());
        }
        let vers = |cle: &str| table(cle).iter().map(|(ecrit, v)| {
            let lieu = v.texte().unwrap_or_default();
            if a.lieux.contains_key(lieu) || nouveaux.contains_key(lieu) { Ok((ecrit.clone(), lieu.to_string())) } else { Err(format!("lieux des relevés : « {lieu} » est inconnu")) }
        }).collect::<Result<Vec<_>, _>>();
        par_nom.extend(vers("graphies")?.into_iter().map(|(ecrit, k)| (nom_de_lieu(&ecrit), k)));
        Ok(Lieux { par_nom, precises: vers("precises")?.into_iter().collect(), nouveaux })
    }

    /// La clé du lieu dans l'arbre, et les mots du relevé quand ils en disent plus.
    fn situer(&self, a: &mut Arbre, t: &str) -> Result<(Option<String>, Option<String>), String> {
        if plat(t).is_empty() {
            return Ok((None, None));
        }
        let (k, precision) = match (self.precises.get(t), self.par_nom.get(&nom_de_lieu(t))) {
            (Some(k), _) => (k.clone(), Some(format!("« {t} »").replace('"', ""))),
            (_, Some(k)) => (k.clone(), None),
            _ => (t.to_string(), None),
        };
        if !a.lieux.contains_key(&k) {
            a.ajouter_lieu(&k, self.nouveaux.get(&k).unwrap_or(&Noeud::Texte(k.clone())))?;
        }
        Ok((Some(k), precision))
    }
}

// ---------------------------------------------------------------- la greffe

/// Les personnes déjà placées, par source et clé Geneanet : deux relevés du même arbre se recoupent.
pub type Places = HashMap<(String, String), String>;

pub fn greffer(a: &mut Arbre, g: &Greffe, places: &mut Places) -> Result<Bilan, String> {
    let ouvrir = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{} : {e}", p.display()));
    if !a.sources.contains_key(&g.source) || a.personnes.get(&g.tete).is_none_or(|p| p.vivant) {
        return Err(format!("relevé {} : source « {} » ou personne « {} » inconnue, ou vivante", g.fichier.display(), g.source, g.tete));
    }
    let mut bilan = Bilan::default();
    let (gens, premier) = lire(&ouvrir(&g.fichier)?, &mut bilan.remarques).map_err(|e| format!("{} : {e}", g.fichier.display()))?;
    let lieux = Lieux::lire(&ouvrir(&g.lieux)?, a)?;
    if !a.releves.iter().any(|r| r.source == g.source) {
        a.releves.push(g.clone());
    }
    a.defaire_familles();
    let mut c = Chantier { a, g, gens: &gens, lieux: &lieux, pris: places.iter().filter(|((s, _), _)| *s == g.source).map(|(_, i)| i.clone()).collect(), places, bilan };
    c.remonter(&premier)?;
    c.unir()?;
    let Chantier { bilan, .. } = c;
    a.familles();
    Ok(bilan)
}

struct Chantier<'a> {
    a: &'a mut Arbre,
    g: &'a Greffe,
    gens: &'a HashMap<String, Ligne>,
    lieux: &'a Lieux,
    places: &'a mut Places,
    /// Les personnes de l'arbre déjà rapprochées de cette source.
    pris: HashSet<String>,
    bilan: Bilan,
}

impl Chantier<'_> {
    fn preuve(&self, pourquoi: Option<String>) -> Preuve {
        Preuve { sources: vec![self.g.source.clone()], score: SCORE, pourquoi }
    }

    fn placee(&self, cle: &str) -> Option<String> {
        self.places.get(&(self.g.source.clone(), cle.into())).cloned()
    }

    fn placer(&mut self, cle: &str, id: &str) {
        self.places.insert((self.g.source.clone(), cle.into()), id.into());
        self.pris.insert(id.into());
    }

    fn remonter(&mut self, premier: &str) -> Result<(), String> {
        let gens = self.gens;
        let tete = self.g.tete.clone();
        if !self.semblables(&tete, &gens[premier], premier) {
            return Err(format!("relevé {} : il part de {}, pas de {}", self.g.fichier.display(), gens[premier].nom, self.a.nom(&tete)));
        }
        self.placer(premier, &tete);
        let (mut file, mut vus) = (VecDeque::from([(premier.to_string(), tete)]), HashSet::from([premier.to_string()]));
        while let Some((cle, id)) = file.pop_front() {
            let p = &gens[&cle];
            self.faits(&id, p)?;
            let connus: Vec<String> = self.a.parents(&id).map(|(q, _)| q.clone()).collect();
            let du_sexe = |a: &Arbre, s: &str| connus.iter().find(|q| a.personnes[*q].sexe == s).cloned();
            let pere_mere: Vec<(&String, Option<String>)> = p.parents.iter().zip(["M", "F"]).filter_map(|(k, s)| Some((k.as_ref()?, du_sexe(self.a, s)))).collect();
            // Un parent établi qui ne ressemble pas à celui du relevé : c'est un autre couple, le relevé s'arrête là.
            if let Some((k, q)) = pere_mere.iter().find_map(|(k, q)| Some((*k, q.as_ref()?)).filter(|(k, q)| !self.semblables(q, &gens[*k], k))) {
                self.bilan.remarques.push(format!("{} : le relevé dit {}, l'arbre {}. La branche du relevé est laissée de côté", self.a.nom(&id), gens[k].nom, self.a.nom(q)));
                continue;
            }
            let mut manquants = vec![];
            for (k, connu) in pere_mere {
                let etabli = connu.is_some();
                let q = match connu.or_else(|| self.placee(k)).or_else(|| self.chercher(k)) {
                    Some(q) => q,
                    None => self.creer(k),
                };
                self.placer(k, &q);
                if !etabli {
                    manquants.push(q.clone());
                }
                if vus.insert(k.clone()) {
                    file.push_back((k.clone(), q));
                }
            }
            if !manquants.is_empty() {
                let preuve = Some(self.preuve(None));
                self.a.personnes[&id].parents.push(Filiation { qui: manquants, preuve });
            }
        }
        Ok(())
    }

    /// La personne de l'arbre et celle du relevé portent-elles des noms voisins ?
    fn semblables(&self, id: &str, p: &Ligne, cle: &str) -> bool {
        let Some((prenom, nom, autres)) = nommer(&p.nom, cle) else { return false };
        let q = &self.a.personnes[id];
        let (a_nom, a_prenom) = (q.nom.as_deref().unwrap_or("?"), q.prenom.as_deref().unwrap_or("?"));
        let premier = |t: &str| plat(t).split(' ').next().unwrap_or("").to_string();
        nom == "?" || a_nom == "?" || std::iter::once(&nom).chain(&autres).any(|n| proches(n, a_nom)) || q.autres_noms.iter().any(|n| proches(n, &nom))
            || (proches(&premier(&prenom), &premier(a_prenom)) && plat(&nom).chars().take(3).eq(plat(a_nom).chars().take(3)))
    }

    /// Un parent déjà dans l'arbre, mais pas relié : même nom, même prénom, même année de naissance.
    fn chercher(&self, cle: &str) -> Option<String> {
        let p = &self.gens[cle];
        let (prenom, nom, _) = nommer(&p.nom, cle)?;
        let annee = |d: &Date| d.annees().map(|(an, _)| an);
        let ne = dater(&p.naissance.date).ok().and_then(|(d, _)| annee(&d));
        let premier = |t: &str| plat(t).split(' ').next().unwrap_or("").to_string();
        let convient = |id: &String| {
            let q = &self.a.personnes[id];
            !q.vivant && q.sexe == p.sexe && !self.pris.contains(id) && proches(q.nom.as_deref().unwrap_or(""), &nom) && premier(q.prenom.as_deref().unwrap_or("")) == premier(&prenom)
        };
        let memes = |id: &String| ne.is_some() && self.a.faits(id, &["naissance", "bapteme"]).find_map(|f| annee(f.date.as_ref()?)) == ne;
        self.a.personnes.keys().find(|i| convient(i) && memes(i)).cloned()
    }

    fn creer(&mut self, cle: &str) -> String {
        let p = &self.gens[cle];
        let (prenom, nom, autres_noms) = nommer(&p.nom, cle).expect("nom vérifié à la lecture");
        let base = format!("{}-{}", self.g.source, plat(cle).replace(' ', "-"));
        let id = (1..).map(|k| if k == 1 { base.clone() } else { format!("{base}-bis{k}") }).find(|i| !self.a.personnes.contains_key(i)).expect("sans fin");
        self.a.personnes.insert(id.clone(), Personne { nom: Some(nom), prenom: Some(prenom), sexe: p.sexe.clone(), autres_noms, ..Personne::default() });
        self.bilan.ajoutees += 1;
        id
    }

    /// Un fait du relevé, ou rien s'il ne dit ni date ni lieu.
    fn fait(&mut self, genre: &str, d: &Dit, qui: &str) -> Result<Option<Fait>, String> {
        let (lieu, precision) = self.lieux.situer(self.a, &d.lieu)?;
        let (date, pourquoi) = match (!d.date.is_empty()).then(|| dater(&d.date)) {
            Some(Ok((date, dit))) => (Some(date), dit),
            Some(Err(_)) => {
                self.bilan.remarques.push(format!("{qui} : {genre}, date illisible « {} »", d.date));
                (None, None)
            }
            None => (None, None),
        };
        let (genre, libelle, etiquette) = *FAITS.iter().chain(&FAITS_UNION).find(|f| f.0 == genre).expect("genre connu");
        let fait = Fait { genre: genre.into(), libelle, etiquette, lieu, precision, date, valeur: None, preuve: self.preuve(pourquoi) };
        Ok((fait.date.is_some() || fait.lieu.is_some()).then_some(fait))
    }

    /// Ajoute les sortes de faits que l'arbre n'a pas encore.
    fn faits(&mut self, id: &str, p: &Ligne) -> Result<(), String> {
        // Un fait qu'arbre.yaml tient déjà de ce relevé, sans dire où, reçoit son lieu.
        for (types, dit) in [(["naissance", "bapteme"], &p.naissance), (["deces", "inhumation"], &p.deces)] {
            let vague = |f: &Fait| types.contains(&f.genre.as_str()) && f.lieu.is_none() && f.preuve.sources == [self.g.source.clone()];
            if let Some(k) = self.a.personnes[id].faits.iter().position(vague) && let Some(f) = self.fait(types[0], dit, &p.nom)? {
                let ici = &mut self.a.personnes[id].faits[k];
                (ici.date, ici.lieu, ici.precision) = (f.date.or(ici.date.take()), f.lieu, f.precision);
            }
        }
        let manque = |a: &Arbre, types: &[&str]| a.faits(id, types).next().is_none();
        if manque(self.a, &["naissance", "bapteme"]) && let Some(f) = self.fait("naissance", &p.naissance, &p.nom)? {
            self.a.personnes[id].faits.insert(0, f);
        }
        let metier = p.metier.trim_matches(['.', ' ', '-', ';', '"']);
        if manque(self.a, &["metier", "diplome"]) && !["", "sans", "illettree", "neant"].contains(&plat(metier).as_str()) {
            let mut lettres = metier.chars();
            let premiere = lettres.next().map_or(String::new(), |c| c.to_lowercase().collect());
            let valeur = (premiere + lettres.as_str()).replace("echevin", "échevin").replace("Echevin", "échevin").replace("egliseur", "égliseur");
            let (_, libelle, etiquette) = *FAITS.iter().find(|f| f.0 == "metier").expect("genre connu");
            let f = Fait { genre: "metier".into(), libelle, etiquette, date: None, lieu: None, precision: None, valeur: Some(valeur), preuve: self.preuve(None) };
            let faits = &mut self.a.personnes[id].faits;
            let place = faits.iter().position(|f| f.genre == "deces").unwrap_or(faits.len());
            faits.insert(place, f);
        }
        if manque(self.a, &["deces", "inhumation"]) && let Some(f) = self.fait("deces", &p.deces, &p.nom)? {
            self.a.personnes[id].faits.push(f);
        }
        Ok(())
    }

    /// Les mariages, et les autres conjoints des personnes placées.
    fn unir(&mut self) -> Result<(), String> {
        let gens = self.gens;
        let mut cles: Vec<&String> = gens.keys().filter(|k| self.placee(k).is_some()).collect();
        cles.sort();
        for (cle, conjoint, dit) in cles.into_iter().flat_map(|k| gens[k].unions.iter().map(move |(c, d)| (k, c, d))) {
            let id = self.placee(cle).expect("placée");
            let autre = self.placee(conjoint).or_else(|| {
                let siens = self.a.unions.iter().filter(|u| u.epoux.contains(&id)).flat_map(|u| &u.epoux).filter(|e| **e != id);
                siens.filter(|e| !self.pris.contains(*e) && self.semblables(e, &gens[conjoint], conjoint)).cloned().next()
            });
            let autre = autre.unwrap_or_else(|| self.creer(conjoint));
            if autre == id || self.a.personnes[&autre].vivant {
                continue;
            }
            self.placer(conjoint, &autre);
            let couple = |u: &Union| u.epoux.contains(&id) && u.epoux.contains(&autre);
            let k = self.a.unions.iter().position(couple).unwrap_or_else(|| {
                let u = Union { id: format!("{}-{id}-x-{autre}", self.g.source), epoux: vec![id.clone(), autre.clone()], faits: vec![], preuve: None, enfants: vec![], origine: Origine::Releve };
                self.a.unions.push(u);
                self.a.unions.len() - 1
            });
            if !self.a.unions[k].faits.iter().any(|f| f.genre == "mariage") && let Some(f) = self.fait("mariage", dit, &gens[cle].nom)? {
                self.a.unions[k].faits.insert(0, f);
            }
        }
        let preuve = self.preuve(None);
        for u in self.a.unions.iter_mut().filter(|u| u.origine == Origine::Releve && u.faits.is_empty() && u.preuve.is_none()) {
            u.preuve = Some(preuve.clone());
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- les dates impossibles

/// Un relevé peut se contredire : une mère plus jeune que son enfant. La date en cause quitte la vie et devient une note.
///
/// La date qui gêne le plus part d'abord ; quand rien ne dit laquelle est fausse, toutes celles du relevé partent.
pub fn ecarter(a: &mut Arbre, aujourdhui: i64) -> Vec<String> {
    let mut remarques = vec![];
    loop {
        let du_releve = |e: &&Endroit| a.fait_a(e).is_some_and(|f| a.du_releve(&f.preuve));
        let fautes = controle::dates(a, aujourdhui);
        let mut combien: HashMap<&Endroit, usize> = HashMap::new();
        fautes.iter().flat_map(|f| &f.faits).filter(du_releve).for_each(|e| *combien.entry(e).or_default() += 1);
        let Some(&pire) = combien.values().max() else { return remarques };
        let choix: BTreeSet<Endroit> = if pire > 1 {
            combien.iter().filter(|(_, n)| **n == pire).map(|(e, _)| (*e).clone()).min().into_iter().collect()
        } else {
            fautes.iter().map(|f| f.faits.iter().filter(du_releve).cloned().collect::<BTreeSet<_>>()).find(|l| !l.is_empty()).unwrap_or_default()
        };
        let nommee = |m: &str| if a.personnes.contains_key(m) { a.nom(m) } else { m.to_string() };
        let raison = |e: &Endroit| {
            let f = fautes.iter().find(|f| f.faits.contains(e)).expect("comptée");
            let texte = f.texte.split(' ').map(nommee).collect::<Vec<_>>().join(" ");
            if a.personnes.contains_key(&f.qui) { format!("{} : {texte}", a.nom(&f.qui)) } else { texte }
        };
        // Du dernier au premier : les rangs des autres ne bougent pas.
        for (e, raison) in choix.iter().rev().map(|e| (e, raison(e))).collect::<Vec<_>>() {
            remarques.push(a.changer_en_note(e, &raison));
        }
    }
}
