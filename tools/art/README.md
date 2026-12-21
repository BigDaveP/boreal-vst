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
| `gear.py`, `gear2.py` | Le kit de matières et de matériel (tolex, chrome, knobs, pédales, VU, câbles…) |
| `glyphs.py` | Texte converti en tracés avec fontTools |
| `logo4.py`, `logo5.py`, `logo6.py` | La plaque émaillée (`logo_a2`) et l'icône (`icon6`) |
| `spruce.py`, `spruce2.py` | L'épinette (`spruce_real`) |
| `window3.py` | La fenêtre complète du plugin (la maquette) ; ses positions servent aussi à l'export |
| `tuner.py` | La façade de l'accordeur, en calques (reprise de `components/Tuner/preview.html`) |
| `previews3.py`, `logopreview6.py`, `cover4.py` | Les aperçus du design system |
| `render.js`, `render2.js` | Captures PNG des aperçus avec Playwright (`node tools/art/render.js design <dossier>`) |

## Pipeline des images du plugin

```bash
cargo xtask art            # régénère crates/boreal-gui/assets/gen/
cargo xtask art --check    # régénère dans un dossier temporaire et compare octet à octet (code 1 si différent)
```

Python est cherché sous `$PYTHON`, puis `python3`, puis `python` ; un candidat qui échoue (sous Windows, `python3` peut être le raccourci du Microsoft Store) laisse la place au suivant. `cargo xtask art --check` fait foi **sur la CI Linux seulement** : la rastérisation de `resvg` (tiny-skia) a des chemins propres à chaque processeur, et les PNG produits sur une autre machine ou un autre système peuvent différer de quelques octets sans différence visible. Sous Windows ou macOS, `cargo xtask art` sert à voir le résultat ; on ne versionne que ce que la CI régénère à l'identique.

`export.py` écrit des SVG (texte converti en tracés, `var(--x)` remplacé par les jetons de `design/project/tokens.json`), `manifest.json` et deux instances statiques d'Archivo pour egui ; `cargo xtask art` rastérise chaque SVG avec `resvg` à l'échelle 1 et 2 (`<nom>@1x.png`, `<nom>@2x.png`) et refuse un SVG qui contient `<text` ou `var(`. Les PNG sont versionnés : ni Python ni police ne sont nécessaires pour compiler le plugin. La CI Linux régénère et échoue si le résultat diffère.

| Fichier | Rôle |
|---|---|
| `export.py` | Les calques de l'étape 3, découpés dans la maquette aux mêmes positions. Pendant l'export d'un objet, `knob()`, `led()`, `footswitch()`, `jewel()`, `chan_buttons()`, `eq_sliders()`, `minitoggle()` et `tube_glow()` de `gear2` (et de `window3`, qui les a importés) sont remplacés par des versions qui ne dessinent que la partie fixe (graduations, étiquette, rail) et notent la partie mobile dans le manifest (centres arrondis au pixel) |
| `textpath.py` | Texte → tracés Archivo (instance par graisse et largeur, via `fontTools.varLib.instancer`) ; pas de crénage |
| `tokens.py` | `resolve(svg)` : `var(--x)` → valeur « stage » du jeton |
| `fonts/Archivo*.ttf` | Archivo variable (OFL), source et sha256 dans `ASSETS.md` |

`gear.OUTLINE` vaut `False` par défaut : les aperçus du design system gardent leurs `<text>` et sortent identiques. Seul `export.py` le passe à `True`.

Format du manifest : coordonnées logiques à 100 %. `images.<nom>` donne `w`, `h` (1x ; le 2x fait le double). Un *filmstrip* empile 128 images de `cell` pixels (image *k* = valeur *k*/127, centrée dans sa cellule) ; son nom porte le rayon (`knob_chrome_r12_5`). `objects.<nom>` a `image`, `x`, `y` (coin haut gauche dans la fenêtre) ; tout le reste est relatif à ce coin :

| Clé | Contenu |
|---|---|
| `shadow` | ombre portée : image à part posée en `x + dx`, `y + dy`, **sous** le corps |
| `knobs` | `label`, `filmstrip`, centre `cx`, `cy` |
| `lamps` | `name`, images `on` et `off` centrées en `cx`, `cy` ; `off` vaut `null` quand éteint = rien (lueur des lampes de FORGE) |
| `toggles` | `name`, `label`, images `up` et `down` centrées en `cx`, `cy` |
| `sliders` | `label`, image `cap` centrée en `cx` et à une hauteur qui va de `bottom` (valeur 0) à `top` (valeur 1) |
| `hits` | zones cliquables `name`, `rect` [x, y, w, h] (`footswitch`, `treadle`, `chan_1`…`chan_3`, `eq`, `fork`, `cog`) ; les boutons de canal ont aussi `label` (`I`, `II`, `III`) |
| `needle` | aiguille dessinée en direct : pivot `cx`, `cy`, `length` (px), angles `from_deg` (valeur 0) → `to_deg` (valeur 1) en degrés (0 = vers le haut, sens horaire), `width` (px), `color`, découpée par `clip` [x, y, w, h]. VU : `red_from_deg`, début de l'arc rouge (0 VU). Accordeur : `cents` [−50, 50], les écarts qui correspondent à `from_deg` et `to_deg` (linéaire entre les deux) |
| `vfd` | (barre du haut) fenêtre `rect`, `origin` du premier caractère, `dot`, `gap`, `cell_w`, `color`, `dim` (points éteints), `glow_blur` |
| `note` | (accordeur) la note dessinée en direct derrière la vitre. `rect` [x, y, w, h] : la vitre. `font` : instance de `fonts/` (`Archivo-ExpandedBlack`). Nom de note (`C`, `C#`…) centré horizontalement sur `cx`, ligne de base `baseline`, corps `size` (px). Couleur `color` ; halo dessous : même texte en `glow`, flou gaussien d'écart type `glow_blur` (px), opacité `glow_opacity` (0..1). Octave : instance `octave_font`, corps `octave_size`, couleur `octave_color`, ligne de base `octave_baseline` ; elle commence `octave_gap` px après la fin de la chasse (*advance*) du nom, soit en `cx + chasse/2 + octave_gap`. Il n'y a plus de position absolue de l'octave (`octave_x` est retiré) : elle suit la largeur du nom |
| `offset` | (accordeur) l'écart imprimé sous l'aiguille (`+12 ¢`, `−3 ¢`, `0 ¢`), dessiné en direct sur la bande crème : instance `font` (`Archivo-Regular`), centré sur `cx`, ligne de base `baseline`, corps `size` (px), couleur `color` |
| `overlays` | images posées **après** le contenu dessiné en direct (reflet du VFD, lèvre des VU, reflet de la vitre et bande crème de l'accordeur) |

Ordre de pose d'un objet : ombre, image, lampes, knobs, interrupteurs, capuchons, contenu en direct (aiguille, note, points du VFD), `overlays`, puis l'écart imprimé de l'accordeur (sur sa bande). Les calques de la fenêtre se posent dans l'ordre de `window3.py` : `floor`, `clamp`, `ember`, `stage`, `cab_a`, `forge_a`, `floor_cables`, `rack`, `topbar` (avec `vu_in`, `vu_out`) ; `tuner` par-dessus quand il est ouvert.

Les grains, le martelé et le brossage du métal utilisent `feTurbulence` : `resvg` et Chromium dessinent le même genre de bruit mais pas la même graine, donc les stries du métal brossé ne sont pas identiques pixel à pixel.

