# Le standard des pédales

Ce que doit respecter une pédale pour entrer dans Boréal. Le standard vaut pour les pédales de Boréal comme pour celles de la communauté.

Une pédale est un dossier, `pedals/<identifiant>/`, qui contient un fichier `pedal.json`. Elle ne contient **aucun programme** : une fiche, une façade décrite en quelques mots, et un circuit fait de blocs. Le circuit est décrit dans [blocs.md](blocs.md).

Une commande vérifie tout ce qu'une machine peut vérifier :

```bash
cargo xtask pedal pedals/marie.brume
```

Elle donne chaque règle respectée ou brisée par son numéro, et écrit dans `target/pedals/` :

- `marie.brume.png`, la façade ;
- `marie.brume.wav`, de vraies notes dans l'ampli, au même volume : son clair **sans la pédale, puis avec**, ensuite son saturé sans, puis avec. La phrase est en mi, accordage standard, avec les réglages d'origine.

Le rapport finit par un tableau, « what it does » : ce que la pédale ajoute ou enlève dans les graves, les bas médiums, les médiums et les aigus, puis ce que change chaque bouton de 0 à 10. Rien n'y est jugé. Un bouton marqué « next to nothing » ne sert presque à rien.

Les limites chiffrées sont dans le code (`crates/boreal-dsp/src/standard.rs`, `tools/pedal/sheet.py`). Si ce document et le code ne disent pas la même chose, c'est le code qui s'applique.

## 1. La fiche

```json
{
  "format": 1,
  "id": "marie.brume",
  "version": "1.0.0",
  "name": "BRUME",
  "author": {"name": "Marie", "url": "https://exemple.org"},
  "licence": "CC-BY-4.0",
  "category": "tremolo",
  "place": "after",
  "sweeps": true,
  "about": {"fr": "Un va-et-vient lent, comme une vague au large.",
            "en": "A slow swell, like a wave far out."},
  "knobs": [
    {"id": "rate", "label": "RATE", "name": {"fr": "Vitesse", "en": "Rate"}, "default": 4}
  ],
  "face": {"enclosure": "stomp", "paint": "#3d5a4c"},
  "sound": {"version": 1, "circuit": []}
}
```

| Règle | Champ | Ce qui est demandé |
|---|---|---|
| F1 | tous | Rien d'autre que les champs du format, chacun une seule fois. `author.url` et `credits` sont facultatifs. 64 Ko au plus. |
| F2 | `id` | `auteur.pedale`, en minuscules sans accents, chiffres et traits d'union permis : le nom sous lequel vous publiez, puis la pédale. Un mot seul, comme `ember`, est réservé à Boréal. Le dossier porte le même nom. **Définitif** : les projets des gens en dépendent. |
| F3 | `version` | Trois nombres. Voir « Versions ». |
| F4 | `author` | Un nom, et une adresse `https://` si vous voulez. |
| F5 | `category` | `compressor`, `equalizer`, `boost`, `overdrive`, `distortion`, `fuzz`, `wah`, `filter`, `octaver`, `pitch`, `harmonizer`, `gate`, `chorus`, `phaser`, `flanger`, `tremolo`, `vibrato`, `delay`, `reverb` |
| F6 | `place` | `before` : avant l'ampli, en mono. `after` : après le baffle, en stéréo. C'est la place de départ, le guitariste peut la changer. |
| F7 | `sweeps` | `true` si le son bouge tout seul (un `lfo` dans le circuit). |
| F8 | `sound` | Un circuit que le moteur accepte. |
| F9 | dossier | Rien d'autre que `pedal.json`, `README.md` et `LICENSE`. |

## 2. Les boutons

| Règle | Ce qui est demandé |
|---|---|
| B1 | De 1 à 4 boutons. Ce qui est fin va dans les vis (`sound.trims`). |
| B2 | Un `id` en minuscules, unique, **définitif**. |
| B3 | Un `label` imprimé en majuscules, en anglais comme sur une vraie pédale, 9 caractères au plus. Un `name` complet dans les deux langues. |
| B4 | Tous les boutons vont de 0 à 10. `default` est la position de départ. |
| B5 | Chaque bouton agit sur le circuit, et le circuit ne nomme que des boutons et des vis qui existent. |

