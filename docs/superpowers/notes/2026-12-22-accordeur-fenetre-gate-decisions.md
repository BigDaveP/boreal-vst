# Accordeur en direct, fenêtre réorganisée, gate en jouant : décisions

Ce document garde la trace des choix faits pendant la construction. Chaque décision dit ce qu'elle coûte si elle était mauvaise.

- Branche `feat/live-tuner-gate`, partie de `feat/interface`.
- Spec : `docs/superpowers/specs/2026-12-22-boreal-accordeur-fenetre-gate-design.md`.
- Plan : `docs/superpowers/plans/2026-12-22-boreal-accordeur-fenetre-gate.md`.

## Règles R45 à R49, telles qu'appliquées

| # | Règle | Pourquoi | Si c'est faux |
|---|---|---|---|
| R45 | Une lecture porte toujours la vraie note : lettre, `#`, octave. Guitare et basse visent la corde la plus proche et montrent sa lettre ; l'écart reste mesuré par rapport à cette corde. Remplace R34 et R42 sur ce point. | L'auteur voyait des numéros de corde. | Remettre les numéros. |
| R46 | MODE saute CHROMATIC ♭2 et ♭1 (indices 11 et 12) : 12 modes au choix. Les 14 positions restent imprimées et les autres indices ne changent pas. | Ces deux modes montraient E pour un D joué. | Les remettre dans `next_mode`. |
| R47 | `settings.toml` porte `version = 2`. Dans un fichier sans version ou plus ancien, le mode de l'accordeur est lu comme CHROMATIC ; le reste est gardé. | L'auteur avait un mode guitare enregistré sans le vouloir. | Rechoisir son mode une fois. |
| R48 | CLAMP n'est plus une porte à deux états : deux expandeurs et un filtre, pilotés par la guitare propre. Aucun paramètre renommé, latence inchangée. | Le gate doit agir pendant le jeu. | Revenir à l'ancien `clamp.rs`. |
| R49 | La PR vise `feat/interface`. | La PR ne montre ainsi que ces changements. | Changer la base sur GitHub. |

## Décisions prises en route

| Décision | Pourquoi | Si c'était une erreur |
|---|---|---|
| Le plan n'a pas été relu à part. | L'auteur avait approuvé la conception et demandé de construire. | Un mauvais découpage, visible dans la PR. |
| Si le fichier de réglages est illisible après un échec d'enregistrement, la nouvelle valeur l'emporte. | Il n'y a rien à comparer. | Une valeur d'une autre instance écrasée, rarement. |
| Le critère « pire bloc sous 25 % » de l'accordeur permanent n'a pas pu être jugé sur la machine de travail ; l'analyse seule à 2,5 % d'un bloc de 64 (percentile 99,9) est acceptée. | La machine virtuelle fait varier le pire bloc, avant comme après. | Un craquement sur une machine lente. |
| Depuis CHROMATIC, il faut douze clics sur MODE pour revenir au départ, et non treize comme l'écrivait le plan. | Erreur de compte du plan. | Aucun. |
| DECAY garde son sens (60 dB de chute en `decay_ms`). Le test synthétique, qui demandait des arrêts propres de 80 ms à DECAY 188, a été corrigé, pas le gate. | Les projets enregistrés gardent leur comportement. On baisse DECAY pour des arrêts plus nets. | Une constante. |
| Les courbes du gate sont celles choisies à l'oreille par l'auteur : le gate ferme d'abord les aigus et ne touche au corps que sous THRESH (« −42 est bon, −36 coupe encore »). La spec §5.3 a été réécrite en conséquence. | La première version baissait tout dès 10 dB au-dessus de THRESH et mangeait la queue des palm mutes. | Des constantes. |
| L'ancien critère de 2 dB sur une guitare bruyante est abandonné. | Il s'opposait à la transparence choisie par l'auteur. | Souffle sous les notes faibles d'une guitare bruyante. |
| Les 25 dB de silence sont mesurés à 10 dB sous THRESH, et non à 6 dB (environ 14 dB à cet endroit). | Les courbes approuvées priment. | Des arrêts un peu moins silencieux. |
| Le maintien de l'écoute reste à 32 ms. Sur les seuls arrêts du riff de l'auteur, les aigus baissent de 4,1 dB au lieu des 6 visés. | Plus court, il hachait les accords graves jusqu'au drop A. La plainte de l'auteur portait sur le jeu perdu, pas sur le bruit. | Une constante. |
| Ouverture en 0,2 ms et détection d'attaque à 10 dB gardées. | 0,5 ms mangeait l'attaque ; 6 dB aggravait un cas à 65 Hz. | Un petit tic sur des notes graves jouées doucement en canal clair, 23 à 44 dB sous la note. À écouter. |
| Grande TN-1 ouverte, l'accordeur en direct reste sous le voile ; un clic dessus ou sur le diapason ouvre et ferme. | Simple et cohérent avec le diapason. | Un afficheur peu lisible pendant que la TN-1 est ouverte. |
| Les segments de l'afficheur gardent les couleurs de la maquette approuvée, pas les jetons du design system. | La maquette fait foi. | Trois constantes. |
| La zone de clic de la petite TN-1 couvre tout le boîtier. Les deux prises gardent la leur. | La face devient un afficheur qu'on veut cliquer. | Un rectangle dans `export.py`. |
| Une nouvelle note s'affiche après 70 ms de lecture, ou 120 ms si elle est exactement à une octave de la note affichée. Un silence de 60 ms ou moins met ce compte en pause ; une autre note le remet à zéro. | Sur les prises de l'auteur, l'affichage clignotait : 122 notes de 50 ms ou moins, contre 0 avec cette règle. À chaque coup de médiator, la lecture se perd de 20 à 60 ms. | La lettre arrive environ 80 ms après la première lecture et certaines notes ne s'affichent pas en jeu rapide. Trois constantes. |

