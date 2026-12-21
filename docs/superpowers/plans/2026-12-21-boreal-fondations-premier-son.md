# Boréal, étapes 1 et 2 : squelette et premier son — plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal :** un plugin VST3 + CLAP pour Windows (et macOS/Linux en CI) qu'on charge dans Ableton et qui fait sonner une guitare : calibration d'entrée, accordeur, CLAMP → EMBER → FORGE → cabinet 4x12 V30, plus des rendus WAV pour écouter.

**Architecture :** tout le son vit dans `boreal-dsp`, une bibliothèque sans dépendance au framework de plugin. `boreal-plugin` (nice-plug) ne fait que relier les paramètres et l'état à une `Chain` du DSP. `boreal-render` utilise la même `Chain` pour écrire des WAV, mesurer le CPU et tester l'accordeur sur des fichiers. Aucune interface graphique dans ce plan : Ableton affiche ses curseurs génériques (l'interface arrive à l'étape 3, dans un plan séparé).

**Tech Stack :** Rust (édition 2024, rustc 1.97), `nice-plug` 0.4.2 (features `vst3`, `assert_process_allocs`, `unsafe_flush_denormals`), `nice-plug-xtask` 0.1.1, `realfft` 3.5, `hound` 3.5, `rubato` 5.1, `serde` + `toml` 1.2, `dirs` 7, `assert_no_alloc` 1.1 (tests), GitHub Actions, `clap-validator`, le validateur VST3 de Steinberg.

**Spec :** `docs/superpowers/specs/2026-12-20-boreal-design.md` (sections 3, 5.1, 5.2, 5.3, 5.4, 5.8, 6.1–6.3, 7, 8, 9 étapes 1–2).

## Global Constraints

