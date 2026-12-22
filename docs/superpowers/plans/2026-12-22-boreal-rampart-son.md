# Socle des amplis et son de RAMPART : plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** RAMPART sonne dans `boreal-render`, FORGE ne bouge pas, et l'auteur a de quoi comparer.

**Architecture:** Les constantes de `PowerAmp` deviennent une `PowerVoice` dont le défaut est FORGE. `amp/cascade.rs` joue une liste d'étages décrits par des données ; `amp/rampart.rs` l'assemble avec l'égaliseur et la puissance. FORGE garde son code.

**Tech Stack:** Rust 1.100.1, `boreal-dsp`, `boreal-render`.

**Spec:** `docs/superpowers/specs/2026-12-22-boreal-trois-amplis-design.md` (§3, §4.1, §7). Façade, paramètres du plugin et presets ont leur plan après l'écoute de l'auteur.

## Global Constraints

- FORGE identique : sous −120 dB partout, à l'octet près sur la machine de travail.
- Latence de RAMPART = latence de FORGE à chaque fréquence.
- Aucune allocation dans `process` ; repliement sous −60 dB, tout à 10 compris.
- Aucun nom de marque, de groupe ou de chanson. Les prises de l'auteur et les captures restent hors du dépôt.

## Review Focus

- Changement de canal pendant une note : aucun clic (tâche 3).
- Bouton tourné pendant une note : aucun clic (tâche 3).
- Entrée très forte (0 dBFS) à tout à 10 : sortie bornée, sans NaN (tâche 3).
- Vieux fichier de réglages sans `model` : FORGE, même rendu (tâche 4).
- Changement d'ampli pendant une note : aucun clic, rien de l'ancien son au retour (tâche 4).

### Task 1 : Empreinte de FORGE

**Files:** Create `crates/boreal-dsp/tests/forge_fingerprint.rs`, `crates/boreal-dsp/tests/fixtures/forge_fingerprint.bin`.

- [ ] Test `forge_sounds_the_same` : canaux 1 à 3, GAIN 2, 5, 7, 10, EQ éteint et allumé (valeurs par défaut), 44,1, 48 et 96 kHz ; entrée `pluck` de 82,4 Hz à −12 dBFS, 0,5 s ; 64 échantillons régulièrement espacés par rendu ; écart absolu ≤ 1e-6. `BOREAL_BLESS=1` réécrit le fichier. Le test affiche aussi une somme FNV-1a de tous les échantillons.
- [ ] Bénir avant toute autre modification, noter la somme, relancer sans bénir : PASS. Commit.

### Task 2 : Blocs réglables

**Files:** Modify `amp/power.rs`, `amp/tonestack.rs`, `amp/mod.rs` ; Create `amp/cascade.rs` ; Test `tests/amp_blocks.rs`.

**Produces:**
- `PowerVoice { loop_gain, presence_hz, resonance_hz, sag_db, sag_knee, crossover: f64 }`, `PowerVoice::FORGE`, `PowerAmp::with_voice(PowerVoice)`. `crossover` : profondeur 0 à 1 de la perte de gain près de zéro, avant la boucle.
- `ToneStackValues::RAMPART` : 250 k, 1 M, 25 k, 47 k, 470 p, 22 n, 22 n.
- `Stage { shelf_hz, shelf_db, drive_db, bias, lp_hz: f32 }` et `Cascade::new(&'static [Stage])` avec `prepare(rate)`, `reset()`, `process(&mut [f32], gain: impl FnMut() -> f32)` ; le gain s'applique après le premier étage ; polarité de sortie toujours positive.

- [ ] Tests : `shelf_keeps_lows_at_its_floor` (−18 dB sous le plateau, 0 dB au-dessus, à 0,5 dB près), `cold_stage_clips_one_side_first`, `crossover_only_touches_quiet_signals`, `rampart_stack_matches_the_spec` (tableau §4.4, à 0,5 dB près).
- [ ] Implémenter, tout passe, même somme FNV pour FORGE. Commit.

### Task 3 : RAMPART

**Files:** Create `amp/rampart.rs`, `tests/rampart.rs` ; Modify `amp/mod.rs`.

**Produces:** `RampartSettings { lead: bool, rhythm_pre, rhythm_post, crunch: bool, bright: bool, lead_pre, lead_post, low, mid, high, resonance, presence }`, `Rampart: Mono` avec `new()` et `set(&RampartSettings)`.

- [ ] Tests, seuils du §7.3 : course du gain, repliement, clic (canal, boutons), propreté, blocs 16/2048, allocation, latence = FORGE, niveau par défaut à 1 dB de FORGE canal III après le cabinet, graves : la fin d'un palm mute dure au plus 10 % de plus que sur FORGE (mesuré : 4 à 8 %).
- [ ] Implémenter et régler les étages. Commit.

### Task 4 : Choix de l'ampli

**Files:** Create `amp/rack.rs`, `tests/amp_rack.rs` ; Modify `chain.rs`, `boreal-render/settings/`.

**Produces:** `AmpModel { Forge, Rampart }` (serde minuscule), `ChainSettings::model` et `::rampart` (`serde(default)`), `AmpRack: Mono` (fondu de 10 ms, un seul ampli tourne hors fondu).

- [ ] Tests : fichier sans `model` = FORGE à l'octet près ; changement sans clic ; processeur ≤ 1,5 fois FORGE (rapport, non bloquant).
- [ ] Implémenter ; ajouter `rampart.toml`. Suite complète de `boreal-dsp` et `boreal-render`, `fmt`, `clippy`. Commit.

### Task 5 : Écoute

- [ ] Comparer à une capture si elle est accessible (§7.2), hors dépôt.
- [ ] Extraits à volume égal pour l'auteur, dans le dossier du projet, jamais dans le dépôt.
