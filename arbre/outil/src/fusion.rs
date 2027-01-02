//! Plusieurs arbres dans une seule page. Chacun garde son dépôt, ses contrôles et sa personne de départ.
//!
//! Le plan est un fichier YAML, gardé hors de ce dépôt quand l'un des arbres est privé :
//!
//! ```yaml
//! titre: Arbre des familles A et B
//! arbres:
//!   - {nom: A, dossier: chemin/vers/a/arbre}
//!   - {nom: B, dossier: chemin/vers/b/arbre, lieux: positions-de-b.yaml,   # lieux : positions à ajouter
//!      releves: [{fichier: b.tsv, lieux: lieux-b.yaml, tete: une-personne, source: une-source}]}   # voir releve.rs
//! vivants:                       # le nom seul, dit par la famille : ni date, ni lieu, ni note
//!   - {id: "2:vivant-1", prenom: Anne, nom: B}      # déjà dans un arbre : reçoit son nom
//!   - {id: paul, prenom: Paul, nom: A}              # absent des deux arbres : ajouté
//! unions:                        # les personnes du 2e arbre portent le préfixe « 2: »
//!   - {epoux: [vivant-1, "2:vivant-1"], enfants: [paul]}
//! depart: {nom: Les deux familles, personnes: [paul]}   # où la page s'ouvre : des frères et sœurs, montrés ensemble
//! ```

use crate::dessins::Dessins;
use crate::modele::Arbre;
use crate::page::{Decalage, donnees};
use crate::releve::Greffe;
use crate::yaml::Noeud;
use serde_json::{Map, Value, json};
use std::path::Path;

/// `lire` : lit et contrôle l'arbre d'un dossier, avec des lieux et des relevés en plus.
pub fn fusionner(plan: &Path, dessins: &Dessins, lire: impl Fn(&Path, Option<&Path>, &[Greffe]) -> Result<Arbre, String>) -> Result<Map<String, Value>, String> {
    let ici = plan.parent().unwrap_or(Path::new("."));
    let n = Noeud::lire(&std::fs::read_to_string(plan).map_err(|e| format!("{} : {e}", plan.display()))?)?;
    let mut tout: Map<String, Value> = Map::new();
    let mut familles = vec![];
    let mut x = Decalage::default();
    for (k, a) in n.liste("arbres").iter().enumerate() {
        let dossier = ici.join(a.mot("dossier").ok_or("plan : un arbre sans dossier")?);
        let greffes = a.liste("releves").iter().map(|g| Greffe::lire(g, ici)).collect::<Result<Vec<_>, _>>()?;
        let arbre = lire(&dossier, a.mot("lieux").map(|l| ici.join(l)).as_deref(), &greffes)?;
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
    vivants(&n, &mut tout)?;
    for u in n.liste("unions") {
        unir(u, &mut tout)?;
    }
    if let Some(d) = n.get("depart") {
        let tous = d.mots("personnes");
        for i in &tous {
            connue(&tout, i)?;
        }
        let premier = tous.first().ok_or("plan : un départ sans personnes")?;
        let parents = |i: &String| tout["personnes"][i.as_str()]["par"].clone();
        if tous.iter().any(|i| parents(i) != parents(premier)) {
            return Err("plan : les personnes du départ doivent avoir les mêmes parents".into());
        }
        let (commun, depart) = (json!({"nom": d.mot("nom").ok_or("plan : un départ sans nom")?, "depart": premier, "ensemble": tous}), premier.as_str().into());
        tout.insert("commun".into(), commun);
        tout.insert("depart".into(), depart);
    }
    tout.insert("titre".into(), n.mot("titre").ok_or("plan : pas de titre")?.into());
    tout.insert("familles".into(), familles.into());
    Ok(tout)
}

fn connue(tout: &Map<String, Value>, i: &str) -> Result<(), String> {
    tout["personnes"].get(i).map(|_| ()).ok_or(format!("plan : personne inconnue « {i} »"))
}

/// Nomme les vivants que dit le plan, et ajoute ceux qui manquent. Rien d'autre que le nom n'est accepté.
fn vivants(n: &Noeud, tout: &mut Map<String, Value>) -> Result<(), String> {
    for v in n.liste("vivants") {
        let mot = |cle: &str| v.mot(cle).ok_or(format!("plan : une personne vivante sans {cle}"));
        let (i, prenom, nom) = (mot("id")?, mot("prenom")?, mot("nom")?);
        if let Some((cle, _)) = v.entrees().iter().find(|(cle, _)| !["id", "prenom", "nom"].contains(&cle.as_str())) {
            return Err(format!("plan : « {cle} » ne se dit pas d'une personne vivante ({i})"));
        }
        let p = tout["personnes"].as_object_mut().expect("table").entry(i.as_str()).or_insert(json!({"s": "", "vivant": 1}));
        if p.get("vivant").is_none() {
            return Err(format!("plan : « {i} » n'est pas une personne vivante"));
        }
        p["p"] = prenom.into();
        p["n"] = nom.into();
    }
    Ok(())
}

fn unir(u: &Noeud, tout: &mut Map<String, Value>) -> Result<(), String> {
    let (epoux, enfants) = (u.mots("epoux"), u.mots("enfants"));
    if epoux.len() != 2 {
        return Err("plan : une union s'écrit {epoux: [personne, personne], enfants: [...]}".into());
    }
    let rang = tout["unions"].as_array().map_or(0, Vec::len);
    for i in epoux.iter().chain(&enfants) {
        connue(tout, i)?;
    }
    for e in &epoux {
        let siennes = tout["ordre"].as_object_mut().expect("table").entry(e.as_str()).or_insert(json!([]));
        siennes.as_array_mut().expect("liste").push(rang.into());
    }
    for e in &enfants {
        let p = &mut tout["personnes"][e.as_str()];
        if p.get("par").is_some() {
            return Err(format!("plan : « {e} » a déjà des parents"));
        }
        p["par"] = json!([{"q": epoux}]);
        p["via"] = epoux[0].as_str().into();
    }
    tout["unions"].as_array_mut().expect("liste").push(json!({"e": epoux, "c": enfants}));
    Ok(())
}
