# Sources, qualité et certitude

Règle du dépôt depuis le 2 janvier 2027. Chaque fait important porte **trois choses** : sa source exacte, la **qualité** de cette source (A à E) et la **certitude** de la conclusion (0 à 5).

Les deux notes sont séparées exprès. Un acte excellent peut mal prouver ce qu'on lui demande : l'acte de décès de 1925 est parfait pour la date de la mort de Jozefa, moins sûr pour le nom de sa mère, déclaré 85 ans après sa naissance.

## 1. Consigner la source

Assez pour que quelqu'un d'autre la retrouve sans nous :

- **Le document** : nature, lieu, institution ou registre, année, numéro d'acte ou page.
- **L'accès** : lien permanent (ARK, notice), film et numéro d'image, cote d'archives.
- **La lecture** : lu **sur l'image**, sur l'original, ou seulement dans un **index** ; date de la consultation.
- **La copie** : le fichier dans `actes/`, s'il existe.
- **Les doutes de lecture** : mot incertain, date corrigée, page pâle.

**Doubles recopiés.** Beaucoup de registres civils de Budapest sont des seconds exemplaires (*másodpéldány*), recopiés vers 1950, où les signatures portent *s. k.* On les note **A**, comme les autres registres officiels, en signalant la recopie : elle explique une faute de copie, et ses signatures ne prouvent rien.

Une recherche **sans résultat** se consigne aussi : registre, années, images lues, trous, et ce qui n'a été vu que dans l'index.

## 2. Qualité de la source : A à E

| Note | Source | Exemples |
|---|---|---|
| **A** | Document officiel d'époque, lu sur l'image ou l'original | acte d'état civil, registre juif ou paroissial, recensement, testament, diplôme |
| **B** | Document d'époque, non officiel ou copié | journal du jour, faire-part, annuaire, tombe, lettre, photo légendée à l'époque, copie officielle tardive d'un registre |
| **C** | Lecture indirecte d'un document A ou B, non vérifiée sur l'image | index FamilySearch, lecture automatique, relevé publié |
| **D** | Travail postérieur qui cite ses sources | article, livre, notice biographique, base d'historiens |
| **E** | Affirmation sans source vérifiable | souvenir familial, arbre en ligne, légende ajoutée plus tard |

## 3. Certitude de la conclusion : 0 à 5

| Score | Sens | Il faut en général | Marque |
|---|---|---|---|
| **5/5** | Prouvé | un document A qui dit le fait directement, par quelqu'un qui le savait, sans contradiction ; ou deux sources indépendantes concordantes | [✓] |
| **4/5** | Presque certain | un document A, mais une information de seconde main ; ou plusieurs indices A et B qui convergent, sans autre candidat | [◐] |
| **3/5** | Probable | des indices concordants, mais aucun acte ne le dit ; ou une source C seule | [◐] |
| **2/5** | Possible | un ou deux indices ; d'autres explications tiennent encore | [?] |
| **1/5** | Simple piste | un nom, un lieu ou une date qui se ressemblent | [?] |
| **0/5** | Écarté | un document contredit l'hypothèse | [✗] |

Ces scores sont des **jugements, pas des probabilités calculées**. La raison du score est toujours écrite à côté.

## 4. Les règles qui plafonnent un score

1. **Index seul : 3/5 au plus.** Il faut voir l'image pour aller au-delà.
2. **Aucun acte ne dit la filiation : 4/5 au plus**, et 3/5 si un autre candidat reste possible.
3. **Une source seule plafonne selon sa qualité** : B, 4/5 ; C et D, 3/5 ; E, 2/5. Un extrait officiel qui n'est pas le registre compte pour B.
4. **Deux copies ne font pas deux sources.** Un index et son image, deux doubles d'un registre, deux arbres qui se recopient comptent pour une.
5. **Une lignée vaut son maillon le plus faible.** Si A est fils de B à 3/5, tout ce qui est au-dessus de B ne vaut pas plus de 3/5 pour nous.
6. **Une contradiction se note**, même résolue, et elle retire au moins un point tant qu'elle n'est pas expliquée.
7. **Ne pas trouver ne prouve rien** si le registre a des trous ou si seul l'index a été consulté.

### Ce qu'un acte sait vraiment

| Document | Direct et sûr | De seconde main |
|---|---|---|
| Naissance | date, lieu, parents | origine et âge des parents |
| Mariage | date, lieu, époux, témoins | âge ; parents s'ils sont absents ou morts |
| Décès | date, lieu, domicile | naissance, âge, parents, conjoint antérieur |
| Recensement | foyer, lieu, année | âge, parenté si elle n'est pas écrite |

## 5. Comment l'écrire

Dans le texte, après l'affirmation ou dans sa marque : **[✓ A · 5/5]**, **[◐ A · 3/5]**, **[? C · 1/5]**. La lettre est la note de la meilleure source ; le chiffre, la certitude de la conclusion.

Au bas de chaque fiche, un tableau :

| Affirmation | Source | Qualité | Certitude | Pourquoi ce score |
|---|---|---|---|---|
| Herman Kramer épouse Pepi Braun le 23.11.1863 | registre juif de Szered, n° 16, image lue | A | 5/5 | acte direct, lu sur l'image |
| Ce couple est Ármin et Jozefa | le même acte, et les naissances d'Ujlak | A | 4/5 | noms, âges et dates concordent ; l'acte ne nomme pas les parents |

Les anciennes marques sans note restent valables : [✓] vaut en général 5/5, parfois 4/5, [◐] 3/5 ou 4/5, [?] 1/5 ou 2/5. On les précise en repassant sur chaque fiche.
