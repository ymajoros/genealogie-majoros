# L'arbre de la famille

| Fichier | À quoi il sert |
|---|---|
| [arbre.html](arbre.html) | L'arbre à regarder : télécharger le fichier, puis l'ouvrir dans un navigateur. Il marche sans connexion, aussi sur téléphone. |
| [arbre.ged](arbre.ged) | Le même arbre au format GEDCOM 5.5.1, pour Gramps ou Geneanet. |
| [CONTRADICTIONS.md](CONTRADICTIONS.md) | Les désaccords entre les fiches, et ce que l'arbre retient. |
| [arbre.yaml](arbre.yaml) | **Les données : le seul fichier à modifier.** |
| [construire.py](construire.py) | Vérifie les données et fabrique les trois premiers fichiers, avec [modele.html](modele.html) pour la page. |

## Compléter l'arbre

1. Modifier `arbre.yaml`.
2. Lancer le script (il lui faut Python 3 et PyYAML) :

   ```bash
   python3 arbre/construire.py
   ```

3. S'il signale une erreur, rien n'est écrit : corriger, puis relancer.
4. Committer `arbre.yaml` avec les fichiers produits.

**Conflit de fusion sur `arbre.ged`, `arbre.html` ou `CONTRADICTIONS.md` ?** Ne pas les corriger à la main : régler le conflit dans `arbre.yaml`, puis relancer le script.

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
- **Parents de certitude différente** : une ligne pour le père, une pour la mère.
- **Parenté sans filiation connue** (une sœur, un cousin) : `liens: [{a: autre-personne, lien: sœur, source: …, score: …}]`.

## Les règles

- **Personnes vivantes.** Le dépôt est public. Une personne vivante porte `vivant: oui`, et son nom si le dépôt le publie déjà. Jamais de date, de lieu ni de note. Le script refuse aussi toute personne sans décès connu qui pourrait être en vie (moins de 110 ans).
- **Scores.** Chaque fait, chaque union et chaque filiation porte une source et un score, selon [le barème](../docs/SOURCES-ET-CERTITUDE.md). Quand la fiche ne donnait pas de score, il a été attribué ici selon ce barème.
- **Hypothèses.** Un lien à 1/5 ou 2/5 n'est pas une branche : c'est une note, avec `voir` pour pointer vers la personne supposée. Une piste écartée (0/5) n'entre pas.
- **Contradictions.** Deux fiches en désaccord : ajouter une entrée dans `contradictions`, avec les versions et ce qui est retenu.

## Deux branches à relier

Les familles **François** et **Delacharlerie** sont documentées, mais à part. Seul l'arbre de famille dit que Janine François (1925-2006) est la fille de Gaston François et de Suzanne Delacharlerie [? E · 2/5]. Un acte de naissance ou un livret de famille suffirait : il faudrait alors remplacer la note par une ligne `parents` dans sa fiche.
