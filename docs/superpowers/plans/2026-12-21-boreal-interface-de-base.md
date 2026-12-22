# Boréal, étape 3 : interface de base — plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal :** quand l'auteur ouvre Boréal dans Ableton, il voit la vraie fenêtre du design system (barre du haut, pédalier avec l'accordeur TN-1 en tête puis CLAMP et EMBER, FORGE et son cabinet) et joue avec : les knobs tournent, les pédales s'allument, les VU bougent comme de vraies aiguilles, l'accordeur TN-1 s'ouvre en grand par-dessus, et un panneau de réglages calibre l'entrée.

**Architecture :** les scripts Python de `tools/art/` exportent des calques SVG et un `manifest.json` (positions des contrôles) ; `cargo xtask art` les rastérise avec `resvg` en PNG 1x et 2x et en *filmstrips* de 128 images, dans `crates/boreal-gui/assets/gen/` (fichiers versionnés). La crate `boreal-gui` (egui via `nice-plug-egui`) pose ces images, dessine en direct ce qui bouge (aiguilles, points du VFD, bulles) et parle aux paramètres à travers un trait `Bridge` qu'on remplace par un faux dans les tests. Le fil audio publie les niveaux et la hauteur de l'accordeur dans des atomiques ; rien ne verrouille.

**Tech Stack :** Rust 1.100.1 (épinglé), `nice-plug` 0.4.2, `nice-plug-egui` 0.6.0 (egui 0.37, OpenGL), `resvg` 0.51 (dans `xtask` seulement), `png` (décodage dans `boreal-gui`), `serde_json`, `egui_kittest` (version alignée sur egui 0.37, feature `wgpu` + `snapshot`, tests seulement), `windows-sys` (Windows seulement), `sys-locale`, Inno Setup 6 (installeur Windows, en CI), Python 3 + `fontTools` épinglé, police Archivo (OFL).

**Spec :** `docs/superpowers/specs/2026-12-20-boreal-design.md` (sections 4.3, 5.1, 5.8, 6.1, 6.2, 6.4, 9 étape 3). Design system : `design/project/` (README et `components/*/README.md`). Décisions et points reportés : `docs/superpowers/notes/2026-12-21-fondations-decisions.md`.

## Global Constraints

- Aucun nom, logo ou façade de marque dans le code, les images, les noms de paramètres ou les commentaires (spec §2). Le commentaire de `tools/art/gear.py` qui nomme un modèle de micro est reformulé (tâche 1).
- Identifiants de paramètres **définitifs** : ne jamais renommer un `#[id]` existant. Seule exception décidée ici : `tuner_on` sort des paramètres (tâche 4, règle R30).
- Fil audio : pas d'allocation, de verrou bloquant ni d'entrée/sortie ; l'interface ne communique avec lui que par des atomiques (spec §6.2).
- Fenêtre **1200 × 870** à 100 %, paliers **75 / 100 / 125 / 150 %** (spec §6.4 ; la spec l'emporte sur le README `PluginWindow` qui dit 800).
- Zones en coordonnées logiques à 100 % (reprises de `tools/art/window3.py`) : barre du haut y 0–56, Floor 56–338, Stage 338–672, Rack 672–870.
- Knob : rotation **300°** (7 h à 5 h), **128 images** par filmstrip, glisser vertical (**250 px** = course complète), **Maj** = 10 fois plus fin, **double-clic** = valeur par défaut, molette = **1 %** par cran, bulle de valeur (`ember-300` sur `bg-000`) seulement pendant le survol ou le geste, qui s'efface **1 s** après. Clic droit : rien à cette étape (MIDI learn à l'étape 7).
- VU : ressort amorti **ωn = 16,7 rad/s, ζ = 0,8** ; aiguille de l'accordeur **ωn = 8 rad/s, ζ = 1,0** ; intégration **exacte** (solution analytique sur chaque pas), donc indépendante du nombre d'images par seconde. Échelle −20 à +3 VU, **0 VU = −18 dBFS** par défaut (réglable). « Réduire les animations » du système : les aiguilles sautent à leur valeur.
- Le VU suit le **RMS** (constante de temps **300 ms**), jamais la crête.
- Aucun texte que le vrai matériel n'aurait pas ; pas de valeur au repos (design system, principes 1 et 2). Le texte des menus et du panneau de réglages existe en **français et en anglais**, en Archivo (règle R31) ; aucune chaîne affichée n'est écrite en dur hors de `i18n.rs`.
- Pédales : toutes dessinées avec le **kit commun** de `tools/art/kit.py` (règle R39) : peinture à grain fin et marbrure légère, graine différente par pédale ; chanfreins ; texte en tracés mesurés, sans chevauchement (le script échoue si deux textes se touchent) ; caoutchouc grenu ; boutons à jupe crantée. Aucune pédale n'est dessinée hors du kit.
- Tout texte des images est **converti en tracés** à l'export ; aucun `<text>` ni `var(` ne reste dans un SVG exporté.
- Images et polices : licences libres seulement, consignées dans `ASSETS.md` avec leur sha256.
- Chaque nouveau dessin passe par l'auteur avant d'entrer dans l'interface (spec §6.4) : les changements de façade de cette étape (bouton RES et interrupteur EQ de FORGE) sont montrés à l'auteur avec le plan.
- Messages de commit en anglais, terminés par les lignes d'attribution de la session. Branche : `feat/interface`, partie de `feat/fondations` ; pas de PR sans demande.

## Règles de ce plan (à reporter dans le document des décisions, tâche 10)