Trois habitudes que la machine ne vérifie pas : le même mot que les autres pédales pour la même chose (`LEVEL`, `TONE`, `MIX`, `RATE`, `DEPTH`) ; toute la course du bouton sert ; tourner vers la droite donne plus.

## 3. Le son

Mesuré avec **chaque bouton et chaque vis à 0 et à 10**, dans toutes les combinaisons jusqu'à six ; au-delà, l'un après l'autre. Une pédale qui échoue seulement aux extrêmes échoue : souvent, il suffit de resserrer une plage.

| Règle | Ce qui est mesuré | Limite |
|---|---|---|
| S1 | Bruit, silence, impulsion et sinus à plein niveau, à 44,1, 48, 96 et 192 kHz, même avec des réglages absurdes | Aucune valeur invalide |
| S2 | Le même son en blocs de 16 et de 2048, et d'une fois à l'autre | Moins de 0,000001 d'écart |
| S3 | La mémoire demandée en jouant | Aucune |
| S4 | Un bouton qui saute de 0 à 10 | Pas de marche plus haute que 1,1 fois celles du son stable |
| S5 | Le repli (les fausses notes du numérique) sur une note de 3 kHz | Sous −60 dB |
| S6 | La latence | 0,25 ms au plus, la même pour tous les réglages |
| S7 | Le volume aux quatre fréquences d'échantillonnage | À 1 dB près |
| S8 | Le décalage continu de la sortie | 30 dB sous le son |
| S9 | Le processeur, à 48 kHz en blocs de 64 | 1,5 % d'un cœur |

S5 ne peut pas être mesurée quand le son bouge tout seul (`sweeps`) : le rapport l'écrit, et c'est l'oreille qui juge.

## 4. Le volume

Mesuré avec une phrase de guitare qui crête à −12 dBFS, le niveau d'une guitare calibrée dans Boréal.

| Règle | Ce qui est mesuré | Avant l'ampli | Après |
|---|---|---|---|
| V1 | Le volume en allumant la pédale, boutons d'origine | de −3 à +12 dB | de −3 à +3 dB |
| V2 | La crête la plus forte, tous réglages | +12 dBFS | 0 dBFS |
| V3 | Le bruit sans guitare | −90 dBFS | −90 dBFS |
| V4 | Ce qui reste 30 secondes après la dernière note | −60 dBFS | −60 dBFS |
| V5 | La stéréo ramenée en mono ; l'écart entre les deux côtés | les deux côtés identiques | 3,5 dB de perte ; 1 dB d'écart |

Avant l'ampli, une pédale a le droit de pousser : c'est le travail d'un boost ou d'un overdrive, et l'ampli retient les crêtes. Après, plus rien ne les retient.

## 5. La façade

L'auteur choisit, le kit de Boréal dessine : le métal, le grain, la lumière et les boutons sont les mêmes pour tout le monde. Aucune image n'est à fournir.

| Règle | Champ | Choix |
|---|---|---|
| A1 | `enclosure` | `compact` : plaque de caoutchouc à bascule, qui porte le nom de l'auteur. `stomp` : boîtier moulé, interrupteur chromé. |
| A1 | `paint` | Une couleur comme `#3d5a4c`, ou `cream`, `steel`, `red`, `ember`, `sage`, `char`, `mustard`, `plum`, `coal`, `sea`, `indigo`, `rose`. L'encre, claire ou sombre, est choisie pour rester lisible ; une couleur où aucune ne se lit est refusée. |
| A2 | `mark` | Facultatif, sur un `stomp` : un seul trait au-dessus du nom, dans un cadre de 360 × 80. `{"path": "M10 60 C70 60 60 20 120 20", "stroke": 5}`, avec les commandes SVG M L H V C Q A Z. |
| A3 | | Aucun texte ne touche un autre, ne sort du boîtier, ni ne devient trop petit pour être lu. |

Ce que la machine ne juge pas, et qui est regardé à la validation :

- la façade se reconnaît à côté des autres pédales du pédalier ;
- le trait dit quelque chose du son ;
- la couleur n'est pas celle qui a rendu une vraie pédale célèbre, pour le même effet.

