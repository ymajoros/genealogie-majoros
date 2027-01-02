/* La fiche d'une personne, les panneaux, la recherche, et le départ de la page. */
const geo = { mode: null, gen: null };
/** Le nombre de générations choisi ; sinon, le plus petit qui montre au moins trois parents. */
const generations = i => geo.gen ?? [2, 3, 5].find(n => { const { asc, desc } = carteGenerations(i, n).compte; return asc + desc > 2; }) ?? 5;
const choixGenerations = (i, suite) => h("select", { "aria-label": "Générations sur la carte", onchange: e => { geo.gen = +e.target.value; suite(); } },
  [[1, "1 génération"], [2, "2 générations"], [3, "3 générations"], [5, "5 générations"], [99, "Toutes"]].map(([v, x]) => h("option", { value: v, selected: v === generations(i) }, x)));

/** La carte dans une fiche : les lieux d'une vie, ou ceux des générations. */
function blocCarte(i) {
  const vie = carteVie(i), gens = carteGenerations(i, generations(i)), p = P[i];
  const aGens = gens.points.some(x => x.gens.some(y => y.g));
  if (!vie.points.length && !aGens && !carteGenerations(i, 99).points.length) return null;
  const mode = !vie.points.length ? "gens" : geo.mode || (vie.points.length > 1 || !aGens ? "vie" : "gens"), sujet = mode === "vie" ? vie : gens;
  const boite = h("div", { class: "geoboite" }), dit = h("div", {}), boutons = new Map();
  let pilote = null;
  const choisir = points => {
    const cles = points.map(x => x.cle);
    pilote.marquer(cles);
    for (const [b, cle] of boutons) b.setAttribute("aria-pressed", cles.includes(cle));
    dit.replaceChildren(h("div", { class: "geodit", role: "status" }, points.map(x => [
      h("b", {}, x.long), x.probable && h("span", { class: "sous" }, " (emplacement probable)"),
      mode === "vie" ? h("ul", {}, x.faits.map(f => h("li", {}, [f.t, f.d, f.p, f.v].filter(Boolean).join(", "), cert(f.s) <= 3 && h("span", { class: "sous" }, ` (? ${cert(f.s)}/5)`))))
        : listeGens([...x.gens].sort((a, b) => Math.abs(a.g) - Math.abs(b.g)).map(({ j, g, f }) => [j, [g && degre(g), lieuDit(f)].filter(Boolean).join(", ")]), voir)])));
  };
  const changer = o => { Object.assign(geo, o); panneau.querySelector(".geobloc")?.replaceWith(blocCarte(i)); };
  const onglet = (m, texte, possible) => h("button", { type: "button", "aria-pressed": String(mode === m), disabled: !possible, onclick: () => changer({ mode: m }) }, texte);
  const suite = h("div", {});
  if (mode === "vie") {
    suite.append(h("ol", { class: "etapes", style: couleur(i), "aria-label": "Lieux de sa vie, dans l'ordre" }, vie.arrets.map(a => {
      const [debut, fin] = [a.faits.find(f => f.a)?.a, a.faits.findLast(f => f.a)?.a];
      const b = h("button", { type: "button", "aria-pressed": "false", onclick: () => { choisir([a.p]); pilote.voler([a.p], 900); } }, h("b", {}, a.n), a.p.nom, " ", h("small", {}, debut === fin ? debut : `${debut} – ${fin}`));
      boutons.set(b, a.p.cle);
      return h("li", {}, b);
    })));
    if (vie.arrets.length < 2) suite.append(h("p", { class: "sous" }, vie.points.length > 1 ? "Un seul lieu daté." : "Un seul lieu connu."));
    const sansRang = vie.points.filter(x => !x.numeros.length);
    if (sansRang.length) suite.append(h("p", { class: "sous" }, `Sans date ou lieu d'inhumation, hors du trajet : ${sansRang.map(x => x.nom).join(", ")}.`));
    if (vie.perdus.length) suite.append(h("p", { class: "sous" }, `Lieu non situé : ${vie.perdus.join(" ; ")}.`));
  } else {
    const { asc, desc, sans } = gens.compte;
    suite.append(h("p", { class: "sous" }, [asc && pluriel(asc, "ancêtre"), desc && pluriel(desc, "descendant")].filter(Boolean).join(" et ") || "Personne d'autre", " sur la carte",
      sans ? `, ${sans} sans lieu connu` : "", ". Touchez un point pour voir qui."));
    if (!ancre(i) && !p.vivant) suite.append(h("p", { class: "sous" }, "Son propre lieu n'est pas connu."));
  }
  suite.append(dit, h("p", { class: "geopied" }, mode === "vie" ? "Une flèche va d'un lieu connu au suivant ; elle ne dit pas la route." : "Une flèche va du lieu de naissance d'un parent à celui de son enfant ; sans naissance connue, du premier lieu connu.",
    " Tirets : 3/5 ou moins. Frontières d'aujourd'hui. Fond : Natural Earth ; villes : ", h("a", { href: "https://www.geonames.org/", target: "_blank", rel: "noopener" }, "GeoNames"), "."));
  const bloc = h("section", { class: "geobloc", "aria-label": "Carte" }, h("div", { class: "geotete" },
    h("div", { class: "bloc", role: "group", "aria-label": "Sujet de la carte" }, onglet("vie", "Sa vie", vie.points.length), onglet("gens", "Générations", true)),
    mode === "gens" && h("div", { class: "bloc" }, choixGenerations(i, () => changer({})))), boite, suite);
  if (sujet.points.length) {
    pilote = cartographier(boite, { ...sujet, ombres: ombres() }, { choisir });
    const grand = mode === "vie" ? recit([i]) : null;
    boite.append(h("div", { class: "bloc", role: "group", "aria-label": "Zoom de la carte" },
      h("button", { type: "button", "aria-label": "Réduire la carte", onclick: () => pilote.zoomer(.6) }, "−"),
      h("button", { type: "button", "aria-label": "Agrandir la carte", onclick: () => pilote.zoomer(1.6) }, "+"),
      (mode === "gens" || grand.etapes.length > 1) && h("button", { type: "button", "aria-label": "Ouvrir en grand, sur la carte de la famille", title: "En grand", onclick: () => mode === "vie" ? suivre(grand) : autour(i) }, "⤢")));
  } else boite.append(h("p", { class: "sous", style: "padding: 0 12px" }, "Aucun lieu connu à ce niveau. Essayez plus de générations."));
  return bloc;
}

