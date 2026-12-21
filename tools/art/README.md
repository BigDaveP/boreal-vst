# Générateurs d'images Boréal

Les scripts Python qui dessinent le design system Boréal (SVG). La source du design system est dans `design/project/` ; la version en ligne : https://claude.ai/artifact/CTc2W5WMMK3NojeYjb1ULa.

Prérequis : Python 3 et `fontTools` (`pip install fonttools`). Les polices du logo sont dans `fonts/` (SIL Open Font License 1.1, voir les fichiers `OFL-*.txt`) ; elles sont converties en tracés et n'apparaissent jamais dans l'interface.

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

Le pipeline qui en tire les PNG 1x/2x et les *filmstrips* des knobs vient à l'étape 3 (interface de base).
