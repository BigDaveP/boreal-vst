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

Les étapes 1 à 3 du projet sont faites : le squelette, le premier son et
l'interface de base.

- Ce qui marche : la calibration d'entrée, l'accordeur TN-1, CLAMP, EMBER,
  FORGE, le baffle 4x12 (une vraie réponse impulsionnelle, libre de droits)
  et la fenêtre qui les montre.
- Ce qui n'y est pas encore : les autres pédales, le deuxième ampli, le rack
  d'effets et les presets.
- Latence ajoutée de 1 ms au plus, déclarée à l'hôte.
- Aucune version n'est encore publiée, et rien n'est encore signé.

## Installation

### Windows : l'installeur

L'installeur `Boreal-Setup-<version>.exe` est en français et en anglais. Il
met les plugins dans les dossiers standards et ajoute un désinstalleur. La
langue choisie au premier écran devient celle de l'interface.

Tant qu'aucune version n'est publiée, il se trouve dans les artefacts de la
CI :

1. Connectez-vous à GitHub et ouvrez l'onglet **Actions** du dépôt, puis
   **CI**.
2. Ouvrez la dernière exécution réussie et téléchargez l'artefact
   `boreal-windows-installer`. La CI ne tourne que sur les pull requests, sur
   `main` et à la demande, et GitHub efface les vieux artefacts : si vous
   n'en trouvez pas, [compilez depuis les sources](#compiler-depuis-les-sources).
3. Décompressez-le et lancez l'installeur. Il demande les droits
   d'administrateur. Fermez d'abord votre logiciel : s'il tient encore les
   plugins ouverts, l'installeur propose de le fermer.