/** Ouvre la fiche ; recentre l'arbre si la personne n'y est pas affichée. */
function voir(i) {
  if (etat.ecran === "carte") return depuisCarte(i);
  if (cartes.some(c => c.i === i)) { fiche(i); montrer(i); } else aller(i);
  signaler(i);
}
/** Fait briller un instant la case de cette personne dans l'arbre. */
function signaler(i) {
  const c = plan.querySelector(`.carte[data-i="${CSS.escape(i)}"]`);
  if (c) { c.classList.remove("trouvee"); void c.offsetWidth; c.classList.add("trouvee"); }
}
function parente(i) {
  const p = P[i];
  if (DEPARTS.includes(i)) return "Départ de l'arbre.";
  const maillon = p.force ? ` Certitude du lien jusqu'au départ : ${p.force}/5${p.force < 5 ? `, à cause du maillon ${p.maillon}` : ""}.` : "";
  if (p.gen) return `Ancêtre, génération ${p.gen}, n° Sosa ${p.sosa}.${maillon}`;
  if (p.via) return [DEPARTS.includes(p.via) ? "Descendant." : ["Parent de sang, par ", lienNom(p.via), "."], maillon];
  if (D.isoles.some(g => g.includes(i))) return "Pas encore relié au départ : aucun lien ne dépasse 2/5.";
  return "Relié par une union ou par un lien de parenté non précisé, pas par le sang établi.";
}
/** Les métiers en grand : un dessin et les mots de la source ; les mêmes dessins ne se répètent pas. L'incertain est dit. */
function bandeMetiers(i) {
  const par = new Map();
  for (const f of (P[i].f || []).filter(f => estMetier(f) && f.v)) {
    const cle = (f.m || []).join();
    if (!par.has(cle)) par.set(cle, { m: f.m || [], mots: new Map() });
    const mots = par.get(cle).mots, x = mots.get(f.v) || { ans: new Set(), sur: 0 };
    if (f.d) x.ans.add(f.a || f.d);
    x.sur = Math.max(x.sur, cert(f.s)); mots.set(f.v, x);
  }
  const dire = ([v, { ans, sur }]) => h("span", {}, h("b", {}, v), ans.size > 0 && h("span", { class: "sous" }, [...ans].join(", ")), sur <= 3 && h("span", { class: "aconfirmer" }, `À confirmer (${sur}/5)`));
  return par.size ? h("ul", { class: "metiers", style: couleur(i), "aria-label": "Métiers" }, [...par.values()].map(({ m, mots }) => h("li", {},
    m.length > 0 && h("span", { class: "images" }, m.map(x => h("span", { class: "rond" }, dessin(x)))), h("span", { class: "dires" }, [...mots].map(dire))))) : null;
}
function fiche(i) {
  const p = P[i];
  choisir(i);
  const c = [];
  if (!p.vivant) c.push(h("p", { class: "sous" }, vie(i) || "Aucune date connue."));
  c.push(h("p", { class: "sous" }, p.b != null && [h("span", { class: "marque", style: couleur(i) }), D.branches[p.b], ". "], parente(i)));
  if (p.vivant) c.push(h("p", {}, "Cette personne est en vie : ni date ni lieu ici."));
  if (p.an) c.push(h("p", {}, h("span", { class: "sous" }, "Aussi écrit : "), p.an.join(", ")));
  const trajets = lignees(i).length + ((x => x && recit(x).etapes.length > 1)(chemin(i)) ? 1 : 0);
  c.push(h("div", { class: "actions" }, h("button", { type: "button", onclick: () => aller(i, "asc") }, selon("Ses ancêtres", "Ancêtres")),
    h("button", { type: "button", onclick: () => aller(i, "desc") }, selon("Ses descendants", "Descendants")),
    trajets > 0 && h("button", { type: "button", class: "pilule forte", onclick: () => panneauLignees(i) }, selon("Suivre sa lignée", "Sa lignée"))));
  c.push(bandeMetiers(i), blocCarte(i));
  if (p.f) c.push(h("h3", {}, "Vie"), h("ul", {}, p.f.map(fait)));

  const ps = parents(i), us = unionsDe(i);
  if (p.par) {
    c.push(h("h3", {}, "Parents"), h("ul", {}, p.par.map(f => h("li", { class: "fait" },
      f.q.map((q, n) => h("span", { class: "parent" }, h("span", {}, avecDates(q)), !n && score(f.s))), pourquoi(f), sources(f.src)))));
    const fratrie = new Map();
    for (const { q } of ps) for (const u of unionsDe(q)) for (const e of u.c) if (e !== i) fratrie.set(e, u.e.length === ps.length && u.e.every(x => ps.some(y => y.q === x)));
    for (const [plein, titre] of [[true, "Frères et sœurs"], [false, "Demi-frères et demi-sœurs, ou enfants d'une autre union"]]) {
      const ids = [...fratrie].filter(([, x]) => x === plein).map(([e]) => e);
      if (ids.length) c.push(h("h3", {}, titre), h("ul", {}, ids.map(e => h("li", {}, avecDates(e)))));
    }
  }
  if (us.length) c.push(h("h3", {}, us.length > 1 ? "Unions et enfants" : "Union et enfants"), us.map(u => {
    const autre = conjoint(u, i);
    return h("ul", {}, h("li", { class: "fait" },
      h("span", { class: "parent" }, h("span", {}, autre ? ["× ", avecDates(autre)] : "Autre parent inconnu"), score(u.s)), pourquoi(u), sources(u.src),
      u.f && h("ul", {}, u.f.map(fait)),
      u.c.length && h("ul", { class: "enfants" }, u.c.map(e => {
        const f = P[e].par.find(f => f.q.includes(i));
        return h("li", { class: "parent" }, h("span", {}, avecDates(e)), f?.s && cert(f.s) < 5 && score(f.s));
      }))));
  }));
  const liens = [...(p.liens || []).map(l => bloc(l, `${l.t[0].toUpperCase()}${l.t.slice(1)} de`, lienNom(l.a))),
    ...Object.keys(P).flatMap(j => (P[j].liens || []).filter(l => l.a === i).map(l => bloc(l, `A pour ${l.t}`, lienNom(j))))];
  if (liens.length) c.push(h("h3", {}, "Autres liens"), h("ul", {}, liens));
  if (p.no) c.push(h("h3", {}, "Notes"), h("ul", {}, p.no.map(n => h("li", { class: "fait" },
    h("span", { class: "tete" }, h("span", {}, n.voir && h("b", {}, "Piste, pas une branche. "), n.t), score(n.s)),
    n.voir && h("span", { class: "dit" }, "Voir : ", n.voir.map((j, k) => [k ? ", " : "", lienNom(j)])), pourquoi(n), sources(n.src)))));
  const ct = D.contradictions.filter(x => x.q.includes(i));
  if (ct.length) c.push(h("h3", {}, "Contradictions"), ct.map(x => contradiction(x, false)));
  ouvrir(nom(i), c, { image: medaillon(i) });
}
function contradiction(x, avecNoms = true) {
  return h("div", { class: "fait" }, h("b", {}, x.t), h("ul", {}, x.v.map(v => h("li", {}, "– " + v))),
    h("p", {}, h("b", {}, "Retenu : "), x.r), avecNoms && h("p", { class: "sous" }, "Fiches : ", x.q.map((j, k) => [k ? ", " : "", lienNom(j)])), sources(x.src));
}
function basculer(id, fabrique) {
  $(id).addEventListener("click", () => {
    if (bouton === $(id)) return fermer();
    choisir(null);
    ouvrir(...fabrique(), { b: $(id) });
  });
}
basculer("b-contradictions", () => ["Contradictions entre les fiches", [
  h("p", { class: "sous" }, "Rien n'est tranché en silence. « Retenu » dit ce que l'arbre affiche."), ...D.contradictions.map(x => contradiction(x))]]);
