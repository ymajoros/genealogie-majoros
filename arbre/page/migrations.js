/* L'écran « Carte » : toute la famille, la frise des époques, et les récits qui suivent une lignée. */
const carte = { pilote: null, sujet: "famille", famille: null, branche: null, epoque: null, fleches: false, lecture: 0, recit: null, pas: -1, autour: null, allumes: new Set() };
const monde = $("monde"), barre = $("barre");
const PRUDENCE = "Les flèches relient des lieux connus, dans l'ordre ; elles ne prouvent pas un déménagement.";

// ---------- toute la famille
const situations = Object.keys(P).flatMap(i => etapes(i).map(e => e.f).filter(surCarte).map(f => ({ i, f, an: annees(f) })));
const dizaine = an => Math.floor(an / 10) * 10;
const ANS = situations.flatMap(x => x.an || []), DEBUT = dizaine(Math.min(...ANS));
const DIZAINES = Array.from({ length: (dizaine(Math.max(...ANS)) - DEBUT) / 10 + 1 }, (_, k) => DEBUT + 10 * k);
const SANS_DATE = situations.some(x => x.an == null);
const familleDe = b => (D.familles || []).findIndex(f => b >= f.branches[0] && b < f.branches[0] + f.branches[1]);
/** La personne passe-t-elle le filtre par famille ou par branche ? */
function garde(i) {
  const b = P[i].b;
  return carte.branche != null ? b === carte.branche : carte.famille == null || b != null && familleDe(b) === carte.famille;
}
/** La couleur d'une personne sur la carte : sa branche ; avec deux familles à l'écran, sa famille. */
const ton = i => P[i].b == null ? null : D.familles && carte.famille == null ? 3 * familleDe(P[i].b) : P[i].b;
/** Le fait touche-t-il l'époque choisie ? « Entre 1855 et 1864 » touche deux dizaines. */
const aCetteEpoque = an => carte.epoque == null || (carte.epoque === "sans" ? !an : an && dizaine(an[0]) <= carte.epoque && carte.epoque <= an[1]);
const nomEpoque = e => e == null ? `De ${Math.min(...ANS)} à ${Math.max(...ANS)}` : e === "sans" ? "Sans date précise" : `Années ${e}`;

function sujetFamille() {
  const points = new Map(), fleches = [];
  const ranger = (liste, i, f) => { const x = liste.find(x => x.j === i); if (x) x.faits.push(f); else liste.push({ j: i, f, faits: [f] }); };
  for (const { i, f, an } of situations) if (garde(i)) {
    const p = pointEn(points, f.c);
    p.famille = true; ranger(p.tous ??= [], i, f);
    if (aCetteEpoque(an)) ranger(p.gens, i, f);
  }
  for (const p of points.values()) {
    const b = new Set(p.tous.map(x => ton(x.j)));
    Object.assign(p, { pale: !p.gens.length, rang: p.gens.length || -1, b: b.size === 1 ? [...b][0] : null, neuf: carte.epoque != null && p.gens.length && !carte.allumes.has(p.cle) });
  }
  carte.allumes = new Set([...points.values()].filter(p => !p.pale).map(p => p.cle));
  if (carte.fleches) for (const i in P) if (garde(i)) for (const { q, f } of parents(i)) {
    const v = garde(q) && ancre(i) && ancre(q) && aCetteEpoque(annees(ancre(i))) && flecheVers(points, q, i, f, ton(q));
    if (v) fleches.push({ ...v, flux: true });
  }
  return { points: [...points.values()], fleches };
}
const enEurope = ps => { const c = FOND.cadre, x = ps.filter(p => p.x > c[0] && p.x < c[2] && p.y > c[1] && p.y < c[3]); return x.length ? x : ps; };
const ombres = () => [...sujetToutes()].map(([cle, p]) => ({ cle, x: p.x, y: p.y, b: p.b }));
let toutes = null;
/** Tous les lieux de la famille, sans filtre : le fond pâle des récits et des cartes de fiche. */
function sujetToutes() {
  if (!toutes) {
    toutes = new Map();
    for (const { i, f } of situations) { const neuf = !toutes.has(cleDe(f.c)), p = pointEn(toutes, f.c); p.b = neuf || p.b === P[i].b ? P[i].b : null; }
  }
  return toutes;
}

