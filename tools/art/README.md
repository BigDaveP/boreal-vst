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
| `window3.py` | La fenêtre complète du plugin |
| `previews3.py`, `logopreview6.py`, `cover4.py` | Les aperçus du design system |
| `render.js`, `render2.js` | Captures PNG des aperçus avec Playwright (`node tools/art/render.js design <dossier>`) |

## Pipeline des images du plugin

```bash
cargo xtask art            # régénère crates/boreal-gui/assets/gen/
cargo xtask art --check    # régénère dans un dossier temporaire et compare octet à octet (code 1 si différent)
```

`export.py` écrit des SVG (texte converti en tracés, `var(--x)` remplacé par les jetons de `design/project/tokens.json`), `manifest.json` et deux instances statiques d'Archivo pour egui ; `cargo xtask art` rastérise chaque SVG avec `resvg` à l'échelle 1 et 2 (`<nom>@1x.png`, `<nom>@2x.png`) et refuse un SVG qui contient `<text` ou `var(`. Les PNG sont versionnés : ni Python ni police ne sont nécessaires pour compiler le plugin. La CI Linux régénère et échoue si le résultat diffère.

| Fichier | Rôle |
|---|---|
| `export.py` | Les objets exportés. Pendant l'export d'un objet, `knob()`, `led()` et `footswitch()` de `gear2` sont remplacés par des versions qui ne dessinent que la partie fixe et notent la partie mobile dans le manifest (centres arrondis au pixel). `jewel()`, `chan_buttons()` et `eq_sliders()` lèvent `NotImplementedError` tant qu'aucun objet exporté ne s'en sert |
| `textpath.py` | Texte → tracés Archivo (instance par graisse et largeur, via `fontTools.varLib.instancer`) ; pas de crénage |
| `tokens.py` | `resolve(svg)` : `var(--x)` → valeur « stage » du jeton |
| `fonts/Archivo*.ttf` | Archivo variable (OFL), source et sha256 dans `ASSETS.md` |

`gear.OUTLINE` vaut `False` par défaut : les aperçus du design system gardent leurs `<text>` et sortent identiques. Seul `export.py` le passe à `True`.

Format du manifest : coordonnées logiques à 100 %. `objects.<nom>` a `x`, `y` (coin haut gauche dans la fenêtre) ; les `cx`, `cy` et `rect` de ses contrôles sont relatifs à ce coin. Un *filmstrip* empile 128 images de `cell` pixels (image *k* = valeur *k*/127, centrée dans sa cellule). `shadow` est l'ombre portée de l'objet, une image à part posée en `x + dx`, `y + dy` sous le corps.

Les grains, le martelé et le brossage du métal utilisent `feTurbulence` : `resvg` et Chromium dessinent le même genre de bruit mais pas la même graine, donc les stries du métal brossé ne sont pas identiques pixel à pixel.

