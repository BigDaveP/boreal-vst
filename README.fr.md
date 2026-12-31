# Boréal

**[Télécharger pour Windows](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Setup.exe)** · [Comment l'installer](#installation) · [English version](README.md)

![La fenêtre de Boréal](docs/images/window.webp)

Boréal est un simulateur d'ampli et de pédales pour guitare électrique, en
plugin **VST3** et **CLAP**, et en **application** qui joue sans logiciel de
musique. On branche sa guitare dans la carte son, on ouvre Boréal, et ça sonne.

La chaîne d'un nouveau projet, toute en mono (la sortie est stéréo, le même
signal des deux côtés) :

```text
entrée → calibration → CLAMP (noise gate) → EMBER (overdrive) → FORGE (ampli 3 canaux + EQ 5 bandes) → baffle 4x12 → CLAMP (suite) → sortie
                     └→ accordeur
```

CLAMP agit à deux endroits : avant EMBER et après le baffle. RIME (chorus),
WHORL (phaser) et WAKE (flanger) s'ajoutent au pédalier, normalement après le
baffle ; la sortie est alors en vraie stéréo. C'est le pédalier de départ :
l'ordre des pédales se change.

Les modèles sont inspirés de styles d'amplis et de pédales, sans affiliation
avec aucun fabricant.

## État