Ces installeurs de développement ne sont **pas signés** : Windows affiche un
avertissement. Cliquez sur « Informations complémentaires », puis sur
« Exécuter quand même ». Les versions publiées seront signées quand la
signature sera en place (voir la
[politique de signature](#politique-de-signature-du-code--code-signing-policy)).

Relancez ensuite la recherche de plugins dans votre logiciel.

### Windows : à la main

Téléchargez l'artefact `boreal-windows` au même endroit, décompressez-le,
puis copiez :

- `Boreal.vst3` tel quel (c'est un dossier) dans
  `C:\Program Files\Common Files\VST3` ;
- `Boreal.clap` dans `C:\Program Files\Common Files\CLAP`.

Il faut les droits d'administrateur pour écrire dans ces dossiers.

### macOS et Linux

La CI publie aussi `boreal-macos` et `boreal-linux`, sans installeur. Le
plugin pour macOS n'est pas signé par Apple. Windows reste la cible
principale.

## Quel format pour quel logiciel

| Logiciel | VST3 | CLAP |
|---|:-:|:-:|
| Ableton Live | oui | |
| Bitwig | oui | oui |
| Cakewalk | oui | |
| Cubase | oui | |
| FL Studio | oui | oui |
| REAPER | oui | oui |
| SoundCraft | | oui |
| Studio One | oui | |

Ce tableau dit quels formats chaque logiciel sait charger, d'après la
documentation des éditeurs, décembre 2026. L'interface de
cette étape n'a été vérifiée que dans **REAPER 7.86**, en VST3 et en CLAP : la
version Linux, et la version Windows sous Wine. Elle n'a pas encore été
vérifiée dans les autres, ni sur un vrai Windows.

Dans Ableton, par exemple, activez les dossiers système VST3 dans les préférences des
plug-ins, puis relancez l'analyse.

### Pilote audio : ASIO

Sous Windows, choisissez le pilote **ASIO** de votre carte son dans les
préférences audio de votre logiciel, avec un tampon de **64 ou 128
échantillons**. Par exemple, dans Ableton : **Préférences → Audio → Type de
pilote : ASIO**. Le pilote appartient au logiciel, pas au plugin. En bas des
réglages, Boréal affiche la fréquence et la taille de bloc de l'hôte, et sa
propre latence.

### Piste

Branchez la guitare dans une entrée de la carte son, choisissez cette entrée
sur la piste, activez l'écoute (dans Ableton : **Monitor → In** ou **Auto**
avec la piste armée) et mettez Boréal sur la piste. Si l'entrée de la piste est
mono, il n'y a rien d'autre à faire. Si elle est stéréo, dites à Boréal où est
la guitare : réglages → **Entrée guitare** → **Gauche**, **Droite** ou **Somme**
(les deux mélangées).

## Interface

De haut en bas : la barre du haut, le pédalier (TN-1, CLAMP, EMBER), puis
FORGE et son baffle. Le bas de la fenêtre attend le rack.

| Geste | Effet |
|---|---|
| Glisser un bouton vers le haut ou le bas | tourne le bouton ; sa valeur s'affiche dessous |
| **Maj** en glissant | réglage dix fois plus fin |
| Double-clic sur un bouton | valeur par défaut |
| Molette sur un bouton | 1 % par cran |
| Clic sur le caoutchouc de CLAMP ou d'EMBER | allume ou éteint la pédale |
| **I**, **II**, **III** sur FORGE | choisit le canal ; les six grands boutons montrent ses réglages |
| Interrupteur **EQ** sur FORGE | allume l'égaliseur à curseurs |
| **T**, ou le diapason en haut | ouvre et ferme l'accordeur |
| Roue dentée en haut | ouvre les réglages |
| **Échap** | ferme l'accordeur ou les réglages |

Si une touche ne répond pas, cliquez d'abord dans la fenêtre de Boréal :
c'est l'hôte qui a le clavier.

Les VU-mètres montrent le niveau moyen à l'entrée et à la sortie. 0 VU vaut
−18 dBFS par défaut.

### Accordeur TN-1

Cliquez sur la pédale, sur le diapason, ou appuyez sur **T** : la TN-1 s'ouvre
en grand. Pour la fermer, refaites **T**, cliquez sur son caoutchouc ou à côté
d'elle.

- **MODE** passe au mode suivant. Il y en a 14, imprimés sous l'échelle :
  basse (♭3 à ♭0), guitare (♭6 à ♭0) et chromatique (♭2 à ♭0). Le chiffre des
  bémols dit de combien de demi-tons l'instrument est accordé plus bas. En
  guitare et en basse, l'afficheur donne la corde, jusqu'à 7 cordes à la
  guitare et 6 à la basse.
- **STREAM/CENT** change l'affichage. En CENT, une DEL vaut 5 cents. En
  STREAM, les DEL défilent tant que la note n'est pas juste. Tenez le bouton
  2 secondes pour la **haute luminosité**.
- **PITCH ▼ ▲** règle le La de référence, de 432 à 446 Hz.
- **OUTPUT** et **BYPASS** sont les deux sorties. Cliquez sur une prise pour y
  brancher le câble. Avec OUTPUT, le son est coupé pendant l'accordage. Avec
  BYPASS, on entend toujours la guitare.

### Réglages

La roue dentée ouvre le panneau : calibration de l'entrée, entrée guitare, La
de référence, niveau de 0 VU, taille de la fenêtre (75, 100, 125 ou 150 %) et
langue (français ou anglais). Chaque changement est enregistré tout de suite.
Tant que vous n'avez pas choisi de taille, la fenêtre s'ouvre à 100 %, ou à
75 % sous Windows si l'écran est trop petit.
Les réglages décrivent votre machine, pas le son : ils ne font pas partie du
projet de l'hôte.

## Calibration

Boréal ramène le niveau de votre carte son à sa référence interne : un coup
de médiator fort doit valoir −12 dBFS crête.

1. Réglez le gain de la carte son pour qu'elle ne sature pas.
2. Ouvrez les réglages. La barre **Entrée en direct** doit bouger quand vous
   jouez.
3. Cliquez sur **Mesurer 5 s** et jouez votre passage le plus fort.
4. Cliquez sur **Appliquer** pour garder la crête mesurée.

Si Boréal affiche « Aucun signal clair », vérifiez l'entrée guitare et
recommencez.

### Le fichier de réglages

Tout est enregistré dans `%APPDATA%\Boreal\settings.toml` (macOS :
`~/Library/Application Support/Boreal/settings.toml` ; Linux :
`~/.config/Boreal/settings.toml`). Vous pouvez aussi le modifier à la main,
plugin fermé :

```toml
# Crête d'un coup de médiator fort, en dBFS, telle que la carte son la
# reçoit (de -40 à 0). Par défaut : -12.
cal_dbfs = -12.0
```

Le séparateur décimal est un point : `-12.0` est juste, `-12,0` est une
erreur. Le fichier est lu quand une nouvelle instance du plugin est créée
(en l'insérant sur une piste ou en rouvrant le projet), puis chaque fois que sa
fenêtre s'ouvre. Toutes les instances partagent ce fichier : un changement fait
dans l'une arrive aux autres quand vous ouvrez leur fenêtre. À la création, un
fichier absent ou illisible donne les valeurs par défaut ; ensuite, il ne change
rien aux valeurs en place.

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

Pour construire l'installeur Windows, voir
[installer/README.md](installer/README.md).

### Les images

Les images de l'interface sont dessinées par les scripts de `tools/art/` et
générées par `cargo xtask art`. Elles sont versionnées : il n'en faut pas plus
pour compiler. Ne les modifiez pas à la main ; voir
[tools/art/README.md](tools/art/README.md).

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
propre crête, comme la calibration des réglages ; avec `render`,
`--cal <dBFS>` remplace le `cal_dbfs` du réglage. La CI Windows publie les
rendus dans l'artefact `boreal-renders`, prêts à écouter.

## Politique de signature du code / Code signing policy

*Pas encore en place : la demande à SignPath Foundation reste à faire, et
aucun fichier n'est signé aujourd'hui.*

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org)

- **Ce qui sera signé** : l'installeur Windows des versions publiées,
  construit par GitHub Actions à partir de ce dépôt. Les installeurs de
  développement ne le sont pas.
- **Rôles** : [BigDaveP](https://github.com/BigDaveP) est l'auteur, le
  relecteur et l'approbateur. Chaque signature est approuvée à la main.
- **Confidentialité** : Boréal ne transmet aucune donnée et ne se connecte à
  rien. Ses réglages restent dans un fichier sur votre ordinateur.

*In English: this policy is not active yet and nothing is signed today. Only
the Windows installer of published releases will be signed; it is built by
GitHub Actions from this repository. BigDaveP is the author, reviewer and
approver, and approves every signature by hand. Privacy: Boréal transfers no
data and connects to nothing.*

## Licence

GPL-3.0-or-later (voir [LICENSE](LICENSE)).

Les réponses impulsionnelles, les enregistrements de guitare DI et les polices
viennent de sources libres (IR de jesterdyne, notes de FreePats, Archivo) ;
leurs sources et licences sont dans [ASSETS.md](ASSETS.md).