basculer("b-isoles", () => ["Branches à relier", [
  h("p", {}, "Ces familles sont documentées, mais le lien avec le départ ne dépasse pas 2/5. Elles restent donc à part, et le lien supposé est une note sur la personne."),
  ...D.isoles.map(g => {
    const tete = g.reduce((a, b) => profondeur(b) > profondeur(a) ? b : a);
    const voisins = [...new Set(Object.keys(P).filter(j => !g.includes(j) && pistes(j).some(n => n.voir.some(v => g.includes(v)))))];
    return h("div", { class: "fait" }, h("p", {}, h("b", {}, `Famille ${P[tete].n}`), ` : ${pluriel(g.length, "personne")}. Elle part de `, avecDates(tete), "."),
      voisins.length && h("p", {}, "Lien supposé, noté chez : ", voisins.map((j, k) => [k ? ", " : "", lienNom(j)])),
      h("div", { class: "actions" }, h("button", { type: "button", onclick: () => aller(tete, "asc") }, "Voir cette branche")));
  })]]);
function profondeur(i) { const ps = parents(i); return ps.length ? 1 + Math.max(...ps.map(x => profondeur(x.q))) : 0; }
basculer("b-metiers", () => {
  const gens = new Map();
  for (const i in P) for (const m of metiers(i)) gens.set(m, [...(gens.get(m) || []), i]);
  const sans = Object.values(P).filter(p => !p.vivant).length - Object.keys(P).filter(i => metiers(i).length).length;
  const dits = i => [...new Set(P[i].f.filter(f => estMetier(f) && f.v).map(f => f.v + (cert(f.s) <= 3 ? ` (? ${cert(f.s)}/5)` : "")))].join(" ; ");
  const tuiles = h("div", { class: "tuiles" });
  tuiles.append(...[...gens].sort((a, b) => b[1].length - a[1].length || D.dessins[a[0]].r - D.dessins[b[0]].r).map(([m, qui]) => {
    const b = h("button", { type: "button", "aria-expanded": "false", onclick: () => {
      const etait = b.getAttribute("aria-expanded") === "true";
      tuiles.querySelector(".gens")?.remove();
      for (const x of tuiles.children) x.setAttribute("aria-expanded", "false");
      if (etait) return;
      b.setAttribute("aria-expanded", "true");
      b.after(listeGens(qui.sort((x, y) => (+P[x].ne?.match(/\d{4}/)?.[0] || 9e3) - (+P[y].ne?.match(/\d{4}/)?.[0] || 9e3)).map(i => [i, [dits(i), vie(i)].filter(Boolean).join(" · ")]), voir));
    } }, h("span", { class: "rond" }, dessin(m)), h("span", {}, D.dessins[m].t), h("small", {}, pluriel(qui.length, "personne")));
    return b;
  }));
  return ["Les métiers", [h("p", { class: "sous" }, `Les métiers que disent les actes et les arbres de famille. Touchez un dessin pour voir qui. Aucun métier connu pour ${sans} personnes : leur rond porte leurs initiales.`), tuiles]];
});
basculer("b-legende", () => {
  const trait = c => s("svg", { viewBox: "0 0 96 26" }, s("path", { class: `trait t${c}`, d: "M0 13 H96" }), ...(c && c < 5 ? [etiquetteCert(48, 13, c)] : []));
  const ligne = (c, t) => h("div", { class: "echantillon" }, trait(c), h("span", {}, t));
  return ["Légende", [
    h("h3", {}, "Traits entre parents et enfants"),
    ligne(5, "Certain, 5/5 : trait épais."), ligne(4, "Très probable, 4/5 : trait fin, avec le score."),
    ligne(3, "Incertain, 3/5 : tirets, avec un point d'interrogation."), ligne(0, "Sans score : personnes vivantes, et ancêtres repris d'un arbre de famille en ligne, que leur fiche nomme."),
    h("p", {}, "En dessous de 3/5, pas de trait. L'hypothèse est une note, et la carte porte la mention « piste »."),
    h("h3", {}, "Scores"),
    h("p", {}, "La lettre dit la qualité de la source, de A (acte original) à E (arbre en ligne sans source). Le chiffre dit la certitude du fait, de 0 à 5."),
    h("p", {}, h("a", { href: `${D.depot}/blob/main/docs/SOURCES-ET-CERTITUDE.md`, target: "_blank", rel: "noopener" }, "Le barème complet")),
    h("h3", {}, "Cases de l'arbre"),
    h("p", {}, "° naissance ou baptême, † décès, × union ; v. = vers, av. = avant, ap. = après."),
    h("p", {}, "Le rond porte le dessin du premier métier connu ; sans métier connu, les initiales. Sa couleur dit la branche :"), h("ul", {}, D.branches.map((b, k) => h("li", {}, h("span", { class: "marque", style: teinte(k) }), b))),
    h("h3", {}, "Cartes de géographie"),
    h("p", {}, "La carte de la famille, en haut : un point translucide par lieu, d'autant plus grand qu'il y a de personnes, en parts de la couleur des branches. En bas, la frise des époques : chaque barre compte les personnes situées dans ces dix ans. « Suivre une lignée » va de lieu en lieu, d'un ancêtre à ses descendants."),
    h("p", {}, "Dans chaque fiche. « Sa vie » : les lieux connus, numérotés dans l'ordre. « Générations » : du lieu de naissance de chaque parent à celui de son enfant ; le nombre dit combien de personnes."),
    h("p", {}, "Point plein : ancêtres ; point creux : descendants ; point sombre cerclé : la personne ; point gris : plusieurs branches. Sans naissance connue, le premier lieu connu en tient lieu. Cercle en tirets : emplacement probable."),
    h("h3", {}, "Se déplacer"),
    h("p", {}, "Glisser pour se déplacer ; molette ou deux doigts pour le zoom ; toucher une case pour sa fiche ; « +7 » pour déplier sept personnes."),
    h("p", { class: "sous" }, `${pluriel(Object.keys(P).length, "personne")}, à jour au ${D.jour}. Page produite par arbre/outil, dans le `, h("a", { href: D.depot, target: "_blank", rel: "noopener" }, "dépôt"), "."),
  ]];
});

