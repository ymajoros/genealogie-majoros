#!/usr/bin/env python3
"""Vérifie arbre.yaml, puis en tire arbre.ged, arbre.html et CONTRADICTIONS.md.

    python3 arbre/construire.py              vérifie et écrit les trois fichiers
    python3 arbre/construire.py --controle   vérifie seulement, et dit si les fichiers sont à jour

Une seule dépendance : PyYAML.
"""
import datetime
import json
import re
import sys
from collections import Counter, deque
from pathlib import Path
from urllib.parse import quote

import yaml

ICI = Path(__file__).resolve().parent
RACINE = ICI.parent

# ---------------------------------------------------------------- vocabulaire

FAITS = {  # type de fait -> (libellé, étiquette GEDCOM)
    "naissance": ("Naissance", "BIRT"),
    "bapteme": ("Baptême", "BAPM"),
    "deces": ("Décès", "DEAT"),
    "inhumation": ("Inhumation", "BURI"),
    "metier": ("Métier", "OCCU"),
    "domicile": ("Domicile", "RESI"),
    "diplome": ("Diplôme", "GRAD"),
    "immigration": ("Immigration", "IMMI"),
    "nom": ("Changement de nom", "EVEN"),
    "religion": ("Religion", "EVEN"),
    "deportation": ("Déportation", "EVEN"),
}
FAITS_UNION = {"mariage": ("Mariage", "MARR"), "divorce": ("Divorce", "DIV")}

CLES_PERSONNE = {"id", "nom", "prenom", "sexe", "autres_noms", "vivant", "parents", "liens", "faits", "notes",
                 "mort_presumee"}
CLES_VIVANT = {"id", "vivant", "nom", "prenom", "sexe", "parents"}
CLES_PARENTS = {"qui", "source", "score", "pourquoi", "protege"}
CLES_LIEN = {"a", "lien", "source", "score", "pourquoi"}
CLES_FAIT = {"type", "date", "lieu", "precision", "valeur", "source", "score", "pourquoi"}
CLES_NOTE = {"texte", "source", "score", "pourquoi", "voir"}
CLES_UNION = {"id", "epoux", "faits", "source", "score", "pourquoi"}
CLES_SOURCE = {"titre", "fiche", "lien"}
CLES_CONTRADICTION = {"sujet", "personnes", "versions", "retenu", "source"}

PLAFOND = {"A": 5, "B": 5, "C": 4, "D": 4, "E": 2}  # au plus, toutes sources réunies
SEUIL_LIEN = 3  # en dessous, une hypothèse reste une note
SEUIL_FAIT = 2
DUREE_DE_VIE = 110  # au-delà, une personne sans décès connu n'est plus vivante

MOIS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre",
        "novembre", "décembre"]
MOIS_GED = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"]


# ---------------------------------------------------------------- lecture

class Lecteur(yaml.BaseLoader):
    """Tout est lu comme du texte (1871-12 reste 1871-12) et une clé répétée est une erreur."""


def _dictionnaire(lecteur, noeud):
    cles = [lecteur.construct_object(c, deep=True) for c, _ in noeud.value]
    for cle, n in Counter(cles).items():
        if n > 1:
            raise yaml.constructor.ConstructorError(None, None, f"clé répétée : {cle}", noeud.start_mark)
    return {lecteur.construct_object(c, deep=True): lecteur.construct_object(v, deep=True) for c, v in noeud.value}


Lecteur.add_constructor(yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, _dictionnaire)


def lire(chemin):
    with open(chemin, encoding="utf-8") as f:
        return yaml.load(f, Lecteur)


def liste(x):
    """« source: a » et « source: [a, b] » se lisent de la même façon."""
    return [] if x is None else x if isinstance(x, list) else [x]


# ---------------------------------------------------------------- dates

_JOUR = r"\d{4}(?:-\d{2}(?:-\d{2})?)?"
_DATE = re.compile(rf"^(?:(vers|avant|après) )?({_JOUR})$|^entre ({_JOUR}) et ({_JOUR})$")