/** Les personnes de quelques lieux, commune par commune ; un nom mène à l'arbre. */
function listeLieux(points) {
  const la = points.some(p => p.gens.length), gens = p => la ? p.gens : p.tous, uns = new Set(points.flatMap(p => gens(p).map(x => x.j)));
  if (uns.size === 1 && carte.sujet === "famille") return depuisCarte([...uns][0]);
  const lieux = points.filter(p => gens(p).length).sort((a, b) => gens(b).length - gens(a).length);
  const dire = x => x.faits ? x.faits.map(f => [f.t.toLowerCase(), f.a].filter(Boolean).join(" ")).join(", ") : [x.g ? degre(x.g) : "au centre", lieuDit(x.f)].join(", ");
  ouvrir(lieux.length > 1 ? `${lieux[0].nom} et ${pluriel(lieux.length - 1, "autre")} ${lieux.length > 2 ? "lieux" : "lieu"}` : lieux[0].long, [
    h("p", { class: "sous" }, pluriel(uns.size, "personne"), carte.sujet === "famille" && `, ${(!la ? "à d'autres époques" : carte.epoque == null ? "toutes époques" : nomEpoque(carte.epoque).toLowerCase())}`, ". Touchez un nom pour le voir dans l'arbre."),
    lieux.length > 1 && h("div", { class: "actions" }, h("button", { type: "button", onclick: () => { carte.pilote.voler(lieux); if (innerWidth <= 760) fermer(); } }, "Zoomer sur ces lieux")),
    lieux.map(p => [h("h3", {}, p.long, p.probable && h("span", { class: "sous" }, " (emplacement probable)")), listeGens([...gens(p)].sort((a, b) => (a.f.j ?? 1e9) - (b.f.j ?? 1e9)).map(x => [x.j, dire(x)]), depuisCarte)]),
  ]);
  carte.pilote.marquer(points.map(p => p.cle));
}
const lieuDit = f => `${f.t.toLowerCase()}${f.a ? " " + f.a : ""}${estNaissance(f) ? "" : " (premier lieu connu)"}`;
const listeGens = (gens, suite) => h("ul", { class: "gens" }, gens.map(([j, dit]) => h("li", {}, h("button", { type: "button", onclick: () => suite(j) }, medaillon(j), h("span", {}, h("b", {}, nom(j)), h("small", {}, dit))))));
/** De la carte à l'arbre : la personne au centre, sa fiche ouverte, et un bouton pour revenir. */
function depuisCarte(i) {
  pause();
  aller(i, P[i].par || !unionsDe(i).some(u => u.c.length) ? "asc" : "desc");
  $("b-retour").hidden = false;
  signaler(i);
}
function versCarte() {
  if (etat.ecran !== "carte") { fermer(); noter("#carte"); }
  ecran("carte"); $("b-retour").hidden = true;
  if (!carte.pilote) {
    const sujet = sujetFamille();
    carte.pilote = cartographier(monde, sujet, { libre: true, reserve: 190, toucher: pause, choisir: toucherLieu, choisirFleche,
      marges: (l, t) => ({ g: Math.min(60, l * .09), d: Math.min(60, l * .09), h: Math.min(76, t * .2), b: Math.min(70, t * .2) }) });
    carte.pilote.cadrer(enEurope(sujet.points));
    dessinerBarre();
  }
}
function toucherLieu(points) {
  $("astuce").hidden = true;
  pause();
  if (carte.sujet !== "recit") return listeLieux(points);
  const cles = points.map(p => p.cle), ici = (e, k) => cles.includes(e.cle) && k;
  const k = [...carte.recit.etapes.keys()].filter(k => ici(carte.recit.etapes[k], true));
  if (k.length) allerPas(k.find(x => x > carte.pas) ?? k[0]);
}
function choisirFleche(f) {
  const liens = f.liens.filter(x => x.parent);
  if (!liens.length) return;
  pause();
  ouvrir(`${f.a.nom} → ${f.z.nom}`, [h("p", { class: "sous" }, `${pluriel(liens.length, "lien")} de parent à enfant${f.doute ? ", incertains (3/5 ou moins)" : ""}. ${PRUDENCE}`),
    h("ul", {}, liens.map(x => h("li", { class: "fait" }, [x.parent, x.enfant].map((j, n) => h("span", { class: "parent" }, h("span", {}, n ? "→ " : "", h("button", { type: "button", class: "nom", onclick: () => depuisCarte(j) }, nom(j)),
      h("span", { class: "sous" }, ` ${LIEUX[ancre(j).c].t}, ${lieuDit(ancre(j))}`)))))))]);
}

