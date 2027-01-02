//! Vérifie arbre.yaml, puis en tire arbre.ged, arbre.html et CONTRADICTIONS.md.
//!
//!     cargo run --manifest-path arbre/outil/Cargo.toml                  vérifie et écrit les trois fichiers
//!     cargo run --manifest-path arbre/outil/Cargo.toml -- --controle    vérifie seulement, et dit s'ils sont à jour
//!     cargo run --manifest-path arbre/outil/Cargo.toml -- --fusion <plan.yaml> <page.html>    voir fusion.rs

use arbre::{controle, date, dessins::Dessins, fusion, gedcom, modele::Arbre, page, releve::{self, Greffe}};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let fait = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => construire(false),
        ["--controle"] => construire(true),
        ["--fusion", plan, sortie] => fusionner(Path::new(plan), Path::new(sortie)),
        _ => Err("Usage : arbre [--controle | --fusion <plan.yaml> <page.html>]".into()),
    };
    match fait {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Le dossier « arbre » du dépôt où l'on se trouve.
fn dossier() -> Result<PathBuf, String> {
    let ici = std::env::current_dir().map_err(|e| e.to_string())?;
    ici.ancestors().map(|d| d.join("arbre")).find(|d| d.join("arbre.yaml").is_file())
        .ok_or("arbre/arbre.yaml introuvable : lancer la commande depuis le dépôt.".into())
}

fn texte(chemin: &Path) -> Result<String, String> {
    std::fs::read_to_string(chemin).map_err(|e| format!("{} : {e}", chemin.display()))
}

/// Lit un arbre et le contrôle, y greffe ses relevés et ceux du plan, puis contrôle le tout.
fn lire(dossier: &Path, lieux: Option<&Path>, greffes: &[Greffe]) -> Result<Arbre, String> {
    let refuser = |erreurs: Vec<String>| {
        let liste: String = erreurs.iter().map(|e| format!("ERREUR {e}\n")).collect();
        if erreurs.is_empty() { Ok(()) } else { Err(format!("{liste}{} erreur(s) : rien n\x27est écrit.", erreurs.len())) }
    };
    let aujourdhui = date::aujourdhui();
    let mut a = Arbre::lire(&texte(&dossier.join("arbre.yaml"))?, dossier.parent().unwrap_or(dossier)).or_else(|e| refuser(e).map(|()| unreachable!()))?;
    refuser(controle::controler(&a, aujourdhui))?;
    if let Some(l) = lieux {
        a.situer(&texte(l)?)?;
    }
    let mut places = releve::Places::default();
    for g in a.releves.clone().iter().chain(greffes) {
        let bilan = releve::greffer(&mut a, g, &mut places)?;
        println!("Relevé {} : {} personnes ajoutées.", g.fichier.file_name().unwrap_or_default().display(), bilan.ajoutees);
        bilan.remarques.iter().for_each(|r| println!("  {r}"));
    }
    let ecartes = releve::ecarter(&mut a, aujourdhui);
    if !ecartes.is_empty() {
        println!("Dates impossibles des relevés, changées en notes : {}.", ecartes.len());
        ecartes.iter().for_each(|r| println!("  {r}"));
    }
    refuser(controle::controler(&a, aujourdhui))?;
    Ok(a)
}

fn bilan(a: &Arbre, dessins: &Dessins) {
    println!("{} personnes, {} unions, {} sources, {} contradictions ; {} groupe(s) de personnes reliées.",
        a.personnes.len(), a.unions.len(), a.sources.len(), a.contradictions.len(), a.groupes().len());
    let mut par_force: BTreeMap<u8, usize> = BTreeMap::new();
    for p in a.personnes.values().flat_map(|p| &p.parents).filter_map(|f| f.preuve.as_ref()) {
        *par_force.entry(p.score.certitude).or_default() += 1;
    }
    println!("Filiations : {}.", par_force.iter().rev().map(|(c, n)| format!("{n} à {c}/5")).collect::<Vec<_>>().join(", "));
    let perdus: Vec<&str> = a.lieux.values().filter(|l| l.position.is_none()).map(|l| l.nom.as_str()).collect();
    let metiers = a.personnes.values().flat_map(|p| &p.faits).filter(|f| f.genre == "metier" && dessins.du_fait(f).is_empty());
    let nus: BTreeSet<&str> = metiers.filter_map(|f| f.valeur.as_deref()).collect();
    for (quoi, liste) in [("Lieux sans position, absents des cartes", perdus), ("Métiers sans dessin", nus.into_iter().collect())] {
        if !liste.is_empty() {
            println!("{quoi} : {}.", liste.join(" ; "));
        }
    }
}

fn construire(controle_seul: bool) -> Result<(), String> {
    let dossier = dossier()?;
    let a = lire(&dossier, None, &[])?;
    let dessins = Dessins::lire(&texte(&dossier.join("dessins.yaml"))?)?;
    let sorties = [
        ("arbre.ged", gedcom::gedcom(&a)),
        ("arbre.html", page::page(page::donnees(&a, &dessins, &page::Decalage::default()), &dossier)?),
        ("CONTRADICTIONS.md", page::contradictions_md(&a)),
    ];
    bilan(&a, &dessins);
    if controle_seul {
        let vieux: Vec<&str> = sorties.iter().filter(|(n, t)| std::fs::read_to_string(dossier.join(n)).ok().as_ref() != Some(t)).map(|(n, _)| *n).collect();
        if !vieux.is_empty() {
            return Err(format!("À refaire : {}.", vieux.join(", ")));
        }
        println!("Les trois fichiers sont à jour.");
        return Ok(());
    }
    for (n, t) in sorties {
        std::fs::write(dossier.join(n), t).map_err(|e| format!("{n} : {e}"))?;
        println!("écrit : arbre/{n}");
    }
    Ok(())
}

fn fusionner(plan: &Path, sortie: &Path) -> Result<(), String> {
    let dossier = dossier()?;
    let dessins = Dessins::lire(&texte(&dossier.join("dessins.yaml"))?)?;
    let donnees = fusion::fusionner(plan, &dessins, |d, lieux, greffes| {
        let a = lire(d, lieux, greffes)?;
        println!("— {}", a.meta.titre);
        bilan(&a, &dessins);
        Ok(a)
    })?;
    std::fs::write(sortie, page::page(donnees, &dossier)?).map_err(|e| format!("{} : {e}", sortie.display()))?;
    println!("écrit : {}", sortie.display());
    Ok(())
}
