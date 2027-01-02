//! Plusieurs arbres dans une seule page. Chacun garde son dépôt, ses contrôles et sa personne de départ.
//!
//! Le plan est un fichier YAML, gardé hors de ce dépôt quand l'un des arbres est privé :
//!
//! ```yaml
//! titre: Arbre des familles A et B
//! arbres:
//!   - {nom: A, dossier: chemin/vers/a/arbre}
//!   - {nom: B, dossier: chemin/vers/b/arbre, lieux: positions-de-b.yaml}   # lieux : positions à ajouter
//! unions:
//!   - [vivant-1, "2:vivant-1"]   # les personnes du 2e arbre portent le préfixe « 2: »
//! ```

use crate::dessins::Dessins;
use crate::modele::Arbre;
use crate::page::{Decalage, donnees};
use crate::yaml::Noeud;
use serde_json::{Map, Value, json};
use std::path::Path;

/// `lire` : lit et contrôle l'arbre d'un dossier, avec des lieux en plus.
pub fn fusionner(plan: &Path, dessins: &Dessins, lire: impl Fn(&Path, Option<&Path>) -> Result<Arbre, String>) -> Result<Map<String, Value>, String> {
    let ici = plan.parent().unwrap_or(Path::new("."));
    let n = Noeud::lire(&std::fs::read_to_string(plan).map_err(|e| format!("{} : {e}", plan.display()))?)?;
    let mut tout: Map<String, Value> = Map::new();
    let mut familles = vec![];
    let mut x = Decalage::default();
    for (k, a) in n.liste("arbres").iter().enumerate() {
        let dossier = ici.join(a.mot("dossier").ok_or("plan : un arbre sans dossier")?);
        let arbre = lire(&dossier, a.mot("lieux").map(|l| ici.join(l)).as_deref())?;
        if k > 0 {
            x.prefixe = format!("{}:", k + 1);
        }
        let d = donnees(&arbre, dessins, &x);
        familles.push(json!({"nom": a.mot("nom"), "depart": d["depart"], "depot": d["depot"], "branches": [x.branches, arbre.meta.branches.len()]}));
        x.unions += arbre.unions.len();
        x.branches += arbre.meta.branches.len();
        for (cle, v) in d {
            match (tout.get_mut(&cle), v) {
                (Some(Value::Object(avant)), Value::Object(v)) => avant.extend(v),
                (Some(Value::Array(avant)), Value::Array(v)) => avant.extend(v),
                (Some(_), _) => {} // titre, départ, jour, dépôt : ceux du premier arbre
                (None, v) => { tout.insert(cle, v); }
            }
        }
    }
    for u in n.liste("unions") {
        let Noeud::Liste(l) = u else { return Err("plan : une union s'écrit [personne, personne]".into()) };
        let epoux: Vec<&str> = l.iter().filter_map(Noeud::texte).collect();
        let rang = tout["unions"].as_array().map_or(0, Vec::len);
        for e in &epoux {
            if tout["personnes"].get(e).is_none() {
                return Err(format!("plan : personne inconnue « {e} »"));
            }
            let siennes = tout["ordre"].as_object_mut().expect("table").entry(*e).or_insert(json!([]));
            siennes.as_array_mut().expect("liste").push(rang.into());
        }
        tout["unions"].as_array_mut().expect("liste").push(json!({"e": epoux, "c": []}));
    }
    tout.insert("titre".into(), n.mot("titre").ok_or("plan : pas de titre")?.into());
    tout.insert("familles".into(), familles.into());
    Ok(tout)
}
