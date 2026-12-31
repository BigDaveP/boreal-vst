# Le son d'une pédale en blocs

Une pédale est un dossier, `pedals/<identifiant>/`, avec `pedal.json`. Elle ne contient **aucun programme** : seulement des pièces choisies dans une liste, leurs valeurs, et ce que chaque bouton leur fait. Ce document décrit la partie `sound`. Le reste de la fiche (identité, boutons, façade, règles) est dans le standard des pédales.

Le moteur est `crates/boreal-blocks`. La liste des blocs, `BLOCKS` dans `format.rs`, sert à la fois aux vérifications, à L'atelier et à ce document : en cas de désaccord, c'est elle qui a raison.

## Un exemple

EMBER au complet :

```json
{
  "knobs": [
    {"id": "drive", "label": "DRIVE", "default": 5},
    {"id": "tone", "label": "TONE", "default": 5},
    {"id": "level", "label": "LEVEL", "default": 5}
  ],
  "sound": {
    "version": 1,
    "trims": [
      {"id": "body", "label": {"fr": "Corps", "en": "Body"}, "default": 5}
    ],
    "circuit": [
      {"id": "bass_cut", "block": "filter", "shape": "highpass", "freq": {"knob": "body", "from": 2160, "to": 240, "taper": "exp"}},
      {"id": "drive", "block": "gain", "db": {"knob": "drive", "from": 12.0412, "to": 52.0412}},
      {"id": "soften", "block": "filter", "shape": "lowpass", "slope": 6, "freq": {"knob": "drive", "from": 61189.905, "to": 5663.675, "taper": "inv"}},
      {"id": "clip", "block": "clip", "curve": "soft"},
      {"id": "clean", "block": "mix", "in": ["input", "clip"]},
      {"id": "tone", "block": "filter", "shape": "lowpass", "freq": {"knob": "tone", "from": 1000, "to": 6000, "taper": "exp"}},
      {"id": "level", "block": "gain", "db": {"knob": "level", "from": -25.95, "to": 4.05}}
    ]
  }
}
```

## Les trois niveaux

| Niveau de L'atelier | Dans le fichier |
|---|---|
| Jouer | `knobs`, les boutons de la façade |
| Ajuster | `sound.trims`, les vis à l'intérieur : 8 au plus |
| Concevoir | `sound.circuit`, les pièces et leurs branchements |

Une vis porte `id`, `label` en français et en anglais, et `default`. Un bouton et une vis vont de 0 à 10 et se lient de la même façon. Leurs identifiants sont dans le même espace de noms.

## Le circuit

- C'est une liste, dans l'ordre du signal. Un bloc sans `in` écoute le bloc de son qui le précède ; le premier écoute `input`, la guitare.
- `in` nomme une source, ou une liste pour `mix` et `blend`. Une source est toujours **plus haut** dans la liste, donc une boucle est impossible à écrire. Les boucles utiles (répétitions, résonance) sont dans les blocs qui en ont besoin.
- Le dernier bloc de son est la sortie de la pédale.
- Un champ inconnu est une erreur, pour qu'une faute de frappe ne passe pas inaperçue.

## Une valeur

| Forme | Sens |
|---|---|
| `720` | fixe |
| `{"knob": "drive", "from": 12, "to": 52, "taper": "lin"}` | suit un bouton ou une vis, de 0 à 10 |
| `{"value": 7.5, "mod": {"by": "lfo", "amount": 3.5}}` | bouge avec un bloc de contrôle placé plus haut |

`mod` s'ajoute aux deux premières formes, et `amount` peut lui-même suivre un bouton. Pour une fréquence, `amount` est en octaves ; ailleurs, dans l'unité de la valeur. Le même bouton peut agir sur autant de valeurs qu'on veut.

`taper`, la progression : `lin` ; `exp`, le même rapport à chaque cran, pour les fréquences et les temps ; `inv`, celle d'un potentiomètre avec un condensateur. `from` peut être plus grand que `to`.

## Les blocs

