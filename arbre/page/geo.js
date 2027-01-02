/* Les cartes de géographie : lieux, trajets, et le moteur qui les dessine. */
const LIEUX = D.lieux;
const tactile = matchMedia("(pointer: coarse)").matches, calme = matchMedia("(prefers-reduced-motion: reduce)");
const teinte = b => b == null ? "" : `--c: var(--b${b % 4})`;

/** Relit un tracé de fond-de-carte.rs : une suite d'écarts codés en caractères. */
function decoder(t) {
  let d = "", x = 0, y = 0, k = 0;
  const lire = () => {
    let b, r = 0, pas = 0;
    do { b = t.charCodeAt(k++) - 63; r |= (b & 31) << pas; pas += 5; } while (b >= 32);
    return r & 1 ? ~(r >> 1) : r >> 1;
  };
  while (k < t.length) { x += lire(); y += lire(); d += `${d ? "L" : "M"}${x} ${-y}`; }
  return d;
}
const fonds = {};
const fond = zone => fonds[zone] ??= Object.entries(FOND[zone]).map(([nom, traces]) => [nom, traces.map(decoder).join(nom === "terre" ? "Z" : "")]);

{ const c = FOND.cadre; $("dessins").append(s("clipPath", { id: "coupe" }, s("rect", { x: c[0] + 20, y: -c[3] + 20, width: c[2] - c[0] - 40, height: c[3] - c[1] - 40 }))); }

// ---------- les lieux d'une personne
/** Les faits situés d'une vie, dans l'ordre, puis ceux que rien ne permet de ranger (« hors »). */
function etapes(i) {
  const lire = (rangs, hors) => (rangs || []).map(([k, u]) => ({ f: (u == null ? P[i] : U[u]).f[k], hors }));
  return [...lire(P[i].e, false), ...lire(P[i].h, true)];
}
const surCarte = f => LIEUX[f.c].x != null;
const cleDe = c => `${LIEUX[c].x},${LIEUX[c].y}`;
function pointEn(points, c) {
  const l = LIEUX[c], cle = cleDe(c);
  if (!points.has(cle)) points.set(cle, { cle, x: l.x, y: l.y, nom: l.t, long: l.n, probable: l.pr, faits: [], gens: [], numeros: [], rang: 0 });
  return points.get(cle);
}
/** Le lieu qui place une personne : sa naissance, sinon son premier lieu connu. */
const ancres = new Map();
function ancre(i) {
  if (!ancres.has(i)) {
    const fs = etapes(i).map(e => e.f).filter(surCarte);
    ancres.set(i, fs.find(f => f.k === "naissance" || f.k === "bapteme") || fs[0]);
  }
  return ancres.get(i);
}
/** La première et la dernière année que dit un fait ; null sans date, ou avec une date ouverte (« avant », « après »). `j` ne sert qu'à trier. */
const annees = f => f.y == null ? null : Array.isArray(f.y) ? f.y : [f.y, f.y];
const estNaissance = f => f.k === "naissance" || f.k === "bapteme";

/** Distance à vol d'oiseau, en kilomètres, et direction entre deux points de la carte. */
const latitude = y => 2 * Math.atan(Math.exp(y / 1000 * Math.PI / 180)) - Math.PI / 2;
function ecart(a, z) {
  const [p, q] = [latitude(a.y), latitude(z.y)], dl = (z.x - a.x) / 1000 * Math.PI / 180;
  const km = 12742 * Math.asin(Math.sqrt(Math.sin((q - p) / 2) ** 2 + Math.cos(p) * Math.cos(q) * Math.sin(dl / 2) ** 2));
  const cap = Math.atan2(Math.sin(dl) * Math.cos(q), Math.cos(p) * Math.sin(q) - Math.sin(p) * Math.cos(q) * Math.cos(dl));
  return { km, vers: ["le nord", "le nord-est", "l'est", "le sud-est", "le sud", "le sud-ouest", "l'ouest", "le nord-ouest"][Math.round(cap / (Math.PI / 4) + 8) % 8] };
}
const enKm = km => `${(km < 20 ? Math.round(km) : Math.round(km / 10) * 10).toLocaleString("fr")} km`;

