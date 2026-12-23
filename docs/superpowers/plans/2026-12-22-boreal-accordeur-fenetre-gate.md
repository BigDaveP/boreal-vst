# Accordeur en direct, fenêtre réorganisée, gate en jouant — plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal :** l'auteur lit la note qu'il joue sans rien ouvrir, voit un pédalier 50 % plus gros sans zone vide, et CLAMP baisse le bruit pendant qu'il joue.

**Architecture :** `Chain` analyse la hauteur en permanence et `BorealUi` fait avancer un seul `TunerPanel` à chaque image, qui éclaire la petite TN-1, l'afficheur de la barre du haut et la grande vue. `Clamp` devient deux étages (`pre` avant EMBER, `post` après le baffle) pilotés par une même écoute de la guitare propre. La géométrie de la fenêtre vit dans `tools/art/window3.py` et arrive à l'interface par `manifest.json`, comme aujourd'hui.

**Tech Stack :** inchangé (Rust 1.100.1, nice-plug 0.4.2, egui 0.37, Python + `cargo xtask art`).

**Spec :** `docs/superpowers/specs/2026-12-22-boreal-accordeur-fenetre-gate-design.md` (prioritaire), puis `docs/superpowers/specs/2026-12-20-boreal-design.md`. Règles R30 à R44 : `docs/superpowers/plans/2026-12-21-boreal-interface-de-base.md`.

## Global Constraints

- Aucun nom, logo ou façade de marque dans le code, les images, les noms de paramètres ou les commentaires.
- Aucun `#[id]` de paramètre n'est renommé, retiré ou changé de plage. Les projets enregistrés s'ouvrent avec les mêmes valeurs.
- Fil audio : pas d'allocation, de verrou bloquant ni d'entrée/sortie. `Chain::latency()` ne change pas.
- Fenêtre **1200 × 870** à 100 %, paliers 75 / 100 / 125 / 150 %. Images en 1x et 2x.
- Zones logiques : barre du haut y **0–56**, pédalier **56–430**, ampli **430–870**. Pas de rack.
- Toute chaîne affichée vient de `i18n.rs` (français et anglais), sauf les gravures du matériel et les points des VFD.
- Texte des images converti en tracés. Pédales dessinées avec `tools/art/kit.py`.
- Le son de l'auteur ne bouge pas : corde à 16 dB ou plus au-dessus de THRESH, la sortie est identique échantillon pour échantillon à CLAMP éteinte.
- Code, commentaires et commits en anglais. Commits au nom de `BigDaveP <90649552+BigDaveP@users.noreply.github.com>` (config du dépôt), terminés par les lignes d'attribution de la session. Aucun nom de personne ni courriel dans le dépôt.
- Aucune poussée par un sous-agent. Avant la poussée (tâche 6) : R44 au complet, en local.
- Les enregistrements de l'auteur ne vont jamais dans le dépôt ; aucun test n'en dépend.

## Règles de ce plan

| # | Règle | Pourquoi | Si c'est faux |
|---|---|---|---|
| R45 | Une lecture d'accordeur porte toujours la **vraie note** : lettre, dièse, octave. GUITAR et BASS visent la corde la plus proche et montrent sa lettre. | L'auteur voyait des numéros de corde. Remplace R34/R42 sur ce point. | Remettre les numéros dans `GUITAR` et `BASS`. |
| R46 | Les indices 11 et 12 (CHROMATIC ♭2 et ♭1) ne sont plus des modes choisissables ; MODE passe de 10 à 13. Les indices des autres modes ne changent pas. | Ils montraient E pour un D joué. | Les remettre dans `next_mode`. |
| R47 | `settings.toml` gagne `version = 2`. Un fichier sans version (ou < 2) est lu avec `tuner_mode = 13` ; le reste est gardé. | L'auteur a un mode GUITAR enregistré sans le vouloir. | Un joueur rechoisit son mode une fois. |
| R48 | CLAMP n'est plus une porte à deux états mais deux expandeurs et un filtre pilotés par la guitare propre. | Il doit agir en jouant. | Revenir au fichier précédent. |
| R49 | La PR vise `feat/interface`, pas `main`. | `feat/interface` n'est pas fusionnée ; la PR ne montre ainsi que ces changements. | Changer la base sur GitHub, sans toucher au code. |

