/* Les données, puis l’arbre : mise en place, dessin, gestes et panneau. */
const D = /*DONNEES*/null;
const FOND = /*FOND*/null;
const P = D.personnes, U = D.unions;
const LARGE = 240, HAUT = 70, ECART_X = 92, ECART_Y = 14, CONJOINT = 16;
// Plusieurs arbres dans une page (fusion.rs) : un départ par famille.
const DEPARTS = D.familles ? D.familles.map(f => f.depart) : [D.depart];
const $ = id => document.getElementById(id);
const toile = $("toile"), plan = $("plan"), panneau = $("panneau");

// ---------- petits outils
function h(tag, attrs, ...enfants) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k === "style") e.style.cssText = v;
    else e.setAttribute(k, v === true ? "" : v);
  }
  e.append(...enfants.flat(9).filter(x => x != null && x !== false && x !== ""));
  return e;
}
function s(tag, attrs, ...enfants) {
  const e = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  e.append(...enfants);
  return e;
}
/** La certitude d'un score. Sans score, rien à signaler : la source est nommée dans la fiche. */
const cert = score => score ? +score[2] : 5;
const sansAccents = t => t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[łŁ]/g, "l").replace(/[øØ]/g, "o").toLowerCase();
/** Un texte pour les grands écrans, un plus court pour le téléphone. */
const selon = (long, court) => [h("span", { class: "large" }, long), h("span", { class: "etroit" }, court)];
const pluriel = (n, mot) => `${n} ${mot}${n > 1 ? "s" : ""}`;
function nom(i) {
  const p = P[i];
  if (p.vivant && !p.n) return "Vivant";
  return [p.p === "?" ? "(prénom inconnu)" : p.p, p.n === "?" ? "(nom inconnu)" : p.n].join(" ");
}
function vie(i) {
  const p = P[i];
  if (p.vivant) return DEPARTS.includes(i) ? "départ de l'arbre" : "en vie";
  if (p.ne && p.mort && p.mort !== "?") return `${p.ne} – ${p.mort}`;
  return [p.ne && `° ${p.ne}`, p.mort && (p.mort === "?" ? "†" : `† ${p.mort}`)].filter(Boolean).join(" ");
}
const couleur = i => P[i].b == null ? "" : `--c: var(--b${P[i].b % 4})`;
const parents = i => (P[i].par || []).flatMap(f => f.q.map(q => ({ q, f }))).sort((a, b) => (P[a.q].s === "F") - (P[b.q].s === "F"));
const unionsDe = i => (D.ordre[i] || []).map(k => U[k]);
const conjoint = (u, i) => u.e.find(e => e !== i);
const pistes = i => (P[i].no || []).filter(n => n.voir);
/** Certitude d'une union : sa meilleure preuve ; null si elle se déduit d'un enfant commun. */
const certUnion = u => { const c = [...(u.s ? [u] : []), ...(u.f || [])].map(x => cert(x.s)); return c.length ? Math.max(...c) : null; };

// ---------- les dessins
$("dessins").innerHTML = Object.entries({ ...D.dessins, pousse: { d: '<path d="M24 42V22"/><path class="v" d="M24 26C10 27 7 18 8 9c11 0 17 6 16 17z"/><path class="v" d="M24 22c0-9 6-14 16-13 1 9-5 15-16 13z"/><path class="m" d="M12 42c3-6 21-6 24 0z"/>' } })
  .map(([cle, x]) => `<symbol id="d-${cle}" viewBox="0 0 48 48">${x.d}</symbol>`).join("");
