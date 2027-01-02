//! Fabrique fond-de-carte.json, le fond des cartes de la page. À relancer seulement pour changer ce fond.
//!
//!     cargo run --manifest-path arbre/outil/Cargo.toml --release --features fond --bin fond-de-carte -- <dossier des téléchargements>
//!
//! Terres, frontières, fleuves et pays : Natural Earth (domaine public). Villes : GeoNames (CC BY 4.0).
//! Ce qui manque dans le dossier est téléchargé avec curl.
//!
//! Coordonnées : x = longitude, y = latitude de Mercator en degrés, au millième. Chaque tracé est une suite d'écarts
//! écrite en caractères, comme les « encoded polylines » de Google ; modele.html la relit.

use arbre::{page::projeter, yaml::Noeud};
use serde_json::{Value, json};
use shapefile::{Shape, dbase::FieldValue, record::polygon::GenericPolygon};
use std::collections::HashMap;
use std::error::Error;
use std::io::{Cursor, Read};
use std::path::Path;

type Resultat<T> = Result<T, Box<dyn Error>>;
type Point = (f64, f64);
type Ligne = Vec<Point>;
type Fiche = HashMap<String, FieldValue>;

/// L'Europe en détail : au-delà, le fond du monde suffit. Ouest, sud, est, nord.
const DETAIL: [f64; 4] = [-6., 42., 29., 58.5];
/// En degrés : autour d'un lieu de l'arbre, on garde aussi les petites villes et les petites rivières.
const AUTOUR: f64 = 0.7;
/// Villes que Natural Earth n'a pas et que GeoNames donne dans une autre langue.
const FRANCAIS: [(&str, &str); 14] = [
    ("Mechelen", "Malines"), ("Leuven", "Louvain"), ("Sint-Truiden", "Saint-Trond"), ("Tongeren", "Tongres"), ("Halle", "Hal"),
    ("Vilvoorde", "Vilvorde"), ("Aalst", "Alost"), ("Dendermonde", "Termonde"), ("Geraardsbergen", "Grammont"),
    ("Tienen", "Tirlemont"), ("Aachen", "Aix-la-Chapelle"), ("Lier", "Lierre"), ("Ronse", "Renaix"), ("Brussels", "Bruxelles"),
];

fn archive(dossier: &Path, url: &str) -> Resultat<zip::ZipArchive<Cursor<Vec<u8>>>> {
    let fichier = dossier.join(url.rsplit('/').next().unwrap_or(url));
    if !fichier.exists() {
        let ok = std::process::Command::new("curl").args(["-fsSL", "-o"]).arg(&fichier).arg(url).status()?.success();
        if !ok {
            return Err(format!("téléchargement impossible : {url}").into());
        }
    }
    Ok(zip::ZipArchive::new(Cursor::new(std::fs::read(fichier)?))?)
}

fn extraire(z: &mut zip::ZipArchive<Cursor<Vec<u8>>>, nom: &str) -> Resultat<Cursor<Vec<u8>>> {
    let mut v = vec![];
    z.by_name(nom)?.read_to_end(&mut v)?;
    Ok(Cursor::new(v))
}

/// Une couche de Natural Earth : les suites de points de chaque forme, et sa fiche.
fn couche(dossier: &Path, theme: &str, nom: &str) -> Resultat<Vec<(Vec<Ligne>, Fiche)>> {
    let mut z = archive(dossier, &format!("https://naciscdn.org/naturalearth/{}/{theme}/{nom}.zip", &nom[3..6]))?;
    let formes = shapefile::ShapeReader::new(extraire(&mut z, &format!("{nom}.shp"))?)?;
    let fiches = shapefile::dbase::Reader::new(extraire(&mut z, &format!("{nom}.dbf"))?)?;
    fn contours<P: Copy>(p: &GenericPolygon<P>, lire: impl Fn(P) -> Point) -> Vec<Ligne> {
        p.rings().iter().map(|r| r.points().iter().map(|p| lire(*p)).collect()).collect()
    }
    shapefile::Reader::new(formes, fiches).iter_shapes_and_records().map(|r| {
        let (forme, fiche) = r?;
        let lignes = match &forme {
            Shape::Polygon(p) => contours(p, |p| (p.x, p.y)),
            Shape::PolygonZ(p) => contours(p, |p| (p.x, p.y)),
            Shape::Polyline(l) => l.parts().iter().map(|l| l.iter().map(|p| (p.x, p.y)).collect()).collect(),
            Shape::PolylineZ(l) => l.parts().iter().map(|l| l.iter().map(|p| (p.x, p.y)).collect()).collect(),
            Shape::Point(p) => vec![vec![(p.x, p.y)]],
            Shape::NullShape => vec![],
            autre => return Err(format!("{nom} : forme inattendue, {}", autre.shapetype()).into()),
        };
        Ok((lignes, fiche.into_iter().map(|(k, v)| (k.to_uppercase(), v)).collect()))
    }).collect()
}