## Review Focus

1. **Accord ou bruit au lieu d'une note** : l'afficheur garde la dernière note 1 s puis montre `--` ; jamais une lettre qui clignote au hasard. Test : `live_tuner_goes_blank` (tâche 5).
2. **Projet ou réglages de la version d'avant** : THRESH, DECAY et tout le reste gardent leur valeur, seul le mode de l'accordeur change. Tests : `settings_v1_only_resets_the_mode` (tâche 2), `clamp_params_unchanged` (tâche 3).
3. **THRESH tout en haut (−20 dB) pendant qu'on joue doucement** : le son baisse, sans craquement ni coupure brusque, et revient à l'attaque suivante. Test : `clamp_high_threshold_no_click` (tâche 3).
4. **Hôte arrêté ou plugin désactivé** : la petite pédale et l'afficheur s'éteignent. Test : `live_tuner_dark_when_the_host_stops` (tâche 5).
5. **Accordeur en direct avec le panneau de réglages ouvert, ou fenêtre fermée puis rouverte** : pas de panique, pas de note fantôme de la fenêtre d'avant. Test : `live_tuner_survives_reopen` (tâche 5).

---

## Structure des fichiers

```
crates/boreal-dsp/src/clamp.rs           réécrit : écoute, étages pre et post
crates/boreal-dsp/src/chain.rs           accordeur permanent ; clamp.pre / clamp.post
crates/boreal-dsp/src/tuner.rs           nearest_note expose l'octave si besoin
crates/boreal-gui/src/tuner_logic.rs     vraies notes, next_mode, TunerReading.octave
crates/boreal-gui/src/settings.rs        version 2
crates/boreal-gui/src/app.rs             trois défauts ; un TunerPanel qui avance toujours
crates/boreal-gui/src/views/live_tuner.rs  nouveau : l'afficheur de la barre du haut
crates/boreal-gui/src/views/rack.rs      supprimé
tools/art/window3.py, export.py          nouvelle géométrie, afficheur, lampes de la petite TN-1
crates/boreal-gui/assets/gen/            regénéré
```

---

### Task 1: Les trois défauts laissés par la dernière revue

**Files:**
- Modify: `crates/boreal-gui/src/app.rs` (`Interface::frame`, `change`, `save_changes`, `reload_settings`, `settings_action`)
- Modify: `crates/boreal-gui/src/settings.rs` si un accès au contenu du fichier est nécessaire
- Test: tests unitaires de `app.rs`, `crates/boreal-gui/tests/settings.rs`, `crates/boreal-gui/tests/settings_view.rs`

**Interfaces:**
- Produces: rien de nouveau pour les autres tâches ; `BorealUi::change(change, row)` garde sa signature.

