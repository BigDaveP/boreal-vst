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
| TN-1 (toujours première), CLAMP, PRESS, HOWL, WARP, DELVE, EMBER, ANVIL, BURR | TIDE, ORBIT, WAKE ; plus tard DRIFT et VAULT |

C'est la place d'un double-clic dans le tiroir. On peut glisser une pédale dans l'autre partie, sauf la TN-1.

PRESS, DELVE, BURR, TIDE, ORBIT et WAKE sont des **noms provisoires**, à approuver par l'auteur avant d'entrer dans la sauvegarde.

## 3. Fenêtre

Maquettes : `docs/superpowers/mockups/`, produites par `tools/art/board_mockup.py`.

- Le signal descend en serpentin : la première partie va de gauche à droite et entre dans l'ampli, à droite ; l'ampli nourrit le baffle, à sa gauche ; le micro du baffle nourrit la seconde partie, de gauche à droite aussi.
- Trois titres numérotés : avant l'ampli, ampli et baffle, après l'ampli.
- Une place vide en pointillé termine chaque partie ; elle s'allume quand on tient une pédale au-dessus.
- Les pédales rétrécissent pour rester sur une rangée. Un clic en ouvre une en grand.
- Le tiroir de cette maquette est remplacé par un sélecteur sous la chaîne (à confirmer) : `selecteur-fuzz.png` (cent pédales, vingt catégories) et `selecteur-tout.png` (les douze premières). Catégories à gauche, pédales sur des tablettes, pédale choisie en gros à droite. Elle s'essaie dans la chaîne, avec ou sans, avant d'être gardée ; on peut aussi la glisser. La chaîne complète reste visible au-dessus. La caisse (`caisse-*.png`) est écartée.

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

Le chorus, le phaser et le flanger existent dans le moteur (`boreal_dsp::modulation`), pas encore dans le plugin : ni paramètre ni identifiant avant l'accord sur les noms.
