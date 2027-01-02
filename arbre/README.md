# L'arbre de la famille

| Fichier | À quoi il sert |
|---|---|
| [arbre.html](arbre.html) | L'arbre et la carte à regarder : télécharger le fichier, puis l'ouvrir dans un navigateur. Il marche sans connexion, sur ordinateur, tablette et téléphone. |
| [arbre.ged](arbre.ged) | Le même arbre au format GEDCOM 5.5.1, pour Gramps ou Geneanet. |
| [CONTRADICTIONS.md](CONTRADICTIONS.md) | Les désaccords entre les fiches, et ce que l'arbre retient. |
| [arbre.yaml](arbre.yaml) | **Les données : le seul fichier à modifier** pour compléter l'arbre. |
| [dessins.yaml](dessins.yaml) | Un dessin par métier, avec les mots qui le choisissent. |
| [page/](page) | Le code de la page : squelette, style, et quatre scripts (arbre, cartes, migrations, fiche). |
| [outil/](outil) | Le programme, en Rust, qui vérifie les données et fabrique les trois premiers fichiers. |
| [fond-de-carte.json](fond-de-carte.json) | Le fond de carte, déjà prêt : côtes, frontières, fleuves et villes. |

## Ce que la page montre

- **Arbre** : ascendance ou descendance. Chaque personne porte le dessin de son premier métier connu, sinon ses initiales. Un clic ouvre sa fiche.
- **Carte** : tous les lieux de la famille, en points translucides. Un clic sur un point mène à la personne dans l'arbre ; s'il y en a plusieurs, on choisit dans une liste. En bas, la frise allume les lieux, dix ans par dix ans.
- **Suivre une lignée** : lieu après lieu, d'un ancêtre à ses descendants. Une flèche relie deux lieux connus ; elle ne prouve pas un déménagement.
- **Dans la fiche** : la carte d'une vie, ou celle des générations autour de la personne.

## Compléter l'arbre

1. Modifier `arbre.yaml`.
2. Lancer l'outil (il lui faut [Rust](https://rustup.rs)) :

   ```bash
   cargo run -q --manifest-path arbre/outil/Cargo.toml
   ```

3. S'il signale une erreur, rien n'est écrit : corriger, puis relancer.
4. Committer `arbre.yaml` avec les fichiers produits.

**Conflit de fusion sur `arbre.ged`, `arbre.html` ou `CONTRADICTIONS.md` ?** Ne pas les corriger à la main : régler le conflit dans `arbre.yaml`, puis relancer l'outil.

Une personne s'écrit ainsi :

```yaml
  - id: kramer-zsigmond-1871
    nom: Kramer
    prenom: Zsigmond
    sexe: M
    parents:
      - {qui: [kramer-armin-1837, braun-jozefa-1840], source: zsigmond-naissance-1871, score: A 5/5, pourquoi: "acte lu sur l'image"}
    faits:
      - {type: naissance, date: 1871-12-24, lieu: Nyitraújlak, source: zsigmond-naissance-1871, score: A 5/5}
    notes:
      - {texte: "Une hypothèse.", source: readme, score: C 2/5, voir: [autre-personne]}
```

- **Dates** : `1871-12-24`, `1871-12`, `1871`, `vers 1837`, `avant 1898-03-29`, `après 1936`, `entre 1877 et 1880`.
- **Lieux et sources** : une clé des tables `lieux` et `sources`, en haut du fichier.
- **Un lieu nouveau** : `Mocsonok: {nom: "Mocsonok (Močenok), Slovaquie", position: [48.2277, 17.9307]}`, latitude puis longitude ([GeoNames](https://www.geonames.org/) les donne). `position_probable` si le village est sans doute celui-là. Sans position sûre, le nom seul : le lieu n'est alors pas sur les cartes.
- **Un métier sans dessin** : l'outil le signale. Ajouter ses mots à un dessin de `dessins.yaml`, ou un nouveau dessin.
- **Parents de certitude différente** : une ligne pour le père, une pour la mère.
- **Parenté sans filiation connue** (une sœur, un cousin) : `liens: [{a: autre-personne, lien: sœur, source: …, score: …}]`.

## Les règles

- **Personnes vivantes.** Le dépôt est public. Une personne vivante porte `vivant: oui`, et son nom si le dépôt le publie déjà. Jamais de date, de lieu ni de note. L'outil refuse aussi toute personne sans décès connu qui pourrait être en vie (moins de 110 ans).
- **Scores.** Chaque fait, chaque union et chaque filiation porte une source et un score, selon [le barème](../docs/SOURCES-ET-CERTITUDE.md). Quand la fiche ne donnait pas de score, il a été attribué ici selon ce barème.
- **Hypothèses.** Un lien à 1/5 ou 2/5 n'est pas une branche : c'est une note, avec `voir` pour pointer vers la personne supposée. Une piste écartée (0/5) n'entre pas.
- **Arbres de famille en ligne.** C'est la seule exception : recopiés dans [releves/](releves/README.md), ils prolongent l'arbre au-delà des actes. La page nomme leur source, sans score.
- **Contradictions.** Deux fiches en désaccord : ajouter une entrée dans `contradictions`, avec les versions et ce qui est retenu.

## Un acte à trouver

Les familles **François** et **Delacharlerie** tiennent à l'arbre par un seul lien, que dit l'arbre de famille : Janine François (1925-2006) est la fille de Gaston François et de Suzanne Delacharlerie [? E · 2/5]. Un acte de naissance ou un livret de famille suffirait : il faudrait alors écrire une ligne `parents` dans sa fiche.

## Pour modifier l'outil ou la page

- Les contrôles de l'outil : `cargo test --manifest-path arbre/outil/Cargo.toml`.
- Deux arbres dans une seule page : `cargo run -q --manifest-path arbre/outil/Cargo.toml -- --fusion plan.yaml page.html`. Le plan est décrit en tête de [fusion.rs](outil/src/fusion.rs).
- Le fond de carte ne se refait que pour changer de cadre ou de villes ; la marche à suivre est en tête de [fond-de-carte.rs](outil/src/bin/fond-de-carte.rs). Tracés : [Natural Earth](https://www.naturalearthdata.com/), domaine public. Villes : [GeoNames](https://www.geonames.org/), licence CC BY 4.0. Les frontières sont celles d'aujourd'hui.