// ---------- la barre du bas : frise, récit ou générations
function rafraichir() {
  // Une liste ouverte suivrait encore l'ancien filtre.
  if (bouton === $("c-suivre")) panneauLignees(); else if (!panneau.hidden) fermer();
  if (carte.sujet === "famille") carte.pilote.poser(sujetFamille());
  dessinerBarre();
}
function dessinerBarre() {
  const famille = carte.sujet === "famille";
  $("epoque").textContent = famille && typeof carte.epoque === "number" ? carte.epoque : "";
  if (!famille) $("astuce").hidden = true;
  $("c-fleches").hidden = !famille; $("c-fleches").setAttribute("aria-pressed", carte.fleches);
  const foyer = document.activeElement?.closest?.("#barre [data-foyer]")?.dataset.foyer, glisse = barre.querySelector(".puces")?.scrollLeft;
  barre.replaceChildren(...({ famille: barreFrise, recit: barreRecit, autour: barreAutour }[carte.sujet])());
  if (foyer) barre.querySelector(`[data-foyer="${foyer}"]:not(:disabled)`)?.focus({ preventScroll: true });
  const puces = barre.querySelector(".puces"); if (puces) puces.scrollLeft = glisse || 0;
}
function pause() {
  if (!carte.lecture) return;
  clearInterval(carte.lecture); carte.lecture = 0;
  const b = barre.querySelector("[data-foyer=jouer]");
  if (b) { b.textContent = b.classList.contains("jouer") ? "▶" : "▶ Lire"; b.setAttribute("aria-label", "Lire"); }
}
function lire(suivre, ms) {
  clearInterval(carte.lecture);
  carte.lecture = setInterval(() => { if (!suivre()) pause(); }, ms);
}
function allerEpoque(e) { if (e !== carte.epoque) { carte.epoque = e; rafraichir(); } }
function barreFrise() {
  const puce = (actif, texte, b, o) => h("button", { type: "button", "aria-pressed": String(actif), "data-foyer": `p${texte}`, onclick: () => { Object.assign(carte, { famille: null, branche: null }, o); rafraichir(); } }, b != null && h("span", { class: "marque", style: teinte(b) }), texte);
  const toutes = carte.branche == null && carte.famille == null, f = carte.famille;
  const branches = D.branches.map((b, k) => [b, k]).filter(([, k]) => !D.familles || f != null && familleDe(k) === f);
  const compte = new Map(DIZAINES.map(d => [d, new Set()])), lieux = new Set(), gens = new Set();
  for (const { i, f, an } of situations) if (garde(i)) {
    if (an) for (let d = dizaine(an[0]); d <= an[1]; d += 10) compte.get(d).add(i);
    if (aCetteEpoque(an)) { gens.add(i); lieux.add(cleDe(f.c)); }
  }
  const max = Math.max(1, ...[...compte.values()].map(x => x.size)), ici = DIZAINES.indexOf(carte.epoque);
  const dit = `${nomEpoque(carte.epoque)} : ${pluriel(gens.size, "personne")}, ${gens.size ? (lieux.size > 1 ? `${lieux.size} lieux` : "1 lieu") : "aucun lieu"}`;
  const temps = h("div", { class: ici < 0 ? "temps" : "temps une" },
    h("div", { class: "barres", "aria-hidden": "true" }, DIZAINES.map(d => h("i", { class: d === carte.epoque && "la", style: `height:${Math.round(100 * compte.get(d).size / max)}%` }))),
    h("div", { class: "annees", "aria-hidden": "true" }, DIZAINES.map((d, k) => d % 50 === 0 && k && k < DIZAINES.length - 1 && h("span", { class: d % 100 && "demi", style: `left:${100 * (k + .5) / DIZAINES.length}%` }, d))),
    h("input", { type: "range", min: 0, max: DIZAINES.length - 1, value: Math.max(0, ici), "data-foyer": "temps", "aria-label": "Époque", "aria-valuetext": dit, oninput: e => { pause(); allerEpoque(DIZAINES[+e.target.value]); } }));
  const viser = e => { const r = temps.getBoundingClientRect(); allerEpoque(DIZAINES[Math.min(DIZAINES.length - 1, Math.max(0, Math.floor((e.clientX - r.left) / r.width * DIZAINES.length)))]); };
  temps.addEventListener("pointerdown", e => { pause(); e.preventDefault(); frise = true; viser(e); });
  const jouer = () => {
    if (carte.lecture) return pause();
    fermer();
    const suivre = () => { const d = DIZAINES.slice(DIZAINES.indexOf(carte.epoque) + 1).find(d => compte.get(d).size); allerEpoque(d ?? null); return d != null; };
    if (ici === DIZAINES.length - 1) carte.epoque = null;
    lire(suivre, Math.max(900, Math.min(2200, 60000 / DIZAINES.length))); suivre();
  };
  return [h("div", { class: "puces", role: "group", "aria-label": "Branche" }, puce(toutes, D.familles ? "Les deux familles" : "Toute la famille", null, {}),
    (D.familles || []).map((x, k) => puce(f === k && carte.branche == null, x.nom, f == null ? 3 * k : null, { famille: k })), branches.map(([b, k]) => puce(carte.branche === k, b, k, { famille: f, branche: k }))),
  h("div", { class: "frise" }, h("button", { type: "button", class: "jouer", "data-foyer": "jouer", "aria-label": carte.lecture ? "Pause" : "Faire défiler les époques", title: "La famille au fil du temps", onclick: jouer }, carte.lecture ? "❚❚" : "▶"), temps,
    h("div", { class: "quand" }, h("b", {}, nomEpoque(carte.epoque)), h("span", { class: "sous" }, `${pluriel(gens.size, "personne")}, ${lieux.size > 1 ? `${lieux.size} lieux` : `${lieux.size} lieu`}`), " ",
      carte.epoque != null ? h("button", { type: "button", "data-foyer": "tout", onclick: () => { pause(); allerEpoque(null); } }, "Toutes les époques")
        : SANS_DATE && h("button", { type: "button", "data-foyer": "tout", onclick: () => allerEpoque("sans") }, selon("Sans date précise", "Sans date"))))];
}
// Le doigt qui glisse sur la frise : la barre se redessine sous lui, l'écoute est donc ici.
let frise = false;
addEventListener("pointermove", e => {
  const t = frise && barre.querySelector(".temps");
  if (!t) return;
  const r = t.getBoundingClientRect();
  allerEpoque(DIZAINES[Math.min(DIZAINES.length - 1, Math.max(0, Math.floor((e.clientX - r.left) / r.width * DIZAINES.length)))]);
});
for (const fin of ["pointerup", "pointercancel"]) addEventListener(fin, () => { frise = false; });