| Bloc | Valeurs (bornes, défaut) | Choix |
|---|---|---|
| `gain` | `db` −80 à 80, 0 | |
| `filter` | `freq` 10 à 100 000 Hz, 1000 ; `q` 0,1 à 20, 0,707 ; `db` −30 à 30, 0 (cloches et plateaux) | `shape` : `lowpass`, `highpass`, `bandpass`, `notch`, `peak`, `lowshelf`, `highshelf` ; `slope` : 12 ou 6 |
| `clip` | `bias` −2 à 2, 0 : transistor mal réglé ; `headroom` 0,05 à 4, 1 : pile faible | `curve` : `soft`, `hard`, `diode`, `tube`, `fold`, `rectify` ; ou `points`, la courbe dessinée ; `quality` : `normal`, `high` |
| `mix` | `levels` −4 à 4, un par entrée, 1 | 6 entrées au plus ; un niveau négatif inverse |
| `blend` | `amount` 0 à 1, 0,5 : de la première entrée à la seconde, à puissance égale | |
| `delay` | `ms` 0,05 à 2000, 300 ; `feedback` −0,95 à 0,95, 0 ; `damp` 200 à 20 000 Hz, 20 000 | |
| `phaser` | `freq` 20 à 10 000 Hz, 650 ; `feedback` −0,95 à 0,95, 0 | `stages` : 2 à 12, pair, 4 |
| `octave` | `track` 60 à 1000 Hz, 300 : coupe avant de suivre la note, une octave plus bas | `quality` : `normal`, `high` |
| `pitch` | `shift` −24 à 24 demi-tons, 12 : joue tout plus haut ou plus bas, accords compris | |
| `reverb` | `decay` 0,1 à 20 s, 2 : le temps de perdre 60 dB ; `size` 0,1 à 1, 0,6 : la taille de la salle ; `damp` 200 à 20 000 Hz, 5000 : ce que les murs absorbent ; `motion` 0 à 1, 0,3 : la salle bouge un peu, pour ne pas sonner le métal | |
| `envelope` | `threshold` −80 à 0 dB, −40 ; `range` 1 à 80 dB, 40 ; `attack` 0,1 à 500 ms, 5 ; `release` 1 à 5000 ms, 100 | contrôle : 0 au seuil, 1 à `range` au-dessus |
| `lfo` | `rate` 0,01 à 20 Hz, 1 ; `spread` 0 à 0,5 tour, 0,25 : avance du côté droit | contrôle, −1 à 1 ; `wave` : `sine`, `triangle`, `square` |

**Les unités.** Le son est en pleine échelle : 1 vaut 0 dBFS. Une guitare ordinaire joue autour de 0,1 à 0,5. Les niveaux de `mix` sont des facteurs (1 laisse le son tel quel, 0,5 enlève 6 dB, −1 inverse), `amount` d'un `blend` va de 0 (première entrée) à 1 (seconde), et `feedback` est la part du son renvoyée au début. `q` et `amount` n'ont pas d'unité : `q` à 0,707 est neutre, plus haut résonne.

**Les courbes de `clip`.** `x` est le son qui entre, `y` celui qui sort, avec `bias` à 0 et `headroom` à 1. `headroom` agrandit ou réduit toute la courbe : à 0,5, le son plafonne deux fois plus bas et sature deux fois plus tôt. `bias` s'ajoute à `x`.

| `curve` | Forme | Sortie | Petit signal | Caractère |
|---|---|---|---|---|
| `soft` | tanh(x) | −1 à 1 | × 1 | arrondie, celle d'EMBER |
| `hard` | x, coupé net à 1 | −1 à 1 | × 1 | sèche, propre jusqu'au plafond |
| `diode` | 1 − e^(−x), même chose en bas | −1 à 1 | × 1 | sature tôt, monte lentement au plafond |
| `tube` | 0,6 · tanh(x / 0,6) en haut, tanh(x) en bas | −1 à 0,6 | × 1 | inégale, harmoniques paires |
| `fold` | sin(x · π/2) | −1 à 1 | × 1,57 | se replie passé 1, plate après 4 |
| `rectify` | la valeur absolue, coupée à 1 | 0 à 1 | × 1 | une octave plus haut |

Il faut presque toujours un `gain` avant le `clip` pour l'atteindre, et un autre après pour ramener le volume.

`delay`, `phaser`, `pitch` et `reverb` donnent le son traité seul : `blend` ou `mix` ajoute le son propre.

