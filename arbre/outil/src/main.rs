//! Vérifie arbre.yaml, puis en tire arbre.ged, arbre.html et CONTRADICTIONS.md.
//!
//!     cargo run --manifest-path arbre/outil/Cargo.toml                  vérifie et écrit les trois fichiers
//!     cargo run --manifest-path arbre/outil/Cargo.toml -- --controle    vérifie seulement, et dit s'ils sont à jour
//!     cargo run --manifest-path arbre/outil/Cargo.toml -- --fusion <plan.yaml> <page.html>    voir fusion.rs

use arbre::{controle, date, dessins::Dessins, fusion, gedcom, modele::Arbre, page};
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

fn lire(dossier: &Path, lieux: Option<&Path>) -> Result<Arbre, String> {
    let erreurs = match Arbre::lire(&texte(&dossier.join("arbre.yaml"))?, dossier.parent().unwrap_or(dossier)) {
        Ok(mut a) => match controle::controler(&a, date::aujourdhui()) {
            e if e.is_empty() => {
                if let Some(l) = lieux {
                    a.situer(&texte(l)?)?;
                }
                return Ok(a);
            }
            e => e,
        },
        Err(e) => e,
    };
    let liste: String = erreurs.iter().map(|e| format!("ERREUR {e}\n")).collect();
    Err(format!("{liste}{} erreur(s) : rien n'est écrit.", erreurs.len()))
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
    let a = lire(&dossier, None)?;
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
    let donnees = fusion::fusionner(plan, &dessins, |d, lieux| {
        let a = lire(d, lieux)?;
        println!("— {}", a.meta.titre);
        bilan(&a, &dessins);
        Ok(a)
    })?;
    std::fs::write(sortie, page::page(donnees, &dossier)?).map_err(|e| format!("{} : {e}", sortie.display()))?;
    println!("écrit : {}", sortie.display());
    Ok(())
}
