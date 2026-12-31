# L'atelier dans le plugin, et Boréal sans logiciel de musique

Demande : le site donne accès à son atelier ; le plugin joue les mêmes pédales ; l'application, sans logiciel de musique, contient aussi l'atelier.

## 1. Les pédales de L'atelier dans la chaîne

**Décision : huit places fixes.** Un logiciel de musique exige une liste de paramètres qui ne change pas. Chaque place a donc un interrupteur et quatre boutons, `atelier_on_1` à `atelier_k4_8`, automatisables. Le nom de la pédale assise n'est pas dans le nom du paramètre.

| Envisagé | Pourquoi non |
|---|---|
| Une seule pédale « L'atelier » | on ne peut pas en jouer deux à la fois |
| Des paramètres créés à la demande | les logiciels de musique le supportent mal, et l'automatisation se perd |

- Le projet garde une copie complète de chaque pédale assise. Il sonne pareil sur un autre ordinateur, même si la pédale a changé ou disparu.
- Le circuit est préparé hors du fil audio, puis remis tout prêt. Le fil audio n'alloue rien et n'attend rien.
- Les effets à la suite de l'ampli et ceux d'avant suivent les règles du pédalier.

## 2. Mes pédales

- Un fichier par pédale, dans le dossier `atelier`, à côté du fichier de réglages. Partagé entre toutes les fenêtres de Boréal et l'application.
- Une nouvelle pédale n'est écrite qu'au premier changement : ouvrir pour regarder ne laisse rien.
- **Compte** : le code d'appareil donné par le site relie le dossier au compte. Les changements vont dans les deux sens.
- **Établi** : la clé d'un établi ouvre la pédale qui s'y trouve. Le site, l'assistant et le plugin changent la même. Un changement pensé sur une version dépassée est refusé par le site, puis refait sur la nouvelle.
- Sans code ni clé, aucune connexion n'est faite, sauf pour lire le marketplace quand la personne l'ouvre. Le son ne part jamais.
- Le site doit offrir les codes d'appareil pour que le compte fonctionne. L'adresse peut être changée par la variable `BOREAL_ATELIER_URL`, pour les essais.

**Marketplace et publication** (2026-12-31) :

- Essayer n'est pas prendre. Une pédale du marketplace joue sur l'établi sans être enregistrée. Elle rejoint celles de la personne quand elle le demande, quand elle change le circuit ou quand elle la met sur le pédalier.
- `from` garde le nom de la pédale d'origine : c'est lui qui dit au serveur quelle licence et quels crédits s'appliquent.
- Le dessin d'une pédale de Boréal reste à elle : une copie redevient un boîtier nu.
- Les règles et les mesures sont celles du serveur. Le plugin vérifie seulement ce qui manque (nom, couleur, phrase), puis montre la réponse du serveur, traduite en anglais au besoin.
- Un envoi prend quelques secondes, 30 au plus. Fermer le programme pendant ce temps attend la fin.

Laissés au site : créer un compte, retirer une pédale publiée, et l'éclairage du tracé pendant le jeu.

## 3. L'application

**Décision : un programme à part, `Boreal.exe` (`crates/boreal-app`), avec sa propre entrée et sortie de son.** Le mode autonome fourni par nice-plug se règle en ligne de commande et ne laisse pas choisir la carte dans la fenêtre.

- Même moteur, même fenêtre, mêmes fichiers que le plugin.
- cpal pour le son : WASAPI et ASIO sous Windows, CoreAudio sur macOS, ALSA et PulseAudio sous Linux.
- **ASIO** est permis : son SDK est offert sous GPL v3 depuis octobre 2025, et Boréal est sous GPL v3 ou plus récente. Option de compilation `asio`, activée dans l'installateur.
- **Aucune entrée n'est ouverte sans que la personne l'ait choisie** : un portable qui ouvre son micro dans ses haut-parleurs siffle. La feuille « Carte de son » s'ouvre donc d'elle-même la première fois.
- Une carte débranchée n'est pas remplacée par une autre. L'application la cherche toutes les trois secondes.
- Entrée et sortie peuvent être deux appareils, qui n'ont pas la même horloge : un lecteur à 16 points suit l'écart. Avec un seul appareil, il ne fait rien.
- Défaut : 48 kHz et 128 échantillons.
- `audio.toml` garde la carte, `session.json` ce qu'on jouait (écrit toutes les cinq secondes s'il y a du nouveau, et à la fermeture).

## 4. Vérifié et pas vérifié

Vérifié sans personne pour écouter : les tests, l'application sous Linux avec une carte virtuelle, et le compte, l'établi et l'assistant contre le vrai code du site, sur un serveur local.

Pas vérifié : une vraie carte de son, ASIO, un vrai logiciel de musique, macOS, et l'oreille de quelqu'un.
