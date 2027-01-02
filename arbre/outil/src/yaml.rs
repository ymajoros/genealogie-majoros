//! Lecture du YAML. Tout y est du texte (1871-12 reste 1871-12), et une clé répétée est une erreur.

use yaml_rust2::parser::{Event, MarkedEventReceiver, Parser};
use yaml_rust2::scanner::Marker;

#[derive(Debug, Clone)]
pub enum Noeud {
    Texte(String),
    Liste(Vec<Noeud>),
    Table(Vec<(String, Noeud)>),
}

impl Noeud {
    pub fn lire(texte: &str) -> Result<Noeud, String> {
        let mut r = Recepteur::default();
        Parser::new_from_str(texte).load(&mut r, false).map_err(|e| e.to_string())?;
        match (r.erreur, r.fini) {
            (Some(e), _) => Err(e),
            (None, Some(n)) => Ok(n),
            (None, None) => Err("fichier vide".into()),
        }
    }

    pub fn get(&self, cle: &str) -> Option<&Noeud> {
        self.entrees().iter().find(|(c, _)| c == cle).map(|(_, v)| v)
    }

    pub fn entrees(&self) -> &[(String, Noeud)] {
        if let Noeud::Table(t) = self { t } else { &[] }
    }

    /// « source: a » et « source: [a, b] » se lisent de la même façon ; une clé absente donne une liste vide.
    pub fn liste(&self, cle: &str) -> &[Noeud] {
        match self.get(cle) {
            None => &[],
            Some(Noeud::Liste(l)) => l,
            Some(seul) => std::slice::from_ref(seul),
        }
    }

    pub fn texte(&self) -> Option<&str> {
        if let Noeud::Texte(t) = self { Some(t) } else { None }
    }

    /// Un texte non vide.
    pub fn mot(&self, cle: &str) -> Option<String> {
        self.get(cle)?.texte().filter(|t| !t.is_empty()).map(String::from)
    }

    pub fn mots(&self, cle: &str) -> Vec<String> {
        self.liste(cle).iter().filter_map(|n| n.texte()).map(String::from).collect()
    }
}

enum Ouvert {
    Liste(Vec<Noeud>),
    Table(Vec<(String, Noeud)>, Option<String>),
}

#[derive(Default)]
struct Recepteur {
    pile: Vec<Ouvert>,
    fini: Option<Noeud>,
    erreur: Option<String>,
}

impl Recepteur {
    fn refuser(&mut self, ou: Marker, quoi: String) {
        self.erreur.get_or_insert(format!("ligne {} : {quoi}", ou.line()));
    }

    fn poser(&mut self, n: Noeud, ou: Marker) {
        let mut refus = None;
        match self.pile.last_mut() {
            None => self.fini = Some(n),
            Some(Ouvert::Liste(l)) => l.push(n),
            Some(Ouvert::Table(t, attente)) => match (attente.take(), n) {
                (Some(cle), n) => t.push((cle, n)),
                (None, Noeud::Texte(cle)) if t.iter().any(|(c, _)| *c == cle) => refus = Some(format!("clé répétée : {cle}")),
                (None, Noeud::Texte(cle)) => *attente = Some(cle),
                (None, _) => refus = Some("une clé doit être un texte".into()),
            },
        }
        if let Some(quoi) = refus {
            self.refuser(ou, quoi);
        }
    }
}

impl MarkedEventReceiver for Recepteur {
    fn on_event(&mut self, evenement: Event, ou: Marker) {
        if self.erreur.is_some() {
            return;
        }
        match evenement {
            Event::Scalar(t, ..) => self.poser(Noeud::Texte(t), ou),
            Event::SequenceStart(..) => self.pile.push(Ouvert::Liste(vec![])),
            Event::MappingStart(..) => self.pile.push(Ouvert::Table(vec![], None)),
            Event::SequenceEnd | Event::MappingEnd => {
                let n = match self.pile.pop() {
                    Some(Ouvert::Liste(l)) => Noeud::Liste(l),
                    Some(Ouvert::Table(t, _)) => Noeud::Table(t),
                    None => return,
                };
                self.poser(n, ou);
            }
            Event::Alias(_) => self.refuser(ou, "les alias YAML ne sont pas acceptés".into()),
            _ => {}
        }
    }
}