// ---------- recherche
const champ = $("recherche"), sortie = $("resultats");
const index = Object.keys(P).filter(i => P[i].n).map(i => {
  const p = P[i];
  return { i, nom: sansAccents([p.p, p.n, ...(p.an || [])].join(" ")), tout: sansAccents([p.p, p.n, ...(p.an || []), ...(p.f || []).flatMap(f => [f.l, f.d, f.v])].filter(Boolean).join(" ")) };
});
let actif = -1;
function chercher() {
  const mots = sansAccents(champ.value).split(/\s+/).filter(Boolean);
  if (!mots.length) return cacher();
  const debut = (t, m) => (" " + t).includes(" " + m);
  const trouves = index.map(x => ({ i: x.i, n: mots.every(m => debut(x.nom, m)) ? 3 : mots.every(m => x.nom.includes(m)) ? 2 : mots.every(m => x.tout.includes(m)) ? 1 : 0 }))
    .filter(x => x.n).sort((a, b) => b.n - a.n || (P[a.i].gen || 99) - (P[b.i].gen || 99));
  actif = trouves.length ? 0 : -1;
  sortie.replaceChildren(...trouves.slice(0, 40).map(({ i }, n) => h("li", { role: "option", id: `r${n}`, "data-i": i, "aria-selected": n === 0 ? "true" : "false" },
    nom(i), h("small", {}, [vie(i), P[i].lieu, P[i].b != null && D.branches[P[i].b]].filter(Boolean).join(" · ")))));
  if (!trouves.length) sortie.append(h("li", { class: "rien" }, "Personne à ce nom dans l'arbre."));
  if (trouves.length > 40) sortie.append(h("li", { class: "rien" }, `${trouves.length - 40} autres : précisez le nom.`));
  sortie.hidden = false; champ.setAttribute("aria-expanded", true); marquer(actif);
}
function cacher() { sortie.hidden = true; actif = -1; champ.setAttribute("aria-expanded", false); champ.removeAttribute("aria-activedescendant"); }
function marquer(n) {
  const options = [...sortie.querySelectorAll("[role=option]")];
  if (!options.length) return;
  actif = (n + options.length) % options.length;
  options.forEach((o, k) => o.setAttribute("aria-selected", k === actif));
  options[actif].scrollIntoView({ block: "nearest" });
  champ.setAttribute("aria-activedescendant", options[actif].id);
}
function prendre(i) { champ.value = ""; cacher(); champ.blur(); aller(i, P[i].par || !unionsDe(i).some(u => u.c.length) ? "asc" : "desc"); }
champ.addEventListener("input", chercher);
champ.addEventListener("focus", chercher);
champ.addEventListener("blur", () => setTimeout(cacher, 150));
champ.addEventListener("keydown", e => {
  if (e.key === "ArrowDown" || e.key === "ArrowUp") { marquer(actif + (e.key === "ArrowDown" ? 1 : -1)); e.preventDefault(); }
  else if (e.key === "Enter" && actif >= 0) prendre(sortie.querySelectorAll("[role=option]")[actif].dataset.i);
  else if (e.key === "Escape") { champ.value = ""; cacher(); }
});
sortie.addEventListener("pointerdown", e => e.preventDefault());
sortie.addEventListener("click", e => { const o = e.target.closest("[role=option]"); if (o) prendre(o.dataset.i); });