## Valeurs finales du gate

Niveaux de la corde par rapport à THRESH (0 = au seuil).

| Étage ou réglage | Valeur |
|---|---|
| Expandeur d'entrée | pente 0,5 sous 0 ; plancher −40 dB |
| Expandeur de sortie | pente 0,5 sous 0, plus 3 sous −6 dB ; plancher −80 dB |
| Filtre de sortie (deux pôles simples) | 1,8 kHz à 0, une octave tous les 4 dB, 16 kHz au plus ; s'efface de +3 à +6 dB |
| Aucune action | à partir de +6 dB |
| Écoute | RMS 6 ms ; 0,25 ms quand il dépasse le niveau de 10 dB (attaque) ; maintien 32 ms |
| Sous le seuil | les remontées de moins de 2 dB sont ignorées |
| Après une remise à zéro | ouvert 10 ms, puis fermeture immédiate |
| Gains | ouverture 0,2 ms, fermeture 5 ms |
| Allumage de la pédale, rampe de THRESH | 5 ms, 20 ms |

Plages et défauts inchangés : THRESH −90 à −20 dB (−60), DECAY 5 à 500 ms (60).

Sur la prise de l'auteur, à THRESH −42 et DECAY 188 : les moments joués ne bougent pas, et les aigus des arrêts baissent de 11,0 dB sur la prise entière, 4,1 dB dans le riff seul. La prise n'est pas dans le dépôt.

## Coût processeur mesuré

Machine virtuelle partagée à 4 cœurs, 48 kHz, blocs de 64.

| Élément | Coût |
|---|---|
| Accordeur toujours en marche | environ +0,16 % d'un cœur en moyenne ; 2,5 % d'un bloc au percentile 99,9 |
| Nouveau CLAMP | pas de différence mesurable au-delà du bruit du banc (rapport de temps réel de 0,0618 avant et après) |
| Interface (mise en page et triangulation d'une image, sans carte graphique) | médiane de 74 à 90 µs, accordeur compris |

## Points reportés

**Gate**
- aucun test ne fixe les deux planchers (−40 et −80 dB) ;
- aucun test n'allume CLAMP pendant une note forte (vérifié à la main : pas de clic) ;
- une note aiguë (à partir du ré 4 environ) tenue juste au-dessus de THRESH perd plus de 0,5 dB de corps ; la spec admet environ 1,4 dB ;
- une note très faible jouée après un silence, à peine au-dessus de THRESH, peut perdre le début de son attaque ;
- les battements lents (tierce grave, drop B) peuvent encore faire bouger le gate sous THRESH ;
- les arrêts très courts à DECAY long restent bruyants.

**Accordeur et fenêtre**
- certaines notes ne s'affichent pas, surtout en jeu rapide. Sur les prises de l'auteur, parmi les notes lues au moins 300 ms : 12 sur 157 quand la fenêtre affiche 60 images par seconde, 37 sur 172 à 30 ;
- en jeu rapide, la DEL de la petite TN-1 est en retard sur la barre du haut : les deux sont de côtés opposés dans 11 % des images où elles sont allumées ;
- avec des blocs de 4096 échantillons ou plus dans l'hôte, une lecture fausse isolée peut s'afficher : un seul bloc dure plus que les 70 ms de la règle (93 ms à 44,1 kHz) ;
- un vibrato large d'un demi-ton, rapide (vers 6 Hz) et présent dès l'attaque peut laisser l'afficheur éteint, parfois plusieurs secondes ;
- un `settings.toml` d'une version plus récente que 2 est réécrit en version 2 à l'enregistrement.

**Réglages** (défauts mineurs trouvés à la revue des correctifs d'enregistrement)
- recliquer une option avec un fichier illisible le compare aux valeurs par défaut ; un fichier absent au moment de l'échec aussi ;
- un échec de création du dossier saute la mise de côté de la valeur ;
- un test attend 100 ms avec une pause.

**Vérification**
- rien de ce lot n'a encore été essayé dans un hôte ni sur un vrai Windows.

**Design system** : les aperçus de PluginWindow et de Tuner montrent encore l'ancienne fenêtre et l'ancien accordeur à aiguille.
