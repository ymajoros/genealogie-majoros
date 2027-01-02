//! Le contrôle attrape-t-il vraiment les fautes ? Une faute à la fois, dans un petit arbre juste.

use arbre::{controle, date::{self, Date}, dessins::Dessins, gedcom, modele::Arbre, page, releve::{self, Greffe}};
use std::path::Path;

const JUSTE: &str = r#"
meta: {titre: Essai, depart: vivant-1, jour: 2027-01-02, depot: https://exemple.test, branches: [{tete: pere, nom: Pères}]}
lieux:
  Liège: {nom: "Liège, Belgique", position: [50.63, 5.57]}
  Loin: {nom: "Loin (quelque part), Russie"}
sources:
  acte: {titre: Un acte, fiche: README.md, lien: https://exemple.test/acte}
  ligne: {titre: Un arbre en ligne, fiche: README.md}
personnes:
  - {id: vivant-1, vivant: oui, nom: Durand, prenom: Luc, sexe: M, parents: [{qui: [pere, mere], protege: oui}]}
  - id: pere
    nom: Durand
    prenom: Jean (Jan)
    sexe: M
    parents: [{qui: [aieul], source: acte, score: A 4/5, pourquoi: un seul acte}]
    faits:
      - {type: naissance, date: 1900-02-28, lieu: Liège, source: acte, score: A 5/5}
      - {type: metier, date: 1925, valeur: boulanger, source: acte, score: A 5/5}
      - {type: deces, date: avant 1980, source: acte, score: B 4/5}
  - {id: mere, nom: Petit, prenom: Anne, sexe: F, faits: [{type: naissance, date: vers 1905, source: acte, score: A 3/5}, {type: deces, date: 1990-12, lieu: Loin, source: acte, score: A 5/5}]}
  - {id: aieul, nom: Durand, prenom: Paul, sexe: M, faits: [{type: naissance, date: entre 1860 et 1865, source: acte, score: C 3/5}], notes: [{texte: Une piste, source: acte, score: E 2/5, voir: [mere]}]}
unions:
  - {id: u1, epoux: [pere, mere], faits: [{type: mariage, date: 1928-06-01, lieu: Liège, source: acte, score: A 5/5}]}
contradictions:
  - {sujet: Un jour, personnes: [pere], versions: [le 27, le 28], retenu: le 28, source: acte}
"#;

fn erreurs(texte: &str) -> Vec<String> {
    let racine = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    match Arbre::lire(texte, &racine) {
        Ok(a) => controle::controler(&a, date::jours(2027, 1, 2)),
        Err(e) => e,
    }
}

fn arbre() -> Arbre {
    Arbre::lire(JUSTE, &Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).expect("arbre juste")
}

#[test]
fn l_arbre_juste_passe() {
    assert_eq!(erreurs(JUSTE), Vec::<String>::new());
}

#[test]
fn chaque_faute_est_signalee() {
    for (avant, apres, attendu) in [
        ("score: A 4/5, pourquoi", "pourquoi", "pas de score"),
        ("A 4/5", "E 2/5", "trop faible"),
        ("A 4/5", "E 5/5", "plafond"),
        ("A 4/5", "A4", "mal écrit"),
        ("qui: [aieul], source: acte", "qui: [aieul], source: zzz", "source inconnue"),
        ("qui: [aieul], source: acte", "qui: [aieul]", "pas de source"),
        ("qui: [aieul]", "qui: [zzz]", "personne inconnue"),
        ("qui: [aieul]", "qui: [pere]", "cycle"),
        ("qui: [aieul]", "qui: [aieul, grand], protege: oui", "personne inconnue"),
        ("parents: [{qui: [aieul], ", "parents: [{protege: oui, qui: [aieul], ", "réservé aux personnes vivantes"),
        ("epoux: [pere, mere]", "epoux: [pere]", "deux personnes"),
        ("epoux: [pere, mere]", "epoux: [vivant-1, mere]", "ne se publie pas"),
        ("README.md", "zzz.md", "fiche introuvable"),
        ("lien: https:", "lien: http:", "https"),
        ("1900-02-28, lieu: Liège", "1900-02-28, lieu: Zzz", "lieu absent"),
        ("[50.63, 5.57]", "[50.63]", "position illisible"),
        ("[50.63, 5.57]", "[150.63, 5.57]", "position illisible"),
        ("[50.63, 5.57]", "[50.63, 5.57], position_probable: [50.63, 5.57]", "pas les deux"),
        ("1900-02-28", "1900-02-29", "date illisible"),
        ("1900-02-28", "28/02/1900", "date illisible"),
        ("1900-02-28", "2030", "dans le futur"),
        ("1900-02-28", "1850", "moins de 13 ans"),
        ("entre 1860 et 1865", "entre 1865 et 1860", "à l'envers"),
        ("date: 1925", "date: 1899", "avant la naissance"),
        ("date: 1925", "date: 1981", "après le décès"),
        ("1928-06-01", "1981-06-01", "après la mort"),
        ("prenom: Luc, ", "", "vont ensemble"),
        ("prenom: Luc, ", "prenom: Luc, notes: [a], ", "clé inconnue"),
        ("prenom: Luc, ", "prenom: Luc, faits: [{type: naissance, date: 1950}], ", "clé inconnue"),
        ("id: vivant-1", "id: luc", "« vivant-N »"),
        ("type: metier", "type: metié", "type de fait inconnu"),
        ("versions: [le 27, le 28]", "versions: [le 27]", "deux versions"),
        ("prenom: Anne, ", "prenom: Anne, prenom: Annie, ", "clé répétée"),
        ("id: mere,", "id: pere,", "en double"),
    ] {
        assert!(JUSTE.contains(avant), "le texte d'essai n'a plus « {avant} »");
        let e = erreurs(&JUSTE.replacen(avant, apres, 1));
        {
            assert!(e.iter().any(|x| x.contains(attendu)), "« {avant} » → « {apres} » : attendu « {attendu} », obtenu {e:?}");
        }
    }
}

#[test]
fn une_personne_peut_etre_en_vie() {
    let sans_deces = "  - {id: x, nom: X, prenom: Y, sexe: F, faits: [{type: naissance, date: 1940, source: acte, score: A 5/5}]}\nunions:";
    let e = erreurs(&JUSTE.replacen("unions:", sans_deces, 1));
    assert!(e.iter().any(|x| x.contains("peut être en vie")), "{e:?}");
    // Un mari de 1928 sans naissance ni décès connus est né au plus tard en 1914 : mort depuis longtemps.
    assert_eq!(erreurs(&JUSTE.replacen("unions:", &sans_deces.replace("1940", "1914"), 1)), Vec::<String>::new());
}

#[test]
fn les_dates_s_ecrivent_en_francais_et_en_gedcom() {
    for (texte, fr, ged, annee) in [
        ("1871-12-01", "1er décembre 1871", "1 DEC 1871", "1871"),
        ("vers 1837", "vers 1837", "ABT 1837", "v. 1837"),
        ("avant 1898-03-29", "avant le 29 mars 1898", "BEF 29 MAR 1898", "av. 1898"),
        ("après 1936-08", "après août 1936", "AFT AUG 1936", "ap. 1936"),
        ("entre 1877 et 1880-01-02", "entre 1877 et le 2 janvier 1880", "BET 1877 AND 2 JAN 1880", "1877/1880"),
    ] {
        let d = Date::lire(texte).expect(texte);
        assert_eq!((d.fr().as_str(), d.ged().as_str(), d.annee().as_str()), (fr, ged, annee));
    }
    for an in [1, 1600, 1899, 1900, 1917, 1970, 2000, 2027] {
        for jour in [date::jours(an, 1, 1), date::jours(an, 12, 31)] {
            assert_eq!(date::annee_du_jour(jour), an);
        }
    }
    assert_eq!(date::jours(1900, 3, 1) - date::jours(1900, 2, 28), 1);
    assert_eq!(date::jours(2000, 3, 1) - date::jours(2000, 2, 28), 2);
}

#[test]
fn rien_sur_les_vivants_sauf_le_nom() {
    let g = gedcom::gedcom(&arbre());
    let luc = g.split("\n0 ").find(|b| b.contains("Luc /Durand/")).expect("Luc");
    assert!(luc.contains("1 RESN privacy") && !luc.contains("DATE") && !luc.contains("PLAC") && !luc.contains("NOTE"));
    let d = page::donnees(&arbre(), &dessins(), &page::Decalage::default());
    let mut cles: Vec<&String> = d["personnes"]["vivant-1"].as_object().expect("Luc").keys().collect();
    cles.sort();
    assert_eq!(cles, ["gen", "n", "p", "par", "s", "sosa", "vivant"]);
}

#[test]
fn deux_arbres_dans_une_page_ne_se_melangent_pas() {
    let d = page::donnees(&arbre(), &dessins(), &page::Decalage { prefixe: "b:".into(), unions: 10, branches: 4 });
    let pere = &d["personnes"]["b:pere"];
    assert_eq!(pere["par"][0]["q"][0], "b:aieul");
    assert_eq!(pere["b"], 4);
    assert_eq!(pere["f"][0]["src"][0], "b:acte");
    assert_eq!(d["ordre"]["b:pere"][0], 10);
    assert!(d["lieux"].get(pere["f"][0]["c"].as_str().expect("lieu")).is_some());
}

#[test]
fn le_plan_nomme_les_vivants_et_rien_d_autre() {
    let fusion = |nom: &str, vivants: &str| {
        let plan = std::env::temp_dir().join(format!("arbre-{}-{nom}.yaml", std::process::id()));
        let debut = "titre: Deux\narbres: [{nom: A, dossier: a}, {nom: B, dossier: b}]\n";
        let fin = "unions: [{epoux: [vivant-1, \"2:vivant-1\"], enfants: [zoe, leo]}]\ndepart: {nom: Les deux, personnes: [zoe, leo]}\n";
        std::fs::write(&plan, format!("{debut}vivants: [{vivants}]\n{fin}")).expect("plan écrit");
        arbre::fusion::fusionner(&plan, &dessins(), |_, _, _| Ok(arbre()))
    };
    let zoe = "{id: zoe, prenom: Zoé, nom: Durand}, {id: leo, prenom: Léo, nom: Durand}";
    let d = fusion("juste", zoe).expect("plan juste");
    assert_eq!(d["personnes"]["zoe"], serde_json::json!({"s": "", "vivant": 1, "p": "Zoé", "n": "Durand", "par": [{"q": ["vivant-1", "2:vivant-1"]}], "via": "vivant-1"}));
    assert_eq!(d["depart"], "zoe");
    assert_eq!(d["commun"]["ensemble"], serde_json::json!(["zoe", "leo"]));
    let rang = d["ordre"]["2:vivant-1"][0].as_u64().expect("rang") as usize;
    assert_eq!(d["unions"][rang]["c"][0], "zoe");
    assert!(fusion("date", "{id: zoe, prenom: Zoé, nom: Durand, naissance: 2020}, {id: leo, prenom: Léo, nom: Durand}").is_err());
    assert!(fusion("mort", &format!("{zoe}, {{id: pere, prenom: Jean, nom: Durand}}")).is_err());
    assert!(fusion("inconnue", "").is_err());
}

fn dessins() -> Dessins {
    let fichier = Path::new(env!("CARGO_MANIFEST_DIR")).join("../dessins.yaml");
    Dessins::lire(&std::fs::read_to_string(fichier).expect("dessins.yaml")).expect("dessins justes")
}

#[test]
fn chaque_metier_a_son_dessin() {
    let d = dessins();
    for (metier, attendu) in [
        ("boulanger", "pain"),
        ("Tisserand (1850), puis boulanger (1886)", "metier-a-tisser pain"),
        ("professeur d'armes au 2e chasseurs à pied", "fleurets"),
        ("professeure d'histoire, journaliste, historienne", "toque journal livres"),
        ("marchand de bois et de charbon", "buches"),
        ("marchand brasseur", "chope"),
        ("marchand", "balance"),
        ("ouvrier tailleur", "ciseaux"),
        ("ouvrier", "outils"),
        ("mécanicien auto", "voiture"),
        ("lingère", "chemise"),
        ("maïeur, échevin et sergent", "mairie parchemin hallebarde"),
        ("astronaute", ""),
    ] {
        let texte = JUSTE.replacen("valeur: boulanger", &format!("valeur: \"{metier}\""), 1);
        let a = Arbre::lire(&texte, &Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).expect("arbre juste");
        assert_eq!(d.du_fait(&a.personnes["pere"].faits[1]).join(" "), attendu, "{metier}");
    }
}

/// Greffe un relevé sur la mère du petit arbre : ses lignes, avec des « | » à la place des tabulations.
fn greffe(nom: &str, lignes: &str) -> (Arbre, Vec<String>, Vec<String>) {
    let fichier = |fin: &str, texte: &str| {
        let f = std::env::temp_dir().join(format!("releve-{}-{nom}.{fin}", std::process::id()));
        std::fs::write(&f, texte).expect("fichier écrit");
        f
    };
    // Une ligne « P » a quinze colonnes.
    let pleines: String = lignes.lines().map(|l| l.replace('|', "\t") + &"\t".repeat(if l.starts_with('P') { 14 - l.matches('|').count() } else { 0 }) + "\n").collect();
    let lieux = "lieux:\n  Mons: {nom: \"Mons, Belgique\", position: [50.45, 3.95]}\ngraphies: {L!ège: Liège}\nprecises: {\"Mons, au moulin\": Mons}\n";
    let g = Greffe { fichier: fichier("tsv", &pleines), lieux: fichier("yaml", lieux), tete: "mere".into(), source: "ligne".into() };
    let mut a = arbre();
    let bilan = releve::greffer(&mut a, &g, &mut releve::Places::default()).expect("relevé juste");
    let ecartes = releve::ecarter(&mut a, date::jours(2027, 1, 2));
    assert_eq!(controle::controler(&a, date::jours(2027, 1, 2)), Vec::<String>::new());
    (a, bilan.remarques, ecartes)
}

#[test]
fn un_releve_ajoute_les_ancetres_qui_manquent() {
    let (a, remarques, ecartes) = greffe("juste", "\
P|1|F|petit/anne/|Anne PETIT|01/02/1906||M|durand/jean/|Jean DURAND|1928|||Loin|lingère
P|2|M|petit/luc/|Luc PETIT / PETY|31/12/1870|L!ège, 4000|F|le roy/marie/2|Marie LE ROY|05/1895|Mons, au moulin|avant 1940||Échevin.
U|F|zed/eve/|Eve ZED|1890|
P|3|F|le roy/marie/2|Marie LE ROY|||M|petit/luc/|Luc PETIT / PETY|05/1895|Mons, au moulin|||sans
P|6|M|le roy/?/|X LE ROY|1751 ou 1761|Ailleurs
");
    assert_eq!((remarques.len(), ecartes.len()), (0, 0));
    let mere = &a.personnes["mere"];
    // Ce que l'arbre sait déjà ne change pas ; le reste vient du relevé, sans score dans la page.
    assert_eq!(a.faits("mere", &["naissance"]).count(), 1);
    assert_eq!(a.faits("mere", &["metier"]).next().and_then(|f| f.valeur.as_deref()), Some("lingère"));
    assert_eq!(mere.parents[0].qui, ["ligne-petit-luc", "ligne-le-roy-marie-2"]);
    let pere = &a.personnes["ligne-petit-luc"];
    assert_eq!((pere.nom.as_deref(), &pere.autres_noms[..]), (Some("Petit"), &["Pety".to_string()][..]));
    assert_eq!(pere.faits.iter().map(|f| f.genre.as_str()).collect::<Vec<_>>(), ["naissance", "metier", "deces"]);
    assert_eq!(pere.faits[0].lieu.as_deref(), Some("Liège"));
    let (mariage, seconde) = (&a.unions[a.famille_de["mere"]], a.unions_de("ligne-petit-luc").len());
    assert_eq!((mariage.faits[0].lieu.as_deref(), mariage.faits[0].precision.as_deref(), seconde), (Some("Mons"), Some("« Mons, au moulin »"), 2));
    let aieul = a.parents("ligne-le-roy-marie-2").next().expect("père").0;
    assert_eq!((a.personnes[aieul].prenom.as_deref(), a.personnes[aieul].faits[0].date.as_ref().map(|d| d.fr()).as_deref()), (Some("?"), Some("entre 1751 et 1761")));
    let d = page::donnees(&a, &dessins(), &page::Decalage::default());
    assert!(d["personnes"]["mere"]["par"][0].get("s").is_none() && d["personnes"]["ligne-petit-luc"].get("force").is_none());
    assert!(gedcom::gedcom(&a).contains("1 NAME Luc /Petit/"));
}

#[test]
fn un_releve_ne_remplace_rien_et_ses_dates_impossibles_deviennent_des_notes() {
    let (a, _, ecartes) = greffe("dates", "P|1|F|petit/anne/|Anne PETIT\nP|3|F|le roy/marie/|Marie LE ROY|1900\n");
    assert_eq!(ecartes.len(), 1);
    let m = &a.personnes["ligne-le-roy-marie"];
    assert!(m.faits.is_empty() && m.notes[0].texte.contains("1900"));
    let autre = Greffe { fichier: "zzz.tsv".into(), lieux: "zzz.yaml".into(), tete: "vivant-1".into(), source: "acte".into() };
    assert!(releve::greffer(&mut arbre(), &autre, &mut releve::Places::default()).is_err());
}