- [ ] **Step 1: Écrire les tests qui échouent**
  - `hidden_during_the_frame_stays_muted_off` : l'interface est cachée (`hide()`) entre l'entrée de `frame` et la prise du verrou. Attendu : la frame ne dessine rien, `tuner_open` est `false` après elle. Le test tient le verrou depuis un autre fil, appelle `frame` dans un second, puis `hide()`, puis relâche.
  - `failed_save_does_not_undo_a_newer_value` : A change `VuRef(-16)` et la sauvegarde échoue (fichier en lecture seule, comme les tests existants d'échec) ; B écrit `vu_ref_dbfs = -12` dans le fichier ; A change `A4(441)` et la sauvegarde réussit. Attendu : le fichier contient `-12` et `441`, et A montre `-12`.
  - `failed_save_is_retried_when_nothing_changed` : même chose sans B. Attendu : le fichier contient `-16` et `441`.
  - `reselecting_writes_over_another_instance` : A et le fichier sont à `InputChannel::Left` ; B écrit `right` ; A clique « Gauche », déjà enfoncé. Attendu : le fichier contient `left`. Même test pour la langue et pour la taille de fenêtre.
- [ ] **Step 2: Les lancer, les voir échouer** — `cargo test -p boreal-gui hidden_during failed_save reselecting` (un filtre par appel)
- [ ] **Step 3: Corriger**
  - `Interface::frame` prend le verrou **puis** lit `hidden`.
  - Un changement non enregistré retient la valeur que le fichier avait pour ce réglage au moment de l'échec (inconnue si le fichier était illisible). Au prochain essai, si le fichier a une autre valeur, elle est plus récente : le changement est abandonné et la valeur du fichier s'applique ; sinon il est écrit.
  - Un choix (`Input`, `Scale`, `Language`) s'écrit si la valeur **du fichier** diffère, même si la mémoire dit pareil. Un pas en butée n'écrit toujours rien.
- [ ] **Step 4: Tout `boreal-gui` passe** — `cargo test -p boreal-gui`
- [ ] **Step 5: Commit** — `Interface: hidden frames, stale failed saves and re-selected options`

---

### Task 2: L'accordeur écoute toujours et dit la vraie note

**Files:**
- Modify: `crates/boreal-dsp/src/chain.rs`, `crates/boreal-gui/src/tuner_logic.rs`, `crates/boreal-gui/src/settings.rs`
- Modify: `crates/boreal-dsp/src/tuner.rs` seulement si `nearest_note` n'expose pas l'octave
- Test: `crates/boreal-dsp/tests/chain.rs`, `crates/boreal-gui/tests/tuner.rs`, `crates/boreal-gui/tests/settings.rs`

**Interfaces:**
- Produces:
  - `TunerReading { glyph: char, sharp: bool, octave: i32, cents: f32, in_tune: bool }` ; `glyph` ∈ `A..=G` en majuscule dans tous les modes ; octave scientifique (A4 = 440 Hz, D2 ≈ 73,4 Hz).
  - `next_mode(index: u8) -> u8` : 10 → 13, 13 → 0, 11 et 12 → 13.
  - `TunerMode::from_index(11 | 12) == None` ; `TunerMode::ALL` garde ses 14 entrées (ordre imprimé, utilisé par le manifeste).
  - `Chain::tuner()` rend une lecture que `tuner_on` soit vrai ou non.

- [ ] **Step 1: Tests DSP** dans `tests/chain.rs`
  - `chain_tuner_listens_while_closed` : `tuner_on: false`, sinus 73,416 Hz à −20 dBFS pendant 1 s, à 44,1 et 48 kHz. Attendu : `tuner()` est `Some`, à ±1 cent ; la sortie est identique échantillon pour échantillon à celle d'avant le changement de `tuner_on` (aucune coupure).
  - `chain_tuner_keeps_its_reading_when_opened` : passer `tuner_on` de `false` à `true` pendant la note ne remet pas la lecture à `None`.
  - Adapter `chain_tuner_mutes` (sa ligne `c.tuner().is_none()` avant ouverture n'a plus cours).
- [ ] **Step 2: Tests de lecture** dans `tests/tuner.rs`
  - `d_standard_reads_true_names` : D2 G2 C3 F3 A3 D4 (73,42 98,00 130,81 174,61 220,00 293,66 Hz) → lettres `D G C F A D`, octaves `2 2 3 3 3 4`, `sharp` faux, |cents| < 1, en CHROMATIC (13) et en GUITAR ♭2 (indice 8).
  - `guitar_shows_letters` : GUITAR ♭0, les sept cordes → `B E A D G B E` ; GUITAR ♭1 → corde 6 = `D` + `sharp` (D#2).
  - `bass_shows_letters` : BASS ♭0 → `B E A D G C` pour B0 E1 A1 D2 G2 C3.
  - `no_digit_in_any_mode` : pour chaque indice de `TunerMode::ALL` accepté par `from_index`, balayer 27 à 1300 Hz par demi-tons : `glyph` est une lettre `A..=G`.
  - `mode_button_skips_transposed` : depuis 0, treize clics parcourent 0,1,…,10,13,0.
  - Remplacer `chromatic_flat_modes`, `guitar_strings`, `bass_strings`, `guitar_seven_strings`, `bass_five_six_strings` là où ils attendent des chiffres ou une transposition ; garder leurs vérifications de cents.
- [ ] **Step 3: Tests de réglages** dans `tests/settings.rs`
  - `settings_v1_only_resets_the_mode` : un fichier sans `version`, avec `tuner_mode = 8`, `cal_dbfs = -10.0`, `a4_hz = 441.0`, `ui_scale = 125`, `input_channel = "right"` → `tuner_mode == 13`, tout le reste gardé.
  - `settings_v2_keeps_the_mode` : même fichier avec `version = 2` → `tuner_mode == 8`.
  - `settings_written_as_v2` : le texte écrit contient `version = 2` ; écrit puis relu après `Change::TunerMode(8)`, le mode est 8.
  - `settings_transposed_modes_fall_back` : `version = 2`, `tuner_mode = 11` ou `12` → 13.
- [ ] **Step 4: Les voir échouer, puis implémenter.** Dans `Chain`, `tuner.push` à chaque bloc et plus de `tuner.reset()` dans `set`. Dans `tuner_logic`, `GUITAR` et `BASS` deviennent des listes de notes MIDI ; la lettre vient de la note visée abaissée des ♭. Mettre à jour les commentaires de tête (R42 → R45, R46).
- [ ] **Step 5: Mesurer le coût** avec le banc de `boreal-render` (sous-commande existante), blocs de 64 à 48 kHz, avant et après : moyenne et pire bloc, dans le rapport de tâche. Attendu : la moyenne monte de moins de 2 % du temps réel d'un cœur. Si le pire bloc dépasse 25 % du temps d'un bloc de 64, étaler l'analyse n'est **pas** fait ici : le signaler.
- [ ] **Step 6: Tout passe** — `cargo test -p boreal-dsp` et `cargo test -p boreal-gui`
- [ ] **Step 7: Commit** — `Tuner: always listening, true note names in every mode`

---

### Task 3: CLAMP agit pendant le jeu

**Files:**
- Modify: `crates/boreal-dsp/src/clamp.rs` (réécrit), `crates/boreal-dsp/src/chain.rs`
- Test: `crates/boreal-dsp/tests/clamp.rs`, `crates/boreal-dsp/tests/chain.rs`, `crates/boreal-plugin/src/params.rs` (tests)

**Interfaces:**
- Consumes: `Chain` de la tâche 2.
- Produces:
```rust
impl Clamp {
    pub fn new() -> Self;
    /// `path_latency`: samples between `pre` and `post` (EMBER + FORGE + cab).
    pub fn prepare(&mut self, sample_rate: f32, max_block: usize, path_latency: usize);
    pub fn reset(&mut self);
    pub fn set(&mut self, on: bool, s: &ClampSettings); // on/off fades over 5 ms
    /// Listens to the clean guitar in `buf`, then expands it in place.
    pub fn pre(&mut self, buf: &mut [f32]);
    /// The amplified signal of the same block: expander, then closing filter.
    pub fn post(&mut self, buf: &mut [f32]);
}
```
  `ClampSettings` (champs, défauts, plages) ne change pas. `Clamp` n'est plus un `Mono`. Latence : 0.

**Comportement** (valeurs de la spec 5.3, révisée après l'écoute de l'auteur ; `over` = niveau de la corde − THRESH, en dB) :
- **Écoute** : RMS glissante de 6 ms (ou puissance sur 0,25 ms si elle dépasse le niveau de 10 dB : l'attaque d'une note), **maintien 32 ms** (assez long pour que le gain ne suive pas les battements d'un accord de puissance, jusqu'au drop A), puis chute de 60 dB en `decay_ms`, de 5 à 500 ms.
- **`pre`** : gain −0,5·(−over) dB sous over = 0, borné à −40 dB.
- **`post`** : gain −0,5·(−over) dB sous over = 0, plus −3·(−6 − over) dB sous over = −6, borné à −80 dB. L'écoute y est retardée de `path_latency`.
- **Filtre de `post`** : deux passe-bas du premier ordre, coupure 1800·2^(over/4) Hz, bornée à 1,8–16 kHz ; mélangé au signal direct, part filtrée (6 − over)/3 bornée à 0..1.
- À over ≥ 6 (gains et mélange arrivés à destination), `pre` et `post` rendent **exactement** leur entrée.
- Ouverture du gain en 0,2 ms, fermeture en 5 ms.

- [ ] **Step 1: Tests de `Clamp`**. Aide : une fonction de test qui joue `pre`, un gain fixe de 40 dB, puis `post`.
  - `clamp_transparent_when_loud` : sinus 110 Hz, THRESH −60, bit à bit après 100 ms : dès le départ, puis après un silence qui a fermé le gate, et à THRESH + 16 dB.
  - `clamp_off_is_transparent` : éteinte depuis le départ, bit à bit, à tout niveau.
  - `clamp_follows_a_dying_note` : note de 110 Hz qui descend de −20 à −80 dBFS en 3 s, plus bruit blanc à −75 dBFS, THRESH −50. Attendu : le gain total ne monte jamais de plus de 0,5 dB pendant la descente, et ne baisse jamais de plus de 6 dB en 20 ms.
  - `clamp_follows_a_dying_power_chord` : E2+B2, D2+A2, C2+G2, A1+E2 qui meurent : mêmes critères.
  - `clamp_keeps_the_body_of_a_palm_mute` : corde au-dessus de THRESH : le corps (sous 1 kHz) perd au plus 0,5 dB.
  - `clamp_tames_noise_under_a_weak_note` : bruit à −62 dBFS sous une note tenue à THRESH ; bande 1,8–8 kHz : au moins 6 dB de moins que sans gate, et la fondamentale perd au plus 0,5 dB.
  - `clamp_decay_sets_the_closing_time` : 60 dB de chute en `decay_ms` à 5, 20, 60, 188 et 500 ms, à 15 % ou 5 ms près.
  - `clamp_recovers_from_a_huge_sample` : un échantillon de 2e19 ne laisse pas le gate ouvert.
  - `clamp_silence_is_silent` : entrée à THRESH − 10 dB pendant 300 ms : sortie réduite d'au moins 25 dB ; à THRESH − 20 dB : au moins 55 dB.
  - `clamp_keeps_the_attack` : silence de 0,5 s puis note à −20 dBFS (sinus, cordes pincées E2, G3, E5), THRESH −42 : les 10 premières ms perdent au plus 1,5 dB.
  - `clamp_no_ripple_on_low_notes` : sinus 73,4 Hz tenu sous THRESH, là où le gate agit, `decay_ms` 60 : le gain varie de moins de 1 dB crête à crête.
  - `clamp_high_threshold_no_click` : THRESH −20, note à −30 dBFS qui s'arrête et repart ; critère de clic existant (`clamp_no_click`).
  - `clamp_post_waits_for_the_path` : avec `path_latency` = 100, l'ouverture de `post` arrive 100 échantillons après celle de `pre` (±1).
  - Garder et adapter `clamp_threshold_change_no_click`, `clamp_clean`, `clamp_block_invariance` (blocs de 1, 64, 480), `clamp_no_alloc`, `clamp_no_click` et son contrôle négatif. Retirer les tests propres à la porte à deux états (`clamp_no_chatter`, `clamp_never_opens_below_threshold`) seulement si un test ci-dessus couvre le même risque ; le dire dans le rapport.
  - Les tests tournent à 44,1, 48 et 96 kHz.
- [ ] **Step 2: Tests de `Chain`**
  - `chain_clamp_cuts_noise_while_playing` : signal fabriqué qui imite le riff de l'auteur (rafales de dents de scie passées dans un passe-bas à 800 Hz, 73 et 98 Hz, à −18 dBFS RMS, séparées d'arrêts à −52 dBFS ; bruit de fond à −90 dBFS), EMBER allumée (drive 7,7, tone 8,1, level 8,4), FORGE canal 3 gain 6,9. Bande au-dessus de 1,8 kHz, arrêts comparés aux rafales : à THRESH −42, au moins 6 dB plus bas que le même écart avec CLAMP éteinte ; à −36, au moins 12 dB. Deux cas, la partie mesurée commençant une fois la chute de DECAY finie : `decay_ms` 188, arrêts de 160 ms mesurés à partir de 120 ms ; `decay_ms` 60, arrêts de 80 ms mesurés à partir de 60 ms. Rafales : au plus 0,5 dB de différence avec CLAMP éteinte.
  - `chain_clamp_tames_a_noisy_guitar` : bruit blanc de −62 dBFS RMS ajouté à une note sombre de 110 Hz (2,5–6 kHz à environ −45 dB du total) arrivée à THRESH −50 : le bruit ajoute au moins 5 dB d'aigus CLAMP éteinte, CLAMP en retire au moins 6 ; 7 dB au-dessus de THRESH, sortie identique ; sans note, au moins 25 dB de moins.
  - `chain_author_threshold_is_unchanged_when_loud` : THRESH −61, rafales seules sans arrêt : sortie identique bit à bit à CLAMP éteinte après 200 ms.
  - Les tests existants de `Chain` passent sans qu'un seuil soit assoupli ; `latency()` inchangée.
  - `clamp_params_unchanged` dans `params.rs` : identifiants `clamp_on`, `clamp_thresh` (−90..−20, défaut −60), `clamp_decay` (5..500, défaut 60).
- [ ] **Step 3: Les voir échouer, puis implémenter.** Si une valeur de départ ne satisfait pas un critère, changer la **valeur**, pas le critère, et noter l'ancienne et la nouvelle dans le rapport.
- [ ] **Step 4: Tout passe** — `cargo test -p boreal-dsp`, `cargo test -p boreal-plugin`, `cargo test -p boreal-render`
- [ ] **Step 5: Commit** — `CLAMP: works while playing, before the pedals and after the cabinet`

---

### Task 4: La fenêtre réorganisée

**Files:**
- Modify: `tools/art/window3.py`, `tools/art/export.py`, `tools/art/tests/`
- Delete: `crates/boreal-gui/src/views/rack.rs`
- Modify: `crates/boreal-gui/src/views/mod.rs`, `views/floor.rs`, `views/stage.rs`, `views/topbar.rs`
- Regenerate: `crates/boreal-gui/assets/gen/`, `crates/boreal-gui/tests/snapshots/`
- Test: `crates/boreal-gui/tests/scene.rs`, `tests/widgets.rs`

**Référence visuelle, à suivre de près :** l'image et le script donnés dans l'envoi de la tâche (maquette approuvée par l'auteur).

**Interfaces:**
- Produces (manifeste) :
  - `floor` 0,56,1200×374 ; `stage` 0,430,1200×440 ; plus d'objet `rack` ni d'image `rack`.
  - `tn1`, `clamp`, `ember` : 150 px de large, 265 de haut, à x 86, 305, 524 et y 112. `tn1` garde maintenant **toutes** ses lampes (`led_*`, `seg_*`, `sharp`, `flat_arrow`, `sharp_arrow`, `check`) sauf les deux `plug_*`.
  - `forge_a` et `cab_a` à 120 %, centrés, tête à y 474 ; le bas du baffle se fond en bas de fenêtre.
  - Nouvel objet `live_tuner` : cadre VFD à (552, 11, 208, 34), points de 2,2, son `vfd` et son reflet comme les `settings_vfd_*`, une zone `open` sur tout le cadre, et `"strip": {"x", "y", "step", "w", "h", "count": 15}` pour les segments, à droite d'une place de trois caractères.
  - Diapason à x 776 (centre), zone de clic de 28 px.
  - Les knobs, lampes, interrupteurs et zones suivent l'échelle de leur objet ; un filmstrip par taille.

- [ ] **Step 1: Tests**
  - Python (`tools/art/tests`) : les objets ci-dessus aux positions données ; aucune étiquette hors de son boîtier ; `rack` absent.
  - `scene.rs` : adapter `tn1_in_the_manifest`, `tn1_jack_zones`, `cable_variants`, `floor_order` ; ajouter `window_zones` (les bornes ci-dessus), `controls_do_not_overlap` (aucune zone de clic, knob, curseur ou interrupteur de deux objets différents ne se chevauche) et `cable_clears_the_controls` (le câble vers l'ampli ne passe sur aucun knob, curseur ou bouton : comparer l'alpha de `floor_cables` sous chaque zone).
- [ ] **Step 2: Dessiner.** Échelles : `PEDAL_SCALE = 1.5`, `AMP_SCALE = 1.2` dans `window3.py`, une seule source pour l'export et les câbles. Les images sont rastérisées à la taille finale, jamais agrandies. `window()` (la maquette du design system à sept pédales, deux amplis et rack) garde sa géométrie d'avant.
- [ ] **Step 3: Brancher.** Retirer `rack` d'`OBJECTS` et de `paint`. Ajouter `live_tuner` à `OBJECTS` ; à cette tâche il affiche `--` et un clic ouvre la TN-1. La petite TN-1 garde son comportement actuel (CHECK quand elle est ouverte).
- [ ] **Step 4: Regénérer** — `cargo xtask art`, puis `cargo xtask art --check` ; noter la taille du dossier `gen` avant et après.
- [ ] **Step 5: Captures** — mettre à jour les images de référence, et ajouter `snapshot_window_75` et `snapshot_window_150` (pixels par point 0,75 et 1,5). **Regarder** chaque image nouvelle à côté de la maquette avant de la garder, et le dire dans le rapport.
- [ ] **Step 6: Tout passe** — `python -m pytest tools/art/tests -q`, `cargo test -p boreal-gui`
- [ ] **Step 7: Commit** — `Window: larger pedalboard, centred amp, no empty rack`

---

### Task 5: L'accordeur en direct

**Files:**
- Create: `crates/boreal-gui/src/views/live_tuner.rs`
- Modify: `crates/boreal-gui/src/app.rs`, `tuner_logic.rs`, `views/mod.rs`, `views/floor.rs`, `views/topbar.rs`, `views/tuner.rs`
- Test: `crates/boreal-gui/tests/tuner.rs`, tests unitaires de `live_tuner.rs`

**Interfaces:**
- Consumes: `TunerReading` (tâche 2), objet `live_tuner` et lampes de `tn1` (tâche 4).
- Produces:
  - `Lights` gagne `reading: Option<TunerReading>` (la lecture montrée, maintien de 1 s compris).
  - `live_tuner::text(r: Option<&TunerReading>) -> String` : `D2`, `F#3`, `--`.
  - `live_tuner::segment(cents: f32, in_tune: bool) -> i8` : −7..=7.
  - `live_tuner::paint(scene: &Scene, r: Option<&TunerReading>)`.

**Comportement**
- `BorealUi` fait avancer `TunerPanel::frame` à **chaque** image, TN-1 ouverte ou non. Ouvrir la TN-1 ne vide plus la lecture. La presse sur STREAM/CENT se perd toujours quand elle se ferme.
- **Segment** : 0 seulement si `in_tune` ; sinon le signe de l'écart fois `max(1, round(|cents| / 50 × 7))`, borné à 7. Un seul segment allumé. Couleurs : 0 vert, ±1 et ±2 ambre, au-delà rouge (jetons du design system ; maquette : `#53f2a8`, `#ffb52e`, `#ff4b3e`) ; éteints à 16 % d'opacité. Le segment du centre est plus haut de 6 px.
- **Petite TN-1** : mêmes lumières que la grande (`lit` de `views/tuner.rs`, partagée). CHECK allumée si la TN-1 est ouverte ou s'il y a une lecture ; tout s'éteint sans lecture. Pas de haute luminosité sur la petite.
- Clic sur l'afficheur ou le diapason : ouvre ou ferme la TN-1.
- L'afficheur du preset ne change pas (`INIT`, ou `A4 441HZ` 1,5 s).

- [ ] **Step 1: Tests**
  - `live_segment` : (0,5 ; juste) → 0 ; (3 ; pas juste) → 1 ; (−3) → −1 ; (−14) → −2 ; (50) → 7 ; (−49) → −7 ; NaN → 0.
  - `live_text` : D2, F#3, `--`.
  - `live_tuner_reads_while_closed` : `tuner_hz` = 73,416, TN-1 fermée : l'afficheur montre `D2` ; sur `tn1`, les segments du `d`, la DEL centrale et CHECK sont allumés ; `shared.tuner_open` reste `false`.
  - `live_tuner_goes_blank` : `tuner_hz` passe à 0 : encore `D2` à 0,9 s, `--` et pédale éteinte à 1,2 s.
  - `live_tuner_dark_when_the_host_stops` : plus aucun bloc publié : `--` après 0,2 s + 1 s de maintien.
  - `live_tuner_survives_reopen` : fermer puis rouvrir la fenêtre avec `tuner_hz` = 0 : `--` dès la première image ; et avec le panneau de réglages ouvert, l'afficheur suit la note.
  - `opening_keeps_the_note` : ouvrir la TN-1 pendant une note : la grande vue la montre dès la première image.
  - `live_tuner_click_opens` : un clic sur l'afficheur ouvre, un clic sur le diapason aussi.
  - Captures : `snapshot_live_tuner_flat` (73,416 Hz à −14 cents), `snapshot_live_tuner_in_tune`, et la mise à jour de celles que l'afficheur change. Les regarder.
- [ ] **Step 2: Les voir échouer, puis implémenter.**
- [ ] **Step 3: Coût d'une image** : une note tenue ne redessine que ce qui change ; pas de texture créée par image (vérifier comme les tests existants du VFD).
- [ ] **Step 4: Tout passe** — `cargo test -p boreal-gui`
- [ ] **Step 5: Commit** — `Tuner: live note on the pedalboard and in the top bar`

---

### Task 6: Documentation et vérification complète

**Files:**
- Modify: `README.md`, `ASSETS.md`, `docs/superpowers/specs/2026-12-20-boreal-design.md` (§5.2 CLAMP, §5.8, §6.4 : renvois au nouveau document), les fiches du design system touchées (`design/project/components/`)
- Create: `docs/superpowers/notes/2026-12-22-accordeur-fenetre-gate-decisions.md` (règles R45 à R49, valeurs finales du gate, coût mesuré, points reportés)

- [ ] **Step 1: Docs.** Le README explique, en phrases courtes : l'accordeur en direct ; THRESH (bas : nettoie les silences ; monté : nettoie aussi les arrêts en jouant) et DECAY ; la nouvelle capture de la fenêtre si le README en montre une.
- [ ] **Step 2: R44 en local** — `cargo fmt --check` ; `cargo clippy --workspace --all-targets -- -D warnings` ; `cargo test --workspace` ; pytest ; `cargo xtask art --check` ; `actionlint` ; la suite Windows sous Wine ; `cargo xtask bundle` puis `clap-validator` et le validateur VST3.
- [ ] **Step 3: Commit** — `Docs: live tuner, window and gate`