// ---------- boutons et départ
// Au téléphone, les panneaux sont sous « Plus » ; toucher ailleurs le referme.
$("b-plus").addEventListener("click", () => $("b-plus").setAttribute("aria-expanded", document.body.classList.toggle("menu")));
addEventListener("pointerdown", e => { if (!e.target.closest("nav, #b-plus")) document.body.classList.remove("menu"); $("b-plus").setAttribute("aria-expanded", document.body.classList.contains("menu")); });
$("titre").textContent = D.titre;
$("b-contradictions").querySelector("b").textContent = D.contradictions.length;
$("b-isoles").querySelector("b").textContent = D.isoles.length;
$("b-isoles").hidden = !D.isoles.length;

$("v-asc").addEventListener("click", () => aller(etat.p, "asc", false));
$("v-desc").addEventListener("click", () => aller(etat.p, "desc", false));
$("generations").addEventListener("change", e => { etat.gen = +e.target.value; etat.plis.clear(); dessiner(); cadrer(); });
$("z-plus").addEventListener("click", () => zoomer(1.25));
$("z-moins").addEventListener("click", () => zoomer(.8));
$("z-tout").addEventListener("click", () => cadrer(true));
addEventListener("keydown", e => { if (e.key === "Escape" && !panneau.hidden && document.activeElement !== champ) fermer(); });
addEventListener("popstate", ouvrirAdresse);
addEventListener("resize", () => etat.choix ? montrer(etat.choix) : cadrer());
$("departs").append(...(D.familles ? [D.commun, ...D.familles].filter(Boolean) : [{ depart: D.depart }]).map(f => h("button", { type: "button", title: `Revenir à ${f.ensemble ? "l'arbre commun" : nom(f.depart)}`, onclick: () => { fermer(); aller(f.depart, "asc", false); } }, D.familles ? f.nom : selon("Revenir au départ", "Départ"))));
function ouvrirAdresse() {
  lireAdresse(); etat.plis.clear();
  if (etat.ecran === "carte") return fermer(), versCarte();
  ecran("arbre");
  if (etat.p !== D.depart) fiche(etat.p); else fermer();
  dessiner(); cadrer();
}
ouvrirAdresse();
