# Boréal : document de conception

*Plugin guitare VST3/CLAP en Rust. Version 1, 20 décembre 2026.*

## 1. L'intention

Boréal est un plugin guitare tout-en-un pour enregistrer dans un logiciel de musique : un pédalier qu'on réordonne, deux amplis, des cabinets avec micros, un rack d'effets, un accordeur et un chemin dédié à la guitare électro-acoustique.

C'est d'abord l'outil de son auteur, un guitariste qui joue surtout du métal, aussi du rock et de l'acoustique. Il enregistre dans **Ableton Live** (VST3) et dans **SoundCraft** (logiciel libre écrit en Rust, qui charge les plugins **CLAP**). C'est ensuite un projet public sur GitHub (`BigDaveP/boreal-vst`), à montrer et non à vendre.

Les groupes de référence fixent les priorités de son :

| Groupe | Ce qu'il demande au plugin |
|---|---|
| Metallica | Ampli high-gain américain à canaux (esprit Mesa Mark/Rectifier), boost devant, EQ graphique en « V » |
| Gojira | High-gain moderne serré, noise gate solide, whammy très présente, accordages bas |
| Lamb of God | High-gain style 5150, boost devant, gate très serré, cab 4x12 V30 |
| Tool | Ampli moderne mélangé à un britannique, phaser, flanger, delays synchronisés au tempo, octaver |
| Opeth | Clairs et acoustiques soignés (chorus, reverb), autant que le death metal |
| Green Day | Crunch britannique poussé (esprit Plexi modifié), médiums en avant |

**Réussir, c'est** : l'auteur ouvre Boréal dans Ableton, choisit un preset, et enregistre une prise qui sonne comme un disque sans aller chercher un autre plugin.

## 2. Objectifs, non-objectifs, anti-objectifs