- Ce qui marche : la calibration d'entrée, l'accordeur TN-1 (toujours en
  marche), CLAMP, EMBER, RIME, WHORL, WAKE, le pédalier qu'on réorganise,
  les amplis FORGE, RAMPART, REGENT et SOVEREIGN (un clic sur le nom
  passe au suivant),
  le baffle 4x12 (une vraie réponse impulsionnelle, libre de droits) et son
  micro qu'on déplace, la boucle d'effets, les premiers
  presets (les flèches de la barre du haut), la fenêtre qui les
  montre, [L'atelier](#latelier) pour faire ses propres pédales, et
  l'[application](#lapplication).
- Ce qui n'y est pas encore : les autres pédales, le delay, la reverb et
  les presets qu'on enregistre soi-même.
- Latence ajoutée de 1 ms au plus, déclarée à l'hôte.
- C'est une première version, et rien n'est encore signé.

## Installation

### Windows : l'installeur

1. **[Téléchargez l'installeur](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Setup.exe)** et ouvrez-le. Il est en français et en
   anglais ; la langue choisie au premier écran devient celle de l'interface.
2. Si Windows affiche un avertissement, cliquez sur « Informations
   complémentaires », puis sur « Exécuter quand même » : l'installeur n'est pas
   encore signé (voir la
   [politique de signature](#politique-de-signature-du-code--code-signing-policy)).
3. Ouvrez **Boréal** dans le menu Démarrer pour jouer tout de suite.

L'installeur met l'application et les plugins en place, et ajoute un
désinstalleur. Il demande les droits d'administrateur. Fermez d'abord votre
logiciel de musique : s'il tient encore les plugins ouverts, l'installeur
propose de le fermer.

Relancez ensuite la recherche de plugins dans votre logiciel.

### Windows : à la main

Connectez-vous à GitHub, ouvrez une exécution réussie de la
[CI](https://github.com/BigDaveP/boreal-vst/actions/workflows/ci.yml) et
téléchargez l'artefact `boreal-windows`. Décompressez-le, puis copiez :

- `Boreal.vst3` tel quel (c'est un dossier) dans
  `C:\Program Files\Common Files\VST3` ;
- `Boreal.clap` dans `C:\Program Files\Common Files\CLAP`.

Il faut les droits d'administrateur pour écrire dans ces dossiers.

### macOS

Pour Apple Silicon et Intel, macOS 11 ou plus récent.

1. **[Téléchargez l'installeur](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Mac.pkg)** et ouvrez-le.
2. macOS le bloque, parce qu'il n'est pas encore signé par Apple. Ouvrez
   **Réglages Système**, puis **Confidentialité et sécurité**, descendez et
   cliquez sur **Ouvrir quand même**.
3. Ouvrez **Boreal** dans le dossier Applications pour jouer tout de suite, ou
   relancez la recherche de plugins dans votre logiciel. Quand macOS demande
   l'accès au micro, acceptez : c'est ainsi que Boréal entend la guitare.

Pour désinstaller, mettez à la corbeille `Boreal` (dossier Applications),
`/Library/Audio/Plug-Ins/VST3/Boreal.vst3` et
`/Library/Audio/Plug-Ins/CLAP/Boreal.clap`.

### Linux

Pour les processeurs Intel et AMD de 64 bits, avec glibc 2.35 ou plus récent.

- **Ubuntu 22.04, Debian 12, Mint 21 et plus récents** :
  [téléchargez le .deb](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Linux.deb), puis ouvrez-le, ou lancez
  `sudo apt install ./Boreal-Linux.deb`. Pour désinstaller :
  `sudo apt remove boreal`.
- **Autres distributions** :
  [téléchargez l'archive](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Linux.tar.gz),
  décompressez-la et lancez `./install.sh`. Tout va dans votre dossier
  personnel ; `./uninstall.sh` l'enlève.

Windows reste la cible principale.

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
l'étape 3 a été vérifiée dans **REAPER 7.86**, en VST3 et en CLAP : la
version Linux, et la version Windows sous Wine. Depuis, l'accordeur en direct,
la nouvelle disposition de la fenêtre et le nouveau CLAMP n'ont pas été
revérifiés dans un hôte.

Dans Ableton, par exemple, activez les dossiers système VST3 dans les préférences des
plug-ins, puis relancez l'analyse.

### Pilote audio : ASIO

Sous Windows, choisissez le pilote **ASIO** de votre carte son dans les
préférences audio de votre logiciel, avec un tampon de **64 ou 128
échantillons**. Par exemple, dans Ableton : **Préférences → Audio → Type de
pilote : ASIO**. Le pilote appartient au logiciel, pas au plugin. En bas des
réglages, Boréal affiche la fréquence et la taille de bloc de l'hôte, et sa
propre latence.

L'application a son propre choix de pilote : voir
[plus bas](#lapplication).

### Piste

Branchez la guitare dans une entrée de la carte son, choisissez cette entrée
sur la piste, activez l'écoute (dans Ableton : **Monitor → In** ou **Auto**
avec la piste armée) et mettez Boréal sur la piste. Si l'entrée de la piste est
mono, il n'y a rien d'autre à faire. Si elle est stéréo, dites à Boréal où est
la guitare : réglages → **Entrée guitare** → **Gauche**, **Droite** ou **Somme**
(les deux mélangées).

## Interface

De haut en bas : la barre du haut, avec l'accordeur en direct ; le pédalier
(TN-1, CLAMP, EMBER au départ) en grandes pédales ; puis le baffle, à gauche,
et l'ampli. Les pédales rapetissent quand il y en a plus, et se mettent sur deux
rangées, une avant l'ampli et une après, si elles y sont plus grandes.

| Geste | Effet |
|---|---|
| Glisser un bouton vers le haut ou le bas | tourne le bouton ; sa valeur s'affiche dessous |
| **Maj** en glissant | réglage dix fois plus fin |
| Double-clic sur un bouton | valeur par défaut |
| Molette sur un bouton | 1 % par cran |
| Clic sur le caoutchouc ou l'interrupteur d'une pédale | allume ou éteint la pédale |
| Glisser une pédale | la change de place, aussi de l'autre côté de l'ampli (la TN-1 reste première) |
| **Ajouter une pédale** | ouvre le sélecteur |
| **I**, **II**, **III** sur FORGE | choisit le canal ; les six grands boutons montrent ses réglages |
| Clic sur le nom de l'ampli | passe à l'ampli suivant |
| Interrupteur **EQ** sur FORGE et REGENT | allume l'égaliseur à curseurs |
| Clic sur **BRIGHT**, **SHIFT** ou **DEEP** sur REGENT | tire ou repousse le bouton au-dessus |
| Clic sur l'entrée **I** ou **II** de SOVEREIGN | y branche la guitare : **I** a plus de gain, **II** est plus claire et plus pleine |
| Glisser le micro | le déplace devant le baffle ; un double-clic le remet en place |
| Molette sur le baffle, ou **Maj** en glissant le micro | approche ou éloigne le micro |
| **Boucle de l'ampli** / **Après le micro** | où se branchent les pédales d'après l'ampli |
| Flèches de la barre du haut | changent de preset |
| **T**, le diapason ou l'afficheur de note en haut | ouvre et ferme l'accordeur |
| Clic n'importe où sur la petite TN-1 | ouvre l'accordeur |
| Roue dentée en haut | ouvre les réglages |
| **Échap** | repose la pédale tenue, vide la recherche, puis ferme l'accordeur, les réglages ou le sélecteur |

Si une touche ne répond pas, cliquez d'abord dans la fenêtre de Boréal :
c'est l'hôte qui a le clavier.

Les VU-mètres montrent le niveau moyen à l'entrée et à la sortie. 0 VU vaut
−18 dBFS par défaut.

### Sélecteur de pédales

Toute la chaîne reste visible en haut. En dessous : les catégories, les
pédales sur leurs tablettes et, à droite, la pédale choisie en gros.

- Une pédale choisie s'entend tout de suite dans la chaîne, sans être
  enregistrée. **Avec** et **Sans** comparent. **Garder sur le pédalier**
  l'enregistre ; fermer sans garder la retire.
- On peut aussi glisser une pédale d'une tablette jusqu'à sa place dans la
  chaîne, ou de la chaîne vers les tablettes pour la retirer.
- La recherche prend le nom ou la sorte de pédale. L'étoile ajoute aux
  favorites, communes à tous les projets.

### L'atelier

**L'atelier**, à côté d'**Ajouter une pédale**, sert à faire ses pédales. On
part d'un boîtier vide ou d'une pédale de Boréal, et on change son circuit
pendant qu'on joue.

- Un clic sur une pièce ouvre ses réglages : sa courbe, ses valeurs, et le
  bouton de la façade qui la tourne. **+** en ajoute une sur le fil ; on la
  glisse pour la déplacer.
- **Écouter sans** saute la pièce. **Ctrl+Z** et **Ctrl+Maj+Z** défont et
  refont.
- **Nom et apparence** change le nom, la sorte, la couleur et les boutons.
- **Mettre sur le pédalier** la branche dans la chaîne. Huit pédales de
  L'atelier jouent à la fois. Le projet en garde une copie : il sonne pareil
  sur un autre ordinateur, même si la pédale change ou disparaît ensuite.

Les pédales sont enregistrées à mesure dans le dossier `atelier`, à côté du
[fichier de réglages](#le-fichier-de-réglages).

L'onglet **Marketplace** montre les pédales publiées par d'autres musiciens, et
celles de Boréal :

- Un clic sur une pédale et on la joue. **Ajouter à mes pédales** la garde ;
  changer son circuit aussi, mais pas tourner ses boutons.
- Sa fiche dit qui l'a faite, d'où elle vient et ce qu'on peut faire de sa
  propre version.

**Publier**, sous **Nom et apparence**, envoie une pédale au marketplace. Il
faut un nom, une couleur et une phrase qui dit comment elle sonne. Le serveur
de Boréal la mesure et dit quoi corriger, puis quelqu'un l'écoute et répond en
sept jours au plus. La réponse s'affiche sur la même page. Une copie garde la
règle de la pédale d'où elle vient. Pour retirer une pédale déjà publiée, passe
par le site.

Deux liens avec L'atelier du site, au choix :

- **Ton compte** : tape le code que donne « Ajouter un appareil » sur le site,
  et les mêmes pédales sont aux deux endroits.
- **Établi du site** : colle la clé d'un établi, et la pédale change ici, sur
  le site et chez l'assistant IA qui y travaille, en même temps.

Sans code ni clé, rien ne quitte l'ordinateur : le marketplace ne fait que lire
la liste des pédales.

### Accordeur TN-1

L'accordeur est toujours en marche. Pendant que vous jouez, deux endroits
montrent la note, sans rien ouvrir et sans couper le son :

- **l'afficheur en haut** donne la note et son octave (`D2`, `F#3`) et l'écart
  sur 15 segments : vert au centre quand la note est juste, ambre près, rouge
  loin ;
- **la petite TN-1** du pédalier s'allume comme la grande.

Quand il n'y a plus de note claire, la dernière reste affichée 1 seconde. Puis
l'afficheur montre `--` et la petite pédale s'éteint.

Une note s'affiche quand elle est tenue environ un à deux dixièmes de seconde.
En jeu rapide, certaines notes n'apparaissent pas.

L'accordeur affiche toujours la vraie note, en lettre, avec `#` pour les
altérations (un mi bémol s'écrit `D#`). En modes guitare et basse, il vise la
corde la plus proche de l'accordage choisi : il montre la lettre de cette
corde et l'écart par rapport à elle.

Pour ouvrir la TN-1 en grand, cliquez n'importe où sur la petite TN-1, sur le
diapason, sur l'afficheur en haut, ou appuyez sur **T**. Pour la fermer,
refaites **T**, cliquez sur son caoutchouc ou à côté d'elle.

- **MODE** passe au mode suivant. Il y en a 12 : basse (♭3 à ♭0), guitare
  (♭6 à ♭0) et chromatique (♭0). Le chiffre des bémols dit de combien de
  demi-tons l'instrument est accordé plus bas. La guitare va jusqu'à 7 cordes
  et la basse jusqu'à 6. Les positions chromatiques ♭2 et ♭1 restent imprimées
  sur la pédale, mais MODE les saute.
- **STREAM/CENT** change l'affichage des DEL. En CENT, une DEL vaut 5 cents.
  En STREAM, les DEL défilent tant que la note n'est pas juste. Tenez le bouton
  2 secondes pour la **haute luminosité**.
- **PITCH ▼ ▲** règle le La de référence, de 432 à 446 Hz.
- **OUTPUT** et **BYPASS** sont les deux sorties. Cliquez sur une prise pour y
  brancher le câble. Avec OUTPUT, le son est coupé tant que la TN-1 est
  ouverte. Avec BYPASS, on entend toujours la guitare.

Après cette mise à jour, l'accordeur revient une fois au mode chromatique.
Rechoisissez votre mode au besoin.

CLAMP a changé aussi. Un projet enregistré garde ses réglages, mais le gate se
ferme maintenant peu à peu. Réécoutez vos arrêts et ajustez THRESH au besoin.

### CLAMP, le noise gate

CLAMP écoute votre guitare avant les pédales et l'ampli. Il baisse le son à
l'entrée et après le baffle, là où le bruit est amplifié. Cliquez sur son
caoutchouc pour l'allumer.

**THRESH** (de −90 à −20 dB) est le seuil. CLAMP compare le niveau de la corde
à ce seuil :

- bien au-dessus du seuil, il ne touche pas au son ;
- près du seuil, il retire d'abord des aigus ;
- sous le seuil, il baisse tout le son, de plus en plus à mesure que la corde
  s'éteint.

Très bas, THRESH ne nettoie que les silences. Plus haut, il nettoie aussi les
arrêts à l'intérieur d'un riff. Montez-le juste assez pour que vos arrêts
soient propres. Si une note qui s'éteint se fait couper, redescendez un peu.
Pour un son très saturé, −42 dB est un bon point de départ avec une guitare
calibrée. Une guitare qui sort faible demande un seuil plus bas, ou une
[calibration](#calibration) refaite.

**DECAY** (de 5 à 500 ms) est le temps que CLAMP met à se refermer. Court pour
des palm mutes serrés et des arrêts nets ; long pour des notes qui résonnent.
Avec un DECAY long, les arrêts très courts restent bruyants.

CLAMP n'enlève pas tout : le souffle sous une note encore forte reste là.

### Réglages

La roue dentée ouvre le panneau : calibration de l'entrée, entrée guitare, La
de référence, niveau de 0 VU, taille de la fenêtre (75, 100, 125 ou 150 %) et
langue (français ou anglais). Chaque changement est enregistré tout de suite.
Tant que vous n'avez pas choisi de taille, la fenêtre s'ouvre à 100 %, ou à
75 % sous Windows si l'écran est trop petit.
Les réglages décrivent votre machine, pas le son : ils ne font pas partie du
projet de l'hôte.

## L'application

`Boreal.exe` ouvre la même fenêtre que le plugin, L'atelier compris, et joue
directement sur la carte son. À la première ouverture, elle demande où est la
guitare ; aucun micro n'est ouvert avant ce choix. Le bouton en haut à gauche
rouvre la feuille **Carte de son** et affiche la latence.

| Réglage | |
|---|---|
| **Pilote** | sous Windows, **ASIO** donne le délai le plus court ; WASAPI marche avec toutes les cartes |
| **Guitare** | l'entrée où elle est branchée ; **Niveau** bouge quand on joue |
| **Prises** | la paire d'entrées, si la carte en a plus de deux |
| **Sortie**, **Fréquence** | où et comment le son sort |
| **Tampon** | plus petit, le délai est plus court ; si le son coupe, prends plus grand |

L'application retrouve à l'ouverture ce qu'on jouait à la fermeture. Si la
carte est débranchée, le son reprend quand elle revient.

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
cargo run -p boreal-app --release           # l'application
```

`Boreal.vst3` et `Boreal.clap` arrivent dans `target/bundled/`. Sous Linux,
installez d'abord les paquets listés dans `.github/workflows/ci.yml`.

Sous Windows, `--features asio` ajoute les pilotes ASIO à l'application. La
compilation télécharge alors le SDK de Steinberg, offert sous GPL v3, et
demande LLVM.

Pour construire les installeurs, voir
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

Les réglages de départ sont `clean`, `crunch`, `metal` (FORGE), `rampart`, `regent` et
`sovereign`, dans `crates/boreal-render/settings/`. `render-all` calibre chaque fichier sur sa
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
- **Confidentialité** : Boréal ne transmet rien sans que vous le demandiez.
  Il se connecte seulement au site de Boréal, quand vous ouvrez le
  marketplace, pour lire la liste des pédales, ou quand vous y reliez
  L'atelier avec un code ou une clé ; il y envoie alors vos pédales, jamais
  votre son. Le reste demeure dans des fichiers sur votre ordinateur.

*In English: this policy is not active yet and nothing is signed today. Only
the Windows installer of published releases will be signed; it is built by
GitHub Actions from this repository. BigDaveP is the author, reviewer and
approver, and approves every signature by hand. Privacy: this program
will not transfer any information to other networked systems unless
specifically requested by the user. It only connects to Boréal's website, when
you open the marketplace, to read the list of pedals, or once you link the
workshop to it with a code or a key, and then sends your pedals, never your
sound.*

## Licence

GPL-3.0-or-later (voir [LICENSE](LICENSE)).

ASIO is a trademark and software of Steinberg Media Technologies GmbH.

Les réponses impulsionnelles, les enregistrements de guitare DI et les polices
viennent de sources libres (IR de jesterdyne, notes de FreePats, Archivo) ;
leurs sources et licences sont dans [ASSETS.md](ASSETS.md).