// ---------- suivre une lignée
/** De l'ancêtre le plus ancien à la dernière personne : les lieux l'un après l'autre, avec les faits qui les donnent. */
/** De la première à la dernière date, telles que les actes les disent : « v. 1761 – 1812 ». */
const duree = ans => !ans.length ? "" : ans[0] === ans.at(-1) ? ans[0] : `${ans[0]} – ${ans.at(-1)}`;
function recit(chaine) {
  const etapes_ = [];
  let trous = [], lien = 5;
  // Un parent compte jusqu'à la première date connue de ses descendants dans la lignée ; la dernière personne, toute sa vie.
  const bornes = chaine.map(() => Infinity);
  for (let n = chaine.length - 2; n >= 0; n--) bornes[n] = Math.min(bornes[n + 1], ...etapes(chaine[n + 1]).filter(e => !e.hors && e.f.j != null).map(e => e.f.j));
  chaine.forEach((i, n) => {
    if (n) { const f = (P[i].par || []).find(f => f.q.includes(chaine[n - 1])); if (f?.s) lien = Math.min(lien, cert(f.s)); }
    const faits = etapes(i).filter(e => !e.hors && surCarte(e.f) && (e.f.j == null || e.f.j <= bornes[n])).map(e => e.f);
    if (!faits.length && !P[i].vivant) trous.push(i);
    for (const f of faits) {
      const p = LIEUX[f.c], cle = cleDe(f.c);
      if (etapes_.at(-1)?.cle !== cle) { etapes_.push({ cle, x: p.x, y: p.y, c: f.c, nom: p.t, long: p.n, faits: [], trous: etapes_.length ? trous : [], lien, force: 0 }); lien = 5; }
      const e = etapes_.at(-1);
      e.faits.push({ j: i, f }); e.force = Math.max(e.force, cert(f.s)); trous = [];
    }
  });
  etapes_.slice(1).forEach((e, k) => { Object.assign(e, ecart(etapes_[k], e)); e.sur = Math.min(e.lien, e.force, etapes_[k].force); });
  const qui = [...new Set(etapes_.flatMap(e => e.faits.map(x => x.j)))], ans = etapes_.flatMap(e => e.faits.map(x => x.f.a)).filter(Boolean);
  return { chaine, etapes: etapes_, qui, km: etapes_.reduce((t, e) => t + (e.km || 0), 0), b: P[qui[0]]?.b, ans: duree(ans), lieux: new Set(etapes_.map(e => e.cle)).size };
}
/** Toutes les lignées d'une personne, des plus vieux ancêtres jusqu'à elle ; un même trajet ne compte qu'une fois. */
function lignees(i) {
  const fins = [], vus = new Map();
  (function monter(j, chaine) {
    const ps = parents(j).filter(({ q }) => !chaine.includes(q));
    if (!ps.length) fins.push(chaine);
    for (const { q } of ps) monter(q, [q, ...chaine]);
  })(i, [i]);
  for (const r of fins.map(recit).filter(r => r.etapes.length > 1)) {
    const cle = r.etapes.map(e => e.cle).join(">");
    if (!vus.has(cle)) vus.set(cle, r);
  }
  return [...vus.values()].sort((a, b) => b.km - a.km);
}
/** Le chemin d'un ancêtre au départ de l'arbre, ou null. */
function chemin(i) {
  const suite = new Map(DEPARTS.map(d => [d, null])), file = [...DEPARTS];
  for (const j of file) for (const { q } of parents(j)) if (!suite.has(q)) { suite.set(q, j); file.push(q); }
  if (!suite.get(i)) return null;
  const c = [];
  for (let j = i; j; j = suite.get(j)) c.push(j);
  return c;
}
/** Les lieux qui disent le mieux un trajet : le premier, le dernier, et les plus grands pas entre les deux. */
function grandesEtapes(r) {
  const es = r.etapes, milieu = es.slice(1, -1).filter(e => e.km > 40 || es.length < 6).sort((a, b) => b.km - a.km).slice(0, 4);
  return es.filter((e, k) => !k || k === es.length - 1 || milieu.includes(e)).map(e => e.nom).filter((n, k, t) => n !== t[k - 1]);
}
function routes(rs) {
  return h("ul", {}, rs.map(r => h("li", { class: "route", style: teinte(r.b) }, h("button", { type: "button", onclick: () => suivre(r) },
    h("b", {}, grandesEtapes(r).map((x, k) => [k ? h("i", {}, " → ") : "", x])),
    h("span", { class: "sous" }, `${r.qui.length > 1 ? `De ${nom(r.qui[0])} à ${nom(r.qui.at(-1))}` : nom(r.qui[0])} · ${[r.ans, `${r.etapes.length} étapes`, enKm(r.km)].filter(Boolean).join(" · ")}`)))));
}
/** Une liste de trajets qui commence court. */
function liste(rs, n) {
  const suite = h("div", {}, routes(rs.slice(0, n)));
  if (rs.length > n) suite.append(h("div", { class: "actions" }, h("button", { type: "button", onclick: () => suite.replaceChildren(routes(rs)) }, `Voir les ${rs.length} trajets`)));
  return suite;
}
function panneauLignees(i = null) {
  const garder = r => carte.branche == null && carte.famille == null || garde(r.qui[0]);
  const bas = i && chemin(i), vers = bas ? [recit(bas)].filter(r => r.etapes.length > 1) : [];
  const rs = i ? lignees(i) : DEPARTS.flatMap(lignees).filter(garder);
  if (i && vers.length + rs.length === 1) return suivre(vers[0] || rs[0]);
  const branches = [...new Set(rs.map(r => r.b))].sort((a, b) => a - b);
  ouvrir(i ? `La lignée ${de(nom(i))}${nom(i)}` : "Suivre une lignée", [h("p", { class: "sous" }, "Lieu après lieu, d'un ancêtre à ses descendants. Les plus longs trajets d'abord, à vol d'oiseau."),
    vers.length > 0 && [h("h3", {}, "De cette personne au départ de l'arbre"), routes(vers)],
    i ? rs.length > 0 && [h("h3", {}, "De ses plus vieux ancêtres à elle"), liste(rs, 8)]
      : branches.map(b => [h("h3", {}, h("span", { class: "marque", style: teinte(b) }), D.branches[b] ?? "Autres"), liste(rs.filter(r => r.b === b), branches.length > 1 ? 3 : 8)]),
    !rs.length && !vers.length && h("p", {}, "Aucun trajet : il faut au moins deux lieux connus.")], { b: i ? null : $("c-suivre") });
}
/** Joue un récit sur la carte ; il s'ouvre sur la vue d'ensemble. */
function suivre(r) {
  versCarte(); fermer(); pause();
  Object.assign(carte, { sujet: "recit", recit: r });
  allerPas(-1);
}
function allerPas(k) {
  const r = carte.recit, points = new Map(), tout = k < 0;
  carte.pas = k;
  r.etapes.forEach((e, n) => {
    const p = pointEn(points, e.c);
    p.numeros.push(n + 1); p.faits.push(...e.faits.map(x => x.f));
    Object.assign(p, { b: r.b, rang: Math.max(p.rang, n === k ? 1000 : 500 - n), ici: p.ici || n === k, creux: !tout && p.creux !== false && n > k });
  });
  const fleches = r.etapes.slice(1).map((e, n) => ({ de: r.etapes[n], vers: e, c: e.sur, b: r.b, pale: !tout && n + 1 < k, neuve: n + 1 === k, n, dit: `${r.etapes[n].nom} → ${e.nom}, ${enKm(e.km)}` })).filter(f => tout || f.n < k);
  const vus = tout ? r.etapes : k ? [r.etapes[k - 1], r.etapes[k]] : [r.etapes[0]];
  carte.pilote.poser({ points: [...points.values()], fleches, ombres: ombres() });
  dessinerBarre();
  carte.pilote.voler(vus, 1100);
}
function finir() { pause(); Object.assign(carte, { sujet: "famille", recit: null, autour: null }); fermer(); const s = sujetFamille(); carte.pilote.poser(s); carte.pilote.voler(enEurope(s.points)); dessinerBarre(); }
const de = t => /^[aeiouéèêàâîôûœ]/i.test(t) ? "d'" : "de ";
function barreRecit() {
  const r = carte.recit, k = carte.pas, e = r.etapes[k], n = r.etapes.length, seul = r.chaine.length === 1;
  const lireRecit = () => {
    if (carte.lecture) return pause();
    lire(() => { if (carte.pas + 1 >= n) return false; allerPas(carte.pas + 1); return carte.pas + 1 < n; }, 5000);
    allerPas(k + 1 >= n ? 0 : k + 1);
  };
  const lien = j => h("button", { type: "button", class: "nom", onclick: () => depuisCarte(j) }, nom(j));
  const ans = x => duree(x.faits.map(y => y.f.a).filter(Boolean));
  const texte = e ? [h("h2", {}, e.nom, " ", h("small", {}, ans(e))),
    (k > 0 || e.trous.length > 0) && h("p", { class: "sous" }, k > 0 && `À ${enKm(e.km)} de ${r.etapes[k - 1].nom}, vers ${e.vers}. `, k > 0 && e.sur <= 3 && `Étape incertaine (${e.sur}/5). `, e.trous.length > 0 && [`Sans lieu connu entre les deux : `, e.trous.map((j, x) => [x ? ", " : "", lien(j)]), "."]),
    h("ul", { class: "faits" }, e.faits.map(({ j, f }) => h("li", {}, f.m && dessin(f.m[0]), h("span", {}, `${f.t} `, seul ? "" : [de(nom(j)), lien(j)], f.v && ` : ${f.v}`, f.d && h("span", { class: "sous" }, `${seul && !f.v ? "" : ", "}${f.d}`), cert(f.s) <= 3 && h("span", { class: "sous" }, ` (? ${cert(f.s)}/5)`)))))]
    : [h("h2", {}, `${r.lieux} lieux, ${seul ? "" : `${pluriel(r.qui.length, "génération")}, `}${enKm(r.km)}`, " ", h("small", {}, r.ans)), h("p", { class: "sous" }, `De ${r.etapes[0].nom} à ${r.etapes.at(-1).nom}, à vol d'oiseau. ${PRUDENCE}`)];
  return [h("div", { class: "recit", style: teinte(r.b) },
    h("div", { class: "titre" }, h("span", {}, seul ? ["La vie ", de(nom(r.chaine[0])), lien(r.chaine[0])] : ["De ", lien(r.qui[0]), " à ", lien(r.qui.at(-1))], e && ` · étape ${k + 1} sur ${n}`), h("button", { type: "button", class: "fermer", "aria-label": "Quitter ce trajet", onclick: finir }, "×")),
    h("div", { role: "status" }, texte),
    h("div", { class: "pas" }, h("button", { type: "button", class: "pilule", "data-foyer": "avant", disabled: k < 0, onclick: () => { pause(); allerPas(k - 1); } }, "← Précédent"),
      h("button", { type: "button", class: "pilule", "data-foyer": "jouer", "aria-label": carte.lecture ? "Pause" : "Lire", onclick: lireRecit }, carte.lecture ? "❚❚ Pause" : "▶ Lire"),
      h("button", { type: "button", class: "pilule forte", "data-foyer": "apres", disabled: k >= n - 1, onclick: () => { pause(); allerPas(k + 1); } }, k < 0 ? "Partir →" : "Suivant →")),
    h("div", { class: "jalons" }, r.etapes.map((x, m) => h("button", { type: "button", class: m < k && "fait-deja", "aria-current": m === k && "step", "aria-label": `Étape ${m + 1}, ${x.nom}`, title: x.nom, onclick: () => { pause(); allerPas(m); } }))))];
}