def _bornes(s):
    """Premier et dernier jour possibles de « 1871 », « 1871-12 » ou « 1871-12-24 »."""
    m = [int(x) for x in s.split("-")]
    if len(m) == 3:
        j = datetime.date(*m)
        return j, j
    if len(m) == 2:
        fin = datetime.date(m[0] + m[1] // 12, m[1] % 12 + 1, 1) - datetime.timedelta(days=1)
        return datetime.date(m[0], m[1], 1), fin
    return datetime.date(m[0], 1, 1), datetime.date(m[0], 12, 31)


def intervalle(s):
    """(au plus tôt, au plus tard) ; None d'un côté si la date est ouverte. ValueError si illisible."""
    m = _DATE.match(s)
    if not m:
        raise ValueError(f"date illisible : {s}")
    mot, jour, debut, fin = m.groups()
    if debut:
        a, b = _bornes(debut)[0], _bornes(fin)[1]
        if a > b:
            raise ValueError(f"intervalle à l'envers : {s}")
        return a, b
    a, b = _bornes(jour)
    if mot == "vers":
        marge = datetime.timedelta(days=366 * 3 if len(jour) == 4 else 366)
        return a - marge, b + marge
    if mot == "avant":
        return None, b
    if mot == "après":
        return a, None
    return a, b


def _jour_fr(s, article=False):
    m = s.split("-")
    if len(m) == 1:
        return s
    texte = f"{MOIS[int(m[1]) - 1]} {m[0]}"
    if len(m) == 3:
        texte = ("1er" if int(m[2]) == 1 else str(int(m[2]))) + " " + texte
        return "le " + texte if article else texte
    return texte


def date_fr(s):
    mot, jour, debut, fin = _DATE.match(s).groups()
    if debut:
        return f"entre {_jour_fr(debut, True)} et {_jour_fr(fin, True)}"
    return f"{mot} {_jour_fr(jour, True)}" if mot else _jour_fr(jour)


def _jour_ged(s):
    m = s.split("-")
    return " ".join(([str(int(m[2]))] if len(m) == 3 else []) + ([MOIS_GED[int(m[1]) - 1]] if len(m) > 1 else [])
                    + [m[0]])


def date_ged(s):
    mot, jour, debut, fin = _DATE.match(s).groups()
    if debut:
        return f"BET {_jour_ged(debut)} AND {_jour_ged(fin)}"
    return {"vers": "ABT ", "avant": "BEF ", "après": "AFT ", None: ""}[mot] + _jour_ged(jour)


def annee(s):
    """Forme courte pour les cartes : 1871, v. 1837, av. 1898, ap. 1936."""
    mot, jour, debut, fin = _DATE.match(s).groups()
    if debut:
        return f"{debut[:4]}/{fin[:4]}" if debut[:4] != fin[:4] else debut[:4]
    return {"vers": "v. ", "avant": "av. ", "après": "ap. ", None: ""}[mot] + jour[:4]


def _pour_trier(faits):
    """Le milieu de la première date d'une liste de faits. Une date fausse se range à la fin : controler() la signale."""
    for f in faits:
        if "date" in f:
            try:
                a, b = intervalle(f["date"])
            except ValueError:
                break
            return a + (b - a) / 2 if a and b else a or b
    return datetime.date.max


# ---------------------------------------------------------------- modèle

class Arbre:
    def __init__(self, donnees):
        self.d = donnees
        self.meta = donnees.get("meta", {})
        self.lieux = donnees.get("lieux", {})
        self.sources = donnees.get("sources", {})
        self.personnes = {p["id"]: p for p in donnees.get("personnes", []) if "id" in p}
        self.contradictions = donnees.get("contradictions", [])
        self.unions = [dict(u) for u in donnees.get("unions", [])]
        self._familles()

    def parents(self, i):
        """Les parents d'une personne : [(id du parent, filiation), ...]."""
        return [(q, f) for f in liste(self.personnes[i].get("parents")) for q in liste(f.get("qui"))]

    def faits(self, i, *types):
        return [f for f in liste(self.personnes[i].get("faits")) if f.get("type") in types]

    def _familles(self):
        """Range chaque enfant dans l'union de ses parents ; en crée une quand arbre.yaml n'en dit rien."""
        par_couple = {}
        for u in self.unions:
            u["enfants"] = []
            par_couple.setdefault(frozenset(liste(u.get("epoux"))), u)
        self.famille_de = {}
        for i in self.personnes:
            couple = [q for q, _ in self.parents(i)]
            if not couple:
                continue
            u = par_couple.get(frozenset(couple))
            if u is None:
                u = {"id": "f-" + "-x-".join(couple), "epoux": couple, "enfants": [], "deduite": True}
                par_couple[frozenset(couple)] = u
                self.unions.append(u)
            u["enfants"].append(i)
            self.famille_de[i] = u
        for u in self.unions:
            u["enfants"].sort(key=self.rang)
        self.unions_de = {i: [] for i in self.personnes}
        for u in self.unions:
            for e in u["epoux"]:
                if e in self.unions_de:
                    self.unions_de[e].append(u)
        for us in self.unions_de.values():
            us.sort(key=self._rang_union)

    def rang(self, i):
        """Clé de tri par naissance ; sans date, à la fin."""
        return _pour_trier(self.faits(i, "naissance", "bapteme")), i

    def _rang_union(self, u):
        mariage = _pour_trier([f for f in liste(u.get("faits")) if f.get("type") == "mariage"])
        if mariage == datetime.date.max and u["enfants"]:  # sans date de mariage, le premier enfant
            mariage = self.rang(u["enfants"][0])[0]
        return mariage, u["id"]

    def nom(self, i):
        p = self.personnes[i]
        if p.get("vivant") and not p.get("nom"):
            return "Vivant"
        return " ".join(x for x in (p.get("prenom"), p.get("nom")) if x and x != "?")

    # ---- place de chacun par rapport à la personne de départ

    def ascendance(self):
        """{ancêtre: (génération, numéro Sosa, certitude du maillon le plus faible, ce maillon)}."""
        depart = self.meta["depart"]
        vus = {depart: (0, 1, None, None)}
        file = deque([depart])
        while file:
            i = file.popleft()
            gen, sosa, force, maillon = vus[i]
            for q, f in self.parents(i):
                s = None if f.get("protege") else certitude(f["score"])
                faible = s is not None and (force is None or s < force)
                nouveau = (gen + 1, 2 * sosa + (self.personnes[q].get("sexe") == "F"),
                           s if faible else force, (i, q) if faible else maillon)
                if q not in vus:
                    vus[q] = nouveau
                    file.append(q)
        return vus

    def parente(self):
        """Parents de sang hors ancêtres : {id: (ancêtre commun, certitude, maillon le plus faible)}."""
        asc = self.ascendance()
        meilleur = {}
        for a, (gen, _, force, maillon) in sorted(asc.items(), key=lambda x: x[1][0]):
            file = deque([(a, force, maillon)])
            while file:
                i, s0, m0 = file.popleft()
                for u in self.unions_de[i]:
                    for e in u["enfants"]:
                        f = next(f for q, f in self.parents(e) if q == i)
                        s = None if f.get("protege") else certitude(f["score"])
                        faible = s is not None and (s0 is None or s < s0)
                        s1, m1 = (s, (e, i)) if faible else (s0, m0)
                        if e in asc or (e in meilleur and (meilleur[e][1] or 9) >= (s1 or 9)):
                            continue
                        meilleur[e] = (a, s1, m1)
                        file.append((e, s1, m1))
        return meilleur

    def voisins(self, pistes=False):
        """Graphe des liens affichés (filiations, unions, liens) ; avec les pistes des notes si demandé."""
        v = {i: set() for i in self.personnes}

        def relier(a, b):
            v[a].add(b)
            v[b].add(a)
        for i, p in self.personnes.items():
            for q, _ in self.parents(i):
                relier(i, q)
            for l in liste(p.get("liens")):
                relier(i, l["a"])
            if pistes:
                for n in liste(p.get("notes")):
                    for j in liste(n.get("voir")) if isinstance(n, dict) else []:
                        relier(i, j)
        for u in self.unions:
            for a in u["epoux"]:
                for b in u["epoux"]:
                    if a != b:
                        relier(a, b)
        return v

    def groupes(self):
        """Les ensembles de personnes reliées entre elles ; le premier contient la personne de départ."""
        v, reste, sortie = self.voisins(), dict.fromkeys(self.personnes), []
        depart = self.meta["depart"]
        while reste:
            debut = depart if depart in reste else next(iter(reste))
            vus, file = {debut}, deque([debut])
            while file:
                for j in v[file.popleft()]:
                    if j not in vus:
                        vus.add(j)
                        file.append(j)
            sortie.append([i for i in self.personnes if i in vus])
            for i in vus:
                reste.pop(i, None)
        return sortie

    def branches(self):
        """{id: rang de la branche} : la tête de branche la plus proche."""
        v = self.voisins(pistes=True)
        tetes = [b["tete"] for b in liste(self.meta.get("branches"))]
        rang = {t: k for k, t in enumerate(tetes)}
        file = deque(tetes)
        while file:
            i = file.popleft()
            for j in v[i]:
                if j not in rang and not self.personnes[j].get("vivant"):
                    rang[j] = rang[i]
                    file.append(j)
        return rang


def certitude(score):
    return int(score[2])


def qualite(score):
    return score[0]


# ---------------------------------------------------------------- contrôle

def controler(a, racine=RACINE, aujourdhui=None):
    """Renvoie la liste des erreurs, vide si tout va bien."""
    aujourdhui = aujourdhui or datetime.date.today()
    err = []
    connus = a.personnes

    def cles(objet, permises, ou):
        for k in objet:
            if k not in permises:
                err.append(f"{ou} : clé inconnue « {k} »")

    def sources(objet, ou, obligatoire=True):
        ss = liste(objet.get("source"))
        if obligatoire and not ss:
            err.append(f"{ou} : pas de source")
        for s in ss:
            if s not in a.sources:
                err.append(f"{ou} : source inconnue « {s} »")

    def score(objet, ou, seuil):
        s = objet.get("score")
        if s is None:
            err.append(f"{ou} : pas de score")
        elif not re.fullmatch(r"[A-E] [0-5]/5", s):
            err.append(f"{ou} : score mal écrit « {s} » (attendu : « A 5/5 »)")
        elif certitude(s) > PLAFOND[qualite(s)]:
            err.append(f"{ou} : {s} dépasse le plafond de la qualité {qualite(s)} ({PLAFOND[qualite(s)]}/5)")
        elif certitude(s) < seuil:
            err.append(f"{ou} : {s} est trop faible ; une hypothèse sous {seuil}/5 s'écrit dans les notes")

    def personne(i, ou):
        if i not in connus:
            err.append(f"{ou} : personne inconnue « {i} »")
            return False
        return True

    def fait(f, types, ou):
        cles(f, CLES_FAIT, ou)
        if f.get("type") not in types:
            err.append(f"{ou} : type de fait inconnu « {f.get('type')} »")
        ou = f"{ou}, {f.get('type')}"
        sources(f, ou)
        score(f, ou, SEUIL_FAIT)
        if "lieu" in f and f["lieu"] not in a.lieux:
            err.append(f"{ou} : lieu absent de la table « {f['lieu']} »")
        if "date" in f:
            try:
                debut, fin = intervalle(f["date"])
                if debut and debut > aujourdhui:
                    err.append(f"{ou} : date dans le futur {f['date']}")
            except ValueError as e:
                err.append(f"{ou} : {e}")

    # --- forme de chaque objet
    for nom, n in Counter(p.get("id") for p in a.d.get("personnes", [])).items():
        if nom is None or n > 1:
            err.append(f"personne sans identifiant ou en double : « {nom} »")
    for nom, n in Counter(u.get("id") for u in a.d.get("unions", [])).items():
        if nom is None or n > 1:
            err.append(f"union sans identifiant ou en double : « {nom} »")
    for k, s in a.sources.items():
        cles(s, CLES_SOURCE, f"source {k}")
        if not s.get("titre"):
            err.append(f"source {k} : pas de titre")
        if not s.get("fiche"):
            err.append(f"source {k} : pas de fiche du dépôt")
        elif not (racine / s["fiche"]).is_file():
            err.append(f"source {k} : fiche introuvable « {s['fiche']} »")
        if "lien" in s and not s["lien"].startswith("https://"):
            err.append(f"source {k} : lien qui n'est pas en https « {s['lien']} »")
    for cle in ("depart",):
        personne(a.meta.get(cle), f"meta, {cle}")
    for b in liste(a.meta.get("branches")):
        personne(b.get("tete"), "meta, branches")

    for i, p in connus.items():
        if p.get("vivant"):
            # Dépôt public : d'une personne vivante, le nom seul, et un identifiant qui ne dit rien.
            cles(p, CLES_VIVANT, f"{i} (personne vivante)")
            if bool(p.get("nom")) != bool(p.get("prenom")):
                err.append(f"{i} : le nom et le prénom d'une personne vivante vont ensemble, ou pas du tout")
            if not re.fullmatch(r"vivant-\d+", i):
                err.append(f"{i} : l'identifiant d'une personne vivante est « vivant-N »")
        else:
            cles(p, CLES_PERSONNE, i)
            for k in ("nom", "prenom"):
                if not p.get(k):
                    err.append(f"{i} : pas de {k} (« ? » s'il est inconnu)")
            if p.get("sexe") not in ("M", "F"):
                err.append(f"{i} : sexe à remplir (M ou F)")
        for f in liste(p.get("parents")):
            ou = f"filiation de {i}"
            cles(f, CLES_PARENTS, ou)
            for q in liste(f.get("qui")):
                personne(q, ou)
            if not liste(f.get("qui")):
                err.append(f"{ou} : aucun parent nommé")
            if f.get("protege"):
                if not p.get("vivant"):
                    err.append(f"{ou} : « protege » est réservé aux personnes vivantes, il faut un score")
            else:
                sources(f, ou)
                score(f, ou, SEUIL_LIEN)
        for l in liste(p.get("liens")):
            ou = f"lien de {i}"
            cles(l, CLES_LIEN, ou)
            personne(l.get("a"), ou)
            sources(l, ou)
            score(l, ou, SEUIL_LIEN)
        for f in liste(p.get("faits")):
            fait(f, FAITS, i)
        for n in liste(p.get("notes")):
            if isinstance(n, dict):
                cles(n, CLES_NOTE, f"note de {i}")
                sources(n, f"note de {i}")
                score(n, f"note de {i}", 1)
                for j in liste(n.get("voir")):
                    personne(j, f"note de {i}")
    for u in a.d.get("unions", []):
        ou = f"union {u.get('id')}"
        cles(u, CLES_UNION, ou)
        if len(liste(u.get("epoux"))) != 2:
            err.append(f"{ou} : il faut deux personnes")
        for e in liste(u.get("epoux")):
            if personne(e, ou) and connus[e].get("vivant"):
                err.append(f"{ou} : {e} est une personne vivante, son union ne se publie pas")
        for f in liste(u.get("faits")):
            fait(f, FAITS_UNION, ou)
        if "score" in u or not u.get("faits"):
            sources(u, ou)
            score(u, ou, SEUIL_LIEN)
    for c in a.contradictions:
        ou = f"contradiction « {c.get('sujet')} »"
        cles(c, CLES_CONTRADICTION, ou)
        for i in liste(c.get("personnes")):
            personne(i, ou)
        sources(c, ou)
        if len(liste(c.get("versions"))) < 2 or not c.get("retenu"):
            err.append(f"{ou} : il faut au moins deux versions, et ce que l'arbre retient")
    if err:
        return err  # la suite suppose des données bien formées

    # --- une union sans score propre doit tenir par une date sûre ou par un enfant commun
    for u in a.unions:
        if u.get("deduite") or "score" in u:
            continue
        if not any(certitude(f["score"]) >= SEUIL_LIEN for f in u["faits"]) and not u["enfants"]:
            err.append(f"union {u['id']} : sous {SEUIL_LIEN}/5 et sans enfant commun, elle doit rester une note")

    # --- filiations : un père, une mère, pas de cycle
    for i in connus:
        ps = [q for q, _ in a.parents(i)]
        for s, mot in (("M", "pères"), ("F", "mères")):
            if sum(connus[q].get("sexe") == s for q in ps) > 1:
                err.append(f"filiation de {i} : deux {mot}")
        if len(set(ps)) != len(ps):
            err.append(f"filiation de {i} : parent cité deux fois")
    etat = {}

    def visiter(i, chemin):
        if etat.get(i) == "fini":
            return
        if i in chemin:
            err.append("cycle : " + " → ".join(chemin[chemin.index(i):] + [i]))
            return
        for q, _ in a.parents(i):
            visiter(q, chemin + [i])
        etat[i] = "fini"
    for i in connus:
        visiter(i, [])
    if err:
        return err

    err += _dates(a)
    err += _vie_privee(a, aujourdhui)
    return err


def _dates(a):
    """Les dates se tiennent : aucune borne possible ne doit contredire l'ordre d'une vie."""
    err = []
    an = datetime.timedelta(days=365.25)

    def bornes(i, *types):
        for f in a.faits(i, *types):
            if "date" in f:
                return intervalle(f["date"])
        return None, None
    nes = {i: bornes(i, "naissance", "bapteme") for i in a.personnes}
    morts = {i: bornes(i, "deces") for i in a.personnes}

    def apres(tot, tard, marge=datetime.timedelta()):
        """Vrai si « tot » est certainement plus tard que « tard » + marge."""
        return tot is not None and tard is not None and tot > tard + marge

    for i, p in a.personnes.items():
        for f in liste(p.get("faits")):
            if "date" not in f:
                continue
            d = intervalle(f["date"])
            if f["type"] != "naissance" and apres(nes[i][0], d[1]):
                err.append(f"{i} : {f['type']} {f['date']} avant la naissance")
            if f["type"] not in ("deces", "inhumation") and apres(d[0], morts[i][1]):
                err.append(f"{i} : {f['type']} {f['date']} après le décès")
        if apres(morts[i][0], nes[i][1], 112 * an):
            err.append(f"{i} : plus de 112 ans à son décès")
        for q, _ in a.parents(i):
            mere = a.personnes[q].get("sexe") == "F"
            if nes[i][1] and nes[q][0] and nes[i][1] < nes[q][0] + 13 * an:
                err.append(f"{i} : {q} aurait moins de 13 ans à sa naissance")
            if apres(nes[i][0], nes[q][1], (55 if mere else 85) * an):
                err.append(f"{i} : {q} serait trop âgé{'e' if mere else ''} à sa naissance")
            # Un père peut mourir avant la naissance, pas une mère.
            if apres(nes[i][0], morts[q][1], datetime.timedelta(days=0 if mere else 300)):
                err.append(f"{i} : naissance après la mort de {q}")
    for u in a.unions:
        mariage = None
        for f in liste(u.get("faits")):
            if "date" not in f:
                continue
            d = intervalle(f["date"])
            for e in u["epoux"]:
                if d[1] and nes[e][0] and d[1] < nes[e][0] + 13 * an:
                    err.append(f"union {u['id']} : {e} aurait moins de 13 ans au {f['type']}")
                if apres(d[0], morts[e][1]):
                    err.append(f"union {u['id']} : {f['type']} après la mort de {e}")
            if f["type"] == "mariage":
                mariage = d
            elif mariage and apres(mariage[0], d[1]):
                err.append(f"union {u['id']} : divorce avant le mariage")
    return err


def _vie_privee(a, aujourdhui):
    """Toute personne nommée doit être morte, ou née il y a plus de DUREE_DE_VIE ans."""
    limite = aujourdhui.year - DUREE_DE_VIE
    nee = {}  # année de naissance au plus tard

    def baisser(i, an):
        if an is not None and an < nee.get(i, 9999):
            nee[i] = an
            return True
        return False
    for i, p in a.personnes.items():
        for f in liste(p.get("faits")):
            if "date" in f and (fin := intervalle(f["date"])[1]):
                baisser(i, fin.year if f["type"] not in ("metier", "diplome") else fin.year - 14)
    for u in a.unions:
        for f in liste(u.get("faits")):
            if "date" in f and (fin := intervalle(f["date"])[1]):
                for e in u["epoux"]:
                    baisser(e, fin.year - 14)
    change = True
    while change:  # un parent a au moins 13 ans de plus que son enfant
        change = False
        for i in a.personnes:
            for q, _ in a.parents(i):
                change |= i in nee and baisser(q, nee[i] - 13)
    err = []
    for i, p in a.personnes.items():
        if p.get("vivant") or p.get("mort_presumee") or a.faits(i, "deces", "inhumation"):
            continue
        if nee.get(i, 9999) > limite:
            quand = f"née au plus tard en {nee[i]}" if i in nee else "sans aucune date"
            err.append(f"{i} : sans décès connu et {quand} ; elle peut être en vie. Écrire « vivant: oui » sans date "
                       f"ni lieu, ou « mort_presumee: <raison> »")
    return err


# ---------------------------------------------------------------- GEDCOM

def quay(score):
    """QUAY du GEDCOM : 3 = preuve directe, 2 = seconde main, 1 = douteux, 0 = non fiable."""
    q, c = qualite(score), certitude(score)
    if c <= 1:
        return 0
    if c == 2 or q == "E":
        return 1
    return 3 if c == 5 and q in "AB" else 2


class Gedcom:
    LONGUEUR = 200  # la norme permet 255 caractères par ligne

    def __init__(self, a):
        self.a = a
        self.lignes = []
        self.ind = {i: f"@I{n}@" for n, i in enumerate(a.personnes, 1)}
        self.fam = {u["id"]: f"@F{n}@" for n, u in enumerate(a.unions, 1)}
        self.src = {s: f"@S{n}@" for n, s in enumerate(a.sources, 1)}

    def l(self, niveau, etiquette, valeur=""):
        """Écrit une ligne ; coupe les textes longs en CONC, jamais à côté d'une espace."""
        valeur = str(valeur)
        if not valeur.startswith("@") or " " in valeur:
            valeur = valeur.replace("@", "@@")
        morceaux = []
        while len(valeur) > self.LONGUEUR:
            n = self.LONGUEUR
            while n > 1 and (valeur[n - 1] == " " or valeur[n] == " " or valeur[n - 1:n + 1] == "@@"):
                n -= 1
            morceaux.append(valeur[:n])
            valeur = valeur[n:]
        morceaux.append(valeur)
        self.lignes.append(f"{niveau} {etiquette} {morceaux[0]}".rstrip())
        for m in morceaux[1:]:
            self.lignes.append(f"{niveau + 1} CONC {m}")

    def citations(self, niveau, objet, page=None):
        for s in liste(objet.get("source")):
            self.l(niveau, "SOUR", self.src[s])
            if page:
                self.l(niveau + 1, "PAGE", page)
            self.l(niveau + 1, "NOTE", explication(objet))
            self.l(niveau + 1, "QUAY", quay(objet["score"]))

    def fait(self, f, libelle, etiquette):
        valeur = f.get("valeur", "")
        if etiquette == "OCCU":
            self.l(1, "OCCU", valeur)
        elif etiquette == "DEAT" and "date" not in f and "lieu" not in f:
            self.l(1, "DEAT", "Y")
        else:
            self.l(1, etiquette)
            if etiquette == "EVEN":
                self.l(2, "TYPE", libelle)
        if "date" in f:
            self.l(2, "DATE", date_ged(f["date"]))
        if "lieu" in f:
            self.l(2, "PLAC", self.a.lieux[f["lieu"]])
        reste = [f["precision"]] if "precision" in f else []
        if valeur and etiquette != "OCCU":
            reste.append(valeur)
        if reste:
            self.l(2, "NOTE", " ; ".join(reste))
        self.citations(2, f)

    def personne(self, i, p):
        a = self.a
        self.l(0, self.ind[i], "INDI")
        if p.get("vivant"):
            self.l(1, "RESN", "privacy")
            if p.get("nom"):
                self.l(1, "NAME", f"{p['prenom']} /{p['nom']}/")
                self.l(2, "GIVN", p["prenom"])
                self.l(2, "SURN", p["nom"])
            else:
                self.l(1, "NAME", "Vivant")
            self.l(1, "SEX", p.get("sexe", "U"))
        else:
            prenom, autres_prenoms, suffixe, remarques = prenoms(p["prenom"])
            nom = "" if p["nom"] == "?" else p["nom"].removesuffix(" (?)")
            if nom != p["nom"] and nom:
                remarques.append("Nom de lecture incertaine.")
            self.l(1, "NAME", f"{prenom} /{nom}/ {suffixe}".strip())
            for etiquette, valeur in (("GIVN", prenom), ("SURN", nom), ("NSFX", suffixe)):
                if valeur:
                    self.l(2, etiquette, valeur)
            autres = [f"{x} /{nom}/" for x in autres_prenoms]
            for autre in liste(p.get("autres_noms")):
                # Écrits « Nom Prénom » dans arbre.yaml ; un seul mot est une autre forme du nom.
                autre = re.sub(r" \(.*\)$", "", autre).removeprefix("veuve ")
                famille, reste = (autre, "") if autre[0].islower() else autre.partition(" ")[::2]
                autres.append(f"{reste or prenom} /{famille}/".strip())
            for autre in autres:
                self.l(1, "NAME", autre)
                self.l(2, "TYPE", "aka")
            self.l(1, "SEX", p["sexe"])
            for f in liste(p.get("faits")):
                self.fait(f, *FAITS[f["type"]])
            for r in remarques:
                self.l(1, "NOTE", r)
        filiations = liste(p.get("parents"))
        if filiations:
            self.l(1, "FAMC", self.fam[a.famille_de[i]["id"]])
            if not p.get("vivant"):
                self.l(2, "PEDI", "birth")
                for f in filiations:
                    self.l(2, "NOTE", f"Filiation ({' et '.join(a.nom(q) for q in f['qui'])}). {explication(f)}")
        for u in a.unions_de[i]:
            self.l(1, "FAMS", self.fam[u["id"]])
        for l in liste(p.get("liens")):
            self.l(1, "ASSO", self.ind[l["a"]])
            self.l(2, "RELA", l["lien"][:25])
            self.l(2, "NOTE", f"{l['lien']} de {a.nom(l['a'])}. {explication(l)}")
            self.citations(2, l)
        for n in liste(p.get("notes")):
            self.l(1, "NOTE", texte_note(n))
        for c in a.contradictions:
            if i in c["personnes"]:
                self.l(1, "NOTE", f"Contradiction. {c['sujet']} : {' / '.join(c['versions'])}. Retenu : {c['retenu']}")
        for f in filiations:
            if not p.get("vivant"):
                self.citations(1, f, "Filiation")

    def texte(self):
        a = self.a
        jour = _jour_ged(a.meta["jour"])
        self.l(0, "HEAD")
        self.l(1, "SOUR", "GENEALOGIE-MAJOROS")
        self.l(2, "NAME", a.meta["titre"])
        self.l(1, "DATE", jour)
        self.l(1, "SUBM", "@U1@")
        self.l(1, "FILE", "arbre.ged")
        self.l(1, "GEDC")
        self.l(2, "VERS", "5.5.1")
        self.l(2, "FORM", "LINEAGE-LINKED")
        self.l(1, "CHAR", "UTF-8")
        self.l(1, "LANG", "French")
        self.l(1, "NOTE", "Fichier produit par arbre/construire.py à partir de arbre/arbre.yaml. Qualité des sources de "
                          "A à E, certitude de 0/5 à 5/5. Les personnes vivantes n'ont ni date ni lieu.")
        self.l(0, "@U1@", "SUBM")
        self.l(1, "NAME", "Dépôt genealogie-majoros")
        self.l(1, "WWW", a.meta["depot"])
        for i, p in a.personnes.items():
            self.personne(i, p)
        for u in a.unions:
            self.l(0, self.fam[u["id"]], "FAM")
            for e in u["epoux"]:
                # Un conjoint vivant a aussi son sexe : sans lui, la famille n'aurait ni mari ni femme.
                self.l(1, "WIFE" if a.personnes[e].get("sexe") == "F" else "HUSB", self.ind[e])
            for e in u["enfants"]:
                self.l(1, "CHIL", self.ind[e])
            for f in liste(u.get("faits")):
                self.fait(f, *FAITS_UNION[f["type"]])
            if "score" in u:
                self.l(1, "NOTE", f"Union sans date connue. {explication(u)}")
                self.citations(1, u)
        for k, s in a.sources.items():
            self.l(0, self.src[k], "SOUR")
            self.l(1, "TITL", s["titre"])
            self.l(1, "REPO", "@R1@")
            self.l(2, "CALN", s["fiche"])
            self.l(1, "NOTE", f"Fiche : {adresse(a, s['fiche'])}")
            if "lien" in s:
                self.l(1, "NOTE", f"En ligne : {s['lien']}")
        self.l(0, "@R1@", "REPO")
        self.l(1, "NAME", "Dépôt genealogie-majoros")
        self.l(1, "WWW", a.meta["depot"])
        self.l(0, "TRLR")
        return "\n".join(self.lignes) + "\n"


def prenoms(texte):
    """« Ármin (Hermán) » -> Ármin, [Hermán] ; « Camille (fils) » -> Camille, suffixe « fils »."""
    autres, suffixe, remarques = [], "", []
    for m, suite in re.findall(r"\(([^)]*)\)([^(]*)", texte):
        if m in ("père", "fils"):
            suffixe = m
        elif m.isdigit():
            pass  # une année qui distingue deux homonymes : la date de naissance la donne déjà
        elif m[0].islower():
            remarques.append(m[0].upper() + m[1:] + ".")
        else:  # « Anne (Jeanne) Marie » : l'autre forme est « Jeanne Marie »
            autres += [x + suite.rstrip() for x in m.split(", ")]
    prenom = " ".join(re.sub(r"\([^)]*\)", "", texte).split())
    return ("" if prenom == "?" else prenom), autres, suffixe, remarques


def explication(objet):
    s = objet["score"]
    raison = objet.get("pourquoi")
    return f"Qualité {qualite(s)}, certitude {certitude(s)}/5." + (f" {raison[0].upper()}{raison[1:]}." if raison else "")


def texte_note(n):
    return n if isinstance(n, str) else f"{n['texte']} {explication(n)}"


def adresse(a, fiche):
    return f"{a.meta['depot']}/blob/main/{quote(fiche)}"


# ---------------------------------------------------------------- page et liste des contradictions

def donnees_page(a):
    """Ce que la page affiche, déjà mis en français ; les clés courtes gardent le fichier léger."""
    asc, sang, branche, groupes = a.ascendance(), a.parente(), a.branches(), a.groupes()

    def preuve(o):
        d = {"s": o["score"], "src": liste(o.get("source"))} if "score" in o else {}
        if o.get("pourquoi"):
            d["w"] = o["pourquoi"]
        return d

    def fait(f, libelle):
        d = {"k": f["type"], "t": libelle, **preuve(f)}
        if "date" in f:
            d["d"] = date_fr(f["date"])
        if "lieu" in f:
            d["l"] = a.lieux[f["lieu"]]
        for cle, court in (("precision", "p"), ("valeur", "v")):
            if cle in f:
                d[court] = f[cle]
        return d

    def maillon(m):
        return f"{a.nom(m[0])} → {a.nom(m[1])}" if m else None

    def premiere(i, *types):
        fs = [f for f in a.faits(i, *types) if "date" in f]
        return annee(fs[0]["date"]) if fs else ""

    personnes = {}
    for i, p in a.personnes.items():
        d = personnes[i] = {"s": p.get("sexe", "")}
        if i in branche:
            d["b"] = branche[i]
        if i in asc:
            gen, sosa, force, m = asc[i]
            d["gen"], d["sosa"] = gen, sosa
            if force is not None:
                d["force"], d["maillon"] = force, maillon(m)
        elif i in sang:
            ancetre, force, m = sang[i]
            d["via"] = ancetre
            if force is not None:
                d["force"], d["maillon"] = force, maillon(m)
        if p.get("parents"):
            d["par"] = [{"q": liste(f["qui"]), **preuve(f)} for f in liste(p["parents"])]
        if p.get("vivant"):
            d["vivant"] = 1
            if p.get("nom"):
                d["n"], d["p"] = p["nom"], p["prenom"]
            continue
        d["n"], d["p"] = p["nom"], p["prenom"]
        d["ne"], d["mort"] = premiere(i, "naissance", "bapteme"), premiere(i, "deces")
        if not d["mort"] and a.faits(i, "deces", "inhumation"):
            d["mort"] = "?"
        lieu = next((f["lieu"] for f in a.faits(i, "naissance", "bapteme", "domicile", "metier", "deces") if "lieu" in f), "")
        if lieu:
            d["lieu"] = lieu
        if p.get("autres_noms"):
            d["an"] = liste(p["autres_noms"])
        if p.get("liens"):
            d["liens"] = [{"a": l["a"], "t": l["lien"], **preuve(l)} for l in liste(p["liens"])]
        if p.get("faits"):
            d["f"] = [fait(f, FAITS[f["type"]][0]) for f in p["faits"]]
        if p.get("notes"):
            d["no"] = [{"t": n} if isinstance(n, str) else
                       {"t": n["texte"], **preuve(n), **({"voir": liste(n["voir"])} if "voir" in n else {})}
                       for n in liste(p["notes"])]
    unions = []
    for u in a.unions:
        d = {"e": u["epoux"], "c": u["enfants"], **preuve(u)}
        if u.get("faits"):
            d["f"] = [fait(f, FAITS_UNION[f["type"]][0]) for f in u["faits"]]
        unions.append(d)
    return {
        "titre": a.meta["titre"], "depart": a.meta["depart"], "jour": date_fr(a.meta["jour"]), "depot": a.meta["depot"],
        "branches": [b["nom"] for b in liste(a.meta.get("branches"))],
        "personnes": personnes, "unions": unions,
        "ordre": {i: [a.unions.index(u) for u in us] for i, us in a.unions_de.items() if us},
        "sources": {k: {"t": s["titre"], "u": adresse(a, s["fiche"]), **({"l": s["lien"]} if "lien" in s else {})}
                    for k, s in a.sources.items()},
        "contradictions": [{"t": c["sujet"], "q": liste(c["personnes"]), "v": liste(c["versions"]), "r": c["retenu"],
                            "src": liste(c["source"])} for c in a.contradictions],
        "isoles": groupes[1:],
    }


def page(a):
    modele = (ICI / "modele.html").read_text(encoding="utf-8")
    donnees = json.dumps(donnees_page(a), ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/")
    return modele.replace("/*DONNEES*/null", donnees)


def contradictions_md(a):
    t = ["# Contradictions entre les fiches", "",
         "Liste produite par `construire.py` ; elle se modifie dans [arbre.yaml](arbre.yaml), section `contradictions`.",
         "Rien n'est tranché en silence : « retenu » dit ce que l'arbre affiche, et pourquoi.", ""]
    for n, c in enumerate(a.contradictions, 1):
        t += [f"## {n}. {c['sujet']}", ""]
        t += [f"- {v}" for v in c["versions"]]
        fiches = {}
        for s in liste(c["source"]):
            fiches.setdefault(a.sources[s]["fiche"], a.sources[s]["titre"])
        t += ["", f"**Retenu** : {c['retenu']}", "",
              "Sources : " + " ; ".join(f"[{titre}](../{quote(f)})" for f, titre in fiches.items()) + ".", ""]
    return "\n".join(t)


# ---------------------------------------------------------------- lancement

def main(arguments):
    try:
        a = Arbre(lire(ICI / "arbre.yaml"))
    except yaml.YAMLError as e:
        print(f"arbre.yaml est illisible : {e}", file=sys.stderr)
        return 1
    erreurs = controler(a)
    for e in erreurs:
        print("ERREUR", e, file=sys.stderr)
    if erreurs:
        print(f"{len(erreurs)} erreur(s) : rien n'est écrit.", file=sys.stderr)
        return 1
    sorties = {"arbre.ged": Gedcom(a).texte(), "arbre.html": page(a), "CONTRADICTIONS.md": contradictions_md(a)}
    scores = Counter(f["score"] for i in a.personnes for f in liste(a.personnes[i].get("parents")) if "score" in f)
    print(f"{len(a.personnes)} personnes, {len(a.unions)} unions, {len(a.sources)} sources, "
          f"{len(a.contradictions)} contradictions ; {len(a.groupes())} groupe(s) de personnes reliées.")
    par_force = Counter()
    for s, n in scores.items():
        par_force[certitude(s)] += n
    print("Filiations : " + ", ".join(f"{n} à {c}/5" for c, n in sorted(par_force.items(), reverse=True)) + ".")
    if "--controle" in arguments:
        vieux = [n for n, t in sorties.items() if not (ICI / n).is_file() or (ICI / n).read_text(encoding="utf-8") != t]
        if vieux:
            print("À refaire avec construire.py : " + ", ".join(vieux), file=sys.stderr)
            return 1
        print("Les trois fichiers sont à jour.")
        return 0
    for n, t in sorties.items():
        (ICI / n).write_text(t, encoding="utf-8", newline="\n")
        print(f"écrit : arbre/{n}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
