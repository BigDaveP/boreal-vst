# Boréal

Boréal est un simulateur d'ampli et de pédales pour guitare électrique, en
plugin **VST3** et **CLAP**. On branche sa guitare dans la carte son, on met
Boréal sur la piste, et ça sonne.

La chaîne, toute en mono (la sortie est stéréo, le même signal des deux
côtés) :

```text
entrée → calibration → CLAMP (noise gate) → EMBER (overdrive) → FORGE (ampli 3 canaux + EQ 5 bandes) → baffle 4x12 → sortie
                     └→ accordeur
```

Les modèles sont inspirés de styles d'amplis et de pédales, sans affiliation
avec aucun fabricant.

## État

Étapes 1 et 2 du projet : le squelette et le premier son.

- Ce qui marche : la calibration d'entrée, CLAMP, EMBER, FORGE et le baffle
  4x12 (une vraie réponse impulsionnelle, libre de droits).
- L'accordeur analyse le signal, mais n'a pas encore d'affichage : il
  arrive à l'étape 3. Pour l'instant, le paramètre « Tuner (mute) » ne fait
  que couper la sortie, et il est enregistré avec le projet.
  `boreal-render tune` montre les lectures.
- Latence ajoutée de 1 ms au plus, déclarée à l'hôte.
- Pas encore d'interface graphique : l'hôte affiche ses curseurs génériques.
  L'interface arrive à l'étape 3.

## Installation sous Windows

Téléchargez l'artefact `boreal-windows` de la dernière compilation réussie
(onglet **Actions** du dépôt GitHub), puis décompressez-le.

- **Ableton (VST3)** : copiez `Boreal.vst3` tel quel (c'est un dossier) dans
  `C:\Program Files\Common Files\VST3`. Dans Ableton, activez les dossiers
  système VST3 dans les préférences des plug-ins et relancez l'analyse.
- **SoundCraft (CLAP)** : copiez `Boreal.clap` dans
  `C:\Program Files\Common Files\CLAP`.

Il faut les droits d'administrateur pour écrire dans ces dossiers.

### Pilote audio : ASIO

Dans Ableton : **Préférences → Audio → Type de pilote : ASIO**, avec un
tampon de **64 ou 128 échantillons**. Le pilote appartient à Ableton : le
plugin n'a rien à régler de ce côté.

### Piste

Dans Ableton, choisissez une entrée **mono** pour la piste (« 1 » ou « 2 »,
celle où la guitare est branchée) : Boréal lit le canal 0 de son entrée.

## Calibration

Boréal ramène le niveau de votre carte son à sa référence interne : un coup
de médiator fort doit valoir −12 dBFS crête. En attendant l'assistant de
l'étape 3, on règle ça à la main dans
`%APPDATA%\Boreal\settings.toml` (créez le dossier et le fichier au besoin) :

```toml
# Crête d'un coup de médiator fort, en dBFS, telle que la carte son la
# reçoit (de -40 à 0). Par défaut : -12.
cal_dbfs = -12.0
```

Le séparateur décimal est un point : `-12.0` est juste, `-12,0` est une
erreur. Le fichier est lu quand une nouvelle instance du plugin est créée
(en l'insérant sur une piste ou en rouvrant le projet). Un fichier absent ou
illisible donne la valeur par défaut, −12. La calibration ne fait pas partie
des presets : elle décrit votre machine, pas le son.

## Compiler depuis les sources

Il faut [Rust](https://rustup.rs). La version du compilateur est fixée dans
`rust-toolchain.toml`. Depuis la racine du dépôt :

```sh
rustup toolchain install                    # la version fixée
cargo test --workspace --release            # les tests
cargo xtask bundle boreal-plugin --release  # les plugins
```

`Boreal.vst3` et `Boreal.clap` arrivent dans `target/bundled/`. Sous Linux,
installez d'abord les paquets listés dans `.github/workflows/ci.yml`.

## boreal-render

`boreal-render` fait passer des fichiers WAV dans la même chaîne que le
plugin, sans hôte. On l'utilise depuis la racine du dépôt :

```sh
# Rendre un fichier DI avec un réglage (WAV stéréo 24 bits)
cargo run -p boreal-render --release -- render --input di.wav --settings crates/boreal-render/settings/crunch.toml --output sortie.wav

# Tous les DI de assets/di × tous les réglages de crates/boreal-render/settings
cargo run -p boreal-render --release -- render-all --out renders

# L'accordeur sur un fichier : une ligne par demi-seconde
cargo run -p boreal-render --release -- tune --input assets/di/notes/E2.wav

# Mesure du CPU (temps de calcul / durée audio)
cargo run -p boreal-render --release -- bench --block 32 --seconds 20
```

Les réglages de départ sont `clean`, `crunch` et `metal`, dans
`crates/boreal-render/settings/`. `render-all` calibre chaque fichier sur sa
propre crête, comme le fera l'assistant de calibration ; avec `render`,
`--cal <dBFS>` remplace le `cal_dbfs` du réglage. La CI Windows publie les
rendus dans l'artefact `boreal-renders`, prêts à écouter.

## Licence

GPL-3.0-or-later (voir [LICENSE](LICENSE)), en attendant le choix final de
l'auteur.

Les réponses impulsionnelles et les enregistrements de guitare DI viennent
de sources libres (IR de jesterdyne, notes de FreePats) ; leurs sources et
licences sont dans [ASSETS.md](ASSETS.md).