**`quality`.** À `high`, `clip` et `octave` gardent le même son et font beaucoup moins de fausses notes (le repli) sur une note très aiguë : 15 à 25 dB de moins. C'est surtout le premier `clip` après un gros `gain` qui en profite. `normal` reste ce qu'il a toujours été, pour que les pédales déjà faites ne changent pas.

**`pitch`.** Une note tenue ressort intacte. Un accord ressort avec un léger tremblement, plus fort à mesure qu'on monte : discret jusqu'à une quinte ou une octave plus bas, présent à une octave plus haut, franc à deux. Le son arrive jusqu'à 25 ms plus tard en descendant et 35 en montant, sans latence à compenser : c'est le temps de l'effet. Une saturation placée avant salit le résultat ; placée après, elle le nourrit. Un bouton peut bouger `shift` pendant qu'on joue, comme une pédale d'expression. Deux blocs `pitch` à ±0,1, mélangés au son propre, l'épaississent.

**`reverb`.** Elle va après l'ampli, dans une pédale de sorte `reverb`. Les deux côtés n'entendent pas la même salle, ce qui l'ouvre en stéréo. Son niveau tient d'un réglage à l'autre. Un `delay` avant recule la salle, un `filter` `highpass` avant l'empêche de gronder, un `pitch` avant la fait monter dans le ciel.

**Une courbe dessinée** : `"points": [[-4, -0.9], [-1, -0.8], [0, 0], [1, 0.7], [4, 0.75]]`. De 2 à 17 points, de gauche à droite, `x` entre −4 et 4, `y` entre −1,5 et 1,5. Le moteur passe par tous les points sans dépasser ; après le dernier, la courbe est plate. Une courbe inégale, ou un `bias`, décale l'onde, et le bloc retire ce décalage. Une courbe égale n'y touche pas, mais une vraie guitare n'est pas égale : après une grosse saturation, ajoutez un `filter` `highpass`, `slope` 6, à 30 Hz.

## Ce que le moteur garantit

- **Suréchantillonnage** : tout ce qui se trouve entre le premier et le dernier `clip` tourne à 4 fois la fréquence, en un seul aller-retour. Quatre étages de saturation ont la même latence qu'un seul : 4 échantillons à 48 kHz. Sans `clip`, la latence est nulle. Entre deux `clip`, `pitch` et `reverb` redescendent d'eux-mêmes à la fréquence ordinaire : ils coûtent 12 unités de plus, pas quatre fois plus. Le son qui contourne cette partie est retardé d'autant.
- **Boutons** : lus tous les 16 échantillons, avec une rampe entre deux lectures ; 20 ms pour un changement, 120 ms pour un temps de delay. Le son ne dépend pas de la taille des tampons.
- **Stéréo** : deux exemplaires de la pédale, `BlockPedal::new` et `BlockPedal::right`. Seuls les `lfo`, de leur `spread`, et la `reverb`, de ses murs, diffèrent.
- **Sécurité** : la sortie est plafonnée à +12 dBFS. Un circuit qui déraille est coupé et repart de zéro.
- **Aucune allocation** en jouant.

## Ce qui est refusé

| Limite | Valeur |
|---|---|
| Taille du fichier | 64 Ko |
| Blocs, boutons, vis | 32, 8, 8 |
| Delay, au total | 4 secondes |
| Travail, au total | 200 unités (EMBER : 38, BURR : 98, une `reverb` : 40, un `pitch` : 20) |
| Nombres | finis, dans les bornes du bloc |

Le refus dit où et pourquoi : ``circuit[2] `clip`.points: the points go from left to right, 0.01 apart at least``.

## Versions

`sound.version` est 1, ou 2 quand le circuit contient `pitch`, `reverb` ou une `quality` à `high`. Il monte seulement si un ancien moteur jouerait mal un nouveau fichier ; un moteur refuse une version plus récente que lui. Ajouter un bloc ou un champ facultatif monte aussi la version, parce qu'un champ inconnu est une erreur. Un bloc existant ne change jamais de son : s'il faut le corriger, on en ajoute un autre.

## Ce qui manque

- **CLAMP et TN-1** restent dans le code : l'un écoute la guitare avant toutes les pédales et agit à deux endroits, l'autre n'est pas un son.