const dessin = cle => s("svg", { class: "d", viewBox: "0 0 48 48", "aria-hidden": "true" }, s("use", { href: `#d-${cle}` }));
const estMetier = f => f.k === "metier" || f.k === "diplome" && f.m?.[0] !== "diplome";
/** Les dessins des métiers d'une personne, sans répétition, les plus sûrs d'abord. */
const metiers = i => [...new Set((P[i].f || []).filter(estMetier).sort((a, b) => (cert(b.s) > 3) - (cert(a.s) > 3)).flatMap(f => f.m || []))];
/** Le rond d'une personne : son métier, sinon ses initiales ; une pousse pour un vivant sans nom. */
function medaillon(i) {
  const p = P[i], m = metiers(i)[0], lettres = [p.p, p.n].filter(x => x && x !== "?").map(x => x.replace(/^\(/, "")[0]).join("");
  return h("span", { class: "rond", style: couleur(i), "aria-hidden": "true" }, m ? dessin(m) : lettres || dessin("pousse"));
}

// ---------- état, gardé dans l'adresse de la page
const etat = { ecran: "arbre", p: D.depart, vue: "asc", gen: 3, choix: null, plis: new Map(), x: 0, y: 0, z: 1 };
function lireAdresse() {
  const q = new URLSearchParams(location.hash.slice(1));
  etat.ecran = q.has("carte") ? "carte" : "arbre";
  if (etat.ecran === "carte") return;
  etat.p = P[q.get("p")] ? q.get("p") : D.depart;
  etat.vue = q.get("vue") === "desc" ? "desc" : "asc";
}
function noter(adresse) {
  // Dans un aperçu (pièce jointe, cadre isolé), le navigateur refuse l'historique : la page marche sans.
  try { if (location.hash !== adresse) history.pushState(null, "", adresse); } catch { /* sans retour arrière */ }
}
/** Montre l'arbre ou la carte de la famille. Chacun garde sa place et son zoom. */
function ecran(nom) {
  etat.ecran = nom;
  if (nom === "arbre") pause();
  toile.hidden = nom !== "arbre"; $("carte").hidden = nom !== "carte";
  for (const x of ["arbre", "carte"]) $(`e-${x}`).setAttribute("aria-pressed", x === nom);
}
function aller(p, vue = etat.vue, ouvrir = true) {
  etat.p = p; etat.vue = vue; etat.plis.clear();
  noter(`#p=${p}&vue=${vue}`);
  ecran("arbre");
  if (ouvrir) fiche(p);
  dessiner(); cadrer();
}

// ---------- mise en place
let cartes = [], traits = [], ronds = [], parChemin = new Map(), taille = { l: 0, h: 0 };
const ouvert = (chemin, gen) => etat.plis.has(chemin) ? etat.plis.get(chemin) : gen < etat.gen;

/** Les frères et sœurs du départ commun, montrés ensemble à gauche de leurs parents. */
const fratrie = () => etat.vue === "asc" && D.commun?.ensemble.includes(etat.p) ? D.commun.ensemble : [];
const NOEUD = 34;  // de leurs cases au point où leurs traits se rejoignent

/** Ascendance : chaque parent à droite de son enfant ; renvoie la hauteur prise. */
function placerAsc(i, gen, y0, chemin) {
  const ps = parents(i), deplie = ps.length && ouvert(chemin, gen);
  const noeuds = [];
  let y = y0;
  if (deplie) for (const { q, f } of ps) {
    const [n, haut] = placerAsc(q, gen + 1, y, chemin + "/" + q);
    noeuds.push([n, f]); y += haut;
  }
  const haut = Math.max(y - y0, HAUT + ECART_Y);
  const milieu = noeuds.length ? (noeuds[0][0].y + noeuds.at(-1)[0].y) / 2 : y0;
  const tous = fratrie(), ensemble = tous.length > 1, sortie = ensemble && !gen ? NOEUD : 0;
  const carte = { i, x: gen * (LARGE + ECART_X) + (gen && ensemble ? NOEUD : 0), y: milieu, chemin, gen };
  cartes.push(carte); parChemin.set(chemin, carte);
  if (sortie) {
    const pas = HAUT + 14, place = k => milieu + (k - (tous.length - 1) / 2) * pas;
    tous.forEach((j, k) => {
      if (j === i) carte.y = place(k); else cartes.push({ i: j, x: carte.x, y: place(k), chemin: "~" + j, gen });
      traits.push({ x1: carte.x + LARGE, y1: place(k) + HAUT / 2, x2: carte.x + LARGE + sortie, y2: milieu + HAUT / 2, c: 0, court: true });
    });
  }
  for (const [n, f] of noeuds) traits.push({ x1: carte.x + LARGE + sortie, y1: milieu + HAUT / 2, x2: n.x, y2: n.y + HAUT / 2, c: f.s ? cert(f.s) : 0 });
  if (ps.length) ronds.push({ x: carte.x + LARGE + sortie, y: milieu + HAUT / 2, chemin, deplie, n: compter(i, q => parents(q).map(x => x.q)) });
  return [carte, haut];
}
/** Descendance : la personne, ses conjoints dessous, leurs enfants à droite. */
function placerDesc(i, gen, y0, chemin) {
  const us = unionsDe(i), enfants = us.flatMap(u => u.c.map(e => [e, u]));
  const deplie = enfants.length && ouvert(chemin, gen);
  const propre = (1 + us.filter(u => conjoint(u, i)).length) * (HAUT + 4) - 4 + ECART_Y + 8;
  const sortie = new Map();
  let y = y0;
  if (deplie) {
    const total = enfants.reduce((t, [e]) => t + hauteurDesc(e, gen + 1, chemin + "/" + e), 0);
    y += Math.max(0, (propre - total) / 2);
    for (const [e, u] of enfants) {
      const [n, haut] = placerDesc(e, gen + 1, y, chemin + "/" + e);
      sortie.set(u, [...(sortie.get(u) || []), n]); y += haut;
    }
  }
  const haut = Math.max(propre, y - y0);
  const carte = { i, x: gen * (LARGE + ECART_X), y: y0 + (haut - propre) / 2, chemin, gen };
  cartes.push(carte); parChemin.set(chemin, carte);
  let yu = carte.y;
  for (const u of us) {
    const c = conjoint(u, i);
    if (c) { yu += HAUT + 4; cartes.push({ i: c, x: carte.x + CONJOINT, y: yu, chemin: chemin + "+" + c, u }); }
    for (const n of sortie.get(u) || []) {
      const f = P[n.i].par.filter(f => f.q.some(q => u.e.includes(q)));
      const notes = f.filter(x => x.s).map(x => cert(x.s));
      traits.push({ x1: carte.x + LARGE, y1: yu + HAUT / 2, x2: n.x, y2: n.y + HAUT / 2, c: notes.length ? Math.min(...notes) : 0 });
    }
  }
  if (enfants.length) ronds.push({ x: carte.x + LARGE, y: carte.y + HAUT / 2, chemin, deplie, n: compter(i, q => unionsDe(q).flatMap(u => u.c)) });
  return [carte, haut];
}
function hauteurDesc(i, gen, chemin) {
  const us = unionsDe(i), propre = (1 + us.filter(u => conjoint(u, i)).length) * (HAUT + 4) - 4 + ECART_Y + 8;
  const enfants = us.flatMap(u => u.c);
  if (!enfants.length || !ouvert(chemin, gen)) return propre;
  return Math.max(propre, enfants.reduce((t, e) => t + hauteurDesc(e, gen + 1, chemin + "/" + e), 0));
}
function compter(i, suite) {
  const vus = new Set(), pile = suite(i);
  while (pile.length) { const q = pile.pop(); if (!vus.has(q)) { vus.add(q); pile.push(...suite(q)); } }
  return vus.size;
}

// ---------- dessin
function etiquetteCert(x, y, c) {
  const texte = c <= 3 ? `? ${c}/5` : `${c}/5`, l = c <= 3 ? 42 : 30;
  return s("g", { class: `cert c${c}` }, s("rect", { x: x - l / 2, y: y - 9, width: l, height: 18, rx: 3 }), Object.assign(s("text", { x, y: y + 4 }), { textContent: texte }));
}
function courbe(t) {
  if (t.court) return `M${t.x1} ${t.y1} C${t.x1 + 22} ${t.y1} ${t.x2 - 16} ${t.y2} ${t.x2} ${t.y2}`;
  const m = t.x1 + (t.x2 - t.x1) * .42;
  return `M${t.x1} ${t.y1} C${m} ${t.y1} ${m - 8} ${t.y2} ${t.x2 - 46} ${t.y2} H${t.x2}`;
}
function carteHtml(c) {
  const p = P[c.i], u = c.u;
  let ligne = vie(c.i);
  if (u && !p.vivant) {
    const m = (u.f || []).find(f => f.k === "mariage" && f.d), an = m && m.d.match(/\d{4}/g);
    const quand = m && (/^(avant|après|vers|entre)/.test(m.d) ? m.d.split(" ")[0] + " " : "") + an.join("-");
    ligne = [`× ${quand || ""}`.trim(), ligne].filter(Boolean).join(" · ");
  } else if (!p.vivant && p.lieu) ligne = [ligne, p.lieu].filter(Boolean).join(" · ");
  const doute = u && certUnion(u) != null && certUnion(u) <= 3 ? `union ? ${certUnion(u)}/5` : "";
  const piste = pistes(c.i).length ? `piste ${Math.max(...pistes(c.i).map(n => cert(n.s)))}/5` : "";
  return h("button", {
    type: "button", class: ["carte", u && "conjoint", p.vivant && "vivant", (c.chemin === etat.p || c.chemin[0] === "~") && "racine", c.i === etat.choix && "choisie"].filter(Boolean).join(" "),
    style: `left:${c.x}px;top:${c.y}px;${couleur(c.i)}`, "data-i": c.i, title: nom(c.i),
  }, medaillon(c.i), h("span", { class: "texte" }, h("span", { class: "qui" }, p.vivant && !p.n ? "Vivant" : [p.p === "?" ? "(prénom inconnu)" : p.p, " ", h("b", {}, p.n === "?" ? "(nom inconnu)" : p.n)]),
     h("span", { class: "vie" }, ligne)), (doute || piste) && h("span", { class: "piste" }, doute || piste));
}
function dessiner() {
  cartes = []; traits = []; ronds = []; parChemin = new Map();
  (etat.vue === "asc" ? placerAsc : placerDesc)(etat.p, 0, 0, etat.p);
  const haut = Math.min(...cartes.map(c => c.y));
  for (const o of [...cartes, ...ronds]) o.y -= haut;
  for (const t of traits) { t.y1 -= haut; t.y2 -= haut; }
  taille = { l: Math.max(...cartes.map(c => c.x)) + LARGE + 20, h: Math.max(...cartes.map(c => c.y)) + HAUT };
  const svg = s("svg", { width: taille.l, height: taille.h, "aria-hidden": "true" });
  for (const t of traits) svg.append(s("path", { class: `trait t${t.c}`, d: courbe(t) }));
  for (const t of traits) if (t.c && t.c < 5) svg.append(etiquetteCert(t.x2 - 25, t.y2, t.c));
  const mot = etat.vue === "asc" ? "ancêtre" : "descendant";
  plan.replaceChildren(svg, ...cartes.sort((a, b) => a.x - b.x || a.y - b.y).map(carteHtml), ...ronds.map(r => h("button", {
    type: "button", class: "plus", style: `left:${r.x}px;top:${r.y}px`, "data-chemin": r.chemin,
    "aria-label": r.deplie ? "Replier" : `Déplier ${pluriel(r.n, mot)}`, title: r.deplie ? "Replier" : `${pluriel(r.n, mot)} de plus`,
  }, r.deplie ? "−" : `+${r.n}`)));
  $("v-asc").setAttribute("aria-pressed", etat.vue === "asc");
  $("v-desc").setAttribute("aria-pressed", etat.vue === "desc");
  $("generations").value = etat.gen;
  const isole = D.isoles.some(g => g.includes(etat.p));
  const seul = cartes.length === 1 && (etat.vue === "asc" ? "Aucun parent établi pour cette personne." : "Aucun conjoint ni enfant établi pour cette personne.");
  const avis = [seul, isole && "Cette branche n'est pas reliée au départ : le lien ne vaut que 2/5. Voir « À relier »."].filter(Boolean).join(" ");
  $("avis").textContent = avis; $("avis").hidden = !avis;
}

// ---------- déplacement et zoom
function poser() { plan.style.transform = `translate(${etat.x}px, ${etat.y}px) scale(${etat.z})`; }
function zoomer(k, cx = toile.clientWidth / 2, cy = toile.clientHeight / 2) {
  const z = Math.min(2.5, Math.max(.12, etat.z * k));
  etat.x = cx - (cx - etat.x) * z / etat.z; etat.y = cy - (cy - etat.y) * z / etat.z; etat.z = z;
  poser();
}
/** Cadre l'arbre ; sans « tout », garde une taille lisible et part de la personne au centre. */
function cadrer(tout = false) {
  const marge = { g: 14, h: $("avis").hidden ? 60 : 64 + $("avis").offsetHeight, b: 58 };
  const l = toile.clientWidth - 2 * marge.g, haut = toile.clientHeight - marge.h - marge.b;
  const z = Math.min(1, l / taille.l, haut / taille.h);
  etat.z = tout ? Math.max(.12, z) : Math.max(innerWidth < 760 ? .8 : .85, z);
  const tete = cartes.filter(c => c.gen === 0), centre = { x: tete[0].x, y: (Math.min(...tete.map(c => c.y)) + Math.max(...tete.map(c => c.y))) / 2 };
  const libre = (dispo, t) => Math.max(0, (dispo - t * etat.z) / 2);
  etat.x = marge.g + Math.min(libre(l, taille.l), 60) - (taille.l * etat.z > l ? centre.x * etat.z : 0);
  etat.y = taille.h * etat.z <= haut ? marge.h + libre(haut, taille.h) : marge.h + haut / 2 - (centre.y + HAUT / 2) * etat.z;
  poser();
}
/** Ramène une carte dans la partie visible, par exemple quand la fiche vient de s'ouvrir. */
function montrer(i) {
  const c = cartes.find(c => c.i === i);
  if (!c) return;
  const x = etat.x + c.x * etat.z, y = etat.y + c.y * etat.z, l = LARGE * etat.z, t = HAUT * etat.z;
  const bord = (v, d, min, max) => v < min ? min - v : v + d > max ? Math.max(min - v, max - v - d) : 0;
  etat.x += bord(x, l, 10, toile.clientWidth - 20); etat.y += bord(y, t, 56, toile.clientHeight - 54);
  poser();
}
const doigts = new Map();
let bouge = false, depart = null;
toile.addEventListener("pointerdown", e => {
  if (e.target.closest(".outils") || e.button > 0) return;
  doigts.set(e.pointerId, [e.clientX, e.clientY]);
  if (doigts.size === 1) { bouge = false; depart = [e.clientX, e.clientY]; }
});
toile.addEventListener("pointermove", e => {
  const avant = doigts.get(e.pointerId);
  if (!avant) return;
  const ici = [e.clientX, e.clientY];
  if (!bouge && doigts.size === 1 && Math.hypot(ici[0] - depart[0], ici[1] - depart[1]) < 6) return;
  if (!bouge) { bouge = true; toile.classList.add("glisse"); for (const d of doigts.keys()) toile.setPointerCapture(d); }
  if (doigts.size === 1) { etat.x += ici[0] - avant[0]; etat.y += ici[1] - avant[1]; poser(); }
  else {
    const autre = [...doigts].find(([d]) => d !== e.pointerId)[1], r = toile.getBoundingClientRect();
    const d0 = Math.hypot(avant[0] - autre[0], avant[1] - autre[1]), d1 = Math.hypot(ici[0] - autre[0], ici[1] - autre[1]);
    etat.x += (ici[0] - avant[0]) / 2; etat.y += (ici[1] - avant[1]) / 2;
    if (d0 > 0) zoomer(d1 / d0, (ici[0] + autre[0]) / 2 - r.left, (ici[1] + autre[1]) / 2 - r.top);
  }
  doigts.set(e.pointerId, ici);
});
for (const fin of ["pointerup", "pointercancel"]) addEventListener(fin, e => {
  doigts.delete(e.pointerId);
  if (!doigts.size) toile.classList.remove("glisse");
});
toile.addEventListener("click", e => {
  if (bouge) { bouge = false; return; }
  const rond = e.target.closest(".plus"), carte = e.target.closest(".carte");
  if (rond) {
    const chemin = rond.dataset.chemin, avant = parChemin.get(chemin), y = avant.y, x = avant.x;
    etat.plis.set(chemin, rond.textContent !== "−");
    dessiner();
    const apres = parChemin.get(chemin);
    etat.x += (x - apres.x) * etat.z; etat.y += (y - apres.y) * etat.z;
    poser();
    plan.querySelector(`.plus[data-chemin="${CSS.escape(chemin)}"]`)?.focus({ preventScroll: true });
  } else if (carte) { fiche(carte.dataset.i); montrer(carte.dataset.i); }
});
toile.addEventListener("dblclick", e => { const c = e.target.closest(".carte"); if (c) aller(c.dataset.i); });
toile.addEventListener("wheel", e => {
  e.preventDefault();
  const r = toile.getBoundingClientRect(), pas = e.deltaMode === 1 ? 30 : 1;
  zoomer(Math.exp(-Math.max(-120, Math.min(120, e.deltaY * pas)) * (e.ctrlKey ? .01 : .002)), e.clientX - r.left, e.clientY - r.top);
}, { passive: false });
toile.addEventListener("keydown", e => {
  if (e.target.matches("select")) return;
  const d = { ArrowLeft: [70, 0], ArrowRight: [-70, 0], ArrowUp: [0, 70], ArrowDown: [0, -70] }[e.key];
  if (d) { etat.x += d[0]; etat.y += d[1]; poser(); }
  else if (e.key === "+" || e.key === "=") zoomer(1.25);
  else if (e.key === "-") zoomer(.8);
  else return;
  e.preventDefault();
});
// Une carte atteinte au clavier doit être visible : le navigateur ne doit pas faire défiler la toile lui-même.
toile.addEventListener("focusin", e => { if (e.target.matches(".carte:focus-visible")) montrer(e.target.dataset.i); });
toile.addEventListener("scroll", () => { toile.scrollLeft = toile.scrollTop = 0; });

// ---------- panneau
let bouton = null, origine = null;
const etroit = matchMedia("(max-width: 760px)");
function ouvrir(titre, contenu, { b = null, image = null } = {}) {
  const avant = panneau.hidden, ici = document.activeElement, clavier = ici?.matches(":focus-visible") && ici !== champ;
  if (clavier && !panneau.contains(ici)) origine = ici;
  const tete = h("h2", { tabindex: -1 }, titre);
  panneau.replaceChildren(h("div", { class: "entete" },
    h("button", { type: "button", class: "poignee", "aria-label": "Agrandir ou réduire le volet", onclick: () => { if (!tiree) panneau.classList.toggle("haut"); tiree = false; } }),
    image, tete, h("button", { type: "button", class: "fermer", "aria-label": "Fermer", onclick: fermer }, "×")), ...contenu.flat(9).filter(Boolean));
  panneau.hidden = false; panneau.scrollTop = 0;
  if (avant) panneau.classList.remove("haut");
  document.body.classList.add("volet"); document.body.classList.remove("menu");
  bouton?.setAttribute("aria-expanded", false); bouton = b; b?.setAttribute("aria-expanded", true);
  if (clavier) tete.focus({ preventScroll: true });
}
/** Au clavier, fermer le volet ramène là d'où il s'est ouvert, même si la case ou le point a été redessiné. */
function revenir() {
  if (!panneau.contains(document.activeElement)) return;
  const o = origine, meme = o && (o.isConnected ? o : o.dataset.i ? plan.querySelector(`.carte[data-i="${CSS.escape(o.dataset.i)}"]`) : o.dataset.cles && carte.pilote?.groupeDe(o.dataset.cles));
  (meme || (etat.ecran === "carte" ? monde : toile)).focus({ preventScroll: true });
}
// Sur téléphone, le volet se tire : vers le haut il s'agrandit, vers le bas il se réduit puis se ferme. Lire plus bas l'agrandit aussi.
let tire = null, tiree = false;
panneau.addEventListener("pointerdown", e => { tiree = false; tire = e.isPrimary && e.target.closest(".entete") && !e.target.closest(".fermer") ? e.clientY : null; });
addEventListener("pointercancel", () => { tire = null; });
addEventListener("pointerup", e => {
  const d = tire == null || !etroit.matches ? 0 : e.clientY - tire;
  tire = null; tiree = Math.abs(d) > 30;
  if (d < -30) panneau.classList.add("haut");
  else if (d > 30) { if (panneau.classList.contains("haut")) panneau.classList.remove("haut"); else fermer(); }
});
panneau.addEventListener("scroll", () => { if (etroit.matches && panneau.scrollTop > 60) panneau.classList.add("haut"); });
function choisir(i) {
  etat.choix = i;
  for (const c of plan.querySelectorAll(".carte")) c.classList.toggle("choisie", c.dataset.i === i);
}
function fermer() {
  revenir(); origine = null;
  panneau.hidden = true; panneau.classList.remove("haut"); document.body.classList.remove("volet");
  bouton?.setAttribute("aria-expanded", false); bouton = null; choisir(null); carte.pilote?.marquer([]);
}

const score = x => x && h("span", { class: cert(x) <= 3 ? "score faible" : "score", title: `Qualité ${x[0]}, certitude ${cert(x)} sur 5` },
  (cert(x) <= 3 ? "? " : "") + x, h("i", { "aria-hidden": "true" }, "●".repeat(cert(x)) + "○".repeat(5 - cert(x))));
const sources = cles => cles?.length ? h("span", { class: "sources" }, "Source : ", cles.map((k, n) => [n ? " ; " : "",
  h("a", { href: D.sources[k].u, target: "_blank", rel: "noopener" }, D.sources[k].t),
  D.sources[k].l && [" (", h("a", { href: D.sources[k].l, target: "_blank", rel: "noopener" }, "en ligne"), ")"]])) : null;
const pourquoi = o => o.w && h("span", { class: "pourquoi" }, o.w[0].toUpperCase() + o.w.slice(1) + ".");
const lienNom = i => h("button", { type: "button", class: "nom", onclick: () => voir(i) }, nom(i));
const avecDates = i => [lienNom(i), vie(i) && !P[i].vivant ? h("span", { class: "sous" }, " " + vie(i)) : null];
const bloc = (o, quoi, dit) => h("li", { class: o.m ? "fait illustre" : "fait" }, o.m && dessin(o.m[0]), h("div", {}, h("span", { class: "tete" }, h("span", { class: "quoi" }, quoi), score(o.s)),
  dit && h("span", { class: "dit" }, dit), pourquoi(o), sources(o.src)));
const fait = f => bloc(f, f.t, [[f.d, f.l].filter(Boolean).join(", "), [f.p, f.v].filter(Boolean).join(" ; ")].filter(Boolean).join(" — "));