Les pédales de Boréal ont leurs propres dessins, dans `tools/art` : leur `face` est `{"drawing": "ember"}`.

## 6. Les textes

| Règle | Ce qui est demandé |
|---|---|
| T1 | `name` : de 2 à 10 majuscules ou chiffres, sans accents. Espace et trait d'union permis au milieu. |
| T2 | `about` : une phrase de 10 à 90 caractères, en français et en anglais, qui dit **comment ça sonne**. « Épais et rugueux, au bord de la panne. », pas « La meilleure fuzz pour le rock ». |

## 7. Les marques et la licence

| Règle | Ce qui est demandé |
|---|---|
| M1 | Aucun nom de fabricant, de pédale, d'ampli ou de musicien connu, dans aucun texte. La machine connaît une liste ; elle ne connaît pas tout, et un jeu de mots transparent est refusé aussi. |
| M2 | Le nom n'est pas déjà celui d'une pédale ou d'un plugin du même genre. Cherchez « nom + effet + pedal » et « nom + effet + plugin » sur le web **avant** de l'écrire, et notez dans la proposition ce que vous avez trouvé. Ce n'est pas une recherche de marques officielle. |
| L1 | `licence` : `CC0-1.0`, `CC-BY-4.0` ou `GPL-3.0-or-later`. Les trois permettent de livrer la pédale avec Boréal, qui est sous GPL. Dans le doute, `CC-BY-4.0` : chacun peut la reprendre et la modifier, en vous nommant. |
| L2 | `credits` : ce qui vient d'une autre pédale ou d'une autre personne, une ligne chacun. |

On peut s'inspirer du son ou du schéma d'une pédale connue. On ne copie ni son nom, ni son logo, ni son allure.

## 8. La validation

| Étape | Qui | Quoi | Délai |
|---|---|---|---|
| 1 | La machine | Toutes les règles numérotées, sauf M2. Un échec revient tout de suite à l'auteur, avec le numéro de la règle et la mesure. | Quelques minutes |
| 2 | Une personne de Boréal | Elle écoute l'extrait, puis joue la pédale avec sa guitare. | **7 jours au plus** |
| 3 | La même personne | Acceptée, à corriger ou refusée, toujours avec un mot d'explication. | |

À l'étape 2, quatre questions :

1. **Est-elle utile ?** Elle apporte un son que les pédales du catalogue ne donnent pas déjà.
2. **Sonne-t-elle bien ?** Aux réglages d'origine, puis sur toute la course de chaque bouton.
3. **Est-elle honnête ?** Elle fait ce que disent son nom, sa catégorie et sa phrase.
4. **Est-elle originale ?** Ni marque, ni façade, ni circuit repris sans le dire.

**Après l'acceptation.** Une mise à jour repasse l'étape 1. Elle est réécoutée si `sound` ou un `default` a changé. Une pédale qui pose problème peut être retirée du catalogue ; elle reste dans les projets de ceux qui l'ont.

## 9. Versions

| Ce qui change | Nombre qui monte |
|---|---|
| Un texte, la façade | 1.0.**1** |
| Un bouton ou une vis en plus, dont le `default` ne change pas le son | 1.**1**.0 |
| Le son, avec les mêmes réglages | **2**.0.0 |

On n'enlève jamais un bouton et on ne change jamais son `id`. Si le son doit vraiment changer, une nouvelle pédale est souvent plus juste : les anciens morceaux gardent le leur.

## Écarts connus

Les pédales de Boréal passent par le même banc, et trois n'y sont pas encore :

| Pédale | Règle | Mesure | Pourquoi |
|---|---|---|---|
| EMBER | S8 | −11 dB au pire | Rien ne retire le décalage continu après l'écrêtage. Un filtre le ferait, en changeant un peu un son déjà approuvé. |
| EMBER en blocs | S4 | 1,11 | TONE qui saute d'un bout à l'autre ; l'originale est à 1,00. |
| BURR | S5 | −35 dB | FUZZ à fond, TONE à 0 et la vis d'octave à 10, sur une note très aiguë. |
| DELVE | S5 | −50 dB | Les octaves seules, sur une note très aiguë. |

Une nouvelle pédale n'a pas droit à un écart.
