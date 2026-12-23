# Pédalier en deux parties : avant et après l'ampli

Remplace la conception du pédalier du 22 décembre, perdue avant d'être poussée, pour ce qui touche au branchement, à la disposition et à la sauvegarde. Le son des nouvelles pédales a sa propre étape.

## 1. Branchement

Deux essais, mesurés sur trois prises sèches (riff en son saturé, accords tenus en son saturé, accords en son clair), avec un chorus, un phaser, un flanger et un delay d'essai :

- **boucle** : l'effet entre l'EQ et l'ampli de puissance de FORGE ;
- **après le baffle** : l'effet après le cabinet et le second étage de CLAMP.

| | Boucle dans l'ampli | Après le baffle |
|---|---|---|
| Chorus, phaser, flanger : niveau | référence | à 0,2 dB près |
| Chorus, phaser, flanger : équilibre par bandes, sous 4 kHz | référence | à 0,4 dB près |
| Fin d'un delay quand la guitare s'arrête (CLAMP allumé) | coupée par le second étage du gate | intacte |
| Stéréo | impossible : l'ampli et le baffle sont mono | oui |
| Travail | l'effet tourne à 4 fois la fréquence, dans FORGE | rien à toucher dans FORGE |

**Décision (R50) : les pédales de la seconde partie sont après le baffle et après le second étage de CLAMP, avant le volume.** Le son est presque le même, FORGE ne change pas d'un octet, et les fins de delay et de reverb ne sont pas coupées.

Chaîne : entrée → calibration → **avant** (mono) → FORGE → cabinet → second étage de CLAMP → **après** (stéréo) → volume.

Limites : ce sont des effets d'essai, sur un seul ampli. Un ampli poussé très fort écraserait un peu plus les répétitions d'un delay placé dans sa boucle ; ce caractère-là n'est pas offert.

## 2. Place des pédales

| Avant | Après |
|---|---|
| TN-1 (toujours première), CLAMP, TAMP, HOWL, WARP, DELVE, EMBER, ANVIL, BURR | RIME, WHORL, WAKE ; plus tard DRIFT et VAULT |

C'est la place proposée quand on choisit une pédale dans le sélecteur. On peut glisser une pédale dans l'autre partie, sauf la TN-1.

TAMP, DELVE, BURR, RIME, WHORL et WAKE sont approuvés par l'auteur : les identifiants sont définitifs. TAMP, RIME et WHORL remplacent PRESS, TIDE et ORBIT, déjà pris par des pédales du commerce.

## 3. Fenêtre

Maquettes : `docs/superpowers/mockups/`, produites par `tools/art/board_mockup.py`.

Dans le plugin, la disposition diffère des maquettes `pedalier-*.png`, pour garder les pédales grandes (`crates/boreal-gui/src/layout.rs`) :

- Le pédalier reste au-dessus de l'ampli. La première partie est à gauche, la seconde à droite, après un espace où passent les câbles de l'ampli. Trois pédales sont à 150 %, comme avant.
- Quand il y en a plus, elles rapetissent ; dès que c'est plus grand ainsi, chaque partie a sa rangée. Douze pédales tiennent.
- Le nom de chaque partie s'affiche dès que la seconde a une pédale.
- Une pédale tenue ouvre sa place parmi les autres ; lâchée hors du pédalier, elle y retourne.
- Les câbles sont dessinés par la fenêtre, d'une prise à l'autre.
- Le sélecteur est sous la chaîne, qui prend le haut de la fenêtre : `selecteur-fuzz.png` (cent pédales, vingt catégories) et `selecteur-tout.png` (les douze premières). Catégories à gauche, pédales sur des tablettes, pédale choisie en gros à droite. Elle s'essaie dans la chaîne, avec ou sans, avant d'être gardée ; on peut aussi la glisser. La chaîne complète reste visible au-dessus. La caisse (`caisse-*.png`) est écartée.

## 4. Sauvegarde

Le champ `board` du projet, en JSON :

```json
{"version":1,
 "before":[{"pedal":"tn1"},{"pedal":"clamp"},{"pedal":"ember"}],
 "after":[]}
```

- Un identifiant de pédale est définitif. Les boutons restent des paramètres du plugin.
- Un projet sans `board`, ou avec un `board` illisible, reçoit le pédalier ci-dessus : c'est celui des projets déjà enregistrés.
- Le format ne fait que grandir. Une pédale inconnue garde sa place et ses entrées ; elle laisse passer le son.
- Les paramètres et les champs d'une version plus récente sont mis de côté dans le champ `kept` et réécrits à l'enregistrement. La version qui les connaît les remet à leur place.
- Une pédale de Boréal est sur le pédalier une seule fois. La TN-1 est toujours la première.

Le moteur suit `board` : `Board::order` en tire l'ordre des pédales connues, que le fil audio lit dans un atomique (`SharedBoard`). Un nouvel ordre est pris dans un silence de 24 ms : 8 ms pour descendre, 8 ms à zéro, 8 ms pour remonter. Pour l'ordre par défaut, le son est identique à l'octet près. CLAMP écoute toujours la guitare à l'entrée, où qu'il soit ; EMBER absent garde sa latence, donc celle du plugin ne change jamais.

Pendant un essai dans le sélecteur, le moteur suit le pédalier essayé ; le projet garde le sien. Un changement gardé réécrit le paramètre d'allumage de la pédale déplacée, sans quoi l'hôte ne saurait pas que le projet a changé.

Les favorites sont dans `pedals.toml`, à côté des réglages de l'utilisateur.

## Révision du 2026-12-22 : boucle d'effets, cabinet et micro

Cette partie remplace ce qui précède là où elles diffèrent.

- **Deux branchements au choix** pour les pédales d'après l'ampli (`a_fx_loop`) : dans la boucle d'effets,
  entre le préampli et la puissance (le défaut), ou sur le câble du micro. Dans la boucle, chaque côté a
  sa puissance et son cabinet, donc le son est stéréo, et le deuxième étage de CLAMP passe avant les
  pédales, donc il ne coupe pas leurs traînes. Sans pédale après l'ampli, la boucle n'existe pas.
- **Compatibilité** : un projet sans `a_fx_loop` qui a des pédales après l'ampli reste sur le micro. La latence
  est la même partout : 15 échantillons à 48 kHz (4 de plus qu'avant).
- **Micro** (`a_mic_x`, `a_mic_y`, `a_mic_distance`) : la réponse du cabinet est un seul enregistrement réel.
  Une autre place est cette réponse plus un écart calculé : effet de proximité (premier ordre) et perte
  d'aigus du centre vers le bord, plus faible de loin. À la place d'origine, l'écart est nul au bit près.
- **Fenêtre** : le cabinet complet à gauche, la tête à sa droite, le micro qu'on glisse devant. Aucun titre
  de zone.