/** Une vie : un point par lieu, une flèche d'un lieu connu au suivant. */
function carteVie(i) {
  const points = new Map(), arrets = [];
  for (const { f, hors } of etapes(i).filter(e => surCarte(e.f))) {
    const p = pointEn(points, f.c);
    p.faits.push(f);
    if (hors) continue;
    if (arrets.at(-1)?.p !== p) { arrets.push({ p, n: arrets.length + 1, faits: [] }); p.numeros.push(arrets.length); }
    arrets.at(-1).faits.push(f);
  }
  const force = a => Math.max(...a.faits.map(f => cert(f.s)));
  for (const p of points.values()) Object.assign(p, { b: P[i].b, creux: !p.numeros.length, rang: p.numeros.length ? 100 - p.numeros[0] : 0 });
  return { points: [...points.values()], arrets, perdus: [...new Set(etapes(i).filter(e => !surCarte(e.f)).map(e => e.f.l))],
    fleches: arrets.slice(1).map((a, k) => ({ de: arrets[k].p, vers: a.p, c: Math.min(force(arrets[k]), force(a)), b: P[i].b, dit: `${arrets[k].p.nom} → ${a.p.nom}` })) };
}
/** La flèche du lieu d'un parent à celui de son enfant ; null si l'un des deux n'est pas situé. */
function flecheVers(points, parent, enfant, f, b) {
  const de = ancre(parent), vers = ancre(enfant);
  if (!de || !vers) return null;
  const a = pointEn(points, de.c), z = pointEn(points, vers.c);
  return a === z ? null : { de: a, vers: z, b, parent, enfant, c: Math.min(...[f?.s, de.s, vers.s].filter(Boolean).map(cert)), dit: `${nom(parent)} (${a.nom}) → ${nom(enfant)} (${z.nom})` };
}
/** Les générations autour d'une personne : une flèche du lieu de chaque parent à celui de son enfant. */
function carteGenerations(i, n) {
  const rang = new Map([[i, 0]]), liens = [], points = new Map();
  for (const sens of [-1, 1]) {
    for (let g = 1, file = [i]; g <= n && file.length; g++) {
      const suite = [];
      for (const j of file) {
        const voisins = sens < 0 ? parents(j).map(({ q, f }) => [q, q, j, f])
          : unionsDe(j).flatMap(u => u.c.map(e => [e, j, e, P[e].par.find(f => f.q.includes(j))]));
        for (const [v, parent, enfant, f] of voisins) {
          liens.push([parent, enfant, f, P[v].b]);
          if (!rang.has(v)) { rang.set(v, sens * g); suite.push(v); }
        }
      }
      file = suite;
    }
  }
  const compte = { asc: 0, desc: 0, sans: 0 };
  for (const [j, g] of rang) {
    const f = ancre(j);
    if (!f) { compte.sans += !P[j].vivant; continue; }
    pointEn(points, f.c).gens.push({ j, g, f });
    if (g) compte[g < 0 ? "asc" : "desc"]++;
  }
  for (const p of points.values()) {
    const b = new Set(p.gens.map(x => P[x.j].b));
    Object.assign(p, { b: b.size === 1 ? [...b][0] : null, soi: p.gens.some(x => !x.g), creux: p.gens.every(x => x.g > 0),
      rang: Math.max(...p.gens.map(x => 100 - Math.abs(x.g))) + Math.min(.9, p.gens.length / 100) });
  }
  const fleches = liens.map(([parent, enfant, f, b]) => flecheVers(points, parent, enfant, f, b)).filter(Boolean);
  return { points: [...points.values()], fleches, compte };
}
const GENERATIONS = { "-1": "parent", "-2": "grand-parent", "-3": "arrière-grand-parent", 1: "enfant", 2: "petit-enfant", 3: "arrière-petit-enfant" };
const degre = g => GENERATIONS[g] || (g < 0 ? `ancêtre, génération ${-g}` : `descendant, génération ${g}`);