**Objectifs**
- Sortir en **VST3 et CLAP** pour **Windows** (la machine de l'auteur, priorité absolue) et macOS, avec le même code.
- Des amplis dont les boutons réagissent comme de vrais amplis, et un emplacement pour charger des **captures NAM** (Neural Amp Modeler) de vrais amplis.
- Un pédalier qu'on **réordonne** en glissant les pédales.
- Un routage stéréo à **deux amplis** (Mono, Dual, Wet/Dry).
- Un **accordeur** précis au cent près, avec les accordages bas.
- Un chemin **électro-acoustique** qui ne passe pas par un ampli.
- Tout paramètre **automatisable** dans le logiciel et assignable en **MIDI learn** (wah et whammy à la pédale d'expression).
- Une interface fidèle au design system Boréal (section 6.4).
- Des **tests de son** automatiques, et des fichiers WAV rendus à partir de guitares directes (DI) pour que l'auteur écoute.

**Non-objectifs**
- Pas de version autonome (standalone) dans la v1 : les deux logiciels ciblés chargent le plugin.
- Pas d'AU (Logic) ni de Linux comme cible prioritaire. Linux compile en CI parce que c'est gratuit, sans plus.
- Pas de vente, de licence, de protection anticopie, de compte en ligne.
- Pas de bibliothèque de presets partagée en ligne.

**Anti-objectifs** (échecs même si tout « marche »)
- **Utiliser une marque** : aucun nom, logo ou façade copiés de Marshall, Mesa Boogie, Blackstar, Boss, etc. Les modèles portent des noms inventés (FORGE, Sovereign, EMBER…). Le repo est public.
- **Un son « numérique »** : aliasing audible, craquements quand on tourne un bouton, clics quand on réordonne le pédalier.
- **Un plugin qui fait planter le logiciel hôte** ou qui alloue de la mémoire dans le fil audio.
- **Une interface de logiciel générique** (cartes à bordures, texte partout) au lieu du matériel dessiné du design system.

## 3. Contraintes

- **Langage et framework** : Rust, avec **nice-plug**, la suite communautaire de nih-plug ([Codeberg BillyDM/nih-plug](https://codeberg.org/BillyDM/nih-plug), crate `nice-plug`). L'original est en maintenance seulement.
- **Licence** : les liaisons VST3 de nice-plug sont sous **GPLv3**, donc le projet entier est **GPLv3**. Ça convient à un repo public.
- **Captures NAM** : lues avec la crate **`nam-rs`** (MIT, pur Rust, sans allocation dans le fil audio, WaveNet et LSTM).
- **Pas de matériel ici** : le développement se fait dans un conteneur Linux sans carte son ni oreilles. Tout ce qui touche au son doit se vérifier par des tests et des rendus WAV ; l'auteur écoute et juge.
- **Temps réel** : pas d'allocation, de verrou bloquant ni d'entrée/sortie dans le fil audio.
- **Fréquences d'échantillonnage** : 44,1 à 192 kHz ; tailles de bloc de 16 à 2048.
- **Windows et ASIO** : l'auteur travaille sur Windows et enregistre en **ASIO** dans Ableton. Le pilote audio (ASIO, WASAPI) appartient au logiciel hôte, pas au plugin : un VST3 ou CLAP fonctionne avec n'importe quel pilote choisi dans Ableton. Ce que l'ASIO exige du plugin, c'est de tenir les **petits tampons** qu'il permet (32 ou 64 échantillons) sans décrochage : c'est un critère de test (section 7). SoundCraft, lui, passe par WASAPI sous Windows selon sa documentation ; ce n'est pas du ressort du plugin.
- **Réponses impulsionnelles (IR) de cabinets** : seulement des IR dont la licence permet la redistribution dans un repo public (CC0, CC-BY ou faites par nous). On peut aussi charger ses propres IR.

## 4. Approches considérées

### 4.1 Comment modéliser les amplis
- **A. Modèles programmés** : on recrée les étages (préampli à lampes, égaliseur passif, étage de puissance, sag). Tous les boutons réagissent, c'est léger. Ça sonne « bon plugin » plus que « vrai ampli dans la pièce ».
- **B. Captures NAM seulement** : le plus réaliste, des milliers de captures gratuites, mais chaque capture fige un réglage : les boutons ne réagissent pas comme sur l'ampli.
- **C. Les deux** : les modèles programmés comme base, plus un emplacement « Capture » qui charge un fichier `.nam` à la place du préampli.

**Choix : C** (décision de Claude, non contestée par l'auteur). Avec Gojira et Lamb of God comme références, les captures valent la peine ; les modèles programmés donnent des boutons vivants et un plugin utilisable sans télécharger quoi que ce soit.

### 4.2 Framework
- **nice-plug (Rust)** : VST3 et CLAP depuis le même code, Rust comme le souhaitait l'auteur, GPLv3.
- **JUCE (C++)** : le standard de l'industrie, mais C++ et licence commerciale ou GPL.
- **truce (Rust)** : plus jeune, moins éprouvé.

**Choix : nice-plug** (décision de Claude).

### 4.3 Interface
- **egui** avec des images pré-rendues : on dessine le matériel une fois (SVG → PNG), et l'interface affiche des images. Les knobs sont des bandes de 128 images (*filmstrips*), pour que l'éclairage reste fixe quand ils tournent. C'est la technique des plugins commerciaux.
- **VIZIA** (retained, styles CSS) : plus « application », moins adapté à du matériel photoréaliste.
- **Dessin vectoriel en direct** : coûteux à chaque image, et difficile d'obtenir les matières (tolex, brossé, chrome).

**Choix : egui + images pré-rendues** (décision de Claude), via l'adaptateur `nice-plug-egui`.

## 5. Le son

### 5.1 La chaîne du signal

```
Entrée ─ calibration ─┬─ Accordeur (écoute seulement)
                      │
              [mode Électrique]                         [mode Acoustique]
                      │                                         │
        Pédalier (ordre libre, 8 emplacements)          Chaîne acoustique (5.6)
                      │                                         │
                   SPLIT (Mono / Dual / Wet-Dry)                │
                 ┌────┴────┐                                    │
              Ampli A    Ampli B                                │
              Cab A      Cab B                                  │
                 └────┬────┘                                    │
                Rack : BLEND → EQ → modulation → DRIFT (delay) → VAULT (reverb) → looper
                      │
                    Sortie (volume général, VU)
```

- **Calibration d'entrée** : un réglage « niveau de ta carte son » (dBFS pour un coup de médiator fort), pour que le gain des amplis réagisse comme avec une vraie guitare. Un assistant mesure 5 secondes de jeu et propose la valeur. Elle décrit la machine, pas le son : elle est **globale**, dans un fichier de réglages de l'utilisateur, et un preset ne l'écrase jamais. Les presets de départ sont réglés pour une calibration de référence (−12 dBFS en crête). *(Décision de Claude.)*
- Le **mode** (Électrique / Acoustique) est un choix du preset.

### 5.2 Le pédalier

Le pédalier a **huit emplacements**. On y pose jusqu'à huit pédales choisies parmi les onze types ci-dessous ; chaque type existe **une seule fois** dans la v1 (pas deux EMBER). Tous les types ont leurs paramètres en permanence, posés ou non, ce qui garde des paramètres fixes et automatisables ; une pédale absente du pédalier ne fait rien. Quelles pédales sont posées, et dans quel **ordre**, est un état du preset, pas un paramètre automatisable ; réordonner se fait sans clic (fondu court sur le changement).

Le pédalier est **mono**, comme un vrai pédalier devant un ampli ; la largeur stéréo vient des deux amplis, de DRIFT et de VAULT. *(Décisions de Claude.)*

| Nom | Rôle | Esprit | Boutons principaux |
|---|---|---|---|
| CLAMP | Noise gate | Gate rapide et serré pour le métal (style ISP Decimator, sans le nom) | THRESH, DECAY |
| (à nommer) | Compresseur | Compresseur de pédale (clairs, Opeth, Green Day) | SUSTAIN, ATTACK, LEVEL |
| EMBER | Overdrive / boost | Esprit Tube Screamer : coupe les graves, pousse les médiums | DRIVE, TONE, LEVEL |
| ANVIL | Distorsion métal | Distorsion épaisse à EQ actif | GAIN, LEVEL, LOW, HIGH, TIGHT, MID+ |
| (à nommer) | Fuzz | Fuzz à silicium | FUZZ, TONE, LEVEL |
| HOWL | Wah | Wah à inductance, course réglable | pédale, Q, plage |
| WARP | Whammy | Transposition ±2 octaves, harmonies, glissements à la pédale | intervalle, pédale, mix |
| (à nommer) | Octaver | Octave basse et haute, monophonique (Tool) | SUB, UP, DRY |
| (à nommer) | Chorus | Chorus analogique (clairs Opeth) | RATE, DEPTH, MIX |
| (à nommer) | Phaser | Phaser 4/8 étages (Tool) | RATE, DEPTH, FEEDBACK |
| (à nommer) | Flanger | Flanger à bande (Tool) | RATE, DEPTH, FEEDBACK |

Les modulations, delays et reverbs ont une **synchro au tempo** de l'hôte.

*CLAMP a changé : il agit maintenant pendant le jeu, avant les pédales et après le baffle. Voir `2026-12-22-boreal-accordeur-fenetre-gate-design.md`, §5.*

### 5.3 Les amplis

Deux amplis à l'écran (A et B). Chacun charge **un modèle** ou **une capture NAM**.

| Modèle | Esprit | Pour | Façade (design system) |
|---|---|---|---|
| **FORGE** | High-gain américain à 3 canaux (Mesa Mark / Rectifier) | Metallica, Gojira, Lamb of God | Plaque diamantée, logo chromé, EQ graphique 5 bandes |
| **Sovereign** | Britannique, du Plexi au JCM poussé | Green Day, rock, crunch | Panneau or, grille sel et poivre, logo script |
| (v1.1) | High-gain moderne style 5150 | Lamb of God | à dessiner |
| (v1.1) | Clair américain | Opeth, clairs | à dessiner |
| (v1.1) | Moderne allemand | Tool | à dessiner |

Chaque modèle programmé a : étages de préampli à lampes (saturation asymétrique, couplage, filtres entre étages), égaliseur passif (Bass/Mid/Treble interdépendants comme un tone stack), étage de puissance avec **Presence/Resonance** et **sag** d'alimentation. Les étages non linéaires sont **suréchantillonnés** (au moins 4x) pour éviter l'aliasing.

**Paramètres des amplis** *(décision de Claude)* : chaque emplacement (A et B) porte les paramètres de **tous** les modèles, chacun sous son propre nom (`a_forge_gain`, `b_sovereign_presence`…), plus un jeu pour la capture NAM. Le modèle choisi est un paramètre automatisable par emplacement. Ajouter un modèle en v1.1 ajoute des paramètres sans changer ceux qui existent, donc l'automation des projets déjà enregistrés reste valide. FORGE a trois canaux avec **chacun ses propres** Gain, Bass, Mid, Treble, Presence et Master, comme sur les vrais amplis à canaux ; le canal est automatisable ; l'EQ graphique 5 bandes et Resonance sont communs aux canaux.

**Capture NAM** : on charge un `.nam`, il remplace le préampli et l'étage de puissance ; il reste un gain d'entrée, un EQ Bass/Mid/Treble/Presence après la capture et le volume. L'état garde le **chemin et l'empreinte** du fichier, pas le fichier lui-même. Le plugin cherche d'abord le chemin, puis l'empreinte dans un dossier « Bibliothèque Boréal », et affiche clairement une capture introuvable. *(Décision de Claude : les projets restent légers.)* Même règle pour les IR personnelles.

*Les trois amplis suivants (RAMPART, REGENT, SOVEREIGN), leurs paramètres et les presets de départ sont décrits dans `2026-12-22-boreal-trois-amplis-design.md`, à approuver.*

### 5.4 Cabinets et micros

- Chaque ampli a son cabinet : **4x12 V30**, **4x12 Greenback**, **2x12**, **1x12** dans la v1, plus **charger sa propre IR** (`.wav`).
- Le **micro se déplace** sur le haut-parleur (comme sur la maquette). La position mélange des IR prises à plusieurs endroits (centre, mi-chemin, bord) et à deux distances ; pas de knob de position.
- Deux types de micros dans la v1 : dynamique et ruban.
- **Si les IR libres ne couvrent pas cette grille** *(décision de Claude)* : on réduit la grille à ce qui existe (au minimum trois positions, une distance, un micro dynamique), et le déplacement du micro mélange ce qu'on a. Pas d'IR synthétiques pour les cabinets : elles sonnent faux. On préfère moins de cabinets bien faits que quatre approximatifs.
- Convolution par blocs partitionnés, sans latence ajoutée.

### 5.5 Le routage stéréo (SPLIT et BLEND)

- **Mono** : un seul ampli (A), sortie mono dupliquée sur les deux canaux.
- **Dual** : le même signal vers A et B, A à gauche et B à droite par défaut (le son classique du métal à double piste).
- **Wet/Dry** : A reçoit les effets du rack, B reste sec.
- **BLEND** (première unité du rack) : niveau et panoramique de chaque ampli, **inversion de phase** sur B, et un petit délai (0 à 2 ms) sur B pour corriger les phases entre les deux cabinets.

### 5.6 Le chemin électro-acoustique

La guitare de l'auteur est une **Taylor 294ce**, à capteur **piezo** Taylor (Expression System, derrière ou sous le sillet selon l'année) avec préampli actif. Un piezo branché dans un ampli guitare sonne « plastique ». En mode Acoustique, le signal ne passe ni par le pédalier électrique ni par les amplis :

1. **Préampli acoustique** : impédance simulée, gain, filtre passe-haut.
2. **Simulation de caisse** : une IR qui transforme le son piezo en son de guitare micro (corps, table), pensée pour une Grand Symphony en épicéa. Plus tard, l'auteur pourra enregistrer sa Taylor en même temps par le piezo et par un micro, et un outil de `boreal-render` en tirera une IR sur mesure de **sa** guitare.
3. **Anti-larsen** : un filtre coupe-bande qu'on accorde sur la fréquence qui siffle, et un bouton phase.
4. **EQ 3 bandes** et **compresseur** doux.
5. Puis le **rack** habituel (chorus, delay, reverb).

### 5.7 Le rack

Dans l'ordre : **BLEND** (5.5), **EQ graphique 7 bandes** (le « V » de Metallica), **DRIFT** (delay stéréo, synchro au tempo, filtre dans la répétition), **VAULT** (reverb stéréo, avec un mode SHIMMER), **looper**.

- **Looper** : enregistrement, superposition, lecture, annulation de la dernière couche, synchro optionnelle au tempo. Il vit dans le plugin (pas sauvegardé dans le preset).

### 5.8 L'accordeur

- Détection de hauteur (algorithme YIN ou MPM), **précision ±1 cent** de 30 Hz (Si grave d'une 7 cordes en drop) à 1,3 kHz.
- Accordages proposés : Standard, Drop D, Drop C, Drop B, Drop A, demi-ton et ton plus bas, Open D ; La de référence réglable (432–446 Hz).
- **Coupe le son** quand il est ouvert (comme une vraie pédale d'accordeur), raccourci `T`.
- Aiguille avec la même inertie que les VU (section 6.4), plus lente et sans dépassement.

*L'accordeur est maintenant toujours en marche et affiché en direct, et il nomme toujours la vraie note. Voir `2026-12-22-boreal-accordeur-fenetre-gate-design.md`, §3.*

### 5.9 Presets et comparaison

- Presets de départ couvrant les six groupes (noms descriptifs, jamais de nom de groupe ni de marque, par exemple « 07 DROP C CHUG »).
- **A/B** : deux réglages complets en mémoire, on bascule pour comparer.
- Sauvegarde dans l'état du plugin (le projet Ableton garde tout) et en fichiers presets importables.

## 6. Architecture logicielle

### 6.1 Organisation du dépôt (espace de travail Cargo)

| Crate | Rôle |
|---|---|
| `boreal-dsp` | Tout le traitement audio, **sans dépendance au framework de plugin**. Testable seul. |
| `boreal-plugin` | Le plugin nice-plug : paramètres, état, presets, routage, lien avec le DSP. |
| `boreal-gui` | L'interface egui : textures, widgets de matériel, glisser-déposer. |
| `boreal-render` | Outil en ligne de commande : passe un fichier DI dans un preset et écrit un WAV. Sert aux tests et aux écoutes. |
| `xtask` | Empaquetage (`.vst3`, `.clap`) et génération des images du design system. |

### 6.2 Règles temps réel
- Tout ce que le fil audio utilise est alloué à l'avance (y compris les deux amplis, les IR et les tampons du looper).
- Les changements lourds (charger une capture NAM, une IR, changer de modèle) se préparent hors du fil audio puis s'échangent par un message sans verrou, avec un fondu enchaîné.
- Les paramètres sont lissés pour éviter les craquements.
- Les dénormaux sont désactivés dans le fil audio.
- **Latence** *(décision de Claude)* : l'auteur joue à travers le plugin en enregistrant, donc la latence s'entend. Sans WARP, le plugin ajoute **au plus 1 ms** : le suréchantillonnage utilise des filtres à phase minimale (pas de phase linéaire). Cette latence fixe est déclarée à l'hôte et ne change jamais. WARP ajoute au plus 10 ms quand elle est engagée, comme une vraie whammy ; cette latence-là n'est pas déclarée, pour ne pas faire recalculer la compensation de l'hôte à chaque engagement.

### 6.3 Paramètres
- Chaque pédale, chaque ampli et chaque unité du rack a ses paramètres fixes, tous automatisables. A et B ont chacun leur jeu complet de paramètres d'ampli et de cabinet.
- L'ordre du pédalier, le mode, le routage, les fichiers chargés (NAM, IR) et le preset A/B sont dans l'**état** du plugin, pas dans les paramètres.
- **MIDI learn** : clic droit sur un contrôle → « Assigner », puis bouger un contrôleur MIDI.

### 6.4 Interface

*La disposition de la fenêtre a changé (pédalier plus gros, pas de rack pour l'instant, accordeur en direct dans la barre du haut). Voir `2026-12-22-boreal-accordeur-fenetre-gate-design.md`, §4.*

- La source des images est le **design system Boréal** : https://claude.ai/artifact/CTc2W5WMMK3NojeYjb1ULa (logo final : la plaque émaillée et son icône à l'épinette). Les dessins y sont générés en SVG par des scripts Python ; ces scripts entrent dans le dépôt (`tools/art/`) à l'étape 1, et produisent des PNG (rendu 1x et 2x) puis les *filmstrips* des knobs.
- Les scripts couvrent : la plaque et l'icône, CLAMP, EMBER, ANVIL, WARP, HOWL, SPLIT, FORGE, Sovereign, les cabinets et micros, le rack (BLEND, DRIFT, VAULT), l'afficheur VFD, les VU, l'accordeur, les câbles et fiches. **À dessiner dans le même style** : les pédales encore à nommer, l'EQ 7 bandes, le looper, la vue acoustique et les amplis v1.1. Chaque nouveau dessin passe par l'auteur avant d'entrer dans l'interface.
- Fenêtre de 1200 × 870 par défaut, redimensionnable par paliers (75 %, 100 %, 125 %, 150 %).
- Trois zones : **Floor** (pédalier vu de dessus, câbles, SPLIT), **Stage** (amplis de face, cabinets, micros déplaçables), **Rack**. La barre du haut contient la plaque du logo, l'afficheur VFD du preset, A/B, l'accordeur, le looper, les VU IN/OUT, le volume et les réglages.
- Les valeurs n'apparaissent que pendant le geste, dans une bulle. Knob : glisser vertical, **Maj** pour le réglage fin, **double-clic** pour la valeur par défaut.
- Les **VU** ont la balistique d'une vraie aiguille : ressort amorti, ωn = 16,7 rad/s, ζ = 0,8 (environ 300 ms pour monter, 1,5 % de dépassement). « Réduire les animations » du système : les aiguilles sautent à leur valeur.

## 7. Qualité et tests

**Tests automatiques** (dans `boreal-dsp`, sans hôte) :
- Accordeur : sinus et vraies notes de guitare de 30 Hz à 1,3 kHz → erreur ≤ 1 cent.
- Aucun NaN, infini ou dénormal sur bruit, silence, impulsions et sinus pleine échelle, pour chaque pédale, ampli et unité, à toutes les fréquences d'échantillonnage.
- Aliasing : un sinus aigu dans l'ampli au gain maximum ; les fréquences repliées restent sous −60 dB par rapport à la fondamentale.
- Pas de clic : changer un paramètre, réordonner, changer de modèle ou basculer A/B pendant la lecture ne crée pas de saut d'échantillon au-dessus d'un seuil.
- Sorties identiques en bloc de 16 et de 2048 (le traitement ne dépend pas de la taille de bloc).
- NAM : sortie de `nam-rs` comparée à une sortie de référence pour un fichier d'exemple.
- Budget CPU : Dual avec deux amplis, deux cabs, pédalier plein et rack plein, à 48 kHz et blocs de **64** (un réglage ASIO courant) : moins de 25 % d'un cœur sur la machine Windows de CI (mesuré, publié dans le rapport de CI). Le même rendu en blocs de 32 ne doit jamais dépasser le temps réel.

**Écoutes** : `boreal-render` passe un jeu de guitares DI (enregistrements libres de droits, et ceux de l'auteur s'il en fournit) dans chaque preset de départ. Les WAV sont joints aux étapes pour que l'auteur écoute et juge. C'est son oreille qui valide le son.

**Validation des plugins** : `clap-validator` pour le CLAP, le validateur VST3 de Steinberg pour le VST3, en CI.

## 8. Livraison

- **GitHub Actions** : compilation, tests et validateurs sur Windows (en premier), macOS (universel Intel + Apple Silicon) et Linux à chaque push ; les `.vst3` et `.clap` sont joints comme artefacts, et à chaque version publiée.
- **macOS** : les binaires ne sont pas signés par Apple (pas de compte développeur payant). Le README explique comment autoriser le plugin.
- **README public** : la bannière, des captures, la liste des modèles, l'installation dans Ableton (dossier VST3 de Windows, réglage ASIO conseillé) et SoundCraft (dossier CLAP), la licence GPLv3, et une note claire que les modèles sont inspirés de styles d'amplis, sans affiliation.

## 9. Ordre de construction

Chaque étape finit par quelque chose que l'auteur peut charger dans Ableton et entendre.

1. **Squelette** : espace de travail, plugin vide qui passe le son en VST3 et CLAP, CI sur trois systèmes, validateurs.
2. **Premier son** : calibration d'entrée, accordeur, FORGE, un cabinet 4x12 V30, CLAMP et EMBER. Premiers rendus WAV.
3. **Interface de base** : pipeline des images, fenêtre, barre du haut, pédalier, un ampli, VU.
4. **Le reste du pédalier** et le réordonnancement.
5. **Sovereign**, les autres cabinets, les micros déplaçables, SPLIT et BLEND.
6. **Le rack** : EQ 7 bandes, modulation, DRIFT, VAULT, looper.
7. **WARP** (whammy) et **HOWL** (wah), MIDI learn.
8. **Le chemin acoustique**.
9. **Captures NAM**.
10. **Presets de départ**, A/B, README public, première version publiée.

Les amplis de la v1.1 viennent après.

## 10. Ce qui est laissé au constructeur

- Les algorithmes précis (modèle de lampe, tone stack, pitch shifter de la whammy, reverb, détection de hauteur), tant qu'ils passent les tests de la section 7.
- Le facteur de suréchantillonnage par étage.
- Les noms des pédales encore « à nommer », dans l'esprit des autres (un mot anglais court, en majuscules sérigraphiées).
- La source des IR et des DI, si la licence permet la redistribution.
- Le format des fichiers presets.
- La découpe en modules à l'intérieur de chaque crate.
