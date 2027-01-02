//! Les petits dessins de la page : dessins.yaml, et le choix du dessin de chaque fait.

use crate::modele::Fait;
use crate::yaml::Noeud;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

struct Metier {
    dessin: String,
    nom: String,
    mots: Vec<String>,
    vague: bool,
    svg: String,
}

pub struct Dessins {
    metiers: Vec<Metier>,
    faits: Vec<(String, String)>,
}

/// Minuscules, sans accents.
fn aplatir(t: &str) -> String {
    t.to_lowercase().chars().map(|c| match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        '’' => '\'',
        c => c,
    }).collect()
}

impl Dessins {
    pub fn lire(texte: &str) -> Result<Dessins, String> {
        let d = Noeud::lire(texte).map_err(|e| format!("dessins.yaml est illisible : {e}"))?;
        let metiers: Vec<Metier> = d.liste("metiers").iter().map(|m| {
            let exiger = |cle: &str| m.mot(cle).ok_or(format!("dessins.yaml : un métier sans « {cle} »"));
            let mots: Vec<String> = m.mots("mots").iter().map(|t| aplatir(t)).collect();
            Ok(Metier { dessin: exiger("dessin")?, nom: exiger("nom")?, mots, vague: m.mot("vague").is_some(), svg: exiger("svg")? })
        }).collect::<Result<_, String>>()?;
        let faits = d.get("faits").map_or(&[][..], Noeud::entrees).iter().filter_map(|(k, v)| Some((k.clone(), v.texte()?.into()))).collect();
        Ok(Dessins { metiers, faits })
    }

    /// Les dessins d'un métier, dans l'ordre du texte : « tisserand, puis boulanger » en a deux.
    fn du_metier(&self, valeur: &str) -> Vec<String> {
        let mut texte = aplatir(valeur);
        let mut mots: Vec<(&str, &Metier)> = self.metiers.iter().flat_map(|m| m.mots.iter().map(move |t| (t.as_str(), m))).collect();
        mots.sort_by_key(|(t, _)| std::cmp::Reverse(t.len()));
        let mut trouves: Vec<(usize, &Metier)> = vec![];
        for (mot, metier) in mots {
            while let Some(k) = texte.match_indices(mot).map(|(k, _)| k).find(|&k| !texte[..k].ends_with(char::is_alphanumeric)) {
                trouves.push((k, metier));
                texte.replace_range(k..k + mot.len(), &" ".repeat(mot.len()));
            }
        }
        if trouves.iter().any(|(_, m)| !m.vague) {
            trouves.retain(|(_, m)| !m.vague);
        }
        trouves.sort_by_key(|(k, _)| *k);
        let mut vus = BTreeSet::new();
        trouves.into_iter().filter(|(_, m)| vus.insert(&m.dessin)).map(|(_, m)| m.dessin.clone()).collect()
    }

    pub fn du_fait(&self, f: &Fait) -> Vec<String> {
        let metier = match (f.genre.as_str(), &f.valeur) {
            ("metier" | "diplome", Some(v)) => self.du_metier(v),
            _ => vec![],
        };
        let general = || self.faits.iter().filter(|(k, _)| *k == f.genre).map(|(k, _)| k.clone()).collect();
        if metier.is_empty() { general() } else { metier }
    }

    /// Ceux que la page utilise : {clé: {t: nom, d: svg}}. Un métier porte aussi son rang, pour la galerie.
    pub fn choisis(&self, cles: &BTreeSet<String>) -> Map<String, Value> {
        let metiers = self.metiers.iter().enumerate().map(|(k, m)| (m.dessin.clone(), json!({"t": m.nom, "d": m.svg, "r": k})));
        let faits = self.faits.iter().map(|(k, svg)| (k.clone(), json!({"d": svg})));
        metiers.chain(faits).filter(|(k, _)| cles.contains(k)).collect()
    }
}