| # | Règle | Pourquoi | Si c'est faux |
|---|---|---|---|
| R30 | `tuner_on` n'est plus un paramètre : l'accordeur s'ouvre par l'interface (icône diapason ou touche `T`), son état vit dans un atomique non sauvegardé. | Point reporté : un projet enregistré pendant l'accordage rouvrait muet. Un accordeur n'a rien à faire dans l'automation. | Un projet de l'étape 2 qui automatisait `tuner_on` perd cette piste (l'hôte l'ignore). |
| R31 | Interface bilingue français/anglais. La langue se choisit dans l'assistant d'installation Windows (qui l'écrit dans `C:\ProgramData\Boreal\install.toml`) et se change dans les réglages du plugin (`UserSettings::language`, prioritaire). Sans l'un ni l'autre (macOS, installation à la main) : la langue du système si c'est le français, sinon l'anglais. Les noms de paramètres vus par l'hôte restent en anglais. | Demande de l'auteur ; le projet est public. | Rien : les deux langues existent. |
| R32 | Barre du haut de l'étape 3 : icône, plaque, VFD (« INIT »), diapason, VU IN/OUT, volume, réglages. A/B, ‹ › et looper n'apparaissent qu'avec leur fonction. | Pas de bouton mort. | Rien à défaire. |
| R33 | FORGE gagne un petit knob chromé **RES** (Resonance) et un mini-interrupteur **EQ** (EQ graphique on/off) sur son panneau ; les six grands knobs montrent le canal choisi. | Ces deux paramètres existent sans place sur la façade. | Redessiner deux éléments. |
| R34 | Accordeur : la pédale **TN-1** (« True North », CHROMATIC TUNER), toujours **en tête** du pédalier, hors des huit emplacements. Un clic sur sa pédale, le diapason ou `T` l'ouvre en grand ; ouverte, elle coupe la sortie comme une vraie pédale d'accordage. Fonctions : **14 modes** imprimés sur l'échelle (basse ♭3 ♭2 ♭1 ♭0, guitare ♭6 à ♭0, chromatique ♭2 ♭1 ♭0), afficheur **CENT** ou **STREAM**, signe de justesse (trois DEL centrales et les deux flèches), boutons PITCH. Deux sorties comme la vraie pédale : **OUTPUT** (coupée pendant l'accordage) et **BYPASS** (le son passe toujours) ; le câble du pédalier se branche dans l'une ou l'autre (R42). *(Remplace l'aiguille ±50 ¢ prévue d'abord.)* | Choix de l'auteur, sur le modèle d'un accordeur de pédalier qu'il utilise. | Revenir à l'aiguille : refaire la tâche 8. |
| R35 | Les PNG générés sont versionnés ; la CI Linux les régénère et échoue s'ils diffèrent. | Ni Python ni police à installer pour compiler le plugin. | Le dépôt grossit d'environ 15 Mo. |
| R37 | Installeur Windows **Inno Setup 6** (assistant en français et en anglais, langue choisie au premier écran), construit en CI à chaque push : installe `Boreal.vst3` dans `C:\Program Files\Common Files\VST3` et `Boreal.clap` dans `C:\Program Files\Common Files\CLAP`, écrit la langue, avec désinstalleur. Les installeurs des versions publiées (tags `v*`) sont **signés par SignPath Foundation** (R38) ; ceux de chaque push restent non signés. | Demande de l'auteur ; Inno Setup est libre et sait faire un assistant bilingue. | Changer d'outil d'installation. |
| R38 | Signature du code par **SignPath Foundation** (gratuit pour l'open source ; éditeur affiché : « SignPath Foundation »). La CI prépare tout et ne signe que si les secrets existent ; l'auteur fait la demande à SignPath (MFA GitHub, formulaire), approuve chaque signature, et publie d'abord une version non signée (condition de SignPath : projet déjà publié). | Choix de l'auteur : l'avertissement SmartScreen doit disparaître. Le certificat de la fondation a déjà sa réputation. | SignPath peut refuser un projet trop jeune : on garde alors l'installeur non signé et on réessaie plus tard. |
| R36 | Les réglages globaux (`UserSettings`) passent dans `boreal-gui` (le plugin les réexporte) et gagnent `a4_hz`, `vu_ref_dbfs`, `ui_scale`, `language`. | L'interface les lit et les écrit ; `boreal-gui` ne peut pas dépendre de `boreal-plugin`. | Déplacer un fichier. |
| R39 | Un seul **kit de pédales** (`tools/art/kit.py`) et des familles de boîtiers tirées des références de l'auteur, sans nom ni logo de marque : *compact à pédale basculante* (TN-1, CLAMP) ; *boîtier à grand pad rectangulaire* (EMBER ; plus tard chorus, phaser, flanger avec pad strié) ; *pédale d'expression* avec panneau (WARP, HOWL) ; *grand boîtier noir* (ANVIL) ; *petit boîtier en fonte à interrupteur chromé* (fuzz, octaver) ; *petit boîtier noir à rangée de DEL* (compresseur, DEL de compression en direct). | L'auteur veut le même standard pour toutes les pédales. | Redessiner une famille. |
| R40 | Le La de référence est **une seule valeur** (`UserSettings::a4_hz`, 432–446 Hz). Les boutons PITCH de la TN-1 la changent de 1 Hz ; l'afficheur 7 segments montre le dernier chiffre et le VFD de la barre du haut montre la valeur entière (`A4 441HZ`) pendant 1,5 s. | Un afficheur d'un chiffre ne distingue pas 432 de 442 ; le VFD existe déjà. | Rien de plus que le texte du VFD. |
| R41 | Le mode de la TN-1 (`tuner_mode`, indice 0–13 dans l'ordre imprimé) et l'afficheur (`tuner_meter` : `cent` ou `stream`) sont enregistrés dans `UserSettings` ; valeur inconnue → défaut (chromatique ♭0, cent), comme pour la langue. | Un accordeur garde son mode entre deux sessions. | Deux champs à retirer. |
| R42 | **Fidélité de la TN-1** à l'accordeur de pédalier de référence (manuel officiel, sans aucune marque) : deuxième sortie **BYPASS** à côté d'OUTPUT, le câble se déplace d'un clic sur la prise, choix enregistré (`tuner_output` : `output` ou `bypass`, défaut `output`) ; guitare **7 cordes** (corde 7 = B1, afficheur `7`) et basse **5 et 6 cordes** (Si grave B0 → `b`, Do aigu C3 → `C`) ; **balayage de justesse** : une fois juste et stable, les DEL filent des deux bouts vers le centre ; **haute luminosité** : STREAM/CENT tenu 2 s, non enregistré ; mode choisi affiché 2 s ; La : le chiffre clignote pendant le réglage. Pas d'autres vues d'affichage que CENT et STREAM (la vraie pédale n'en a pas). Plage du La gardée à 432–446 Hz (la vraie : 436–445), car elle la contient. | L'auteur veut la TN-1 « le plus fidèle possible » et pouvoir jouer pendant l'accordage. | Retirer la prise BYPASS et revenir à R34 seule. |
| R43 | **Standard des réglages « Atelier »** (maquette C choisie par l'auteur) : façade d'acier brossé à quatre vis, sans cartes ni titres en capitales espacées ; libellés en casse de phrase couleur crème (`#e8dcc0`) à gauche, contrôle à droite ; les nombres s'affichent dans le **VFD** de la barre du haut avec des boutons ‹ › et l'unité à côté ; les choix passent par **un seul bouton à verrou** (choisi : enfoncé, bord et texte verts) ; la calibration est la seule zone en couleur (bargraphe d'entrée en direct, repère « calibrée »). Tout futur écran de réglages suit ce standard. Le panneau gagne **Entrée guitare** (Gauche / Droite / Somme : le plugin ne lisait que le canal 0) et une **ligne de l'hôte** en lecture seule (fréquence, taille de bloc, latence de Boréal) : le tampon ASIO appartient à l'hôte dans un plugin. | L'auteur trouvait le panneau logiciel pas assez haut de gamme ; passage unslop-anything. | Revenir au style logiciel de la tâche 9. |
| R44 | **Vérification locale d'abord** : avant chaque push, `fmt`, `clippy -D warnings`, tests Linux, `art --check`, `actionlint`, et la suite Windows sous **Wine** (cible `x86_64-pc-windows-gnu`). La CI ne se lance plus à chaque push de branche : PR, `main` et lancement manuel seulement, avec annulation des runs dépassés. | Demande de l'auteur (crédits GitHub Actions). | Ce que Wine ne reproduit pas (réglages système, MSVC) n'est vu qu'à la CI manuelle. |

## Review Focus

1. **Écran à 125 ou 150 % sous Windows** (pixels_per_point 1,25 à 2,25) : l'interface charge les PNG 2x dès que pixels_per_point > 1,0 ; rien n'est flou ni décalé. Test : `texture_scale_for_ppp` (tâche 5).
2. **Ableton ferme et rouvre la fenêtre** plusieurs fois pendant la lecture : rien ne panique, les textures sont rechargées, l'état (canal, valeurs) est celui des paramètres. Test : `ui_survives_close_and_reopen` (tâche 5).
3. **L'automation de l'hôte bouge un knob pendant qu'on le glisse** : le knob suit la valeur de l'hôte au repos, et pendant le geste la valeur part de la valeur courante sans saut. Test : `knob_drag_continues_from_host_value` (tâche 6).
4. **Dossier de réglages en lecture seule** : « Appliquer » la calibration affiche une erreur, la calibration s'applique quand même pour la session, aucun fichier temporaire ne reste. Test : `settings_save_failure_leaves_no_temp` (tâche 4).
5. **Hauteur absente, nulle, NaN, ou La hors bornes dans le fichier** : l'accordeur n'affiche rien plutôt qu'une note fausse ; un La de 500 Hz dans le fichier est ramené à 446. Tests : `tuner_display_rejects_invalid`, `settings_clamp_a4` (tâches 8 et 4).

---

## Structure des fichiers

```
tools/art/
  requirements.txt              fonttools==<version épinglée>
  fonts/Archivo[wdth,wght].ttf  police variable (OFL), + Archivo-Italic[wdth,wght].ttf, OFL-archivo.txt
  textpath.py                   texte → tracés (instances d'Archivo par graisse/largeur, cache)
  tokens.py                     remplace var(--x) par la valeur « stage » de design/project/tokens.json
  export.py                     écrit les calques SVG et manifest.json pour le plugin
  kit.py                        kit de pédales commun (fonte, chanfreins, caoutchouc, boutons, DEL, interrupteurs) — R39
  tn1.py                        accordeur TN-1 (calques du pédalier et de la vue en grand) — R34
xtask/src/main.rs               sous-commande `art`, sinon nice_plug_xtask::main()
xtask/src/art.rs                rastérisation resvg 1x/2x, filmstrips, contrôles
crates/boreal-gui/
  assets/gen/                   PNG générés + manifest.json + fonts/ (instances statiques d'Archivo)
  src/lib.rs                    create_editor(), réexports
  src/settings.rs               UserSettings (déplacé de boreal-plugin), écriture atomique
  src/shared.rs                 Shared : télémétrie et réglages vivants (atomiques)
  src/bridge.rs                 trait Bridge, NiceBridge (ParamPtr), FakeBridge (tests)
  src/assets.rs                 manifest, décodage PNG, choix 1x/2x
  src/ballistics.rs             Needle : ressort amorti exact
  src/vfd.rs                    police 5×7 et dessin des points
  src/widgets/{knob,switch,slider,channel}.rs
  src/views/{topbar,floor,stage,rack,tuner,settings}.rs
  src/i18n.rs                   Lang { Fr, En }, Text (clés), tr(), langue par défaut
  src/app.rs                    BorealUi (testable sans hôte) et NiceEguiApp
  src/motion.rs                 « réduire les animations » (Windows ; ailleurs : non)
  tests/                        tests de widgets et captures (egui_kittest)
crates/boreal-dsp/src/meter.rs  RmsMeter
installer/boreal.iss             script Inno Setup (assistant FR/EN)
```

## Interfaces communes

```rust
// boreal-gui/src/bridge.rs — l'interface ne touche les paramètres que par là.
pub trait Bridge {
    fn normalized(&self, id: &str) -> f32;          // 0..1
    fn default_normalized(&self, id: &str) -> f32;
    fn begin(&self, id: &str);
    fn set_normalized(&self, id: &str, v: f32);
    fn end(&self, id: &str);
    fn display(&self, id: &str) -> String;          // texte de la bulle
}

// boreal-gui/src/shared.rs — partagé par Arc entre plugin, fil audio et interface.
pub struct Shared {
    pub in_rms: AtomicF32, pub out_rms: AtomicF32,   // linéaire, publié chaque bloc
    pub tuner_open: AtomicBool,
    pub tuner_hz: AtomicF32,                         // 0.0 = pas de lecture
    pub cal_dbfs: AtomicF32,                         // lu chaque bloc par le fil audio
    pub cal_request: AtomicBool,                     // interface → audio : lancer la mesure
    pub cal_state: AtomicU8,                         // 0 repos, 1 mesure, 2 fini
    pub cal_progress: AtomicF32,                     // 0..1
    pub cal_suggest: AtomicF32,                      // NaN = pas de signal clair
}
```

`AtomicF32` est un `AtomicU32` sur les bits du `f32`, `Ordering::Relaxed`. Les identifiants passés au `Bridge` sont les `#[id]` existants (`clamp_thresh`, `ember_drive`, `a_forge_c3_gain`, `out_volume`…).

---

### Task 1 : Pipeline des images (Python → SVG → PNG)

**Files :**
- Create : `tools/art/requirements.txt`, `tools/art/textpath.py`, `tools/art/tokens.py`, `tools/art/export.py`, `tools/art/fonts/Archivo[wdth,wght].ttf`, `tools/art/fonts/Archivo-Italic[wdth,wght].ttf`, `tools/art/fonts/OFL-archivo.txt`, `xtask/src/art.rs`
- Modify : `xtask/src/main.rs`, `xtask/Cargo.toml`, `tools/art/gear.py`, `tools/art/README.md`, `ASSETS.md`, `.github/workflows/ci.yml`

**Interfaces :**
- Produces : `cargo xtask art` (régénère tout) et `cargo xtask art --check` (régénère dans un dossier temporaire et compare octet à octet avec `crates/boreal-gui/assets/gen/`, code de sortie 1 si différent). Le format de `manifest.json` ci-dessous, consommé par la tâche 5.

- [ ] **Step 1 : Créer la branche** `git switch -c feat/interface feat/fondations`.

- [ ] **Step 2 : Récupérer Archivo.** Depuis `github.com/google/fonts`, dossier `ofl/archivo/`, à un commit fixe : les deux polices variables et `OFL.txt`. Noter le commit et les sha256 dans `ASSETS.md` (section « Polices »).

- [ ] **Step 3 : Écrire `tokens.py` et `textpath.py`.**
  - `resolve(svg: str) -> str` remplace chaque `var(--nom)` par la valeur `value.stage` du token (en suivant les renvois `{autre-token}`) ; un token inconnu lève une erreur.
  - `text_path(text, x, y, size, weight, width, italic=False, anchor='middle', spacing=0.0) -> str` rend un `<path>` : instance d'Archivo à (`wght`, `wdth`) par `fontTools.varLib.instancer`, mise en cache par couple.
  - `gear.silk()`, le badge FORGE et toute autre balise `<text>` passent par `text_path` quand `gear.OUTLINE = True` (positionné par `export.py`) ; les aperçus du design system restent inchangés quand `OUTLINE` vaut `False`.
  - Reformuler le commentaire de `gear.py` qui nomme un modèle de micro (point reporté).

- [ ] **Step 4 : Écrire `export.py`** : `python3 tools/art/export.py <dossier>` écrit les SVG à rastériser et `manifest.json`. Mécanisme de capture : pendant l'export d'un objet, `knob()`, `led()`, `jewel()`, `chan_buttons()` et `eq_sliders()` sont remplacés par des versions qui dessinent seulement la partie fixe (graduations, étiquette, rail du curseur) et **enregistrent** la partie mobile (centre, rayon, style, étiquette) dans le manifest. Chaque partie mobile est exportée à part (filmstrip ou image on/off). À cette tâche, un seul objet suffit pour prouver la chaîne : la pédale EMBER (corps, trois knobs crème, LED on/off, zone du footswitch).

  Format du manifest (coordonnées logiques à 100 %, origine en haut à gauche de la fenêtre) :
  ```json
  { "scales": [1, 2],
    "images":     { "ember_body": { "w": 104, "h": 176 } },
    "filmstrips": { "knob_cream_r11": { "frames": 128, "cell": [32, 32] } },
    "objects": {
      "ember": { "image": "ember_body", "x": 206, "y": 102,
        "knobs":  [ { "label": "DRIVE", "filmstrip": "knob_cream_r11", "cx": 0, "cy": 0 } ],
        "lamps":  [ { "name": "led", "on": "led_on", "off": "led_off", "cx": 0, "cy": 0 } ],
        "hits":   [ { "name": "footswitch", "rect": [0, 0, 0, 0] } ] } } }
  ```
  Les fichiers s'appellent `<nom>@1x.png` et `<nom>@2x.png` ; un filmstrip empile ses 128 images verticalement, image *k* = valeur *k*/127.

- [ ] **Step 5 : Écrire `xtask/src/art.rs`** (`resvg` 0.51) : lance `python3 tools/art/export.py`, rastérise chaque SVG à l'échelle 1 et 2, écrit les PNG et copie le manifest. Refuse un SVG qui contient `<text` ou `var(`. Écrit aussi `assets/gen/fonts/Archivo-Regular.ttf` (wght 400, wdth 100) et `Archivo-ExpandedBlack.ttf` (wght 900, wdth 125), instanciées par `export.py`, pour egui. `xtask/src/main.rs` : si le premier argument est `art`, appeler `art::run(check)`, sinon `nice_plug_xtask::main()`.

- [ ] **Step 6 : Vérifier la fidélité une fois.** Rastériser `window3.window()` avec `resvg` (texte converti) et avec Chromium (`tools/art/render.js`). Expected : écart moyen absolu par canal < 6/255 sur l'image entière ; noter le chiffre dans le rapport. Si les filtres `feTurbulence`/`feDiffuseLighting` diffèrent visiblement, le dire dans le rapport avec les deux images.

- [ ] **Step 7 : CI.** Job `art` sur `ubuntu-latest` : `pip install -r tools/art/requirements.txt`, puis `cargo xtask art --check`.

- [ ] **Step 8 : Vérifier.** Run : `cargo xtask art && cargo xtask art --check`. Expected : la seconde commande sort avec le code 0 ; `ember_body@2x.png` fait 208 × 352.

- [ ] **Step 9 : Commit** `git commit -m "Art pipeline: outlined SVG layers, manifest and resvg rasterizer"`

### Task 2 : Les images de l'étape 3

**Files :**
- Create : `tools/art/tuner.py`
- Modify : `tools/art/export.py`, `tools/art/gear2.py` (FORGE : RES et EQ), `tools/art/window3.py` (calques), `crates/boreal-gui/assets/gen/*`

**Interfaces :**
- Consumes : le mécanisme de capture et le manifest (tâche 1).
- Produces : dans le manifest, les objets `topbar`, `vu_in`, `vu_out`, `floor`, `clamp`, `ember`, `floor_cables`, `stage`, `forge_a`, `cab_a`, `rack`, `tuner` et les filmstrips `knob_chrome_*`, `knob_cream_*`, `knob_black_*`. Étiquettes des contrôles : CLAMP `THRESH`, `DECAY` ; EMBER `DRIVE`, `TONE`, `LEVEL` ; FORGE `GAIN`, `BASS`, `MID`, `TREBLE`, `PRES`, `MASTER`, `RES`, curseurs `80`, `240`, `750`, `2.2K`, `6.6K`, interrupteur `EQ`, boutons `I`, `II`, `III` ; barre du haut `VOLUME`, zones `fork` et `cog`.

- [ ] **Step 1 : Découper la fenêtre en calques** à partir de `window3.py`, aux mêmes positions :
  - `topbar` : fond, icône, plaque, cadre du VFD (232, 11, 290 × 34) **sans texte**, icônes diapason (860, 28) et réglages (1166, 28), sans A/B, ‹ › ni looper (R32) ;
  - `vu_in` (928, 12, 76 × 34) et `vu_out` (1016, 12, 76 × 34) **sans aiguille** ; le manifest donne le pivot et le rayon de l'aiguille ;
  - knob de volume chromé r 14 en (1120, 28) ;
  - `floor` : rails seuls ; `clamp` (60, 102, 100 × 176) et `ember` (206, 102, 104 × 176) ; `floor_cables` (calque transparent par-dessus) : câble d'entrée vers CLAMP, CLAMP → EMBER, puis EMBER jusqu'à l'entrée de FORGE A, fiches comprises ;
  - `stage` : fond ; `forge_a` (32, 368, 548 × 180) ; `cab_a` 4x12 (32, 556, 548 × 170) avec son micro fixe ; aucune image d'ampli B ;
  - `rack` : fond et rails, vide.

- [ ] **Step 2 : FORGE (R33).** Ajouter au panneau un knob chromé **RES** (r 9) et un mini-interrupteur **EQ** près des curseurs, sans chevauchement. Les lampes des trois canaux, le jewel et la lueur des lampes sont des images on/off séparées ; chaque curseur d'EQ a son capuchon (image `slider_cap`) et le manifest donne le haut et le bas de sa course.

- [ ] **Step 3 : Accordeur.** `tuner.py` reprend la façade de `design/project/components/Tuner/preview.html` (640 × 330) en calques : façade sans note, sans aiguille, sans accordage ni points de cordes (R34) ; lampes bémol/dièse on/off ; le manifest donne la zone de la note, le pivot et le rayon de l'aiguille, et la ligne de l'écart imprimé.

- [ ] **Step 4 : Générer et contrôler.** Run : `cargo xtask art && cargo xtask art --check`. Expected : code 0 ; taille totale de `assets/gen/` ≤ 30 Mo (le noter dans le rapport).

- [ ] **Step 5 : Aperçu pour l'auteur.** Assembler les calques au repos dans une image `renders/apercu-etape3.png` (2x, hors dépôt : `/renders` est ignoré) et la joindre au rapport. Le contrôleur la montre à l'auteur avant la tâche 6.

- [ ] **Step 6 : Commit** `git commit -m "Art: step 3 layers (top bar, CLAMP, EMBER, FORGE with RES and EQ, cab, tuner)"`

### Task 3 : DSP — mesure RMS, accordeur et calibration

**Files :**
- Create : `crates/boreal-dsp/src/meter.rs`, `crates/boreal-dsp/tests/meter.rs`
- Modify : `crates/boreal-dsp/src/lib.rs`, `crates/boreal-dsp/src/chain.rs`, `crates/boreal-dsp/src/tuner.rs`, `crates/boreal-dsp/src/calibration.rs`, `crates/boreal-dsp/tests/{tuner,calibration,chain}.rs`, `crates/boreal-render/src/main.rs`

**Interfaces :**
- Produces :
  - `pub struct RmsMeter` : `new()`, `prepare(sr: f32)`, `reset()`, `push(&mut self, x: &[f32])`, `rms(&self) -> f32` (linéaire). Moyenne quadratique à un pôle, constante de temps 300 ms.
  - `Chain::levels(&self) -> (f32, f32)` : RMS de l'entrée **après calibration** et de la sortie gauche **après le volume**.
  - `pub fn nearest_note(freq_hz: f32, a4_hz: f32) -> Option<NoteReading>` : `None` si `freq_hz` n'est pas fini ou ≤ 0 ; `a4_hz` ramené dans `A4_RANGE_HZ` (non fini → 440).
  - `CalibrationMeter::reset(&mut self)` sans allocation, et `progress(&self) -> f32` (0..1).

- [ ] **Step 1 : Tests qui échouent.**
  - `meter_sine_reads_rms` : sinus de crête 1,0 à 100 Hz et 1 kHz, 2 s, aux quatre fréquences : `20·log10(rms)` = −3,01 dB ± 0,1.
  - `meter_time_constant` : saut de 0 à un sinus constant : après 300 ms, la moyenne quadratique a atteint 63 % ± 3 % de sa valeur finale.
  - `meter_block_invariance` et `meter_no_alloc`, selon la convention des tests du DSP.
  - `nearest_note_rejects_invalid` : `0.0`, `-1.0`, `NaN`, `inf` → `None` ; `nearest_note(440.0, 500.0)` mesure contre 446 Hz ; `nearest_note(440.0, f32::NAN)` contre 440.
  - `tuner_chord_shows_no_note` : un accord de mi majeur ouvert (E2, B2, E3, G#3, B3, E4 ; notes synthétiques à harmoniques décroissantes, plus une version faite des DI réelles transposées) : `reading()` reste `None` ou s'il donne une valeur, ce n'est jamais E1 (41,2 Hz ± 50 ¢). Les tests de précision existants (30 Hz à 1,3 kHz, ±1 ¢) passent toujours.
  - Points reportés de `CalibrationMeter` : `calibration_silence_gives_none` (signal à −61 dBFS → `None`, à −59 → `Some`) ; `calibration_rounds_half_db` (crête −13,3 dBFS → −13,5 ; −13,2 → −13,0) ; `calibration_block_straddles_end` (un bloc de 4096 à cheval sur les 5 s : rien n'est compté après 5 s, `done()` vrai) ; `calibration_reset_restarts` (après `reset`, `progress()` = 0, mesure complète refaite, sans allocation).
  - `chain_levels_follow_signal` : sinus à la référence (−12 dBFS crête, calibration −12) → niveau d'entrée −15,0 dB ± 0,2 RMS ; tuner ouvert → niveau de sortie < −80 dB après 100 ms.

- [ ] **Step 2 : Lancer** `cargo test -p boreal-dsp --release`. Expected : les nouveaux tests échouent (fonctions absentes).

- [ ] **Step 3 : Implémenter.** Le filtre de polyphonie est dans `Tuner` (méthode au choix de l'implémenteur, par exemple exiger que le partiel à f0 ou à 2·f0 porte une part minimale de l'énergie spectrale) ; il est documenté en tête de `tuner.rs`. `boreal-render tune` suit la nouvelle signature de `nearest_note`.

- [ ] **Step 4 : Lancer** `cargo test --workspace --release && cargo clippy --workspace --all-targets -- -D warnings`. Expected : tout passe.

- [ ] **Step 5 : Commit** `git commit -m "DSP: RMS meters, tuner polyphony rejection, calibration meter reset and tests"`

### Task 4 : Crate `boreal-gui`, état partagé et fenêtre vide dans le plugin

**Files :**
- Create : `crates/boreal-gui/Cargo.toml`, `crates/boreal-gui/src/{lib,settings,shared,bridge,app}.rs`, `crates/boreal-gui/tests/settings.rs`
- Delete : `crates/boreal-plugin/src/settings.rs` (déplacé)
- Modify : `Cargo.toml` (membre), `crates/boreal-plugin/Cargo.toml`, `crates/boreal-plugin/src/{lib,params}.rs`, `.github/workflows/ci.yml` (paquets Linux pour baseview)

**Interfaces :**
- Consumes : `Chain::levels`, `Chain::tuner`, `CalibrationMeter` (tâche 3).
- Produces : `Shared` et `Bridge` (voir « Interfaces communes ») ; `UserSettings { cal_dbfs, a4_hz, vu_ref_dbfs, ui_scale, language: Option<Lang> }` avec `load_from`, `save_to`, `default_path`, `load` ; `pub enum UiScale { P75, P100, P125, P150 }` avec `factor() -> f32` ; `pub fn create_editor(params: Arc<dyn Params>, shared: Arc<Shared>, settings: UserSettings) -> Option<Box<dyn Editor>>` ; `NiceBridge` construit sur `params.param_map()` et le `GuiContext`.

- [ ] **Step 1 : Tests qui échouent** (`crates/boreal-gui/tests/settings.rs`) :
  - `settings_clamp_a4` : fichier avec `a4_hz = 500` → 446 ; `a4_hz = "abc"` → fichier rejeté, valeurs par défaut (440).
  - `settings_defaults` : fichier absent → `cal_dbfs = -12`, `a4_hz = 440`, `vu_ref_dbfs = -18`, `ui_scale = P100`, `language = None`. Bornes : `vu_ref_dbfs` dans −24..−6.
  - `language_resolution` : `pub fn resolve_lang(user: Option<Lang>, install_file: &Path, system_locale: Option<&str>) -> Lang`. Réglage de l'utilisateur d'abord ; sinon `install.toml` (`language = "fr"` ou `"en"`, autre valeur ignorée) ; sinon locale commençant par `fr` → `Fr` ; sinon `En`. Cas : (`Some(En)`, fichier `fr`, `fr-CA`) → `En` ; (`None`, fichier `fr`, `en-US`) → `Fr` ; (`None`, fichier absent, `fr-CA`) → `Fr` ; (`None`, fichier `"de"`, `None`) → `En`.
  - `i18n_complete` : `tr(t, Lang::Fr)` et `tr(t, Lang::En)` sont non vides pour chaque valeur de `Text::ALL` (la table est un `match` exhaustif, le compilateur refuse une clé oubliée).
  - `settings_roundtrip` : écrire puis relire donne les mêmes valeurs.
  - `settings_save_is_atomic` : `save_to` écrit `settings.toml.tmp` puis renomme ; une lecture concurrente ne voit jamais un fichier à moitié écrit (vérifier qu'aucun `.tmp` ne reste et que le contenu est complet).
  - `settings_save_failure_leaves_no_temp` : dossier en lecture seule → `Err`, aucun fichier `.tmp`.
  - Les tests de `settings_fallbacks` de l'étape 2 suivent le fichier.

- [ ] **Step 2 : Lancer** `cargo test -p boreal-gui`. Expected : échec (crate vide).

- [ ] **Step 3 : Implémenter.**
  - `settings.rs` déplacé, champs ajoutés, `save_to` atomique (écriture dans `<fichier>.tmp`, `sync_all`, `rename` ; en cas d'échec, suppression du `.tmp`).
  - Plugin : `tuner_on` retiré de `BorealParams` (R30) ; `ChainSettings.tuner_on` vient de `shared.tuner_open` ; `cal_dbfs` vient de `shared.cal_dbfs` (initialisé depuis `UserSettings::load()`). À chaque bloc : `shared.in_rms`/`out_rms` ← `chain.levels()`, `shared.tuner_hz` ← lecture ou 0.
  - Calibration dans `process` : si `cal_request` est vrai, le remettre à faux, `meter.reset()`, `cal_state = 1` ; tant que l'état vaut 1, pousser l'entrée **avant** calibration, publier `progress` ; à la fin, `cal_suggest` ← suggestion ou NaN, `cal_state = 2`. Le `CalibrationMeter` est créé dans `activate`.
  - `Plugin::editor()` retourne `boreal_gui::create_editor(...)` ; `EguiEditorState::from_size((1200, 870), ui_scale.factor())`. `BorealUi` dessine pour l'instant le fond `bg-000` seul.
  - CI Linux : installer les paquets que demande l'édition de liens de baseview (X11, XCB, GL) ; les noter dans le workflow.

- [ ] **Step 4 : Lancer** `cargo test --workspace --release`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask bundle boreal-plugin --release`, puis `clap-validator validate target/bundled/Boreal.clap`. Expected : tout passe ; le validateur ne liste plus `tuner_on`.

- [ ] **Step 5 : Commit** `git commit -m "boreal-gui crate: shared state, atomic settings, editor shell; tuner leaves the parameters"`

### Task 5 : Scène statique, ballistique, VFD et captures

**Files :**
- Create : `crates/boreal-gui/src/{assets,ballistics,vfd}.rs`, `crates/boreal-gui/src/views/{mod,topbar,floor,stage,rack}.rs`, `crates/boreal-gui/tests/{ballistics,vfd,scene}.rs`
- Modify : `crates/boreal-gui/src/app.rs`, `crates/boreal-gui/Cargo.toml`, `.github/workflows/ci.yml`

**Interfaces :**
- Consumes : `assets/gen/` (tâches 1–2), `Bridge`, `Shared` (tâche 4).
- Produces :
  - `pub struct Needle { pos: f32, vel: f32, wn: f32, zeta: f32 }` ; `Needle::vu()`, `Needle::tuner()`, `step(&mut self, target: f32, dt: f32)` (solution exacte), `jump(&mut self, target: f32)`, `pos(&self) -> f32`.
  - `pub fn vu_position(db_rel_0vu: f32) -> f32` : position 0..1 de l'aiguille ; points d'appui (−20 → 0), (0 → 74/96), (+3 → 1), linéaire entre eux, bornée à [−0,02 ; 1,04].
  - `pub fn texture_scale_for(ppp: f32) -> u8` : 1 si ppp ≤ 1,0, sinon 2.
  - `Assets::load(scale: u8, ctx: &egui::Context) -> Assets` ; `Assets::object(name) -> &Object` (positions du manifest) ; `vfd::draw(painter, rect, text)`.
  - `BorealUi::new(bridge: Box<dyn Bridge>, shared: Arc<Shared>, settings: UserSettings)` et `BorealUi::ui(&mut self, ui: &mut egui::Ui)` : la fenêtre entière, utilisable sans hôte.

- [ ] **Step 1 : Tests qui échouent.**
  - `vu_needle_overshoot` : échelon 0 → 1 : dépassement maximal 1,52 % ± 0,05 % ; 99 % atteint pour la première fois entre 0,22 et 0,25 s.
  - `needle_frame_rate_independent` : même trajectoire à 30, 60 et 144 images/s, écart ≤ 1e-4 aux instants communs.
  - `tuner_needle_never_overshoots` : maximum ≤ 1 + 1e-6 ; 99 % entre 0,80 et 0,86 s.
  - `vu_position_knots` : −20 → 0 ; 0 → 0,7708 ; +3 → 1 ; −40 → −0,02 ; +10 → 1,04.
  - `texture_scale_for_ppp` : 0,75 → 1 ; 1,0 → 1 ; 1,25 → 2 ; 2,25 → 2.
  - `vfd_font_covers_charset` : A–Z, 0–9, espace, `.`, `-`, `/` ont chacun 7 lignes de 5 points ; `INIT` allume le même nombre de points que la table Python (`gear2.FONT`), qui sert de référence.
  - `manifest_matches_files` : chaque image et filmstrip du manifest existe en 1x et 2x, aux dimensions annoncées (2x = deux fois 1x).
  - `ui_survives_close_and_reopen` : créer un `BorealUi` avec un `FakeBridge`, rendre 3 images, le détruire, recommencer deux fois : pas de panique.
  - `snapshot_window_at_rest` (feature `snapshots`) : capture egui_kittest de la fenêtre entière au repos, à 100 %.

- [ ] **Step 2 : Lancer** `cargo test -p boreal-gui`. Expected : échec.

- [ ] **Step 3 : Implémenter.** La scène pose les calques dans l'ordre de `window3.py` : `floor`, `clamp`, `ember`, `stage`, `cab_a`, `forge_a`, `floor_cables`, `rack`, puis `topbar` par-dessus tout. L'image *k* d'un filmstrip pour la valeur normalisée *v* est `round(v·127)`. Les textures sont chargées dans `build()` à l'échelle `texture_scale_for(pixels_per_point)` et rechargées si cette échelle change ; elles sont libérées dans `editor_closed()`. Le VFD affiche `INIT` (R32). Repeinture : toutes les 1/60 s tant que la fenêtre est ouverte.

- [ ] **Step 4 : CI.** Job Linux pour les captures : installer `mesa-vulkan-drivers`, lancer `cargo test -p boreal-gui --features snapshots`. Les images de référence vivent dans `crates/boreal-gui/tests/snapshots/`.

- [ ] **Step 5 : Lancer** `cargo test -p boreal-gui --features snapshots` (installer `mesa-vulkan-drivers` dans le conteneur s'il manque). Expected : tout passe ; joindre `snapshot_window_at_rest.png` au rapport.

- [ ] **Step 6 : Commit** `git commit -m "GUI: static scene from the manifest, needle ballistics, VFD, snapshots"`

### Task 6 : Les contrôles (knobs, pédales, canaux, curseurs)

**Files :**
- Create : `crates/boreal-gui/src/widgets/{mod,knob,switch,slider,channel}.rs`, `crates/boreal-gui/tests/widgets.rs`
- Modify : `crates/boreal-gui/src/views/{topbar,floor,stage}.rs`

**Interfaces :**
- Consumes : `Bridge`, `Assets`, objets du manifest (tâches 2, 4, 5).
- Produces : `pub fn drag_to_normalized(start: f32, dy_px: f32, fine: bool) -> f32` (250 px par course, ×0,1 avec Maj, borné 0..1, `dy_px` négatif = vers le haut = augmente) ; widgets `Knob`, `Footswitch`, `Treadle`, `MiniToggle`, `EqSlider`, `ChannelButtons`. Table de liaison étiquette → identifiant :

| Objet | Contrôle | Identifiant |
|---|---|---|
| barre du haut | VOLUME | `out_volume` |
| clamp | THRESH, DECAY, plaque à bascule | `clamp_thresh`, `clamp_decay`, `clamp_on` |
| ember | DRIVE, TONE, LEVEL, footswitch | `ember_drive`, `ember_tone`, `ember_level`, `ember_on` |
| forge_a | GAIN…MASTER du canal *n* | `a_forge_c{n}_gain`, `_bass`, `_mid`, `_treble`, `_presence`, `_master` |
| forge_a | I / II / III | `a_forge_channel` (1, 2, 3) |
| forge_a | RES, EQ, curseurs 80…6.6K | `a_forge_resonance`, `a_forge_geq_on`, `a_forge_geq_80` … `a_forge_geq_6600` |

- [ ] **Step 1 : Tests qui échouent** (egui_kittest + `FakeBridge` qui journalise les appels) :
  - `drag_math` : départ 0,5 ; −125 px → 1,0 ; +125 px → 0,0 ; −125 px avec Maj → 0,55.
  - `knob_drag_brackets_gesture` : glisser un knob → journal `begin`, un ou plusieurs `set`, `end`, dans cet ordre, une seule paire `begin`/`end`.
  - `knob_double_click_resets` : double-clic → `set_normalized(id, default_normalized(id))`.
  - `knob_wheel_steps_one_percent` : un cran de molette vers le haut → +0,01.
  - `knob_drag_continues_from_host_value` : début de geste à 0,3, l'hôte passe le paramètre à 0,6, le geste continue de −25 px : valeur 0,7 (0,6 + 0,1), sans saut.
  - `knob_frame_follows_value` : valeur 0 → image 0 ; 1 → image 127 ; 0,5 → image 64.
  - `bubble_only_while_touched` : aucune bulle au repos ; bulle avec `display(id)` pendant le survol ; disparue 1,0 s après la fin du survol.
  - `footswitch_toggles` : clic sur le footswitch d'EMBER → `ember_on` inversé ; clic sur la plaque de CLAMP → `clamp_on` inversé ; LED allumée = valeur vraie.
  - `channel_buttons_select` : clic sur II → `a_forge_channel` = 2 ; ensuite les six knobs lisent `a_forge_c2_*`.
  - `eq_slider_drag` : le curseur 750 Hz suit le glisser vertical sur sa course (haut = maximum).
  - `snapshot_controls_moved` (feature `snapshots`) : FORGE canal III, GAIN à 7, EMBER allumé, bulle visible sur GAIN.

- [ ] **Step 2 : Lancer** `cargo test -p boreal-gui`. Expected : échec.

- [ ] **Step 3 : Implémenter.** Clic droit : aucune action. Les lampes de canal, la LED et le jewel suivent les paramètres à chaque image (l'automation de l'hôte se voit).

- [ ] **Step 4 : Lancer** `cargo test -p boreal-gui --features snapshots` et `cargo clippy --workspace --all-targets -- -D warnings`. Expected : tout passe.

- [ ] **Step 5 : Commit** `git commit -m "GUI: knobs, footswitches, channel buttons and EQ sliders bound to parameters"`

### Task 7 : VU-mètres et « réduire les animations »

**Files :**
- Create : `crates/boreal-gui/src/motion.rs`
- Modify : `crates/boreal-gui/src/views/topbar.rs`, `crates/boreal-gui/Cargo.toml` (`windows-sys` pour `cfg(windows)`), `crates/boreal-gui/tests/ballistics.rs`

**Interfaces :**
- Consumes : `Needle`, `vu_position` (tâche 5) ; `shared.in_rms`, `shared.out_rms` ; `UserSettings::vu_ref_dbfs`.
- Produces : `pub fn reduce_motion() -> bool` (Windows : `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)` faux → vrai ; ailleurs : faux, noté dans le doc-comment comme à faire pour macOS) ; `pub fn vu_target(rms_linear: f32, vu_ref_dbfs: f32) -> f32` = `vu_position(20·log10(rms) − vu_ref_dbfs)`, silence (rms ≤ 1e-6) → −0,02.

- [ ] **Step 1 : Tests qui échouent.** `vu_target_reference` : RMS à −18 dBFS avec référence −18 → 0,7708 ; même RMS avec référence −12 → `vu_position(-6)` ; RMS 0 → −0,02. `vu_jumps_when_reduced` : avec `reduce = true`, l'aiguille est à la cible dès l'image suivante.

- [ ] **Step 2 : Lancer** `cargo test -p boreal-gui`. Expected : échec.

- [ ] **Step 3 : Implémenter.** À chaque image : lire les deux RMS, calculer la cible, `step` (ou `jump` si `reduce_motion()` lu une fois par seconde), dessiner l'aiguille (trait noir 1,1 px à 100 %, du pivot au rayon du manifest, angle −48° + 96°·pos).

- [ ] **Step 4 : Lancer** `cargo test -p boreal-gui`. Expected : tout passe.

- [ ] **Step 5 : Commit** `git commit -m "GUI: IN/OUT VU meters with spring ballistics and reduced motion"`

### Task 12 : Kit de pédales, TN-1, CLAMP et EMBER (images) — *exécutée après la tâche 7, avant la tâche 8*

**Files :**
- Create : `tools/art/kit.py`, `tools/art/tn1.py`, `tools/art/tests/test_kit.py`
- Modify : `tools/art/gear2.py`, `tools/art/window3.py`, `tools/art/export.py`, `tools/art/README.md`, `crates/boreal-gui/assets/gen/**` (régénérés), `crates/boreal-gui/src/views/{mod,floor}.rs`, `crates/boreal-gui/tests/scene.rs`, `crates/boreal-gui/tests/snapshots/*.png` (régénérées)
- Delete : `tools/art/tuner.py` et l'objet `tuner` du manifest (l'aiguille de R34 n'existe plus)

**Référence :** les maquettes validées par l'auteur et leur code sont dans l'espace de travail SDD de ce plan, dossier `ref-kit/` (`kit.py`, `pedal.py`, `kit.png`, `floor.png`, `zoom.png`). Les dessins doivent leur être fidèles ; le code y est un prototype à porter dans les conventions de `tools/art` (couleurs par `tokens.value()` quand le jeton existe, texte par `textpath`, export par calques).

**Interfaces :**
- Consumes : pipeline et manifest (tâches 1–2) ; `views::param` et les widgets (tâches 5–6), qui lisent positions et zones dans le manifest.
- Produces :
  - `kit.py` : `finish(id, seed, …)` (grain fin + marbrure, graine par pédale), `compact_shell`, `rubber_pad`, `plate_box` (boîtier à grand pad), `knob(cx, cy, r, v, style)`, `led`, `footswitch`, `jacks`, et `check_text_gaps(items, min_gap=4)` qui lève une erreur si deux textes posés sont à moins de 4 unités.
  - Pédalier : `pedal_rects` met `tn1` en premier ; tailles au 1x : `tn1` 100 × 177, `clamp` 100 × 177, `ember` 100 × 177 ; mêmes écarts entre pédales qu'avant, câbles recalculés.
  - Manifest : objets `tn1` (pédalier : corps, zone de la pédale, DEL CHECK on), `tn1_big` (vue en grand, **440 × 778** logiques au 1x : corps éteint ; sprites allumés pour les 21 DEL par couleur, les deux flèches, la DEL CHECK, le point dièse et les 7 segments, avec leur halo ; positions des 21 DEL dans l'ordre −10…+10 ; position de chaque mode sur l'échelle, mêmes décalages que `MODES` du prototype ; zones des boutons `stream_cent`, `mode`, `pitch_down`, `pitch_up` et de la pédale). `clamp` et `ember` gardent leurs noms d'objet, leurs étiquettes de contrôles et leurs identifiants ; la plaque à bascule de CLAMP et le grand pad d'EMBER sont les zones de `clamp_on` et `ember_on`. Nouvelles filmstrips `knob_skirt_black_*` et `knob_skirt_cream_*` (128 images).

- [ ] **Step 1 : Tests qui échouent.**
  - `tools/art/tests/test_kit.py` : `test_text_never_overlaps` (chaque pédale du kit passe `check_text_gaps`) ; `test_seeds_differ` (deux pédales n'ont jamais la même graine de fonte) ; `test_tn1_led_order` (21 DEL, x croissant, symétriques autour de x = 220 à 0,01 près).
  - `crates/boreal-gui/tests/scene.rs` : `manifest_matches_files` couvre `tn1`, `tn1_big` et leurs sprites en 1x et 2x ; `floor_order` : `tn1` est à gauche de `clamp`, lui-même à gauche d'`ember`, sans chevauchement.

- [ ] **Step 2 : Lancer** `python -m pytest tools/art/tests` et `cargo test -p boreal-gui`. Expected : échec.

- [ ] **Step 3 : Implémenter.** Porter le prototype ; `gear2.py` dessine CLAMP (compact acier, THRESH/DECAY, DEL CHECK, `NOISE GATE`, `CL-1`) et EMBER (boîtier à grand pad orange, DRIVE/LEVEL/TONE, `OVERDRIVE`) avec le kit ; les dessins de WARP et des autres familles restent dans `kit.py` pour l'étape 7, sans être exportés. `cargo xtask art` régénère tout.

- [ ] **Step 4 : Captures.** Régénérer les images de référence des tâches 5 et 6 (`UPDATE_SNAPSHOTS=1 cargo test -p boreal-gui --features snapshots`), les relire, puis relancer sans la variable. Joindre `snapshot_window_at_rest.png` au rapport ; le contrôleur la montre à l'auteur.

- [ ] **Step 5 : Lancer** `cargo xtask art --check`, `cargo test --workspace --release`, `cargo test -p boreal-gui --features snapshots`, `cargo clippy --workspace --all-targets -- -D warnings`. Expected : tout passe.

- [ ] **Step 6 : Commit** `git commit -m "Art: shared pedal kit, TN-1 tuner pedal, CLAMP and EMBER redrawn"`

### Task 8 : L'accordeur TN-1

**Files :**
- Create : `crates/boreal-gui/src/tuner_logic.rs`, `crates/boreal-gui/src/views/tuner.rs`, `crates/boreal-gui/tests/tuner.rs`
- Modify : `crates/boreal-gui/src/views/{topbar,floor}.rs`, `crates/boreal-gui/src/app.rs`, `crates/boreal-gui/src/settings.rs`, `crates/boreal-gui/tests/settings.rs`

**Interfaces :**
- Consumes : `nearest_note` (tâche 3), `Needle::tuner()` (tâche 5), `shared.tuner_open`, `shared.tuner_hz`, `UserSettings::{a4_hz, save_to}`, objets `tn1` et `tn1_big` (tâche 12), `vfd::draw` (tâche 5).
- Produces :
  - `pub enum ModeKind { Bass, Guitar, Chromatic }` ; `pub struct TunerMode { pub kind: ModeKind, pub flats: u8 }` ; `TunerMode::ALL: [TunerMode; 14]` dans l'ordre imprimé de gauche à droite (Bass ♭3, ♭2, ♭1, ♭0, Guitar ♭6 … ♭0, Chromatic ♭2, ♭1, ♭0) ; défaut : Chromatic ♭0.
  - `pub enum Meter { Cent, Stream }` (défaut `Cent`).
  - `pub struct TunerReading { pub glyph: char, pub sharp: bool, pub cents: f32, pub in_tune: bool }` ; `pub fn read(hz: f32, a4: f32, mode: TunerMode) -> Option<TunerReading>`.
    - Chromatique ♭k : la note affichée est celle de `hz · 2^(k/12)` (une guitare accordée k demi-tons plus bas s'affiche avec les noms standard) ; `glyph` est la lettre, `sharp` le dièse.
    - Guitare ♭k : cordes E2 A2 D3 G3 B3 E4 baissées de k demi-tons ; la corde la plus proche en cents donne `glyph` = son numéro (`'6'` … `'1'`) et `cents` = l'écart à cette corde. Basse ♭k : E1 A1 D2 G2 (`'4'` … `'1'`).
    - Juste = |écart| ≤ 2 ¢.
  - `pub struct TunerHold` : `update(&mut self, hz, a4, mode, now_s: f64) -> Option<TunerReading>`, garde la dernière lecture **1,0 s**.
  - `pub struct MeterState` : `update(&mut self, reading: Option<&TunerReading>, meter: Meter, dt: f32)`, `lit(&self) -> &[i8]` (DEL allumées, −10…+10), `arrows(&self) -> (bool, bool)` (flèche « trop bas », flèche « trop haut »).
    - **Cent** : l'écart passe par `Needle::tuner()` puis s'arrondit à une DEL tous les **5 ¢** (±50 ¢ = ±10), bornée. Juste : DEL −1, 0, +1 et les deux flèches. Sinon une seule DEL, avec la flèche « trop bas » si écart < 0 et « trop haut » si > 0.
    - **Stream** : une DEL défile vers la gauche (trop bas) ou la droite (trop haut), à **|écart| / 5 DEL par seconde** (20 ¢ → 4 DEL/s), en boucle sur les 21. Juste : arrêt sur −1, 0, +1.
    - Sans lecture : tout est éteint.
  - `UserSettings` gagne `tuner_mode: u8` (0–13) et `tuner_meter: Meter`, enregistrés en `tuner_mode = 13` et `tuner_meter = "cent"` ; une valeur hors bornes ou inconnue revient au défaut sans rejeter le fichier (R41).

- [ ] **Step 1 : Tests qui échouent.**
  - `tuner_display_rejects_invalid` : `hz` = 0, NaN, −5, inf → `None` dès le départ, dans les 14 modes.
  - `chromatic_reading` : La 440, mode chromatique ♭0 : 82,41 Hz → `E`, pas de dièse, |écart| < 0,5 ¢, juste ; 83,0 Hz → `E`, environ +12 ¢ ; 81,5 Hz → `E`, environ −19 ¢ ; 92,50 Hz → `F` dièse.
  - `chromatic_flat_modes` : chromatique ♭1, 77,78 Hz (E♭2) → `E`, juste ; chromatique ♭2, 73,42 Hz → `E`, juste.
  - `guitar_strings` : guitare ♭0 : 110,0 Hz → `5`, juste ; 196,0 Hz → `3` ; 329,63 Hz → `1` ; 85,0 Hz → `6`, environ +54 ¢. Guitare ♭1 : 77,78 Hz → `6`, juste. Guitare ♭6 : 58,27 Hz → `6`, juste.
  - `bass_strings` : basse ♭0 : 41,20 Hz → `4`, juste ; 98,0 Hz → `1`. Basse ♭3 : 34,65 Hz → `4`, juste.
  - `meter_cent_leds` : après stabilisation (3 s à 60 images/s) : −14 ¢ → DEL {−3}, flèche « trop bas » seule ; +23 ¢ → {+5}, « trop haut » ; −1,5 ¢ → {−1, 0, +1}, deux flèches ; +80 ¢ → {+10}.
  - `meter_stream_moves` : −20 ¢ pendant 1 s → la DEL allumée a reculé de 4 positions (±1) ; −40 ¢ → 8 ; juste → arrêtée sur {−1, 0, +1}.
  - `tuner_holds_one_second` : une note à t = 0, puis `hz = 0` : affichée à t = 0,9 s, `None` à t = 1,1 s ; puis toutes les DEL éteintes.
  - `mode_button_cycles` : chaque clic sur MODE passe au mode suivant de `ALL` et revient au premier après le quatorzième ; `tuner_mode` est enregistré ; pendant 1,0 s la DEL du mode choisi (position de l'échelle) s'allume seule.
  - `meter_button_toggles` : clic sur STREAM/CENT → `Stream`, enregistré ; second clic → `Cent`.
  - `pitch_buttons` : ▲ depuis 440 → 441, enregistré, le VFD affiche `A4 441HZ` puis revient à son texte après 1,5 s, le 7 segments montre `1` pendant ce temps ; ▲ depuis 446 reste 446 ; ▼ depuis 432 reste 432.
  - `tuner_opens_and_mutes` : clic sur la pédale de la TN-1 du pédalier → `shared.tuner_open` vrai, DEL CHECK du pédalier allumée ; clic sur la pédale de la vue en grand → faux ; diapason et `T` basculent ; `Échap` ferme ; un clic hors de la pédale en grand ferme ; `editor_closed` remet `tuner_open` à faux (la sortie ne reste jamais coupée sans fenêtre).
  - `settings_tuner_fields` (dans `tests/settings.rs`) : aller-retour de `tuner_mode` et `tuner_meter` ; `tuner_mode = 99` ou `tuner_meter = "x"` → défauts, le reste du fichier est gardé.
  - `snapshot_tuner_cent` (feature `snapshots`) : ouverte, chromatique ♭0, 81,9 Hz (E, environ −10 ¢) ; `snapshot_tuner_in_tune` : 82,41 Hz ; `snapshot_tuner_guitar` : mode guitare ♭0, 110,6 Hz (`5`, environ +9 ¢).

- [ ] **Step 2 : Lancer** `cargo test -p boreal-gui`. Expected : échec.

- [ ] **Step 3 : Implémenter.** `tuner_logic.rs` ne dépend pas d'egui. La vue en grand pose `tn1_big` au centre de la fenêtre, par-dessus la scène assombrie à 60 %, et allume les sprites d'après `MeterState`, `TunerReading` et le mode ; le 7 segments affiche `glyph` (lettres A–G et chiffres 0–9 ; table des segments dans `views/tuner.rs`), le point dièse suit `sharp`. La DEL CHECK est allumée tant que l'accordeur est ouvert. « Réduire les animations » : l'écart saute à sa valeur et le stream est remplacé par l'afficheur cent.

- [ ] **Step 4 : Lancer** `cargo test --workspace --release`, `cargo test -p boreal-gui --features snapshots` et `cargo clippy --workspace --all-targets -- -D warnings`. Expected : tout passe.

- [ ] **Step 5 : Commit** `git commit -m "GUI: TN-1 tuner pedal with modes, cent and stream meters, pitch and hold"`

### Task 9 : Le panneau de réglages (calibration, La, VU, taille)

**Files :**
- Create : `crates/boreal-gui/src/views/settings.rs`, `crates/boreal-gui/tests/settings_view.rs`
- Modify : `crates/boreal-gui/src/app.rs`, `crates/boreal-gui/src/views/topbar.rs`

**Interfaces :**
- Consumes : `Shared` (champs `cal_*`), `UserSettings::save_to` (tâche 4), styles `Button` et `Toggle` du design system.
- Produces : un panneau ouvert par l'icône réglages, avec quatre lignes :
  1. **Calibration** : valeur actuelle (`−12,0 dBFS`) ; bouton « Mesurer 5 s » → barre de progression (`cal_progress`) → « Joue fort pendant 5 secondes » pendant la mesure → à la fin, la suggestion et les boutons « Appliquer » (primaire) et « Annuler », ou « Aucun signal clair » si `cal_suggest` vaut NaN.
  2. **La de référence** : 432 à 446 Hz, pas de 1 (la même valeur que les boutons PITCH de la TN-1, R40).
  3. **0 VU** : −24 à −6 dBFS, pas de 1.
  4. **Taille de la fenêtre** : segmenté 75 % / 100 % / 125 % / 150 %.
  5. **Langue** : segmenté Français / English ; le changement s'applique à l'image suivante.

  Les libellés ci-dessous sont les versions françaises ; chaque chaîne passe par `tr()` avec sa version anglaise (« Measure 5 s », « Play hard for 5 seconds », « Apply », « Cancel », « No clear signal », « Could not save: … », « Reference A », « Window size », « Language »).

  Chaque changement s'applique tout de suite (atomique ou état de l'interface) et s'enregistre par `save_to` ; une erreur d'écriture s'affiche sous la ligne (« Impossible d'enregistrer : … ») sans annuler le changement pour la session.

- [ ] **Step 1 : Tests qui échouent.**
  - `calibration_flow` : « Mesurer » met `cal_request` à vrai ; avec `cal_state = 1` et `cal_progress = 0,4`, la barre est à 40 % ; avec `cal_state = 2` et `cal_suggest = −9,5`, « Appliquer » met `shared.cal_dbfs` à −9,5 et écrit le fichier ; « Annuler » ne change rien.
  - `calibration_no_signal` : `cal_suggest = NaN` → « Aucun signal clair », pas de bouton « Appliquer ».
  - `settings_write_error_is_shown` : chemin de réglages dans un dossier en lecture seule → message d'erreur affiché, `cal_dbfs` appliqué quand même.
  - `scale_step_resizes` : choisir 125 % → l'interface demande la taille 1500 × 1088 (arrondie) et le facteur 1,25 à l'adaptateur (voir `request_resize` dans `nice-plug-egui-0.6.0/src/editor.rs`).
  - `language_switch` : choisir English → le bouton de mesure affiche « Measure 5 s » et `language = Some(En)` est enregistré.
  - `snapshot_settings_open` et `snapshot_settings_open_en` (feature `snapshots`).

- [ ] **Step 2 : Lancer** `cargo test -p boreal-gui`. Expected : échec.

- [ ] **Step 3 : Implémenter.** Style logiciel du design system (`bg-200`/`bg-300`, `line-control`, `radius-sm`, focus `ember-500`), Archivo Regular, phrases au mode impératif. Le panneau est le seul endroit où du texte libre apparaît.

- [ ] **Step 4 : Lancer** `cargo test --workspace --release` et `cargo test -p boreal-gui --features snapshots`. Expected : tout passe.

- [ ] **Step 5 : Commit** `git commit -m "GUI: settings panel with calibration wizard, A4, VU reference and window scale"`

### Task 10 : Installeur Windows bilingue

**Files :**
- Create : `installer/boreal.iss`, `installer/README.md`
- Modify : `tools/art/export.py`, `xtask/src/art.rs` (images de l'assistant en BMP, icône `.ico` multi-tailles 16 à 256)
- Modify : `.github/workflows/ci.yml`

**Interfaces :**
- Consumes : `target/bundled/Boreal.vst3`, `target/bundled/Boreal.clap` (empaquetage existant) ; le format de `install.toml` lu par `resolve_lang` (tâche 4).
- Produces : l'artefact CI `Boreal-Setup-<version>.exe`.

- [ ] **Step 1 : Écrire `installer/boreal.iss`** (Inno Setup 6) :
  - `[Languages]` : `english` (`Default.isl`) et `french` (`Languages\French.isl`) ; `ShowLanguageDialog=yes`, donc le premier écran demande la langue ;
  - `AppName=Boréal`, `AppPublisher=BigDaveP`, version passée par `/DAppVersion=…`, `PrivilegesRequired=admin`, `ArchitecturesAllowed=x64compatible`, `ArchitecturesInstallIn64BitMode=x64compatible`, icône tirée de l'icône du logo (générée par `cargo xtask art` en `.ico`) ;
  - **Finition « produit »** : `AppId` fixe (GUID écrit une fois dans le script, pour que les mises à jour remplacent l'ancienne version sans la désinstaller) ; `WizardStyle=modern` ; image latérale et petite image de l'assistant tirées du design system (la plaque émaillée et l'épinette sur la nuit, générées par `cargo xtask art` en BMP aux tailles 100 % à 200 % qu'Inno Setup choisit selon l'écran) ; icône de l'installeur et de la désinstallation = icône du logo ; informations de version du `.exe` remplies (`VersionInfoVersion`, `VersionInfoCompany`, `VersionInfoDescription`) ; page de licence (GPL) ; page **Composants** avec « VST3 (Ableton Live) » et « CLAP (SoundCraft) », cochés tous les deux ; aucun raccourci ni menu Démarrer inutile ;
  - `[Files]` : le dossier `Boreal.vst3` entier vers `{commoncf64}\VST3\Boreal.vst3`, `Boreal.clap` vers `{commoncf64}\CLAP`, `LICENSE` ;
  - `[INI]` ou `[Code]` : écrire `{commonappdata}\Boreal\install.toml` avec `language = "fr"` ou `"en"` selon `ActiveLanguage()` ;
  - dernière page : rappel en une phrase de rescanner les plugins dans Ableton (et dans SoundCraft pour le CLAP), traduit dans les deux langues (`[CustomMessages]`) ;
  - le désinstalleur retire les deux plugins et `install.toml`, mais jamais `%APPDATA%\Boreal\settings.toml` (la calibration de l'utilisateur).

- [ ] **Step 2 : CI Windows.** Après l'empaquetage : `iscc /DAppVersion=<version> installer\boreal.iss` (Inno Setup 6 est préinstallé sur `windows-latest` ; sinon `choco install innosetup`), puis le test d'installation :
  1. `Boreal-Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /LANG=french` → les deux plugins sont aux bons endroits et `install.toml` contient `language = "fr"` ;
  2. désinstallation silencieuse → plugins et `install.toml` absents ;
  3. même chose avec `/LANG=english` → `language = "en"`.
  4. installation par-dessus une installation existante (version plus récente) : réussit sans désinstaller, une seule entrée dans « Programmes et fonctionnalités » ;
  5. `/COMPONENTS=vst3` → seul le VST3 est installé.
  Publier l'installeur comme artefact.

- [ ] **Step 3 : Signature (R38).** Workflow `release.yml`, déclenché par un tag `v*`, sur runners hébergés par GitHub uniquement (exigence de SignPath) :
  1. construire les plugins et l'installeur comme en CI ;
  2. `actions/upload-artifact` de l'installeur, puis `signpath/github-action-submit-signing-request@v3` avec `api-token: ${{ secrets.SIGNPATH_API_TOKEN }}`, `organization-id: ${{ vars.SIGNPATH_ORGANIZATION_ID }}`, `project-slug: ${{ vars.SIGNPATH_PROJECT_SLUG }}`, `signing-policy-slug: release-signing`, `github-artifact-id` = sortie de l'étape d'envoi, `wait-for-completion: true`, `output-artifact-directory: signed` ;
  3. vérifier la signature (`Get-AuthenticodeSignature` → `Valid`), puis joindre l'installeur signé à la release GitHub (brouillon, publiée à la main par l'auteur) ;
  4. si `SIGNPATH_API_TOKEN` est absent, sauter les étapes 2–3 et joindre l'installeur non signé avec un avertissement dans le journal (le workflow reste vert).
  Les champs de version de l'installeur (`VersionInfoProductName`, `VersionInfoProductVersion`) sont remplis : SignPath les exige. `.github/SIGNPATH.md` décrit pour l'auteur les étapes à faire de son côté (MFA GitHub, demande sur signpath.org/apply, connecteur GitHub, politique `release-signing`, secret et variables à créer).
  Fichiers ajoutés : `.github/workflows/release.yml`, `.github/SIGNPATH.md`.

- [ ] **Step 4 : Lancer la CI** (push) et vérifier le job Windows. Expected : installeur produit, les installations silencieuses passent ; `release.yml` validé par `actionlint` (sans tag, il ne se déclenche pas).

- [ ] **Step 5 : Commit** `git commit -m "Bilingual Windows installer (Inno Setup), signed releases through SignPath"`

### Task 13 : TN-1 fidèle — prise BYPASS, 7 cordes et basse 6 cordes, balayage de justesse, haute luminosité — *exécutée après la tâche 10, avant la tâche 11*

**Files :**
- Modify : `tools/art/tn1.py`, `tools/art/window3.py`, `tools/art/export.py`, `tools/art/tests/test_kit.py`, `crates/boreal-gui/assets/gen/**` (régénérés), `crates/boreal-gui/src/{tuner_logic.rs,settings.rs,shared.rs,app.rs,assets.rs}`, `crates/boreal-gui/src/views/{tuner,floor,mod}.rs`, `crates/boreal-gui/tests/{tuner,settings,scene}.rs`, `crates/boreal-gui/tests/snapshots/*.png` (régénérées), `crates/boreal-plugin/src/lib.rs`
- Référence : `tu3-features.md` (résumé du manuel officiel de la pédale de référence, dans l'espace de travail SDD de ce plan) — on reprend le comportement, jamais le nom ni la marque.

**Interfaces :**
- Consumes : tâches 8, 12 (objets `tn1`, `tn1_big`, `floor_cables`), `Shared::tuner_open`, `UserSettings`.
- Produces :
  - Art : sur le flanc de sortie de la TN-1, **deux prises superposées**, OUTPUT au-dessus, BYPASS dessous, sérigraphie `OUTPUT →` et `BYPASS →` (le contrôle d'écart de texte du kit passe). `tn1` gagne les zones `jack_output` et `jack_bypass` ; le câble TN-1 → CLAMP existe en deux variantes de calque (`floor_cables` et `floor_cables_bypass`, mêmes autres câbles), la fiche sur la prise choisie. `tn1_big` montre les deux prises (et la sortie choisie a sa fiche).
  - `pub enum TunerOutput { Output, Bypass }` (défaut `Output`) ; `UserSettings::tuner_output`, enregistré `tuner_output = "output"` ou `"bypass"`, valeur inconnue → défaut sans rejeter le fichier.
  - `Shared::tuner_bypass: AtomicBool` ; le plugin coupe la sortie **seulement** si `tuner_open && !tuner_bypass` (atomiques, rien d'autre dans le fil audio).
  - Cordes : guitare `[B1, E2, A2, D3, G3, B3, E4]` (B1 → `'7'`), basse `[B0, E1, A1, D2, G2, C3]` (B0 → `'b'`, C3 → `'C'`, les autres `'4'`…`'1'`), toutes baissées de k demi-tons en mode ♭k ; table 7 segments complétée (`b`, `C`, `7`).
  - `MeterState` gagne le balayage de justesse : juste (|écart| ≤ 2 ¢) **sans interruption pendant 0,5 s** → une fois par note, les DEL s'allument des deux bouts (−10 et +10) vers le centre en **0,4 s**, puis l'affichage juste normal ; réarmé quand la lecture sort de la zone juste ou disparaît. « Réduire les animations » : pas de balayage.
  - Haute luminosité : STREAM/CENT **tenu 2,0 s** bascule ; un appui plus court bascule CENT/STREAM au relâchement (jamais les deux) ; non enregistré, remis à normal à l'ouverture du plugin ; effet : halo des sprites allumés ×1,6 et DEL éteintes un peu plus visibles.
  - MODE : la DEL du mode choisi s'allume seule pendant **2,0 s** (au lieu de 1,0 s). PITCH : le chiffre du La **clignote** (2 Hz, 50 %) pendant les 1,5 s d'affichage.

- [ ] **Step 1 : Tests qui échouent.**
  - `test_kit.py` : `test_tn1_has_two_output_jacks` (deux prises sur le même flanc, OUTPUT au-dessus de BYPASS, textes sans chevauchement).
  - `scene.rs` : `tn1_jack_zones` (zones `jack_output` et `jack_bypass` dans le manifest, sans chevauchement) ; `cable_variants` (`floor_cables` et `floor_cables_bypass` existent, même taille, fichiers 1x et 2x).
  - `tuner.rs` : `guitar_seven_strings` (guitare ♭0 : 61,74 Hz → `7`, juste ; guitare ♭1 : 58,27 Hz → `7`, juste) ; `bass_five_six_strings` (basse ♭0 : 30,87 Hz → `b`, juste ; 130,81 Hz → `C`, juste ; 41,20 Hz → `4` toujours) ; `in_tune_sweeps_once` (juste et stable 0,5 s → balayage de 0,4 s des bouts vers le centre, puis {−1, 0, +1} ; pas de second balayage tant que la note reste juste ; réarmé après un passage à +10 ¢) ; `in_tune_sweep_skipped_when_reduced` ; `long_press_brightness` (2,0 s tenu → luminosité haute, afficheur inchangé ; appui de 0,3 s → afficheur basculé, luminosité inchangée) ; `mode_led_two_seconds` ; `pitch_digit_blinks` (allumé à 0,1 s, éteint à 0,35 s, allumé à 0,6 s) ; `bypass_jack_click` (clic sur `jack_bypass` → `tuner_output = Bypass` enregistré, `shared.tuner_bypass` vrai, calque `floor_cables_bypass` posé ; clic sur `jack_output` → retour).
  - `settings.rs` : `settings_tuner_output` (aller-retour ; `"x"` → défaut, reste du fichier gardé).
  - Plugin : `tuner_bypass_passes_audio` (accordeur ouvert + bypass → la sortie égale l'entrée de la chaîne ; ouvert sans bypass → silence).
  - Captures : `snapshot_window_at_rest` régénérée (deux prises), `snapshot_tuner_bypass` (vue en grand, fiche sur BYPASS), `snapshot_tuner_in_tune_sweep` (milieu du balayage).

- [ ] **Step 2 : Lancer** `python -m pytest tools/art/tests` et `cargo test --workspace`. Expected : échec.

- [ ] **Step 3 : Implémenter.** Art avec le kit (graine et finition inchangées, aucun texte qui se touche) ; `cargo xtask art` régénère tout. Logique dans `tuner_logic.rs` (sans egui), vues dans `views/tuner.rs` et `views/floor.rs`.

- [ ] **Step 4 : Lancer** `cargo xtask art --check`, `cargo test --workspace --release`, `cargo test -p boreal-gui --features snapshots`, `cargo clippy --workspace --all-targets -- -D warnings`. Joindre au rapport les captures régénérées ; le contrôleur les montre à l'auteur.

- [ ] **Step 5 : Commit** `git commit -m "GUI: faithful TN-1 — BYPASS output jack, 7-string and 6-string bass, in-tune sweep, high brightness"`

### Task 14 : Panneau de réglages « Atelier » (R43) — *exécutée après la tâche 13, avant la tâche 11*

**Files :**
- Create : `tools/art/settings_art.py`, `crates/boreal-gui/src/views/settings_atelier.rs` (ou remplacement de `views/settings.rs`), `tools/art/tests/test_settings_art.py`
- Modify : `tools/art/export.py`, `crates/boreal-gui/assets/gen/**` (régénérés), `crates/boreal-gui/src/{settings.rs,shared.rs,i18n.rs,app.rs}`, `crates/boreal-gui/src/views/settings.rs`, `crates/boreal-gui/tests/{settings,settings_view}.rs`, `crates/boreal-gui/tests/snapshots/*.png`, `crates/boreal-plugin/src/lib.rs`
- Référence : `settings-atelier-mock.py` et `settings-atelier-mock.png` (fonction `atelier()`) dans l'espace de travail SDD de ce plan.

**Interfaces :**
- Consumes : la logique de la tâche 9 (lignes, enregistrement, assistant de calibration, `pending_scale`), le dessin du VFD de la barre du haut (`vfd` du manifest), Archivo, `Shared`.
- Produces :
  - Art (pipeline existant) : `settings_panel` (façade 520 × 470 à 100 %, acier brossé, 4 vis, filet gravé), sprites `latch_up` / `latch_down`, `step_left` / `step_right`, cadre VFD ; identifiants SVG préfixés ; aucun texte dans l'image (le texte est peint en Archivo par egui, `tr()`).
  - Calibration : bargraphe de **32 segments** de −48 à 0 dBFS (vert < −12, ambre < −3, rouge au-delà), qui lit la crête d'entrée en direct (`Shared::in_peak`, descente 20 dB/s) ; repère « calibrée » à `cal_dbfs` ; VFD `-12.0` avec « Crête calibrée, dBFS » ; bouton « Mesurer 5 s » ; pendant la mesure le bouton montre le temps restant et le bargraphe reste en direct ; à la fin, la suggestion dans le VFD et les boutons « Appliquer » / « Annuler » (mêmes chaînes que la tâche 9).
  - La de référence et 0 VU : `‹ VFD ›` + unité (« Hz », « dBFS »), mêmes bornes et pas que la tâche 9 ; libellé « 0 VU correspond à ».
  - Taille de la fenêtre, Langue : boutons à verrou ; l'option choisie est exposée `selected` à l'accessibilité.
  - **Entrée guitare** : Gauche / Droite / Somme → `UserSettings::input_channel` (`left` | `right` | `sum`, défaut `left`, valeur inconnue → défaut sans rejeter le fichier) et `Shared::input_channel: AtomicU8` ; le plugin copie L, R ou (L+R)/2 dans l'entrée de la chaîne ; avec la disposition mono, toujours le canal 0.
  - **Ligne de l'hôte** (texte secondaire, lecture seule) : « 48 kHz · bloc 64 (1,3 ms) · latence Boréal 0,4 ms » / « 48 kHz · block 64 (1.3 ms) · Boréal latency 0.4 ms », depuis `Shared::sample_rate`, `Shared::max_block`, `Shared::latency_samples` publiés par le plugin à l'initialisation.
- [ ] **Step 1 : Tests qui échouent.**
  - `test_settings_art.py` : `test_panel_has_no_text` (aucun `<text>`, identifiants préfixés), `test_sprites_sizes`.
  - `settings_view.rs` : `ladder_segments` (crête −15 dBFS → segments sous −15 allumés, couleurs par seuil) ; `cal_marker_follows_cal_dbfs` ; `calibration_flow` et `calibration_no_signal` adaptés ; `latch_selected_is_exposed` ; `stepper_bounds` (432 et 446, −24 et −6 non dépassés) ; `host_line_text` (FR et EN, 48 000 Hz, 64, 19 échantillons).
  - `settings.rs` : `settings_input_channel` (aller-retour ; `"x"` → défaut, reste du fichier gardé).
  - Plugin : `input_channel_routing` (Droite → la chaîne reçoit R ; Somme → (L+R)/2 ; disposition mono → canal 0).
  - Captures : `snapshot_settings_open`, `snapshot_settings_open_en` régénérées, `snapshot_settings_measuring`.
- [ ] **Step 2 : Lancer** `python -m pytest tools/art/tests` et `cargo test --workspace`. Expected : échec.
- [ ] **Step 3 : Implémenter.** Reprendre la maquette (espacements, couleurs, ordre des lignes) ; le fil audio ne lit que des atomiques ; la crête d'entrée est publiée comme les niveaux RMS.
- [ ] **Step 4 : Vérifier** selon R44 (dont Wine) et `cargo test -p boreal-gui --features snapshots`. Joindre les captures au rapport ; le contrôleur les montre à l'auteur.
- [ ] **Step 5 : Commit** `git commit -m "GUI: Atelier settings panel — live input meter, VFD steppers, latching buttons, input channel and host info"`

### Task 11 : Vérification dans un vrai hôte, documentation

**Files :**
- Modify : `README.md`, `docs/superpowers/notes/2026-12-21-fondations-decisions.md`, `ASSETS.md`

- [ ] **Step 1 : Contrôle dans un hôte Linux.** Lancer `clap-validator` et le validateur VST3 sur les paquets ; ouvrir l'interface une fois avec un hôte CLAP minimal sous Xvfb si disponible (sinon, le noter dans le rapport). Expected : validateurs sans échec.

- [ ] **Step 2 : Documentation.**
  - `README.md` : section « Installation » (télécharger l'installeur depuis les artefacts ou la version publiée, les versions publiées sont signées ; les installeurs de développement tirés de la CI ne le sont pas et Windows les signale : « Informations complémentaires » puis « Exécuter quand même »), section **« Politique de signature du code / Code signing policy »** exigée par SignPath (rôles : BigDaveP auteur, relecteur et approbateur ; déclaration de confidentialité : le plugin ne transmet aucune donnée et ne se connecte à rien ; mention exacte : « Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org) »), section « Interface » (ce qu'on voit, raccourci `T`, Maj pour le réglage fin, double-clic, réglages et calibration), et note : les images sont générées par `cargo xtask art`.
  - Document des décisions : règles R30 à R38 et nouveaux points reportés (accordages et points de cordes à l'étape 4 ; « réduire les animations » sur macOS ; ampli B et SPLIT à l'étape 5).
  - `ASSETS.md` : Archivo (OFL), sources et sha256.

- [ ] **Step 3 : Vérifier** selon R44, puis lancer la CI **une fois à la main** (`workflow_dispatch`) sur les trois systèmes après le push : tests, validateurs, job `art --check`, captures Linux, installeur. Expected : vert partout.

- [ ] **Step 4 : Commit** `git commit -m "Docs: interface section, step 3 decisions and assets"`
