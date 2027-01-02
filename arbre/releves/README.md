# Les relevés : des arbres de famille en ligne

Un relevé recopie un arbre de famille publié sur Internet. L'outil le greffe sur [arbre.yaml](../arbre.yaml) :
il part d'un grand-parent, remonte père sur père, mère sur mère, et ajoute les ancêtres qui manquent.

| Fichier | Arbre | Départ | Lignes |
|---|---|---|---|
| `fgssoc-gueur.tsv` | [fgssoc](https://gw.geneanet.org/fgssoc), de Françoise Gueur | Lucien Gueur (1922-1986) | 1 065, jusqu'à la génération 21 |
| `fgssoc-francois.tsv` | le même | Janine François (1925-2006) | 1 265, jusqu'à la génération 18 |

Ces ancêtres sont le travail de **Françoise Gueur**. Ses pages ont été lues le 2 janvier 2027, sans compte.

## Ce que fait l'outil

- **arbre.yaml d'abord.** Un fait, un parent ou un mariage établi dans arbre.yaml n'est jamais remplacé. Le relevé
  ajoute seulement ce qui manque, et reprend derrière le dernier ancêtre établi.
- **Le score.** Tout ce qui vient d'un relevé vaut E 2/5 dans le [barème](../../docs/SOURCES-ET-CERTITUDE.md) : un arbre
  en ligne, pas un acte. La page et le GEDCOM nomment la source, sans score.
- **Les mêmes personnes.** Une personne du relevé déjà dans arbre.yaml est reconnue à sa place dans l'arbre et à un
  nom voisin (« Gheur », « Geur »). Si les noms ne se ressemblent pas, la branche est laissée de côté et l'outil le dit.
- **Les dates impossibles.** Deux dates qui se contredisent (un enfant plus vieux que sa mère) deviennent des notes.
  L'outil en donne la liste.
- **Les lieux.** `lieux.yaml` dit où se trouve chaque lieu, et comment lire les graphies du relevé. Un lieu qu'on ne sait
  pas situer garde son nom, sans position.

Quand un acte confirme ou corrige un de ces ancêtres, on l'écrit dans arbre.yaml comme d'habitude : il passe alors devant
le relevé, sans rien changer ici.

## Refaire un relevé

La page lue est la liste d'ascendance de Geneanet, à 40 générations :

    https://gw.geneanet.org/fgssoc?lang=fr&n=gueur&p=lucien+jean+joseph+robert&m=A&t=Z&v=40&num=on&birth=on&birth_place=on&marr=on&marr_date=on&marr_place=on&death=on&death_place=on&occu=on&gen=on

Une ligne par personne, des tabulations entre les colonnes :

    P  n° Sosa  sexe  clé  nom  naissance  lieu  sexe du conjoint  clé  nom  date de l'union  lieu  décès  lieu  métiers
    U  sexe  clé  nom  date de l'union  lieu          (un autre conjoint de la personne au-dessus)

La clé est celle de Geneanet, « nom/prénom/numéro ». Après 1926, seule l'année des dates est recopiée.