// ---------- les générations autour d'une personne, en grand
function autour(i) {
  versCarte(); fermer(); pause();
  Object.assign(carte, { sujet: "autour", autour: i });
  const sujet = carteGenerations(i, generations(i));
  carte.pilote.poser({ ...sujet, ombres: ombres() }); dessinerBarre();
  carte.pilote.voler(sujet.points);
}
function barreAutour() {
  const i = carte.autour, { compte } = carteGenerations(i, generations(i));
  return [h("div", { class: "recit", style: couleur(i) }, h("div", { class: "titre" }, h("span", {}, "Les générations autour ", de(nom(i)), h("button", { type: "button", class: "nom", onclick: () => depuisCarte(i) }, nom(i))), h("button", { type: "button", class: "fermer", "aria-label": "Quitter cette carte", onclick: finir }, "×")),
    h("p", { class: "sous" }, `${pluriel(compte.asc, "ancêtre")} et ${pluriel(compte.desc, "descendant")} sur la carte. Une flèche va du lieu de naissance d'un parent à celui de son enfant ; sans naissance connue, du premier lieu connu.`),
    h("div", { class: "pas" }, h("div", { class: "bloc" }, choixGenerations(i, () => autour(i)))))];
}

$("e-arbre").addEventListener("click", () => { pause(); fermer(); $("b-retour").hidden = true; noter(`#p=${etat.p}&vue=${etat.vue}`); ecran("arbre"); dessiner(); cadrer(); });
$("e-carte").addEventListener("click", versCarte);
$("b-retour").addEventListener("click", versCarte);
$("c-suivre").addEventListener("click", () => { pause(); if (bouton === $("c-suivre")) fermer(); else panneauLignees(); });
$("c-fleches").addEventListener("click", () => { carte.fleches = !carte.fleches; rafraichir(); });
$("c-plus").addEventListener("click", () => carte.pilote.zoomer(1.5));
$("c-moins").addEventListener("click", () => carte.pilote.zoomer(1 / 1.5));
$("c-tout").addEventListener("click", () => { pause(); carte.pilote.voler(carte.sujet === "recit" ? carte.recit.etapes : carte.sujet === "autour" ? carteGenerations(carte.autour, generations(carte.autour)).points : sujetFamille().points); });
monde.addEventListener("keydown", e => {
  if (e.target !== monde) return;
  const d = { ArrowLeft: [70, 0], ArrowRight: [-70, 0], ArrowUp: [0, 70], ArrowDown: [0, -70] }[e.key];
  if (d) carte.pilote.deplacer(...d); else if (e.key === "+" || e.key === "=") carte.pilote.zoomer(1.4); else if (e.key === "-") carte.pilote.zoomer(1 / 1.4); else return;
  e.preventDefault();
});