fn nombre(f: &Fiche, cle: &str) -> f64 {
    match f.get(cle) {
        Some(FieldValue::Numeric(Some(n))) => *n,
        Some(FieldValue::Integer(n)) => f64::from(*n),
        Some(FieldValue::Float(Some(n))) => f64::from(*n),
        Some(FieldValue::Double(n)) => *n,
        _ => f64::NAN,
    }
}

fn mot(f: &Fiche, cle: &str) -> String {
    match f.get(cle) {
        Some(FieldValue::Character(Some(t))) => t.trim_matches(['\0', ' ']).to_string(),
        _ => String::new(),
    }
}

// ---------------------------------------------------------------- géométrie

fn ecart(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn aire(l: &[Point]) -> f64 {
    l.windows(2).map(|p| p[0].0 * p[1].1 - p[1].0 * p[0].1).sum::<f64>().abs() / 2.
}

fn dedans(p: Point) -> bool {
    p.0 >= DETAIL[0] && p.1 >= DETAIL[1] && p.0 <= DETAIL[2] && p.1 <= DETAIL[3]
}

/// Le contour gardé d'un côté puis de l'autre du cadre (Sutherland-Hodgman). Les bords en trop suivent le cadre.
fn rogner_contour(l: &[Point]) -> Ligne {
    let mut l = l.to_vec();
    for (k, borne) in DETAIL.into_iter().enumerate() {
        let axe = |p: Point| if k % 2 == 0 { p.0 } else { p.1 };
        let garde = |p: Point| if k < 2 { axe(p) >= borne } else { axe(p) <= borne };
        let mut suite = vec![];
        for (a, b) in l.iter().copied().zip(l.iter().copied().cycle().skip(1)).take(l.len()) {
            let t = (borne - axe(a)) / (axe(b) - axe(a));
            let passage = (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
            if garde(a) {
                suite.push(a);
            }
            if garde(a) != garde(b) {
                suite.push(passage);
            }
        }
        l = suite;
    }
    l.extend(l.first().copied());
    l
}

/// Les morceaux d'une ligne dont les points conviennent. Un point de plus à chaque bout évite les trous au bord.
fn rogner_ligne(l: &[Point], convient: impl Fn(Point) -> bool) -> Vec<Ligne> {
    let mut morceaux: Vec<Ligne> = vec![];
    let mut ouvert = false;
    for p in l.windows(2) {
        if convient(p[0]) || convient(p[1]) {
            if !ouvert {
                morceaux.push(vec![p[0]]);
            }
            morceaux.last_mut().expect("morceau ouvert").push(p[1]);
            ouvert = true;
        } else {
            ouvert = false;
        }
    }
    morceaux
}

/// Met bout à bout les lignes qui se touchent, pour des tirets réguliers ; s'arrête aux carrefours.
fn relier(lignes: Vec<Ligne>) -> Vec<Ligne> {
    let cle = |p: Point| (p.0.to_bits(), p.1.to_bits());
    let mut bouts: HashMap<(u64, u64), Vec<usize>> = HashMap::new();
    for (k, l) in lignes.iter().enumerate().filter(|(_, l)| l.len() > 1) {
        bouts.entry(cle(l[0])).or_default().push(k);
        bouts.entry(cle(l[l.len() - 1])).or_default().push(k);
    }
    let mut restantes: Vec<Option<Ligne>> = lignes.into_iter().map(|l| (l.len() > 1).then_some(l)).collect();
    let mut sortie = vec![];
    for k in 0..restantes.len() {
        let Some(mut l) = restantes[k].take() else { continue };
        for _ in 0..2 {
            while let [a, b] = bouts[&cle(l[l.len() - 1])][..] {
                let Some(mut suite) = restantes[a].take().or_else(|| restantes[b].take()) else { break };
                if suite[0] != l[l.len() - 1] {
                    suite.reverse();
                }
                l.extend(suite.into_iter().skip(1));
            }
            l.reverse();
        }
        sortie.push(l);
    }
    sortie
}

/// Douglas-Peucker : enlève les points à moins de `tolerance` degrés du tracé.
fn simplifier(l: &[Point], tolerance: f64) -> Ligne {
    let [a, .., b] = l else { return l.to_vec() };
    let loin = |p: Point| {
        let d = ecart(*a, *b);
        if d == 0. { ecart(p, *a) } else { ((b.0 - a.0) * (a.1 - p.1) - (a.0 - p.0) * (b.1 - a.1)).abs() / d }
    };
    let (k, d) = l.iter().enumerate().map(|(k, p)| (k, loin(*p))).fold((0, 0.), |m, x| if x.1 > m.1 { x } else { m });
    if d <= tolerance {
        return vec![*a, *b];
    }
    let mut debut = simplifier(&l[..=k], tolerance);
    debut.extend(&simplifier(&l[k..], tolerance)[1..]);
    debut
}

fn coder(points: &[(i64, i64)]) -> String {
    let (mut texte, mut avant) = (String::new(), (0, 0));
    for &p in points {
        for ecart in [p.0 - avant.0, p.1 - avant.1] {
            let mut v = if ecart < 0 { !(ecart << 1) } else { ecart << 1 };
            while v >= 32 {
                texte.push(((32 | v & 31) as u8 + 63) as char);
                v >>= 5;
            }
            texte.push((v as u8 + 63) as char);
        }
        avant = p;
    }
    texte
}

fn tracer(lignes: &[Ligne], tolerance: f64) -> Vec<String> {
    lignes.iter().filter_map(|l| {
        let mut points: Vec<(i64, i64)> = simplifier(l, tolerance).into_iter().map(|(lon, lat)| projeter(lon, lat)).collect();
        points.dedup();
        (points.len() > 1).then(|| coder(&points))
    }).collect()
}

fn toutes(formes: Vec<(Vec<Ligne>, Fiche)>) -> Vec<Ligne> {
    formes.into_iter().flat_map(|(l, _)| l).collect()
}

// ---------------------------------------------------------------- villes

fn villes(dossier: &Path, pres: impl Fn(Point) -> bool) -> Resultat<Vec<Value>> {
    let connues = couche(dossier, "cultural", "ne_10m_populated_places")?;
    let texte = extraire(&mut archive(dossier, "https://download.geonames.org/export/dump/cities15000.zip")?, "cities15000.txt")?;
    let mut garde: Vec<(String, i64, i64, i64)> = vec![];
    for ligne in std::str::from_utf8(texte.get_ref())?.lines() {
        let f: Vec<&str> = ligne.split('\t').collect();
        let (nom, code, habitants) = (f[1], f[7], f[14].parse::<i64>()?);
        let p = (f[5].parse()?, f[4].parse()?);
        let seuil = if pres(p) { 30_000 } else if dedans(p) { 200_000 } else { 2_500_000 };
        if code == "PPLX" || habitants < seuil && code != "PPLC" { // PPLX : un quartier ; PPLC : une capitale
            continue;
        }
        // Le nom français est dans Natural Earth : mêmes initiales, ou même grande ville au même endroit.
        let francais = FRANCAIS.iter().find(|(n, _)| *n == nom).map(|(_, n)| n.to_string());
        let debut: String = nom.chars().take(3).collect();
        let proche = || connues.iter().map(|(_, v)| (ecart(p, (nombre(v, "LONGITUDE"), nombre(v, "LATITUDE"))), v))
            .filter(|(d, v)| {
                let part = habitants as f64 / nombre(v, "POP_MIN").max(1.);
                *d < 0.15 && !mot(v, "NAME_FR").is_empty()
                    && (mot(v, "NAMEASCII").starts_with(&debut) || habitants > 200_000 && part > 0.5 && part < 2.)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, v)| mot(v, "NAME_FR"));
        let (x, y) = projeter(p.0, p.1);
        garde.push((francais.or_else(proche).unwrap_or(nom.into()), x, y, habitants / 1000));
    }
    garde.sort_by_key(|v| -v.3);
    let mut tri: Vec<(String, i64, i64, i64)> = vec![];
    for v in garde { // une grande ville et son arrondissement portent parfois le même nom
        if !tri.iter().any(|w| v.0 == w.0 && (v.1 - w.1).abs() + (v.2 - w.2).abs() < 1000) {
            tri.push(v);
        }
    }
    Ok(tri.into_iter().map(|(n, x, y, h)| json!([n, x, y, h])).collect())
}

fn main() -> Resultat<()> {
    let telechargements = std::env::args().nth(1).ok_or("Usage : fond-de-carte <dossier des téléchargements>")?;
    let dossier = Path::new(&telechargements);
    std::fs::create_dir_all(dossier)?;
    let donnees = Noeud::lire(&std::fs::read_to_string("arbre/arbre.yaml")?)?;
    let positions: Vec<Point> = donnees.get("lieux").map_or(&[][..], Noeud::entrees).iter().filter_map(|(_, l)| {
        let p = l.get("position").or_else(|| l.get("position_probable"))?;
        let Noeud::Liste(p) = p else { return None };
        Some((p.get(1)?.texte()?.parse().ok()?, p.first()?.texte()?.parse().ok()?))
    }).collect();
    let pres = |p: Point| positions.iter().any(|q| ecart(p, *q) < AUTOUR);

    let mut monde = toutes(couche(dossier, "physical", "ne_50m_land")?);
    monde.retain(|l| aire(l) > 0.25);
    let mut europe: Vec<Ligne> = toutes(couche(dossier, "physical", "ne_10m_land")?).iter().map(|l| rogner_contour(l)).collect();
    europe.retain(|l| aire(l) > 0.002);
    let (mut fleuves, mut rivieres) = (vec![], vec![]);
    for nom in ["ne_10m_rivers_lake_centerlines", "ne_10m_rivers_europe"] {
        for (lignes, f) in couche(dossier, "physical", nom)? {
            for l in lignes {
                if nombre(&f, "SCALERANK") <= 6. { fleuves.extend(rogner_ligne(&l, dedans)) } else { rivieres.extend(rogner_ligne(&l, pres)) }
            }
        }
    }
    let frontieres = |nom: &str| couche(dossier, "cultural", nom).map(toutes);
    let proches = frontieres("ne_10m_admin_0_boundary_lines_land")?.iter().flat_map(|l| rogner_ligne(l, dedans)).collect();
    let pays: Vec<Value> = couche(dossier, "cultural", "ne_10m_admin_0_countries")?.iter().map(|(_, f)| f)
        .filter(|f| nombre(f, "LABELRANK") <= 6.)
        .map(|f| {
            let (x, y) = projeter(nombre(f, "LABEL_X"), nombre(f, "LABEL_Y"));
            json!([mot(f, "NAME_FR"), x, y, nombre(f, "LABELRANK") as i64])
        }).collect();
    let (coin, oppose) = (projeter(DETAIL[0], DETAIL[1]), projeter(DETAIL[2], DETAIL[3]));
    let fond = json!({
        "cadre": [coin.0, coin.1, oppose.0, oppose.1],
        "monde": {"terre": tracer(&monde, 0.1), "frontiere": tracer(&relier(frontieres("ne_50m_admin_0_boundary_lines_land")?), 0.1)},
        "europe": {
            "terre": tracer(&europe, 0.008), "frontiere": tracer(&relier(proches), 0.003),
            "fleuve": tracer(&relier(fleuves), 0.008), "riviere": tracer(&relier(rivieres), 0.003),
        },
        "pays": pays, "villes": villes(dossier, pres)?,
    });
    let texte = format!("{fond}\n");
    std::fs::write("arbre/fond-de-carte.json", &texte)?;
    println!("fond-de-carte.json : {} Ko, {} pays, {} villes", texte.len() / 1024, pays.len(), fond["villes"].as_array().map_or(0, Vec::len));
    Ok(())
}