// ---------- le moteur
const plume = document.createElement("canvas").getContext("2d");
function largeurTexte(t, police) { plume.font = police; return plume.measureText(t).width; }
const texteSvg = (attrs, t) => Object.assign(s("text", attrs), { textContent: t });
const titreSvg = t => Object.assign(s("title", {}), { textContent: t });

/** Le vol d'une vue à l'autre : on recule, on avance, on redescend (van Wijk et Nuij, 2003). `w` : largeur vue. */
function vol([x0, y0, w0], [x1, y1, w1]) {
  const dx = x1 - x0, dy = y1 - y0, d2 = dx * dx + dy * dy, r = Math.SQRT2;
  if (d2 < 1) { const S = Math.log(w1 / w0) / r; return { S: Math.abs(S), en: t => [x0 + t * dx, y0 + t * dy, w0 * Math.exp(r * t * S)] }; }
  const d1 = Math.sqrt(d2), b = (w, q) => (w1 * w1 - w0 * w0 + q * 4 * d2) / (4 * w * d1), rang = x => Math.log(Math.sqrt(x * x + 1) - x);
  const r0 = rang(b(w0, 1)), S = (rang(b(w1, -1)) - r0) / r, c0 = Math.cosh(r0);
  return { S, en: t => { const q = r * t * S + r0, u = w0 / (2 * d1) * (c0 * Math.tanh(q) - Math.sinh(r0)); return [x0 + u * dx, y0 + u * dy, w0 * c0 / Math.cosh(q)]; } };
}

/**
 * Dessine une carte dans sa boîte et renvoie de quoi la piloter.
 * Un sujet : { points, fleches, ombres } ; un point : lieu, `gens` ou `faits`, `numeros`, `rang` (le plus grand d'abord) ;
 * `famille` : point translucide, en parts de couleur ; `pale`, `neuf`, `ici` : son état.
 * Options : choisir(points), choisirFleche(flèche), toucher() à chaque geste, libre (la molette zoome), marges, reserve (px à droite des boutons).
 */
