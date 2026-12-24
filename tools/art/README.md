# Générateurs d'images Boréal

Les scripts Python qui dessinent le design system Boréal (SVG). La source du design system est dans `design/project/` ; la version en ligne : https://claude.ai/artifact/CTc2W5WMMK3NojeYjb1ULa.

Prérequis : Python 3 et `fontTools` à la version épinglée (`pip install -r tools/art/requirements.txt`). Les polices du logo sont dans `fonts/` (SIL Open Font License 1.1, voir les fichiers `OFL-*.txt`) ; elles sont converties en tracés et n'apparaissent jamais dans l'interface.

Regénérer les aperçus, **dans cet ordre** :

```bash
python3 tools/art/previews3.py design
python3 tools/art/logopreview6.py design
python3 tools/art/cover4.py design
```

| Fichier | Rôle |
|---|---|
| `gear.py`, `gear2.py` | Le kit de matières et de matériel (tolex, chrome, knobs, pédales, VU, câbles…) ; `gear2.clamp_pedal()` et `gear2.ember_pedal()` dessinent CLAMP et EMBER avec le kit de pédales |
| `kit.py` | Le kit de pédales (règle R39) : peinture à grain fin et marbrure (`finish`, une graine par pédale dans `SEEDS`), boîtiers chanfreinés (`compact_shell`, `plate_box`, `stomp_shell`), caoutchouc grenu (`rubber_pad`), boutons à jupe crantée (`knob`), DEL (`led`), interrupteur (`footswitch`), jacks. Chaque pédale est une `Face` (ses unités : 440 × 778 pour un boîtier compact) ; ses textes passent par `Silk`, qui échoue si deux textes sont à moins de 4 unités (`check_text_gaps`). WARP (`warp()`) y attend l'étape 7, sans être exporté |
| `board_pedals.py` | Les pédales à venir, dessinées avec le kit : TAMP, HOWL, DELVE, ANVIL, BURR, RIME, WHORL, WAKE (noms définitifs). L'export prend celles que le moteur joue : RIME, WHORL, WAKE |
| `board_mockup.py` | Les maquettes du pédalier en deux parties : `python3 tools/art/board_mockup.py <dossier>` écrit trois SVG (jeu, plein, tiroir) ; captures dans `docs/superpowers/mockups/` |
| `rampart.py` | L'ampli RAMPART : façade d'acier perforé dont les trous dessinent des épinettes, panneau à une rangée ; `python3 tools/art/rampart.py <dossier>` écrit les maquettes ; `export.py` en fait l'objet `rampart_a`, à la place exacte de FORGE |
| `regent.py` | L'ampli REGENT : tête en écorce de bouleau, grille lacée comme une raquette à neige, trois boutons à tirette (`pull` : le mot et la tige forment un voyant, le mot est l'interrupteur) ; même usage que `rampart.py`, objet `regent_a` |
| `sovereign.py` | L'ampli SOVEREIGN : tête vert épinette, toile en ceinture fléchée tissée point par point, panneau d'étain ; deux entrées (`JACKS`), chacune une zone de clic ; même usage que `rampart.py`, objet `sovereign_a` |
| `picker_mockup.py` | Trois façons de choisir une pédale (la caisse, sur place, le banc d'essai) : même usage |
| `browser_mockup.py` | Le sélecteur de pédales : catégories, tablettes et pédale choisie, avec cent pédales ou les douze premières ; les pédales numérotées sont fictives |
| `case_mockup.py` | La caisse (écartée), avec cent pédales en vingt catégories (une catégorie, une recherche) et avec les douze premières ; les pédales numérotées sont fictives |
| `case_textures.py` | Les matières de la caisse (mousse alvéolée, moquette, revêtement, aluminium), calculées avec numpy |
| `tn1.py` | L'accordeur TN-1 (règle R34) : façade, DEL du vu-mètre (`LEDS`, de −10 à +10), modes imprimés sur l'échelle (`MODES`), 7 segments |
| `settings_art.py` | Le panneau de réglages « Atelier » (règle R43) : façade d'acier brossé à quatre vis, puits du bargraphe et ses graduations, filet gravé, boutons à verrou et à flèche, segments allumés, repère de calibration ; ses zones. Aucun texte ; identifiants SVG préfixés `atelier-` |
| `glyphs.py` | Texte converti en tracés avec fontTools |
| `logo4.py`, `logo5.py`, `logo6.py` | La plaque émaillée (`logo_a2`) et l'icône (`icon6`) |
| `spruce.py`, `spruce2.py` | L'épinette (`spruce_real`) |
| `window3.py` | `window()` : la maquette du design system (sept pédales, deux amplis, rack), avec sa propre géométrie. Section « the plugin's window » : la géométrie de la vraie fenêtre, lue par l'export (zones `FLOOR` et `STAGE`, `PEDAL_SCALE` = 1,5, `AMP_SCALE` = 1,2) |
| `previews3.py`, `logopreview6.py`, `cover4.py` | Les aperçus du design system |
| `render.js`, `render2.js` | Captures PNG des aperçus avec Playwright (`node tools/art/render.js design <dossier>`) |

## Pipeline des images du plugin

```bash
cargo xtask art            # régénère crates/boreal-gui/assets/gen/
cargo xtask art --check    # régénère dans un dossier temporaire et compare octet à octet (code 1 si différent)
```

Python est cherché sous `$PYTHON`, puis `python3`, puis `python` ; un candidat qui échoue (sous Windows, `python3` peut être le raccourci du Microsoft Store) laisse la place au suivant. `cargo xtask art --check` fait foi **sur la CI Linux seulement** : la rastérisation de `resvg` (tiny-skia) a des chemins propres à chaque processeur, et les PNG produits sur une autre machine ou un autre système peuvent différer de quelques octets sans différence visible. Sous Windows ou macOS, `cargo xtask art` sert à voir le résultat ; on ne versionne que ce que la CI régénère à l'identique.

`export.py` écrit des SVG (texte converti en tracés, `var(--x)` remplacé par les jetons de `design/project/tokens.json`), `manifest.json` et cinq instances statiques d'Archivo pour egui ; `cargo xtask art` rastérise chaque SVG avec `resvg` à l'échelle 1 et 2 (`<nom>@1x.png`, `<nom>@2x.png`) et refuse un SVG qui contient `<text` ou `var(`. Les PNG sont versionnés : ni Python ni police ne sont nécessaires pour compiler le plugin. La CI Linux régénère et échoue si le résultat diffère.

| Fichier | Rôle |
|---|---|
| `installer_art.py` | Les images de l'installeur Windows (tâche 10) : image latérale (plaque et épinette sur la nuit) et petite image de l'assistant Inno Setup aux tailles de 100 % à 200 %, icône du logo de 16 à 256 px. `export.py` les écrit en SVG dans `installer/` ; `cargo xtask art` en fait des `.bmp` et un `boreal.ico` dans `installer/assets/` (`--check` les compare aussi) |
| `export.py` | Les calques de la fenêtre, placés par `window3.py` et rastérisés à leur taille finale (pédales à 150 %, ampli à 120 %). Les pédales du pédalier (TN-1, CLAMP, EMBER, RIME, WHORL, WAKE) sont des faces du kit dessinées sans leurs parties mobiles (`parts='fixed'`) : elles donnent elles-mêmes leurs knobs, lampes et zones. Pour les autres objets, pendant l'export d'un objet, `knob()`, `led()`, `footswitch()`, `jewel()`, `chan_buttons()`, `eq_sliders()`, `minitoggle()` et `tube_glow()` de `gear2` (et de `window3`, qui les a importés) sont remplacés par des versions qui ne dessinent que la partie fixe (graduations, étiquette, rail) et notent la partie mobile dans le manifest (centres arrondis au pixel ; une rangée de FORGE a un seul pas en pixels entiers, `row()`) |
| `textpath.py` | Texte → tracés Archivo (instance par graisse et largeur, via `fontTools.varLib.instancer`) ; pas de crénage |
| `tokens.py` | `resolve(svg)` : `var(--x)` → valeur « stage » du jeton |
| `fonts/Archivo*.ttf` | Archivo variable (OFL), source et sha256 dans `ASSETS.md` |

Tests (`pytest`, à la version épinglée : `pip install -r tools/art/requirements-dev.txt`) : `python -m pytest tools/art/tests`. La CI Linux les lance.

`gear.OUTLINE` vaut `False` par défaut : les aperçus du design system gardent leurs `<text>` et sortent identiques. Seul `export.py` le passe à `True`.

Format du manifest : coordonnées logiques à 100 %. `images.<nom>` donne `w`, `h` (1x ; le 2x fait le double). Un *filmstrip* empile 128 images de `cell` pixels (image *k* = valeur *k*/127, centrée dans sa cellule) ; son nom porte le rayon (`knob_chrome_r15` ; les boutons à jupe du kit : `knob_skirt_black_r17_05`, `knob_skirt_cream_r12_27`, rayon en pixels au 1x). `objects.<nom>` a `image`, `x`, `y` (coin haut gauche dans la fenêtre) ; tout le reste est relatif à ce coin :

| Clé | Contenu |
|---|---|
| `shadow` | ombre portée : image à part posée en `x + dx`, `y + dy`, **sous** le corps |
| `knobs` | `label`, `filmstrip`, centre `cx`, `cy` |
| `lamps` | `name`, images `on` et `off` centrées en `cx`, `cy` ; `off` vaut `null` quand éteint = rien (lueur des lampes de FORGE ; lumières de la TN-1, dessinées éteintes dans le corps). Les lampes d'une face du kit portent le nom de l'objet (`clamp_led_on`, `tn1_big_led_-3_on`) : l'image garde la fraction de pixel de sa position |
| `toggles` | `name`, `label`, images `up` et `down` centrées en `cx`, `cy` |
| `sliders` | `label`, image `cap` centrée en `cx` et à une hauteur qui va de `bottom` (valeur 0) à `top` (valeur 1) |
| `hits` | zones cliquables `name`, `rect` [x, y, w, h] (`footswitch` : le grand pad d'EMBER, `treadle` : la plaque à bascule de CLAMP, `pedal` : celle de la TN-1 ouverte, et tout le boîtier de la petite, `stream_cent`, `mode`, `pitch_down`, `pitch_up` : boutons de la TN-1 ouverte, `jack_output`, `jack_bypass` : ses deux prises de sortie, `chan_1`…`chan_3`, `eq`, `fork`, `cog`, `open` : l'accordeur en direct) ; les boutons de canal ont aussi `label` (`I`, `II`, `III`) |
| `needle` | aiguille dessinée en direct : pivot `cx`, `cy`, `length` (px), angles `from_deg` (valeur 0) → `to_deg` (valeur 1) en degrés (0 = vers le haut, sens horaire), `width` (px), `color`, découpée par `clip` [x, y, w, h]. VU : `red_from_deg`, début de l'arc rouge (0 VU) |
| `vfd` | (barre du haut, accordeur en direct, afficheurs du panneau de réglages) fenêtre `rect`, `origin` du premier caractère, `dot`, `gap`, `cell_w`, `color`, `dim` (points éteints), `glow_blur` |
| `strip` | (`live_tuner`) les segments d'écart, à droite de la note : `count` segments de `w` × `h`, le premier en `x`, `y`, un tous les `step` ; le plugin les dessine |
| `input` | (`forge_a`, `rampart_a`, `regent_a`) la prise d'entrée ; la zone `name` de ces objets change d'ampli |
| `overlays` | images posées **après** le contenu dessiné en direct (reflet du VFD, lèvre des VU) |
| `modes` | (`tn1_big`) les 14 modes de l'accordeur dans l'ordre imprimé sur l'échelle : `label` imprimé (`3`, `2`, `♭`, `BASS`, `6`…) et `led`, la DEL sous laquelle il est imprimé (−10…10, décalage depuis la DEL centrale) |
| `sprites` | (`settings_panel`) images que la vue place elle-même : `latch_up` et `latch_down` (étirées à la largeur du bouton, coins gardés), `step_left`, `step_right`, `ladder_green`, `ladder_amber`, `ladder_red`, `cal_marker` |

Le plugin place les pédales et dessine les câbles lui-même : `jacks` donne la hauteur des prises d'une pédale (`bypass` pour la seconde sortie de la TN-1, règle R42), `input` la prise de l'ampli, et `patch` les fiches. Les places de RIME, WHORL et WAKE dans le manifest ne servent pas.

Ordre de pose d'un objet : ombre, image, lampes, knobs, interrupteurs, capuchons, contenu en direct (aiguille, points du VFD), puis `overlays`. Les calques de la fenêtre se posent dans l'ordre de `window3.py` : `floor`, `tn1` (corps éteint ; ses lampes sont celles de la grande TN-1, sans les deux fiches), `clamp`, `ember`, `stage`, `cab_a`, `forge_a`, `topbar`, `live_tuner` (l'accordeur en direct), `vu_in`, `vu_out` ; `tn1_big` (la TN-1 ouverte, boîtier de 440 × 778 centré sur la fenêtre, ses deux prises de sortie à droite ; lampes `plug_output` et `plug_bypass` : la fiche dans la prise choisie, avec son câble jusqu'au bas de la fenêtre) par-dessus quand l'accordeur est ouvert ; `settings_panel`, avec ses afficheurs `settings_vfd_cal`, `settings_vfd_a4` et `settings_vfd_vu` (des objets à part, une image de cadre par taille), par-dessus quand les réglages sont ouverts.

Les grains, le martelé et le brossage du métal utilisent `feTurbulence` : `resvg` et Chromium dessinent le même genre de bruit mais pas la même graine, donc les stries du métal brossé ne sont pas identiques pixel à pixel.

