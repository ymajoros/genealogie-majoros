//! Les dates de arbre.yaml : « 1871-12-24 », « 1871-12 », « 1871 », « vers … », « avant … », « après … »,
//! « entre … et … ». Les jours se comptent depuis le 1er janvier 1970.

const MOIS: [&str; 12] = [
    "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre",
];
const MOIS_GED: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];

/// Une date sûre, ou rien quand elle manque : elle se range à la fin.
pub const SANS_DATE: i64 = i64::MAX;

pub fn jours(an: i64, mois: i64, jour: i64) -> i64 {
    let a = if mois <= 2 { an - 1 } else { an };
    let ere = a.div_euclid(400);
    let (reste, m) = (a - ere * 400, (mois + 9) % 12);
    ere * 146097 + reste * 365 + reste / 4 - reste / 100 + (153 * m + 2) / 5 + jour - 1 - 719468
}

pub fn annee_du_jour(jour: i64) -> i64 {
    let mut an = 1970 + jour.div_euclid(365) - 2; // un peu trop tôt, puis on avance
    while jours(an + 1, 1, 1) <= jour {
        an += 1;
    }
    an
}

pub fn aujourdhui() -> i64 {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    (s / 86400) as i64
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sens {
    Exact,
    Vers,
    Avant,
    Apres,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Partie {
    an: i64,
    mois: Option<i64>,
    jour: Option<i64>,
}

impl Partie {
    fn lire(t: &str) -> Option<Partie> {
        let morceaux: Vec<&str> = t.split('-').collect();
        let juste = morceaux.len() <= 3
            && morceaux.iter().enumerate().all(|(k, m)| m.len() == if k == 0 { 4 } else { 2 } && m.bytes().all(|b| b.is_ascii_digit()));
        let lire = |k: usize| morceaux.get(k).and_then(|m| m.parse().ok());
        let p = Partie { an: lire(0)?, mois: lire(1), jour: lire(2) };
        let existe = p.an > 0
            && p.mois.is_none_or(|m| (1..=12).contains(&m))
            && p.jour.is_none_or(|j| j >= 1 && j <= Partie { jour: None, ..p }.bornes().1 - Partie { jour: None, ..p }.bornes().0 + 1);
        (juste && existe).then_some(p)
    }

    /// Premier et dernier jour possibles.
    fn bornes(self) -> (i64, i64) {
        match (self.mois, self.jour) {
            (Some(m), Some(j)) => (jours(self.an, m, j), jours(self.an, m, j)),
            (Some(m), None) => (jours(self.an, m, 1), jours(self.an + m / 12, m % 12 + 1, 1) - 1),
            _ => (jours(self.an, 1, 1), jours(self.an, 12, 31)),
        }
    }

    fn fr(self, article: bool) -> String {
        let Some(m) = self.mois else { return format!("{:04}", self.an) };
        let mois = format!("{} {:04}", MOIS[m as usize - 1], self.an);
        let Some(j) = self.jour else { return mois };
        let numero = if j == 1 { "1er".to_string() } else { j.to_string() };
        format!("{}{numero} {mois}", if article { "le " } else { "" })
    }

    fn ged(self) -> String {
        let mut t = self.jour.map_or(String::new(), |j| format!("{j} "));
        if let Some(m) = self.mois {
            t += MOIS_GED[m as usize - 1];
            t += " ";
        }
        format!("{t}{:04}", self.an)
    }
}

#[derive(Debug, Clone)]
pub struct Date {
    pub texte: String,
    sens: Sens,
    debut: Partie,
    fin: Option<Partie>,
}

impl Date {
    pub fn lire(texte: &str) -> Result<Date, String> {
        let illisible = || format!("date illisible : {texte}");
        if let Some((a, b)) = texte.strip_prefix("entre ").and_then(|t| t.split_once(" et ")) {
            let (debut, fin) = (Partie::lire(a).ok_or_else(illisible)?, Partie::lire(b).ok_or_else(illisible)?);
            if debut.bornes().0 > fin.bornes().1 {
                return Err(format!("intervalle à l'envers : {texte}"));
            }
            return Ok(Date { texte: texte.into(), sens: Sens::Exact, debut, fin: Some(fin) });
        }
        let (sens, jour) = [("vers ", Sens::Vers), ("avant ", Sens::Avant), ("après ", Sens::Apres)]
            .into_iter()
            .find_map(|(mot, sens)| Some((sens, texte.strip_prefix(mot)?)))
            .unwrap_or((Sens::Exact, texte));
        Ok(Date { texte: texte.into(), sens, debut: Partie::lire(jour).ok_or_else(illisible)?, fin: None })
    }

    /// (au plus tôt, au plus tard) ; None d'un côté si la date est ouverte.
    pub fn intervalle(&self) -> (Option<i64>, Option<i64>) {
        let (a, b) = self.debut.bornes();
        if let Some(fin) = self.fin {
            return (Some(a), Some(fin.bornes().1));
        }
        match self.sens {
            Sens::Exact => (Some(a), Some(b)),
            Sens::Avant => (None, Some(b)),
            Sens::Apres => (Some(a), None),
            Sens::Vers => {
                let marge = if self.debut.mois.is_none() { 366 * 3 } else { 366 };
                (Some(a - marge), Some(b + marge))
            }
        }
    }

    /// Le milieu de la date, pour trier.
    pub fn milieu(&self) -> i64 {
        match self.intervalle() {
            (Some(a), Some(b)) => a + (b - a) / 2,
            (a, b) => a.or(b).unwrap_or(SANS_DATE),
        }
    }

    pub fn fr(&self) -> String {
        if let Some(fin) = self.fin {
            return format!("entre {} et {}", self.debut.fr(true), fin.fr(true));
        }
        match self.sens {
            Sens::Exact => self.debut.fr(false),
            Sens::Vers => format!("vers {}", self.debut.fr(true)),
            Sens::Avant => format!("avant {}", self.debut.fr(true)),
            Sens::Apres => format!("après {}", self.debut.fr(true)),
        }
    }

    pub fn ged(&self) -> String {
        if let Some(fin) = self.fin {
            return format!("BET {} AND {}", self.debut.ged(), fin.ged());
        }
        let mot = match self.sens {
            Sens::Exact => "",
            Sens::Vers => "ABT ",
            Sens::Avant => "BEF ",
            Sens::Apres => "AFT ",
        };
        mot.to_string() + &self.debut.ged()
    }

    /// La première et la dernière année que dit la date ; rien si elle est ouverte (« avant », « après »).
    pub fn annees(&self) -> Option<(i64, i64)> {
        (!matches!(self.sens, Sens::Avant | Sens::Apres)).then(|| (self.debut.an, self.fin.unwrap_or(self.debut).an))
    }

    /// Forme courte pour les cases : 1871, v. 1837, av. 1898, ap. 1936.
    pub fn annee(&self) -> String {
        let mot = match (self.sens, self.fin) {
            (_, Some(fin)) if fin.an != self.debut.an => return format!("{:04}/{:04}", self.debut.an, fin.an),
            (Sens::Vers, _) => "v. ",
            (Sens::Avant, _) => "av. ",
            (Sens::Apres, _) => "ap. ",
            _ => "",
        };
        format!("{mot}{:04}", self.debut.an)
    }
}