- Aucun nom, logo ou façade de marque, ni dans le code, ni dans les noms de paramètres, ni dans les commentaires publiés ; les modèles s'appellent FORGE, EMBER, CLAMP (spec §2).
- Licence du dépôt : **GPL-3.0-or-later** comme le dit la spec §3, en attendant le choix de l'auteur (nice-plug 0.4.2 utilise la crate `vst3` sous MIT/Apache-2.0, donc la GPL n'est plus imposée). Ne changer qu'au mot de l'auteur.
- Temps réel : pas d'allocation, de verrou bloquant ni d'entrée/sortie dans `process` ; tout est alloué dans `prepare`/`activate` (spec §6.2).
- Fréquences de 44,1 à 192 kHz, blocs de 16 à 2048 ; tests à 44 100, 48 000, 96 000 et 192 000 Hz (spec §3).
- Latence ajoutée **≤ 1 ms**, filtres de suréchantillonnage à **phase minimale**, latence fixe déclarée à l'hôte et constante pour une fréquence donnée (spec §6.2).
- Étages non linéaires suréchantillonnés **au moins 4x** (spec §5.3).
- Niveau de référence interne : après calibration, un coup de médiator fort vaut **−12 dBFS crête** (spec §5.1).
- IR et DI : seulement des fichiers dont la licence permet la redistribution dans un dépôt public (CC0, CC-BY ou faits par nous), consignés dans `ASSETS.md`. **Jamais d'IR synthétique** pour un cabinet (spec §3, §5.4).
- Identifiants de paramètres **définitifs** dès ce plan (l'automation des projets en dépend) : ne jamais renommer un `#[id]`. Ne créer **aucun paramètre énuméré dont la liste peut grandir** (choix de modèle, de cabinet) : ils arrivent à l'étape 5 avec leur liste complète.
- Les pédales et les amplis sont **mono** ; la sortie est stéréo (même signal à gauche et à droite en mode Mono, spec §5.5).
- Le plugin lit la guitare sur le **canal 0** de l'entrée (les pistes mono d'Ableton dupliquent l'entrée sur les deux canaux ; une entrée stéréo avec la guitare sur 1 la met sur le canal 0).
- Messages de commit en anglais, terminés par les deux lignes d'attribution données par la session. Branche de travail : `feat/fondations` ; pas de PR sans demande de l'auteur.

## Review Focus

1. **Changer de fréquence d'échantillonnage entre deux activations** (Ableton passe de 48 à 96 kHz) : tout se reprépare, l'IR est rééchantillonnée, le son reste le même. Test : `chain_survives_sample_rate_change` (tâche 13).
2. **Blocs de 0, 1 ou 17 échantillons, et blocs plus grands que `max_block`** : rien ne panique, la sortie est la même qu'en blocs de 64. Test : `chain_odd_and_oversized_blocks` (tâche 13).
3. **Entrée trop chaude** (préampli actif d'électro-acoustique, calibration fausse : +12 dBFS) : sortie finie, sans NaN, bornée. Tests : `forge_hot_input_stays_bounded` (tâche 10), `chain_hot_input_is_finite` (tâche 13).
4. **Fichier de réglages absent, corrompu ou dossier non inscriptible** : calibration par défaut −12 dBFS, aucune panique, le plugin se charge. Test : `settings_fallbacks` (tâche 13).
5. **Accordeur sur silence, bruit ou accord** : il n'affiche rien plutôt qu'une note qui saute. Test : `tuner_rejects_noise_and_silence` (tâche 5).

---

## Structure des fichiers

```
Cargo.toml                      espace de travail (membres ci-dessous), profil release
bundler.toml                    [boreal-plugin] name = "Boreal"
.cargo/config.toml              alias xtask
rust-toolchain.toml             channel = "stable"
LICENSE                         GPL-3.0
ASSETS.md                       sources et licences des IR et DI
assets/ir/                      IR de cabinet redistribuables (tâche 12)
assets/di/                      guitares DI redistribuables (tâche 12)
.github/workflows/ci.yml        compilation, tests, empaquetage, validateurs, rendus, CPU
xtask/                          nice_plug_xtask::main()
crates/boreal-dsp/src/
  lib.rs                        modules publics, trait Mono
  util.rs                       dB, lissage (Smoother), Biquad
  testkit.rs                    signaux et vérifications (feature "testkit")
  calibration.rs                gain de calibration, mesure de 5 s
  tuner.rs                      détection de hauteur, note la plus proche
  oversample.rs                 suréchantillonneur à phase minimale
  clamp.rs                      CLAMP (noise gate)
  ember.rs                      EMBER (overdrive)
  amp/mod.rs                    réexports
  amp/tube.rs                   étage de lampe
  amp/tonestack.rs              tone stack passif
  amp/power.rs                  étage de puissance, Presence, Resonance, sag
  amp/forge.rs                  FORGE : 3 canaux + EQ graphique 5 bandes
  cab/convolver.rs              convolution partitionnée sans latence
  cab/ir.rs                     lecture WAV, rééchantillonnage, normalisation
  cab/mod.rs                    Cab (IR par défaut embarquée)
  chain.rs                      Chain + ChainSettings
crates/boreal-dsp/tests/        un fichier de test par module
crates/boreal-plugin/src/
  lib.rs                        Plugin, ClapPlugin, Vst3Plugin, exports
  params.rs                     BorealParams (identifiants définitifs)
  settings.rs                   réglages globaux (calibration) hors preset
crates/boreal-render/src/main.rs   sous-commandes render, tune, bench
crates/boreal-render/settings/     clean.toml, crunch.toml, metal.toml
```

## Interface commune du DSP

Chaque processeur mono de `boreal-dsp` suit ce contrat (défini à la tâche 3, utilisé partout) :

```rust
pub trait Mono {
    /// Hors fil audio : alloue tout. Peut être rappelé avec une autre fréquence.
    fn prepare(&mut self, sample_rate: f32, max_block: usize);
    /// Remet l'état interne à zéro (sans allouer).
    fn reset(&mut self);
    /// Fil audio : traite sur place. `buf.len()` peut valoir 0..=max_block.
    fn process(&mut self, buf: &mut [f32]);
    /// Latence ajoutée, en échantillons à la fréquence de `prepare`.
    fn latency(&self) -> usize { 0 }
}
```

Chaque processeur a une struct `…Settings` (`Clone, Copy, Debug, PartialEq`, `serde` derrière la feature `serde`) et une méthode `set(&mut self, s: &…Settings)` appelée une fois par bloc ; le lissage vers les nouvelles valeurs se fait **par échantillon** à l'intérieur (pas de saut au bord des blocs). Les boutons de façade valent **0.0 à 10.0** comme sur le matériel.

Convention de test : un test `<module>_clean` passe du bruit, du silence, une impulsion et un sinus pleine échelle à 44 100, 48 000, 96 000 et 192 000 Hz, réglages par défaut puis tous au maximum, et appelle `assert_clean` ; un test `<module>_block_invariance` compare des blocs de 16 et de 2048 à 1e-6 près ; un test `<module>_no_alloc` enveloppe `process` dans `run_no_alloc`.

---

### Task 1 : Squelette de l'espace de travail et plugin qui laisse passer le son

**Files :**
- Create : `Cargo.toml`, `bundler.toml`, `.cargo/config.toml`, `rust-toolchain.toml`, `.gitignore` (`/target`, `/renders`), `LICENSE`, `xtask/Cargo.toml`, `xtask/src/main.rs`, `crates/boreal-dsp/Cargo.toml`, `crates/boreal-dsp/src/lib.rs`, `crates/boreal-plugin/Cargo.toml`, `crates/boreal-plugin/src/lib.rs`, `crates/boreal-render/Cargo.toml`, `crates/boreal-render/src/main.rs`

**Interfaces :**
- Produces : le paquet `boreal-plugin` (`crate-type = ["cdylib", "lib"]`), struct `Boreal`, empaqueté en `target/bundled/Boreal.vst3` et `Boreal.clap` par `cargo xtask bundle boreal-plugin --release`.

- [ ] **Step 1 : Créer la branche** `git switch -c feat/fondations`.

- [ ] **Step 2 : Écrire l'espace de travail.** Même montage que la sonde vérifiée : `xtask/src/main.rs` contient `fn main() -> nice_plug_xtask::Result<()> { nice_plug_xtask::main() }` ; `.cargo/config.toml` : `[alias] xtask = "run --package xtask --release --"`. Profil release : `lto = "thin"`, `codegen-units = 1`, `debug = "line-tables-only"`. `boreal-plugin` dépend de `nice-plug = { version = "0.4.2", default-features = false, features = ["vst3", "assert_process_allocs", "unsafe_flush_denormals"] }` et de `boreal-dsp`. `LICENSE` : texte intégral de la GPL v3.

- [ ] **Step 3 : Écrire le plugin passe-tout.** Constantes :
  - `NAME = "Boréal"`, `VENDOR = "BigDaveP"`, `URL = "https://github.com/BigDaveP/boreal-vst"`, `EMAIL = ""`, `VERSION = env!("CARGO_PKG_VERSION")`.
  - `AUDIO_IO_LAYOUTS` : stéréo → stéréo d'abord, puis mono → stéréo.
  - `CLAP_ID = "io.github.bigdavep.boreal"`, `CLAP_FEATURES = [AudioEffect, Stereo, Mono, Distortion]`.
  - `VST3_CLASS_ID = *b"BorealGuitarFx01"`, `VST3_SUBCATEGORIES = [Fx, Distortion]`.
  - `type Editor = ()`.

  `process` copie le canal 0 sur les deux sorties. Un seul paramètre pour l'instant : `out_volume`, voir la tâche 13.

- [ ] **Step 4 : Empaqueter.** Run : `cargo xtask bundle boreal-plugin --release`. Expected : `target/bundled/Boreal.vst3` et `target/bundled/Boreal.clap` existent.

- [ ] **Step 5 : Valider le CLAP localement.** Télécharger la dernière version Linux de `clap-validator` (https://github.com/free-audio/clap-validator/releases) dans le scratchpad. Run : `clap-validator validate target/bundled/Boreal.clap`. Expected : aucun test en échec.

- [ ] **Step 6 : Commit** `git add Cargo.toml bundler.toml .cargo rust-toolchain.toml .gitignore LICENSE xtask crates && git commit -m "Workspace skeleton and pass-through plugin"`

### Task 2 : Intégration continue sur trois systèmes avec les validateurs

**Files :**
- Create : `.github/workflows/ci.yml`

**Interfaces :**
- Consumes : `cargo xtask bundle boreal-plugin --release` (tâche 1).
- Produces : un job `build` en matrice `windows-latest` (en premier), `macos-latest`, `ubuntu-latest`. Les tâches 13 et 14 y ajoutent des étapes.

- [ ] **Step 1 : Écrire le workflow.** Étapes par système :
  1. `cargo test --workspace --release`.
  2. Empaquetage. Sur macOS : `cargo xtask bundle-universal boreal-plugin --release`, après `rustup target add x86_64-apple-darwin aarch64-apple-darwin`.
  3. `clap-validator validate` : binaire de la dernière version, numéro écrit en dur dans le workflow.
  4. Validateur VST3 :
     - `git clone --recursive --depth 1 https://github.com/steinbergmedia/vst3sdk` ;
     - `cmake -B build -DSMTG_ENABLE_VST3_PLUGIN_EXAMPLES=OFF -DSMTG_ENABLE_VST3_HOSTING_EXAMPLES=OFF -DSMTG_ENABLE_VSTGUI_SUPPORT=OFF` ;
     - `cmake --build build --target validator --config Release`, mis en cache avec `actions/cache`, clé = commit du SDK ;
     - puis `validator target/bundled/Boreal.vst3`.
  5. `actions/upload-artifact` de `target/bundled/*`, nommé `boreal-<os>`.

  Sous Ubuntu, installer d'abord `libx11-xcb-dev libxcursor-dev libgl-dev libasound2-dev libjack-jackd2-dev` (dépendances habituelles de nice-plug). Ajouter `cargo fmt --check` et `cargo clippy --workspace -- -D warnings` sur Linux seulement.

- [ ] **Step 2 : Pousser et vérifier.** `git push -u origin feat/fondations`, puis `gh run watch` sur la branche. Expected : les trois jobs sont verts et les deux validateurs ne signalent aucun échec. Si un drapeau cmake du SDK a changé de nom, corriger d'après le `CMakeLists.txt` du SDK cloné.

- [ ] **Step 3 : Commit** `git add .github && git commit -m "CI: Windows, macOS, Linux with CLAP and VST3 validators"`

### Task 3 : Noyau du DSP et trousse de test

**Files :**
- Create : `crates/boreal-dsp/src/util.rs`, `crates/boreal-dsp/src/testkit.rs`
- Modify : `crates/boreal-dsp/src/lib.rs`, `crates/boreal-dsp/Cargo.toml` (features `serde`, `testkit` ; dev-deps `assert_no_alloc`, `realfft`, et `boreal-dsp = { path = ".", features = ["testkit", "serde"] }` pour que les tests d'intégration aient la trousse sans option de ligne de commande : `cargo test --workspace` suffit, en local comme en CI)
- Test : `crates/boreal-dsp/tests/util.rs`

**Interfaces :**
- Produces :
  - `trait Mono` (ci-dessus).
  - `fn db_to_gain(db: f32) -> f32`, `fn gain_to_db(g: f32) -> f32`.
  - `struct Smoother { fn new(time_ms: f32) -> Self; fn prepare(&mut self, sample_rate: f32); fn set_target(&mut self, v: f32); fn snap(&mut self, v: f32); fn next(&mut self) -> f32 }` : rampe linéaire de `time_ms`.
  - `struct Biquad { fn set(&mut self, kind: BiquadKind, sample_rate: f32, freq: f32, q: f32, gain_db: f32); fn tick(&mut self, x: f32) -> f32; fn reset(&mut self); fn response_db(&self, sample_rate: f32, freq: f32) -> f32 }`, avec `enum BiquadKind { LowPass, HighPass, BandPass, Peak, LowShelf, HighShelf, Notch }` (formules RBJ, forme transposée II).
  - `testkit` (feature `testkit`) :
    - signaux : `sine(sr, hz, dbfs, secs) -> Vec<f32>`, `noise(seed: u64, dbfs, n) -> Vec<f32>` (xorshift déterministe), `impulse(n) -> Vec<f32>`, `silence(n) -> Vec<f32>` ;
    - `process_in_blocks(p: &mut impl Mono, input: &[f32], block: usize) -> Vec<f32>` ;
    - `assert_clean(x: &[f32])` : panique sur un NaN, un infini ou un dénormal non nul ;
    - `rms_db(x: &[f32]) -> f32`, `peak_db(x: &[f32]) -> f32` ;
    - `magnitude_db_at(x: &[f32], sr, hz) -> f32` (fenêtre Blackman-Harris) ;
    - `aliasing_db(x: &[f32], sr, f0) -> f32` : la plus forte composante du spectre sous 20 kHz qui n'est **pas** à ±3 classes d'un multiple de `f0`, relative à la fondamentale, en dB ;
    - `assert_no_click(x: &[f32], change_at: usize, sr: f32)` : le plus grand `|x[n]-x[n-1]|` dans les 20 ms après `change_at` ne dépasse pas 1,1 × le plus grand des deux régimes stables (les 20 ms avant, et les 20 ms qui commencent 200 ms après) ;
    - `run_no_alloc(f: impl FnOnce())` : enveloppe `assert_no_alloc` ; l'allocateur global de test est installé dans chaque fichier de test qui l'utilise.

- [ ] **Step 1 : Écrire les tests qui échouent** dans `tests/util.rs` :
  - `db_roundtrip` : `db_to_gain(-6.0)` vaut 0.501 ± 0.001 ; `gain_to_db(db_to_gain(x))` vaut x ± 1e-4 pour x dans [−60, 12].
  - `smoother_reaches_target_in_time` : à 48 kHz et 20 ms, après `set_target(1.0)` depuis 0, l'échantillon 959 est < 1.0 et l'échantillon 960 vaut 1.0.
  - `biquad_peak_gain` : `Peak` à 1 kHz, +6 dB, Q 1 → `response_db(48000, 1000)` = 6.0 ± 0.05 et le gain mesuré sur un sinus avec `magnitude_db_at` lui correspond à ± 0.1 dB.
  - `aliasing_detector_sees_fold` : un sinus de 1 kHz plus un sinus à −50 dB à 1 337 Hz → `aliasing_db` = −50 ± 1.
  - `click_detector` : un sinus de 1 kHz dont le gain passe de 0.5 à 1.0 d'un coup → `assert_no_click` panique (`#[should_panic]`) ; la même chose avec une rampe de 20 ms ne panique pas.

- [ ] **Step 2 : Lancer les tests.** Run : `cargo test -p boreal-dsp --test util`. Expected : FAIL, items introuvables.
- [ ] **Step 3 : Implémenter** `util.rs`, `testkit.rs` et le trait dans `lib.rs`.
- [ ] **Step 4 : Relancer.** Même commande. Expected : PASS.
- [ ] **Step 5 : Commit** `git commit -m "DSP core: Mono trait, smoother, biquad, test kit"` (fichiers par chemin).

### Task 4 : Calibration d'entrée

**Files :**
- Create : `crates/boreal-dsp/src/calibration.rs`
- Test : `crates/boreal-dsp/tests/calibration.rs`

**Interfaces :**
- Produces :
  - `const REFERENCE_PEAK_DBFS: f32 = -12.0` ;
  - `const CAL_RANGE_DBFS: (f32, f32) = (-40.0, 0.0)` ;
  - `fn calibration_gain(card_peak_dbfs: f32) -> f32` = `db_to_gain(REFERENCE_PEAK_DBFS - clamp(card_peak_dbfs))` ;
  - `struct CalibrationMeter { fn new(sample_rate: f32) -> Self; fn push(&mut self, x: &[f32]); fn done(&self) -> bool; fn suggest(&self) -> Option<f32> }`. Il mesure **5 s** ; la suggestion est la plus forte crête de fenêtres de 50 ms, après avoir ignoré la plus forte (un pic isolé ne compte pas), arrondie à 0,5 dB et bornée à `CAL_RANGE_DBFS` ; `None` si cette crête est sous −60 dBFS.

- [ ] **Step 1 : Tests qui échouent :**
  - `gain_maps_card_level_to_reference` : `calibration_gain(-12.0)` = 1.0 ; `calibration_gain(-24.0)` = `db_to_gain(12.0)` ; `calibration_gain(-80.0)` = `calibration_gain(-40.0)`.
  - `meter_suggests_strum_peak` : 5 s de sinus de 110 Hz à −18 dBFS, avec un clic isolé à 0 dBFS → `done()` est vrai et `suggest()` vaut `Some(-18.0)`. À 4,9 s, `done()` est faux.
  - `meter_silence_gives_none` : 5 s de silence → `None`.
- [ ] **Step 2 : Lancer.** Run : `cargo test -p boreal-dsp --test calibration`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** `calibration.rs` (tampon de crêtes alloué dans `new`).
- [ ] **Step 4 : Relancer.** Expected : PASS.
- [ ] **Step 5 : Commit** `git commit -m "Input calibration gain and 5-second meter"`

### Task 5 : Accordeur

**Files :**
- Create : `crates/boreal-dsp/src/tuner.rs`
- Test : `crates/boreal-dsp/tests/tuner.rs`

**Interfaces :**
- Produces :
  - `struct Tuner { fn new(sample_rate: f32) -> Self; fn push(&mut self, x: &[f32]); fn reading(&self) -> Option<Reading>; fn reset(&mut self) }` ;
  - `struct Reading { pub freq_hz: f32, pub clarity: f32 }` ;
  - `fn nearest_note(freq_hz: f32, a4_hz: f32) -> NoteReading`, avec `struct NoteReading { pub midi: i32, pub name: &'static str, pub octave: i32, pub cents: f32 }` (noms `C C# D D# E F F# G G# A A# B`) ;
  - `const A4_RANGE_HZ: (f32, f32) = (432.0, 446.0)`.

  `push` respecte le temps réel : tampons préalloués dans `new`, au plus une analyse par 1 024 échantillons reçus. L'algorithme est laissé au constructeur (YIN ou MPM, spec §10). Suggestion : MPM avec autocorrélation par FFT (`realfft`) sur un signal décimé, interpolation parabolique, et une passe d'affinage à pleine fréquence pour les notes aiguës si les tests l'exigent. `reading()` vaut `None` sous une clarté de 0,9 ou un niveau sous −60 dBFS.

- [ ] **Step 1 : Tests qui échouent :**
  - `tuner_sine_accuracy` : à 44 100 et à 48 000 Hz, pour 40 fréquences réparties en échelle log de 30 à 1 300 Hz, 0,5 s de sinus à −18 dBFS → `cents(reading.freq_hz / f)` a une valeur absolue ≤ 1,0.
  - `tuner_plucked_string_accuracy` : corde pincée synthétique (Karplus-Strong avec fondamentale atténuée de 20 dB et légère inharmonicité B = 0,0001) pour les cordes à vide de Standard, Drop C et Drop A (A1 = 55 Hz) et pour B0 = 30,87 Hz → erreur ≤ 1 cent, mesurée de 0,3 à 1,0 s après l'attaque. Pas d'erreur d'octave.
  - `tuner_real_notes` (`#[ignore]` tant que la tâche 12 n'a pas fourni les notes) : chaque fichier de `assets/di/notes/` a sa note dans son nom (ex. `E2.wav`) → le bon nom de note et la bonne octave, et une lecture stable (écart max − min ≤ 1 cent entre 0,3 et 1,0 s après l'attaque). Les échantillons enregistrés ne sont pas forcément justes au cent : on vérifie la note et la stabilité, pas la justesse absolue. La tâche 12 retire `#[ignore]`.
  - `tuner_rejects_noise_and_silence` (Review Focus 5) :
    - silence → `None` ;
    - bruit blanc à −30 dBFS → `None` sur au moins 95 % des analyses ;
    - un accord de Mi majeur (6 cordes synthétiques) → soit `None`, soit une note stable (le même `midi` sur toutes les analyses de 0,3 à 1 s).
  - `nearest_note_names` : `nearest_note(440.0, 440.0)` → `A`, octave 4, 0 cent ; `nearest_note(82.41, 440.0)` → `E2` à ±0,1 cent ; `nearest_note(440.0, 432.0)` → `A4` à +31,8 cents ± 0,1.
- [ ] **Step 2 : Lancer.** Run : `cargo test -p boreal-dsp --release --test tuner`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** `tuner.rs`.
- [ ] **Step 4 : Relancer.** Expected : PASS. Ajouter un test `tuner_push_no_alloc` : `push` de 10 s de signal sous `run_no_alloc`.
- [ ] **Step 5 : Commit** `git commit -m "Tuner: pitch detection within one cent, 30 Hz to 1.3 kHz"`

### Task 6 : CLAMP, noise gate

**Files :**
- Create : `crates/boreal-dsp/src/clamp.rs`
- Test : `crates/boreal-dsp/tests/clamp.rs`

**Interfaces :**
- Produces :
  - `struct ClampSettings { pub thresh_db: f32 /* −90..−20, défaut −60 */, pub decay_ms: f32 /* 5..500, défaut 60 */ }` ;
  - `struct Clamp` implémente `Mono` et `set(&mut self, &ClampSettings)`.

  Fonctionnement : détecteur de crête avec hystérésis (fermeture à seuil − 6 dB), attaque de 0,2 ms, maintien de 10 ms, puis relâchement en `decay_ms`. Pas d'anticipation : latence 0.

- [ ] **Step 1 : Tests qui échouent :**
  - `clamp_passes_loud` : un sinus de 110 Hz à −12 dBFS, seuil −60 → sortie = entrée à ± 0,1 dB après 5 ms.
  - `clamp_closes_on_hiss` : bruit à −70 dBFS après une note → 200 ms après la fin de la note (decay 60 ms), le niveau RMS de sortie est ≤ −110 dBFS.
  - `clamp_no_chatter` : un sinus de 110 Hz qui décroît lentement à travers le seuil → l'état ouvert/fermé change au plus 2 fois.
  - `clamp_no_click` : `assert_no_click` sur la fermeture, avec un sinus coupé net à −40 dBFS sous un seuil de −30.
  - `clamp_clean` : `assert_clean` sur bruit, silence, impulsion et sinus pleine échelle, aux quatre fréquences de test.
- [ ] **Step 2 : Lancer.** Run : `cargo test -p boreal-dsp --test clamp`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** `clamp.rs`.
- [ ] **Step 4 : Relancer.** Expected : PASS.
- [ ] **Step 5 : Commit** `git commit -m "CLAMP noise gate"`

### Task 7 : Suréchantillonneur à phase minimale

**Files :**
- Create : `crates/boreal-dsp/src/oversample.rs`
- Test : `crates/boreal-dsp/tests/oversample.rs`

**Interfaces :**
- Produces : `struct Oversampler { fn new(factor: usize /* 2, 4 ou 8 */) -> Self; fn prepare(&mut self, sample_rate: f32, max_block: usize); fn process(&mut self, buf: &mut [f32], f: impl FnMut(&mut [f32])); fn latency(&self) -> usize; fn reset(&mut self) }`. `process` suréchantillonne `buf`, appelle `f` sur le tampon suréchantillonné (préalloué), puis décime dans `buf`.

  Filtres : cascade de demi-bandes IIR polyphasées à passe-tout (phase minimale, faible retard). `latency()` = retard de groupe à 1 kHz, arrondi à l'échantillon, constant pour une fréquence donnée.

- [ ] **Step 1 : Tests qui échouent :**
  - `os_passband_flat` : avec `f` identité, à 48 kHz, réponse de 20 Hz à 18 kHz à ±0,1 dB.
  - `os_rejects_images` : facteur 4, `f` = ajout d'un sinus à 30 kHz (au rythme suréchantillonné) → après décimation, toute composante sous 20 kHz est ≤ −80 dB par rapport à 0 dBFS.
  - `os_latency_budget` : pour les facteurs 2, 4 et 8 à 44,1 kHz, `latency()` ≤ 0,5 ms (on laisse 0,5 ms au reste de la chaîne), et la mesure par intercorrélation d'un clic filtré passe-bas à 1 kHz égale `latency()` à ±1 échantillon.
  - `os_no_alloc` : `process` sous `run_no_alloc`.
- [ ] **Step 2 : Lancer.** Run : `cargo test -p boreal-dsp --test oversample`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** `oversample.rs` (coefficients de demi-bande calculés à la construction pour au moins 100 dB d'atténuation et une bande de transition de 0,05).
- [ ] **Step 4 : Relancer.** Expected : PASS.
- [ ] **Step 5 : Commit** `git commit -m "Minimum-phase polyphase IIR oversampler"`

### Task 8 : EMBER, overdrive

**Files :**
- Create : `crates/boreal-dsp/src/ember.rs`
- Test : `crates/boreal-dsp/tests/ember.rs`

**Interfaces :**
- Consumes : `Oversampler` (tâche 7), `Biquad`, `Smoother` (tâche 3).
- Produces :
  - `struct EmberSettings { pub drive: f32, pub tone: f32, pub level: f32 }`, boutons 0–10, défauts 5 / 5 / 5 ;
  - `struct Ember` implémente `Mono` et `set`.

  Esprit « Tube Screamer » sans le nom : filtre passe-haut d'environ 720 Hz sur le chemin écrêté, mélangé au signal propre, écrêtage doux symétrique suréchantillonné 4x, filtre de tonalité passe-bas de 1 à 6 kHz. LEVEL à 5 = gain unité au niveau de référence quand DRIVE vaut 0.

- [ ] **Step 1 : Tests qui échouent :**
  - `ember_mid_hump` : DRIVE 0, TONE 5 → réponse à 720 Hz ≥ réponse à 100 Hz + 6 dB.
  - `ember_unity_at_level_5` : sinus de 1 kHz à −12 dBFS, DRIVE 0, LEVEL 5 → sortie à ±1 dB de l'entrée.
  - `ember_drive_adds_harmonics` : avec DRIVE 10, l'harmonique 3 d'un sinus de 220 Hz est au moins 30 dB plus haut qu'avec DRIVE 0.
  - `ember_aliasing` : sinus de 3 kHz à −12 dBFS, DRIVE 10, à 48 kHz → `aliasing_db` < −60.
  - `ember_no_click` : DRIVE passe de 0 à 10 au milieu d'un bloc → `assert_no_click`.
  - `ember_clean` et `ember_block_invariance` : sorties en blocs de 16 et de 2048 identiques à 1e-6 près, réglages constants.
- [ ] **Step 2 : Lancer.** Run : `cargo test -p boreal-dsp --release --test ember`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** `ember.rs`.
- [ ] **Step 4 : Relancer.** Expected : PASS.
- [ ] **Step 5 : Commit** `git commit -m "EMBER overdrive"`

### Task 9 : Briques d'ampli (lampe, tone stack, puissance)

**Files :**
- Create : `crates/boreal-dsp/src/amp/{mod.rs,tube.rs,tonestack.rs,power.rs}`
- Test : `crates/boreal-dsp/tests/amp_blocks.rs`

**Interfaces :**
- Produces :
  - `struct TubeStage { fn new(bias: f32, drive_db: f32) -> Self; fn prepare(&mut self, sr_oversampled: f32); fn set_drive_db(&mut self, d: f32); fn tick(&mut self, x: f32) -> f32 }` : saturation **asymétrique** (grille qui conduit sur les crêtes positives), filtre de couplage passe-haut de 20 Hz et décalage de polarisation qui suit le signal (effet de « blocking » léger). Pensé pour tourner au rythme suréchantillonné.
  - `struct ToneStack { fn prepare(&mut self, sr: f32); fn set(&mut self, bass: f32, mid: f32, treble: f32); fn tick(&mut self, x: f32) -> f32; fn response_db(&self, sr: f32, hz: f32) -> f32 }` : tone stack passif à trois boutons **interdépendants**. Modèle du circuit RC classique, discrétisé par transformée bilinéaire, valeurs de composants dans `ToneStackValues`, avec un jeu `AMERICAN` pour FORGE.
  - `struct PowerAmp { fn prepare(&mut self, sr: f32); fn set(&mut self, presence: f32, resonance: f32, master: f32); fn tick(&mut self, x: f32) -> f32 }` : push-pull à écrêtage doux, contre-réaction globale dont Presence règle les aigus (étagère autour de 3 kHz) et Resonance les graves (crête autour de 100 Hz), **sag** : suiveur d'enveloppe sur le courant (attaque de 5 ms, retour de 150 ms) qui baisse le gain et la tension de saturation jusqu'à −3 dB.

- [ ] **Step 1 : Tests qui échouent :**
  - `tube_is_asymmetric` : un sinus fort donne une harmonique 2 à moins de 30 dB sous la fondamentale.
  - `tonestack_interacts` : avec bass/mid/treble à 5, creux médium entre 300 et 800 Hz d'au moins 6 dB sous la réponse à 100 Hz. Passer MID de 5 à 10 change aussi la réponse à 100 Hz de plus de 1 dB (interdépendance). Tout à 0 → réponse ≤ −30 dB partout.
  - `power_presence_resonance` : Presence 0 → 10 monte la réponse à 4 kHz d'au moins 6 dB ; Resonance 0 → 10 monte la réponse à 100 Hz d'au moins 6 dB.
  - `power_sag_compresses` : un sinus de 110 Hz qui passe de −20 à −6 dBFS → le gain mesuré 300 ms après le saut est inférieur d'au moins 1 dB au gain des 5 premières ms.
- [ ] **Step 2 : Lancer.** Run : `cargo test -p boreal-dsp --test amp_blocks`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** les trois fichiers.
- [ ] **Step 4 : Relancer.** Expected : PASS.
- [ ] **Step 5 : Commit** `git commit -m "Amp building blocks: tube stage, tone stack, power amp with sag"`

### Task 10 : FORGE

**Files :**
- Create : `crates/boreal-dsp/src/amp/forge.rs`
- Test : `crates/boreal-dsp/tests/forge.rs`

**Interfaces :**
- Consumes : `TubeStage`, `ToneStack`, `PowerAmp` (tâche 9), `Oversampler` (tâche 7).
- Produces :
  - `struct ForgeChannelSettings { pub gain: f32, pub bass: f32, pub mid: f32, pub treble: f32, pub presence: f32, pub master: f32 }` (0–10) ;
  - `struct ForgeSettings { pub channel: u8 /* 1..=3 */, pub ch: [ForgeChannelSettings; 3], pub geq_on: bool, pub geq_db: [f32; 5] /* −12..+12 */, pub resonance: f32 }` ;
  - `const FORGE_GEQ_HZ: [f32; 5] = [80.0, 240.0, 750.0, 2200.0, 6600.0]` ;
  - `fn ForgeSettings::default()` ;
  - `struct Forge` implémente `Mono` et `set`.

  Voix des canaux :
  - **1** : clair, 2 étages de lampe, voix brillante ;
  - **2** : crunch, 3 étages ;
  - **3** : lead high-gain, 4 étages, passe-haut serré à environ 120 Hz avant le 2ᵉ étage (style « Rectifier/Mark », sans le nom).

  Ordre : préampli (étages + filtres entre étages, suréchantillonné au moins 4x), puis tone stack, puis EQ 5 bandes (crêtes Q 1,4, après le tone stack comme sur le vrai matériel), puis puissance. Changer de canal fait un **fondu enchaîné de 10 ms** entre deux préamplis qui tournent tous les deux pendant le fondu.

  Défauts :
  - canal 3 ;
  - c1 = gain 4, bass 5, mid 5, treble 6, presence 5, master 5 ;
  - c2 = gain 6, bass 5, mid 6, treble 6, presence 5, master 5 ;
  - c3 = gain 7, bass 6, mid 4, treble 6, presence 6, master 5 ;
  - EQ en « V » = [+3, 0, −4, 0, +3] mais `geq_on = false` ;
  - resonance 5.

- [ ] **Step 1 : Tests qui échouent :**
  - `forge_channels_rise_in_gain` : sinus de 220 Hz au niveau de référence, défauts → la distorsion harmonique totale est croissante du canal 1 au canal 3, et le canal 1 avec gain 2 est sous 5 %.
  - `forge_gain_knob_lives` : sur le canal 3, gain 2 puis gain 9 → les harmoniques 3 à 9 montent d'au moins 10 dB.
  - `forge_geq_v` : `geq_on` avec −12 dB à 750 Hz → la sortie à 750 Hz baisse d'au moins 8 dB par rapport à `geq_on = false`, sur le canal 1 avec gain 1 (presque linéaire).
  - `forge_aliasing` (spec §7) : sinus de 3 kHz à −12 dBFS, canal 3, gain 10, 48 kHz → `aliasing_db` < −60.
  - `forge_channel_switch_no_click` : passage de 1 à 3 pendant un sinus → `assert_no_click`.
  - `forge_hot_input_stays_bounded` (Review Focus 3) : entrée à +12 dBFS, tous les boutons à 10 → `assert_clean` et crête ≤ +12 dBFS ; avec master 5, crête ≤ +6 dBFS.
  - `forge_clean`, `forge_block_invariance` (16 contre 2048, à 1e-6), `forge_no_alloc`.
  - `forge_latency` : `latency()` ≤ 0,5 ms à 44,1 kHz.
- [ ] **Step 2 : Lancer.** Run : `cargo test -p boreal-dsp --release --test forge`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** `forge.rs`.
- [ ] **Step 4 : Relancer.** Expected : PASS.
- [ ] **Step 5 : Commit** `git commit -m "FORGE three-channel high-gain amp"`

### Task 11 : Convolution sans latence et chargement d'IR

**Files :**
- Create : `crates/boreal-dsp/src/cab/{mod.rs,convolver.rs,ir.rs}`
- Test : `crates/boreal-dsp/tests/convolver.rs`

**Interfaces :**
- Produces :
  - `struct Convolver { fn new(ir: &[f32], max_block: usize) -> Self; fn process(&mut self, buf: &mut [f32]); fn reset(&mut self) }` : tête en FIR direct de `B = 64` coefficients, puis partitions FFT uniformes de taille `B` (`realfft`) pour la suite. Latence nulle ; sortie indépendante de la taille du bloc de l'hôte.
  - `struct Ir { pub samples: Vec<f32>, pub sample_rate: f32 }` ;
  - `fn Ir::from_wav_bytes(bytes: &[u8]) -> Result<Ir, IrError>` (`hound` ; 16, 24 ou 32 bits, entier ou flottant ; canal 0 si stéréo) ;
  - `fn Ir::prepared(&self, sample_rate: f32) -> Vec<f32>` : rééchantillonnage `rubato` hors fil audio, coupe à 170 ms avec un fondu de sortie de 10 ms, normalisation en **énergie** (somme des carrés = 1) pour que changer d'IR ne saute pas de niveau ;
  - `enum IrError { NotWav, Empty, TooLong /* > 10 s */ }`.

- [ ] **Step 1 : Tests qui échouent :**
  - `conv_matches_direct` : IR aléatoire de 3 000 échantillons, entrée aléatoire de 20 000 → même résultat qu'une convolution directe en f64, à 1e-5 près, pour des blocs de 1, 16, 64, 100 et 2048.
  - `conv_zero_latency` : une impulsion d'entrée à l'échantillon 0 → `y[0] == ir[0]`.
  - `ir_reads_formats` : écrire un WAV 24 bits et un WAV flottant 32 bits stéréo avec `hound` dans un `Vec`, les relire : mêmes échantillons à 1e-6 près (canal 0). Des octets quelconques donnent `Err(NotWav)`.
  - `ir_prepared_resamples` : une IR à 44,1 kHz préparée à 96 kHz a 2,18 ± 0,01 fois plus d'échantillons (avant la coupe) ; sa réponse à 1 kHz ne change pas de plus de 0,5 dB.
  - `conv_no_alloc` : `process` sous `run_no_alloc`.
- [ ] **Step 2 : Lancer.** Run : `cargo test -p boreal-dsp --release --test convolver`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** `convolver.rs` et `ir.rs`.
- [ ] **Step 4 : Relancer.** Expected : PASS.
- [ ] **Step 5 : Commit** `git commit -m "Zero-latency partitioned convolution and IR loading"`

### Task 12 : Fichiers libres (IR 4x12 V30, guitares DI) et cabinet par défaut

**Files :**
- Create : `ASSETS.md`, `assets/ir/4x12-v30/*.wav`, `assets/di/riffs/*.wav`, `assets/di/notes/*.wav`
- Modify : `crates/boreal-dsp/src/cab/mod.rs`, `crates/boreal-dsp/tests/tuner.rs` (retirer `#[ignore]`)
- Test : `crates/boreal-dsp/tests/cab.rs`

**Interfaces :**
- Consumes : `Convolver`, `Ir` (tâche 11).
- Produces :
  - `struct CabSettings { pub on: bool, pub level_db: f32 /* −24..+12, défaut 0 */ }` ;
  - `struct Cab` implémente `Mono` et `set`, avec l'IR 4x12 V30 embarquée par `include_bytes!` ;
  - `fn Cab::load_user_ir(&mut self, ir: Vec<f32>)`, appelé hors fil audio. L'échange vers le fil audio et le fondu sont branchés à l'étape 5 ; ici, seulement entre `prepare` et `process`.

- [ ] **Step 1 : Trouver et vérifier les licences.**
  - **IR** : une 4x12 avec haut-parleurs V30 et micro dynamique, au minimum une position. Candidat à vérifier en premier : le pack de cabinets de Darwin's Cat (annoncé CC BY 4.0). Ouvrir la page source et confirmer :
    1. que la licence est écrite par l'auteur des IR ;
    2. qu'elle permet la redistribution ;
    3. le texte d'attribution exigé.
  - **DI** :
    - riffs DI secs (métal, rock, clair) ;
    - notes isolées nommées par leur hauteur, pour le test de l'accordeur.

    Candidats :
    - les échantillons de guitare électrique de Freepats (annoncés CC0, Fender en direct ; utiliser la version non traitée) ;
    - des riffs CC0 de Freesound, en vérifiant sur la page de chacun qu'il s'agit bien d'une DI sèche.
  - Garder au plus 10 Mo dans `assets/`.
  - **Si aucune IR V30 ne passe cette vérification, arrêter la tâche et le dire à l'auteur** : la spec interdit les IR synthétiques. C'est à lui de décider (fournir ses IR, accepter une autre 4x12…).

- [ ] **Step 2 : Écrire `ASSETS.md`.** Une ligne par fichier : chemin, source (URL), auteur, licence, attribution exigée, date de vérification, transformations faites (coupe, conversion).

- [ ] **Step 3 : Tests qui échouent** dans `tests/cab.rs` :
  - `cab_default_ir_shape` : la réponse du cabinet par défaut est au moins 20 dB plus basse à 8 kHz qu'à 1 kHz (un vrai haut-parleur de guitare), et `assert_clean`.
  - `cab_rates` : `prepare` à 44 100, puis 96 000, puis 48 000 → réponse à 1 kHz identique à ±0,5 dB.
  - `cab_level_and_bypass` : `level_db = -6` → −6 dB ±0,1 ; `on = false` → sortie = entrée. Basculer `on` pendant la lecture → `assert_no_click` (fondu de 5 ms).

  Retirer aussi le `#[ignore]` de `tuner_real_notes`.

- [ ] **Step 4 : Lancer.** Run : `cargo test -p boreal-dsp --release --test cab --test tuner`. Expected : FAIL, puis implémenter `cab/mod.rs`, puis PASS.

- [ ] **Step 5 : Commit** `git add ASSETS.md assets crates/boreal-dsp && git commit -m "Redistributable 4x12 V30 IR, DI recordings, default cab"`

### Task 13 : La chaîne et le plugin complet

**Files :**
- Create : `crates/boreal-dsp/src/chain.rs`, `crates/boreal-plugin/src/params.rs`, `crates/boreal-plugin/src/settings.rs`
- Modify : `crates/boreal-plugin/src/lib.rs`, `crates/boreal-plugin/Cargo.toml` (`dirs`, `toml`, `serde`)
- Test : `crates/boreal-dsp/tests/chain.rs`, `crates/boreal-plugin/src/settings.rs` (tests unitaires)

**Interfaces :**
- Consumes : `calibration_gain`, `Tuner`, `Clamp`, `Ember`, `Forge`, `Cab` et leurs `Settings`.
- Produces :
  - `struct ChainSettings { pub cal_dbfs: f32, pub tuner_on: bool, pub clamp_on: bool, pub clamp: ClampSettings, pub ember_on: bool, pub ember: EmberSettings, pub forge: ForgeSettings, pub cab: CabSettings, pub out_db: f32 /* −60..+12 */ }`, avec `Default` et `serde` ;
  - `struct Chain` :
    - `fn new() -> Self`
    - `fn prepare(&mut self, sr: f32, max_block: usize)`
    - `fn set(&mut self, s: &ChainSettings)`
    - `fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32])` : accepte n'importe quelle longueur et découpe en interne au-delà de `max_block`.
    - `fn latency(&self) -> usize`
    - `fn tuner(&self) -> Option<Reading>`
  - L'ordre suit la spec §5.1 : calibration, prise de l'accordeur, CLAMP, EMBER, FORGE, cabinet, volume. Bypass d'une pédale = fondu de 5 ms. `tuner_on` coupe la sortie avec un fondu de 5 ms mais continue d'analyser.
  - Paramètres nice-plug dans `BorealParams`, identifiants **définitifs** :
    - général : `out_volume`, `tuner_on` ;
    - pédales : `clamp_on`, `clamp_thresh`, `clamp_decay`, `ember_on`, `ember_drive`, `ember_tone`, `ember_level` ;
    - FORGE sur l'ampli A : `a_forge_channel` (`IntParam` 1..=3), puis pour `n` de 1 à 3 : `a_forge_c{n}_gain`, `a_forge_c{n}_bass`, `a_forge_c{n}_mid`, `a_forge_c{n}_treble`, `a_forge_c{n}_presence`, `a_forge_c{n}_master` ; `a_forge_geq_on`, `a_forge_geq_80`, `a_forge_geq_240`, `a_forge_geq_750`, `a_forge_geq_2200`, `a_forge_geq_6600`, `a_forge_resonance` ;
    - cabinet A : `a_cab_on`, `a_cab_level`.

    Les bornes et défauts sont ceux des `Settings`. Les noms affichés sont en anglais court (« Ch1 Gain »), regroupés par `#[nested(group = "…")]` : CLAMP, EMBER, FORGE A, CAB A.
  - `struct UserSettings { pub cal_dbfs: f32 }`, avec :
    - `fn load_from(path: &Path) -> UserSettings` : ne panique jamais, défaut −12 ;
    - `fn save_to(&self, path: &Path) -> io::Result<()>` ;
    - `fn default_path() -> Option<PathBuf>` = `dirs::config_dir()/Boreal/settings.toml`, soit `%APPDATA%\Boreal\settings.toml` sous Windows.

    Lu dans `Plugin::default()`, hors fil audio. **Jamais** dans l'état du preset.
  - Latence : `context.set_latency_samples(chain.latency())` dans `activate`.

- [ ] **Step 1 : Tests qui échouent :**
  - Dans `tests/chain.rs` :
    - `chain_clean_all_rates` : bruit, silence, impulsion, sinus pleine échelle, à 44,1, 48, 96 et 192 kHz → `assert_clean` sur les deux sorties.
    - `chain_block_invariance` (spec §7) : 10 s de bruit filtré, blocs de 16 contre 2048 → sorties identiques à 1e-6.
    - `chain_odd_and_oversized_blocks` (Review Focus 2) : `prepare(48000, 64)`, puis blocs de 0, 1, 17 et 4096 → même sortie qu'en blocs de 64, à 1e-6.
    - `chain_survives_sample_rate_change` (Review Focus 1) : `prepare` à 48 kHz, traiter, `prepare` à 96 kHz, traiter → finie, et le niveau RMS du même sinus de 220 Hz à travers la chaîne est à ±1 dB.
    - `chain_hot_input_is_finite` (Review Focus 3) : entrée à +12 dBFS, tous les réglages au maximum → `assert_clean`.
    - `chain_latency_budget` : `latency()` ≤ 1 ms à 44,1, 48, 96 et 192 kHz, et égale au retard mesuré par intercorrélation (±1 échantillon), cabinet coupé.
    - `chain_tuner_mutes` : `tuner_on = true` → sortie ≤ −120 dBFS après 10 ms, et `tuner()` donne 110 Hz ±1 cent pour un sinus de 110 Hz.
    - `chain_no_click_on_bypass` : basculer `ember_on` et `clamp_on` pendant un sinus → `assert_no_click`.
    - `chain_process_no_alloc` : `process` sous `run_no_alloc`.
  - Dans `settings.rs` : `settings_fallbacks` (Review Focus 4). Un fichier absent, un fichier contenant `"{{{"` et un `cal_dbfs = 99` donnent tous −12 pour les deux premiers et 0 (borné) pour le dernier. `save_to` dans un dossier inexistant renvoie `Err` sans paniquer. Aller-retour `save_to` puis `load_from` exact.
- [ ] **Step 2 : Lancer.** Run : `cargo test --workspace --release`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** `chain.rs`, `params.rs`, `settings.rs`, puis brancher `lib.rs` :
  - `activate` prépare la chaîne ;
  - `process` construit les `ChainSettings` à partir des paramètres une fois par bloc et passe le canal 0 ;
  - `reset` remet la chaîne à zéro.
- [ ] **Step 4 : Relancer**, puis `cargo xtask bundle boreal-plugin --release` et `clap-validator validate target/bundled/Boreal.clap`. Expected : PASS et aucun échec de validation. Pousser : la CI (validateur VST3 compris) est verte sur les trois systèmes.
- [ ] **Step 5 : Commit** `git commit -m "Signal chain and plugin parameters: CLAMP, EMBER, FORGE, cab"`

### Task 14 : boreal-render, rendus WAV, mesure CPU et README

**Files :**
- Modify : `crates/boreal-render/src/main.rs`, `crates/boreal-render/Cargo.toml` (`hound`, `toml`, `serde`, `boreal-dsp` avec `serde`), `.github/workflows/ci.yml`
- Create : `crates/boreal-render/settings/{clean,crunch,metal}.toml`, `README.md`
- Test : `crates/boreal-render/tests/cli.rs`

**Interfaces :**
- Consumes : `Chain`, `ChainSettings`, `Tuner`, `nearest_note`.
- Produces, en ligne de commande :
  - `boreal-render render --input <di.wav> --settings <x.toml> --output <out.wav> [--rate <hz>] [--block <n>]` : écrit un WAV stéréo 24 bits à la fréquence de l'entrée, ou à `--rate` après rééchantillonnage.
  - `boreal-render tune --input <wav>` : une ligne par demi-seconde, `t=1.50s E2 +0.4c 82.43Hz`, ou `t=… -` sans lecture.
  - `boreal-render bench --block <n> --seconds <s> [--rate 48000]` : traite du bruit filtré à travers la chaîne en réglage `metal.toml` et écrit `block=64 rate=48000 cpu_ratio=0.031` (temps de calcul divisé par la durée audio).
  - `boreal-render render-all --out <dir>` : chaque WAV de `assets/di/riffs` × chaque fichier de `settings/` → `<dir>/<riff>__<settings>.wav`.

  Réglages de départ :
  - `clean.toml` : canal 1, EMBER coupé, CLAMP coupé ;
  - `crunch.toml` : canal 2, EMBER à drive 3 ;
  - `metal.toml` : canal 3, CLAMP à −55 dB, EMBER drive 0 / level 7 comme booster, EQ en « V » actif.

  Tous avec `cal_dbfs = -12`.

- [ ] **Step 1 : Tests qui échouent** dans `tests/cli.rs` (lancer le binaire avec `env!("CARGO_BIN_EXE_boreal-render")`) :
  - `render_writes_stereo_wav` : rendre 2 s de sinus vers un fichier temporaire → WAV 2 canaux à la même fréquence, même nombre d'échantillons que l'entrée, crête sous 0 dBFS avec `clean.toml`.
  - `tune_prints_note` : un sinus de 82,41 Hz → la sortie contient `E2` et une valeur en cents d'au plus 1 en valeur absolue.
  - `bench_prints_ratio` : `--block 64 --seconds 1` → une ligne qui correspond à `^block=64 rate=48000 cpu_ratio=\d+\.\d+$`.
  - `settings_files_parse` : les trois fichiers de `settings/` se lisent en `ChainSettings`.
- [ ] **Step 2 : Lancer.** Run : `cargo test -p boreal-render --release`. Expected : FAIL.
- [ ] **Step 3 : Implémenter** `main.rs`. Analyse des arguments à la main ou avec `pico-args` ; pas de dépendance lourde.
- [ ] **Step 4 : Relancer.** Expected : PASS. Puis `cargo run -p boreal-render --release -- render-all --out renders`. Écouter n'est pas possible ici : vérifier seulement qu'aucun rendu ne dépasse 0 dBFS de crête et qu'aucun n'est silencieux (RMS > −40 dBFS).

- [ ] **Step 5 : CI.** Dans `ci.yml`, sur Windows seulement :
  - lancer `render-all` et téléverser `renders/` comme artefact `boreal-renders` ;
  - lancer `bench --block 64 --seconds 20` et `bench --block 32 --seconds 20`, puis écrire les deux lignes dans `$GITHUB_STEP_SUMMARY` ;
  - **échouer si `cpu_ratio` ≥ 1,0 à 32 échantillons** (spec §7).

  Le budget de 25 % de la spec vise la chaîne Dual complète ; il devient bloquant à l'étape 6.

- [ ] **Step 6 : README.md.** En français, court :
  - ce qu'est Boréal ;
  - l'état (étapes 1–2) ;
  - l'installation sous **Windows** : copier `Boreal.vst3` dans `C:\Program Files\Common Files\VST3` pour Ableton, et `Boreal.clap` dans `C:\Program Files\Common Files\CLAP` pour SoundCraft ;
  - le conseil **ASIO** : dans Ableton, Préférences → Audio → Type de pilote ASIO, tampon de 64 ou 128 échantillons. Le pilote appartient à Ableton, le plugin n'a rien à régler ;
  - la calibration : éditer `%APPDATA%\Boreal\settings.toml` avec `cal_dbfs`, en attendant l'assistant de l'étape 3 ;
  - `boreal-render` ;
  - la licence ;
  - la mention « modèles inspirés de styles d'amplis, sans affiliation » ;
  - un lien vers `ASSETS.md`.

  Ni bannière ni captures avant l'étape 3.

- [ ] **Step 7 : Commit et pousser.** `git commit -m "boreal-render: renders, tuner and CPU bench; README"`, puis `git push`. Expected : la CI est verte, et les artefacts `boreal-windows` et `boreal-renders` sont téléchargeables pour que l'auteur charge le plugin et écoute.

---

## Ce qui vient après (plans séparés)

L'étape 3 (pipeline des images, fenêtre, barre du haut, pédalier, un ampli, VU, assistant de calibration, affichage de l'accordeur et accordages proposés) aura son propre plan, écrit une fois que l'auteur aura entendu les rendus de ce plan-ci. De même pour les étapes 4 à 10 de la spec §9.