function cartographier(boite, sujet, options) {
  const svg = s("svg", { class: options.libre ? "geo gestes" : "geo" }), base = s("g", {}), dessus = s("g", {});
  svg.append(base, dessus);
  boite.prepend(svg);
  let { points, fleches, ombres = [] } = sujet;
  let l = 0, t = 0, k = 1, cx = 0, cy = 0, zone = null, touchee = false, choisis = new Set(), groupes = [], attente = 0, envol = 0, fraiche = false, but = null;
  const px = p => [(p.x - cx) * k + l / 2, (cy - p.y) * k + t / 2];
  const bornerK = v => Math.min(8, Math.max(.0016, v));

  /** La vue qui montre ces points, sans que les boutons les couvrent. `serre` : la plus petite largeur, en millièmes de degré. */
  function vueSur(ps, serre) {
    const xs = ps.map(p => p.x), ys = ps.map(p => p.y), etendue = serre || (ps.length > 1 ? 130 : 1500);
    const m = options.marges?.(l, t) || { g: Math.min(55, l * .15), d: Math.min(55, l * .15), h: Math.min(45, t * .18), b: Math.min(45, t * .18) };
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const n = bornerK(Math.min(Math.max(40, l - m.g - m.d) / Math.max(x1 - x0, etendue), Math.max(40, t - m.h - m.b) / Math.max(y1 - y0, etendue * .5)));
    return [(x0 + x1) / 2 - (m.g - m.d) / 2 / n, (y0 + y1) / 2 + (m.h - m.b) / 2 / n, n];
  }
  function cadrer(ps = points, serre) {
    but = { ps, serre }; touchee = false;
    if (!l || !t || !ps.length) return;
    cancelAnimationFrame(envol); envol = 0;
    [cx, cy, k] = vueSur(ps, serre); dessiner();
  }
  function voler(ps, serre) {
    but = { ps, serre }; touchee = false;
    if (!l || !t || !ps.length) return;
    cancelAnimationFrame(envol);
    const cible = vueSur(ps, serre), v = vol([cx, cy, l / k], [cible[0], cible[1], l / cible[2]]), duree = Math.min(1500, Math.max(250, v.S * 420));
    if (calme.matches || v.S < .02) { envol = 0; [cx, cy, k] = cible; return arriver(); }
    const debut = performance.now();
    const pas = ici => {
      const x = Math.min(1, Math.max(0, ici - debut) / duree), e = x < .5 ? 2 * x * x : 1 - (2 - 2 * x) ** 2 / 2;
      if (x === 1) { envol = 0; [cx, cy, k] = cible; return arriver(); }
      const [a, b, w] = v.en(e); cx = a; cy = b; k = l / w; dessiner();
      envol = requestAnimationFrame(pas);
    };
    envol = requestAnimationFrame(pas);
  }
  function arriver() { fraiche = true; dessiner(); fraiche = false; }

  const rayon = n => n > 1 ? Math.min(20, Math.max(9, 6.5 + 1.75 * Math.sqrt(n))) : 6.5;
  const pince = tactile ? 38 : 27;
  function grouper() {
    groupes = [];
    for (const p of [...points].sort((a, b) => b.rang - a.rang)) {
      const [x, y] = px(p), r = p.famille ? (p.pale ? 5 : rayon(p.gens.length)) : p.numeros.length || p.gens.length > 1 ? 11 : p.soi ? 9 : 7;
      const g = groupes.find(g => Math.hypot(g.x - x, g.y - y) < (!p.famille ? (g.r + r) * .8 : p.pale ? g.points[0].pale ? 12 : g.r : Math.max(pince, (g.r + r) * .8)));
      if (!g) groupes.push({ x, y, r, n: p.gens.length, points: [p] });
      else { g.points.push(p); if (p.famille) g.r = rayon(g.n += p.gens.length); }
    }
    for (const g of groupes) {
      const tete = g.points[0], autres = g.points.filter(p => !p.pale).length - 1, b = new Set(g.points.map(p => p.b));
      g.b = b.size === 1 ? [...b][0] : null;
      g.nom = tete.nom + (autres > 0 ? ` +${pluriel(autres, "lieu").replace(/s$/, "x")}` : "");
      if (tete.famille) {
        g.pale = tete.pale;
        const gens = new Map(g.points.filter(p => !p.pale).flatMap(p => p.gens.map(x => [x.j, ton(x.j) ?? -1])));
        g.parts = [...gens.values()].reduce((m, b) => m.set(b, (m.get(b) || 0) + 1), new Map());
        g.r = g.l = g.pale ? 5 : rayon(gens.size);
        g.texte = gens.size > 1 ? `${gens.size}` : "";
        continue;
      }
      const n = g.points.flatMap(p => p.numeros).sort((a, b) => a - b), gens = g.points.reduce((x, p) => x + p.gens.length, 0);
      g.texte = n.length ? (n.length > 2 && n.at(-1) - n[0] === n.length - 1 ? `${n[0]}–${n.at(-1)}` : n.length > 4 ? `${n[0]}…${n.at(-1)}` : n.join("·")) : gens > 1 ? `${gens}` : "";
      if (g.texte) g.r = Math.max(g.r, 11);
      g.l = Math.max(g.r, g.texte ? largeurTexte(g.texte, "600 11.5px system-ui") / 2 + 6 : 0);
    }
  }
  function arc(a, z, f) {
    const dx = z.x - a.x, dy = z.y - a.y, d = Math.hypot(dx, dy);
    if (d < a.l + z.l + 12) return null;
    // Une flèche douteuse se courbe un peu plus : elle ne se confond pas avec une sûre entre les mêmes points.
    const bosse = Math.min(d * .16, 46) * (f.doute ? 1.7 : 1), mx = (a.x + z.x) / 2 + dy / d * bosse, my = (a.y + z.y) / 2 - dx / d * bosse;
    const vers = (x0, y0, x1, y1) => { const n = Math.hypot(x1 - x0, y1 - y0); return [(x1 - x0) / n, (y1 - y0) / n]; };
    const [ux, uy] = vers(a.x, a.y, mx, my), [vx, vy] = vers(mx, my, z.x, z.y);
    const bord = (g, x, y) => Math.min(g.l / Math.max(.01, Math.abs(x)), g.r / Math.max(.01, Math.abs(y)), Math.hypot(g.l, g.r)) + 3;
    const ra = bord(a, ux, uy), rz = bord(z, vx, vy), e = Math.min(5, 1.6 + Math.log2(f.n) * .8), o = 4.5 + e * .8, long = 8 + e;
    const bx = z.x - vx * rz, by = z.y - vy * rz, hx = bx - vx * long, hy = by - vy * long;
    const d1 = `M${a.x + ux * ra} ${a.y + uy * ra} Q${mx} ${my} ${hx} ${hy}`;
    const prise = s("path", { class: "prise", d: d1 }, titreSvg(f.liens.slice(0, 12).map(x => x.dit).join("\n") + (f.liens.length > 12 ? `\net ${f.liens.length - 12} autres` : "")));
    if (options.choisirFleche) { prise.style.cursor = "pointer"; prise.addEventListener("click", () => bouge || options.choisirFleche(f)); }
    return s("g", { class: ["fleche", f.pale && "pale", f.flux && "flux", f.neuve && fraiche && "neuve"].filter(Boolean).join(" "), style: teinte(f.b) },
      s("path", { class: f.doute ? "arc doute" : "arc", d: d1, "stroke-width": e, ...(f.neuve && fraiche && !f.doute && { pathLength: 1 }) }),
      s("path", { class: "pointe", d: `M${bx} ${by} L${hx - vy * o} ${hy + vx * o} L${hx + vy * o} ${hy - vx * o}Z` }), prise);
  }
  /** Le rond d'un groupe de la carte de famille : une part par branche, translucide. */
  function parts(g) {
    if (g.pale || g.parts.size < 2) return [s("circle", { class: "part", cx: g.x, cy: g.y, r: g.r, style: teinte(g.pale ? g.b : [...g.parts.keys()].map(b => b < 0 ? null : b)[0]) })];
    const total = [...g.parts.values()].reduce((a, b) => a + b, 0);
    let angle = -Math.PI / 2;
    return [...g.parts].sort((a, b) => a[0] - b[0]).map(([b, n]) => {
      const de = angle, a = angle += 2 * Math.PI * n / total, en = x => `${g.x + g.r * Math.cos(x)} ${g.y + g.r * Math.sin(x)}`;
      return s("path", { class: "part", style: teinte(b < 0 ? null : b), d: `M${g.x} ${g.y}L${en(de)}A${g.r} ${g.r} 0 ${a - de > Math.PI ? 1 : 0} 1 ${en(a)}Z` });
    });
  }
  function dessiner() {
    attente = 0;
    if (!l || !t) return;
    const [x0, x1, y0, y1] = [cx - l / 2 / k, cx + l / 2 / k, cy - t / 2 / k, cy + t / 2 / k], c = FOND.cadre;
    // L'Europe a son fond détaillé. Si la vue déborde, il se pose sur celui du monde ; de très loin, le monde suffit.
    const dedans = x0 >= c[0] && y0 >= c[1] && x1 <= c[2] && y1 <= c[3], voulue = dedans ? "europe" : k > .006 && x0 < c[2] && x1 > c[0] && y0 < c[3] && y1 > c[1] ? "monde europe" : "monde";
    if (voulue !== zone) {
      zone = voulue;
      // Rogné d'un cheveu : les bords de coupe du fond détaillé feraient un filet.
      base.replaceChildren(...zone.split(" ").map((z, n) => s("g", n ? { "clip-path": "url(#coupe)" } : {}, ...(n ? [s("rect", { class: "mer", x: c[0] + 60, y: -c[3] + 60, width: c[2] - c[0] - 120, height: c[3] - c[1] - 120 })] : []), ...fond(z).map(([nom, d]) => s("path", { class: nom, d })))));
    }
    base.setAttribute("transform", `translate(${l / 2 - cx * k} ${t / 2 + cy * k}) scale(${k})`);
    const riviere = base.querySelector(".riviere");
    if (riviere) riviere.style.display = k > .06 ? "" : "none";

    grouper();
    const pris = groupes.map(g => [g.x - g.l - 2, g.y - g.r - 2, g.x + g.l + 2, g.y + g.r + 2]);
    const libre = (r, marge = 2) => r[0] > marge && r[1] > marge && r[2] < l - marge && r[3] < t - marge && !pris.some(q => r[0] < q[2] && r[2] > q[0] && r[1] < q[3] && r[3] > q[1]);
    pris.push([l - (options.reserve || 132), t - 58, l, t]);  // les boutons
    const chez = new Map(groupes.flatMap(g => g.points.map(p => [p.cle, g]))), liens = new Map();
    for (const f of fleches) {
      if (f.neuve && envol) continue;  // elle se trace à l'arrivée
      const a = chez.get(f.de.cle), z = chez.get(f.vers.cle), doute = f.c <= 3, cle = `${groupes.indexOf(a)}>${groupes.indexOf(z)}>${doute}`;
      if (!a || !z || a === z) continue;
      const v = liens.get(cle);
      if (v) { v.n++; v.liens.push(f); if (v.b !== f.b) v.b = null; v.neuve ||= f.neuve; v.pale &&= f.pale; }
      else liens.set(cle, { a, z, doute, n: 1, b: f.b, liens: [f], neuve: f.neuve, pale: f.pale, flux: f.flux });
    }
    const noms = [], decor = [], voile = s("g", { class: "ombres" });
    for (const o of ombres) {
      const [x, y] = px(o);
      if (x > -9 && y > -9 && x < l + 9 && y < t + 9 && !chez.has(o.cle)) voile.append(s("circle", { class: "ombre", cx: x, cy: y, r: 4, style: teinte(o.b) }));
    }
    for (const g of groupes) {
      if (g.pale || g.x < 0 || g.y < 0 || g.x > l || g.y > t) continue;
      const w = largeurTexte(g.nom, "600 12.5px system-ui"), h2 = 8;
      const ou = [[g.x + g.l + 5, g.y], [g.x - g.l - 5 - w, g.y], [g.x - w / 2, g.y - g.r - 11], [g.x - w / 2, g.y + g.r + 11],
        [g.x + g.l, g.y - g.r - 6], [g.x + g.l, g.y + g.r + 6], [g.x - g.l - w, g.y - g.r - 6], [g.x - g.l - w, g.y + g.r + 6]]
        .find(([x, y]) => libre([x, y - h2, x + w, y + h2]));
      if (!ou) continue;
      pris.push([ou[0] - 2, ou[1] - h2, ou[0] + w + 2, ou[1] + h2]);
      noms.push(texteSvg({ class: "lieu", x: ou[0], y: ou[1] + 4.5 }, g.nom));
    }
    const vue = (x, y) => x > x0 && x < x1 && y > y0 && y < y1, largeur = (x1 - x0) / 1000;
    if (largeur > 2) for (const [nomPays, x, y, ordre] of FOND.pays) {
      if (!vue(x, y) || ordre > (largeur > 90 ? 2 : largeur > 45 ? 3 : largeur > 18 ? 5 : 6)) continue;
      const [a, b] = px({ x, y }), w = largeurTexte(nomPays.toUpperCase(), "11.5px system-ui") + nomPays.length * 1.5;
      const r = [a - w / 2, b - 8, a + w / 2, b + 8];
      if (!libre(r)) continue;
      pris.push(r); decor.push(texteSvg({ class: "pays", x: a, y: b + 4 }, nomPays));
    }
    let reste = Math.min(40, Math.round(l * t / (points[0]?.famille ? 26000 : 11000)));
    for (const [nomVille, x, y] of FOND.villes) {
      if (!reste) break;
      if (!vue(x, y)) continue;
      const [a, b] = px({ x, y }), w = largeurTexte(nomVille, "11px system-ui"), r = [a - 4, b - 7, a + 7 + w, b + 7];
      if (points.some(p => Math.hypot(p.x - x, p.y - y) < 25) || !libre(r)) continue;
      pris.push([r[0] - 8, r[1] - 4, r[2] + 8, r[3] + 4]); reste--;
      decor.push(s("circle", { class: "ville", cx: a, cy: b, r: 2 }), texteSvg({ x: a + 5, y: b + 4 }, nomVille));
    }
    const foyer = dessus.contains(document.activeElement) && document.activeElement.dataset.cles;
    dessus.replaceChildren(voile, ...decor, ...[...liens.values()].sort((a, b) => !!b.pale - !!a.pale || a.n - b.n).map(f => arc(f.a, f.z, f)).filter(Boolean), ...noms, ...[...groupes].reverse().map(bouton));
    // Redessiner ne fait pas perdre le foyer du clavier, même si le point a rejoint un autre groupe.
    if (foyer) (groupeDe(foyer) || boite).focus({ preventScroll: true });
  }
  /** Le rond où se trouve maintenant le premier lieu d'un ancien rond. */
  const groupeDe = cles => [...dessus.querySelectorAll("[data-cles]")].find(b => b.dataset.cles.split(" ").includes(cles.split(" ")[0]));
  function bouton(g) {
    const un = (f, x) => g.points.some(p => p[f]) && x, tous = (f, x) => g.points.every(p => p[f]) && x, famille = g.points[0].famille;
    const classe = ["point", famille && "famille", g.pale && "pale", fraiche && un("neuf", "neuf"), un("soi", "soi"), un("ici", "ici"), tous("creux", "creux"), un("probable", "probable"), g.points.some(p => choisis.has(p.cle)) && "choisi"];
    const dit = g.points.slice(0, 12).map(p => `${p.nom} : ${p.gens.length ? p.gens.slice(0, 8).map(x => nom(x.j)).join(", ") + (p.gens.length > 8 ? `… (${p.gens.length})` : "") : p.faits.map(f => [f.t, f.a].filter(Boolean).join(" ")).join(", ")}`).join("\n") + (g.points.length > 12 ? "\n…" : "");
    const cles = g.points.map(p => p.cle).join(" ");
    const b = s("g", { class: classe.filter(Boolean).join(" "), role: "button", tabindex: g.pale ? -1 : 0, "aria-label": dit, style: teinte(g.b), "data-cles": cles },
      titreSvg(dit), s("circle", { cx: g.x, cy: g.y, r: Math.max(g.l, g.pale ? 8 : tactile ? 22 : 15), fill: "transparent" }),
      ...(famille ? parts(g) : [s("rect", { class: "forme", x: g.x - g.l, y: g.y - g.r, width: 2 * g.l, height: 2 * g.r, rx: g.r })]),
      s("rect", { class: "autour", x: g.x - g.l - 4, y: g.y - g.r - 4, width: 2 * g.l + 8, height: 2 * g.r + 8, rx: g.r + 4 }),
      ...(g.texte ? [texteSvg({ x: g.x, y: g.y + 4 }, g.texte)] : []));
    b.addEventListener("click", () => bouge || options.choisir(g.points));
    b.addEventListener("keydown", e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); options.choisir(g.points); } });
    return b;
  }

  // ---------- gestes
  const bientot = () => { attente ||= requestAnimationFrame(dessiner); };
  function prendre() { touchee = true; if (envol) { cancelAnimationFrame(envol); envol = 0; } options.toucher?.(); }
  function zoomer(f, x = l / 2, y = t / 2) {
    prendre();
    const n = bornerK(k * f), ux = cx + (x - l / 2) / k, uy = cy - (y - t / 2) / k;
    cx = ux - (x - l / 2) / n; cy = uy + (y - t / 2) / n; k = n; bientot();
  }
  function deplacer(dx, dy) { prendre(); cx -= dx / k; cy += dy / k; bientot(); }
  const doigts = new Map();
  let bouge = false, parti = null;
  svg.addEventListener("pointerdown", e => {
    if (e.button > 0) return;
    doigts.set(e.pointerId, [e.clientX, e.clientY]);
    if (doigts.size === 1) { bouge = false; parti = [e.clientX, e.clientY]; }
  });
  svg.addEventListener("pointermove", e => {
    const avant = doigts.get(e.pointerId), ici = [e.clientX, e.clientY];
    if (!avant || !bouge && doigts.size === 1 && Math.hypot(ici[0] - parti[0], ici[1] - parti[1]) < (e.pointerType === "touch" ? 9 : 6)) return;
    if (!bouge) { bouge = true; prendre(); svg.classList.add("glisse"); for (const d of doigts.keys()) svg.setPointerCapture(d); }
    const part = 1 / doigts.size;
    cx -= (ici[0] - avant[0]) * part / k; cy += (ici[1] - avant[1]) * part / k;
    if (doigts.size > 1) {
      const autre = [...doigts].find(([d]) => d !== e.pointerId)[1], r = svg.getBoundingClientRect();
      const d0 = Math.hypot(avant[0] - autre[0], avant[1] - autre[1]), d1 = Math.hypot(ici[0] - autre[0], ici[1] - autre[1]);
      if (d0 > 0) zoomer(d1 / d0, (ici[0] + autre[0]) / 2 - r.left, (ici[1] + autre[1]) / 2 - r.top);
    }
    doigts.set(e.pointerId, ici); bientot();
  });
  for (const fin of ["pointerup", "pointercancel", "lostpointercapture"]) svg.addEventListener(fin, e => { doigts.delete(e.pointerId); if (!doigts.size) svg.classList.remove("glisse"); });
  svg.addEventListener("dblclick", e => { const r = svg.getBoundingClientRect(); if (!e.target.closest(".point")) zoomer(2, e.clientX - r.left, e.clientY - r.top); });
  svg.addEventListener("wheel", e => {
    if (!e.ctrlKey && !options.libre) return;  // dans la fiche, la molette fait défiler la fiche
    e.preventDefault();
    const r = svg.getBoundingClientRect(), pas = e.deltaMode === 1 ? 30 : 1;
    zoomer(Math.exp(-Math.max(-120, Math.min(120, e.deltaY * pas)) * (e.ctrlKey ? .01 : .002)), e.clientX - r.left, e.clientY - r.top);
  }, { passive: false });
  new ResizeObserver(() => {
    if (boite.clientWidth === l && boite.clientHeight === t || !boite.clientWidth) return;
    l = boite.clientWidth; t = boite.clientHeight;
    if (touchee) dessiner(); else cadrer(but?.ps, but?.serre);
  }).observe(boite);
  return {
    groupeDe, zoomer, deplacer, cadrer, voler, marquer: cles => { choisis = new Set(cles); bientot(); },
    /** Change ce que la carte montre, sans bouger la vue. */
    poser: nouveau => { ({ points, fleches, ombres = [] } = nouveau); if (l && !envol) { fraiche = true; dessiner(); fraiche = false; } },
  };
}
