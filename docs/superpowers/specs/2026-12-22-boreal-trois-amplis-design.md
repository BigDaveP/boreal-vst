# Boréal : trois amplis de plus, RAMPART, REGENT et SOVEREIGN

Complète `2026-12-20-boreal-design.md` (§5.3, §5.4, §5.9, §9). En cas de conflit, ce document l'emporte. Il remplace une première version perdue avant d'être poussée.

**État : approuvé par l'auteur le 22 décembre 2026**, avec les propositions du §11. RAMPART et REGENT sont des noms définitifs.

Ce document ne nomme ni marque, ni groupe, ni chanson. Il décrit les amplis de référence par leur circuit.

## 1. L'intention

L'auteur aime le son de FORGE et joue avec. Il lui manque d'autres caractères : un vrai ampli à lampes a toujours un son chaud, bien à lui. Il demande de partir des **vraies caractéristiques** d'amplis connus et des réglages publiés de ceux qui les jouent, pour s'approcher de leur son.

Chaque ampli copie donc ce qui fait le caractère de sa référence : l'ordre des étages, les valeurs de l'égaliseur, l'endroit où les graves sont coupés, l'étage de puissance. Il porte aussi les **mêmes boutons, au même endroit du circuit**, pour qu'un réglage lu dans une entrevue ait un sens ici.

| Ordre | Nom | Référence | Caractère | Sert à |
|---|---|---|---|---|
| 1 | **RAMPART** | Tête américaine de 120 W, 1992, deux canaux | Beaucoup de gain, graves serrés, médiums présents | Métal moderne, accordages bas |
| 2 | **REGENT** | Tête américaine de 1984, canal lead en cascade, EQ graphique | Égaliseur **avant** la saturation, attaque nette, « V » à la fin | Thrash, progressif, groove |
| 3 | **SOVEREIGN** | Tête britannique de 100 W, un canal, master | Médiums en avant, mordant, réagit au jeu | Punk, rock, métal progressif, crunch |

## 2. Objectifs, non-objectifs, anti-objectifs

**Objectifs**
- Trois amplis reconnaissables les yeux fermés, à volume égal, sur la même prise sèche.
- Un son **proche de l'ampli de référence aux mêmes positions de boutons**, mesuré (§7.2) puis jugé à l'oreille.
- Douze presets de départ (§6).
- Changer d'ampli pendant la lecture, sans clic.

**Non-objectifs** : deux amplis à la fois (SPLIT), captures `.nam` dans le plugin, micros déplaçables, réponses de cabinet personnelles, fichiers de presets importables.

**Anti-objectifs**
- **Changer FORGE.** Son rendu reste identique à l'octet près. Un test le prouve avant tout autre travail (§7.1).
- Trois variantes de FORGE avec d'autres façades.
- Annoncer « identique au vrai ». On dit « inspiré de », et on publie l'écart mesuré.
- Ajouter de la latence, ou la faire varier d'un ampli à l'autre.

## 3. Ce que les trois amplis partagent

Ils sont faits des blocs de FORGE : `TubeStage`, `ToneStack`, `PowerAmp`, le tout en suréchantillonnage 4x, et 8x pour la puissance. Un modèle devient une **description** (étages, égaliseur, puissance) jouée par un moteur commun. FORGE garde son propre code.

Il manque quatre choses aux blocs actuels :

| Ajout | Pourquoi | Pour |
|---|---|---|
| **Étage polarisé froid** (`bias` négatif) : une demi-onde est coupée bien avant l'autre | C'est l'étage qui donne le grain des deux têtes concernées. `TubeStage` accepte déjà ces valeurs, aucun modèle ne les utilise. | RAMPART, SOVEREIGN |
| **Coupe-graves en plateau** entre deux étages (résistance et condensateur en parallèle) | Les graves sont baissés avant la saturation, pas supprimés. FORGE a une coupure franche. | Les trois |
| **Égaliseur placé où on veut** dans la chaîne | Celui de REGENT vient après le premier étage | REGENT |
| **`PowerAmp` réglable** : contre-réaction, affaissement, fréquences de PRESENCE et RESONANCE, croisement à froid | Aujourd'hui, ce sont des constantes. Leurs valeurs actuelles deviennent celles de FORGE. | Les trois |

**Origine des chiffres.** Dans les tableaux qui suivent :
- **R** : relevé sur un schéma, une nomenclature ou une analyse publiée du circuit ;
- **P** : relevé sur une version proche du même ampli, à vérifier sur le schéma de la bonne version ;
- **E** : estimation de départ, à régler à la mesure et à l'oreille.

Une valeur P se vérifie au début de l'étape de l'ampli. Si le schéma dit autre chose, il l'emporte et ce document est corrigé.

## 4. Les trois amplis

### 4.1 RAMPART

**Référence** : cinq doubles triodes au préampli, inverseur de phase compris, quatre 6L6, 120 W, polarisation fixe et froide (R). Deux canaux, rythmique et lead, chacun avec PRE et POST. Égaliseur, PRESENCE et RESONANCE **communs** aux deux canaux (R). Il n'a pas de vrai canal clair.

```
entrée → V1 → coupe-graves → PRE → V2 → V3 froid → V4 → V5 → V6 → égaliseur → POST → puissance
```

| Élément | Valeur | Origine |
|---|---|---|
| Étages qui saturent, canal lead | 6 (FORGE en a 4) | E, d'après la structure publiée |
| Charge de plaque | 220 kΩ sur la plupart des étages | P |
| Coupe-graves avant la saturation | 470 kΩ et 2,2 nF en parallèle ; plateau de départ : −18 dB sous 150 Hz | R pour les pièces, E pour le plateau |
| Étage froid | cathode de 39 kΩ, sans condensateur | R |
| Liaison après l'étage serré | 22 nF | R |
| Égaliseur | pente 47 kΩ, aigus 250 kΩ et 470 pF, basses 1 MΩ et 22 nF, médiums 50 kΩ avec 47 kΩ en parallèle (environ 25 kΩ) et 22 nF | R pour la pente et les médiums, P pour le reste |
| Puissance | peu d'affaissement, léger croisement à bas volume, RESONANCE vers 100 Hz | E |

**Ce qu'on doit entendre** : les palm mutes restent courts, même en drop A. Le creux de médiums à midi est moins profond que sur FORGE (4,4 dB contre 6,8 dB).

**Boutons** : canal RHYTHM/LEAD ; PRE et POST par canal ; CRUNCH et BRIGHT (rythmique) ; LOW, MID, HIGH ; RESONANCE, PRESENCE.

### 4.2 REGENT

**Référence** : cinq doubles triodes, 6L6, 60 à 100 W selon la version, 75 W pour la réédition (R). L'égaliseur est **avant** les étages de gain, l'EQ graphique **après** (R). Le mode lead ajoute deux étages en cascade (R).

```
entrée → V1 → égaliseur → VOLUME → V2 → [LEAD DRIVE → V3 → V4 → LEAD MASTER] → MASTER → V5 → EQ 5 bandes → puissance
```

| Élément | Valeur | Origine |
|---|---|---|
| Égaliseur | aigus 250 kΩ et 250 pF, basses 100 nF, médiums 10 kΩ et 47 nF | R |
| Pente et potentiomètre de basses | 150 kΩ et 1 MΩ, ou 100 kΩ et 250 kΩ : **les deux relevés se contredisent** | à trancher sur le schéma |
| EQ graphique | 80, 240, 750, 2 200 et 6 600 Hz, environ ±12 dB : les bandes de FORGE | R |
| PULL BRIGHT | condensateur sur VOLUME, sans effet à 10 | R |
| PULL DEEP | graves ajoutés après la saturation | R |
| PULL SHIFT (aigus) | relève les aigus, en mode lead seulement | R |
| Puissance | affaissement un peu plus marqué que FORGE | E |

**Ce qu'on doit entendre** : comme les graves traversent toute la saturation, **BASS se règle bas (1 à 3)** et on redonne du corps avec l'EQ. BASS à 8 doit devenir mou et flou : c'est le comportement de la référence, pas un défaut. TREBLE agit autant sur le gain que sur la brillance.

**Construit le 23 décembre 2026** (`regent.rs`) :
- pente 150 kΩ et basses 1 MΩ, la paire du calcul du §4.4. Le schéma n'a pas pu être relu : c'est un choix, pas une vérification ;
- les graves baissent aussi de 6 dB sous 600 Hz à l'entrée de V3 (E). Sans ça, un riff en drop D sortait plus sombre et plus gros que FORGE et RAMPART sans pédale ;
- le repliement se tient à 4x avec moins de gain par étage et un passe-bas après chacun : −64 dB au pire, tout à 10, à 48 kHz ;
- MASTER est avant V5 et la boucle d'effets : il change donc le niveau envoyé aux pédales, pas celui de la puissance.

**Boutons** : VOLUME, TREBLE, BASS, MIDDLE, MASTER ; mode RHYTHM/LEAD, LEAD DRIVE, LEAD MASTER ; PRESENCE ; tirettes BRIGHT, SHIFT, DEEP ; EQ 5 bandes et son interrupteur.

### 4.3 SOVEREIGN

**Référence** : un seul canal, deux entrées. L'entrée basse saute un étage de gain (R) et rapproche l'ampli de son ancêtre sans master. Quatre EL34, 100 W (R).

```
entrée I  → V1 → coupe-graves → GAIN → V2 froid → V3 → suiveur → égaliseur → MASTER → puissance
entrée II ──────────────────→ GAIN → V2 froid → V3 → suiveur → égaliseur → MASTER → puissance
```

| Élément | Valeur | Origine |
|---|---|---|
| Premier étage | cathode de 2,7 kΩ et 0,68 µF : déjà peu de graves | R |
| Coupe-graves avant le gain | 470 kΩ et 470 pF en parallèle ; plateau de départ : −12 dB sous 160 Hz | R pour les pièces, E pour le plateau |
| GAIN | 1 MΩ, condensateur de brillance de 1 nF : il éclaircit quand on baisse GAIN | R |
| Étage froid | cathode de 10 kΩ, sans condensateur | R |
| Troisième étage | cathode de 820 Ω | R |
| Suiveur avant l'égaliseur | compresse un peu les crêtes | R pour sa présence, E pour l'effet |
| Égaliseur | pente 33 kΩ, aigus 250 kΩ et 470 pF, basses 1 MΩ et 22 nF, médiums 25 kΩ et 22 nF | R, sauf le condensateur de médiums (P) |
| Contre-réaction | 100 kΩ depuis la sortie 4 Ω : environ trois fois moins que l'ancêtre | R |
| Puissance | s'écrase plus tôt et plus doucement que les 6L6 | E |

**Ce qu'on doit entendre** : des médiums toujours là, un gain moyen, et un ampli qui **se nettoie quand on joue doucement**. Pour du métal, EMBER devant est normal, comme sur le vrai.

**Réglé à la construction (2026-12-24).** Le plateau de départ laissait trop de graves entrer dans la saturation : l'ampli sonnait plus sombre que les trois autres sur un riff grave. Il est maintenant de −13 dB sous 420 Hz, après un premier étage qui en retire déjà 8 sous 230 Hz. Le condensateur de brillance est calculé avec le potentiomètre (1 MΩ, 1 nF). L'entrée II est 18 dB plus basse que l'entrée I. Mesuré à 82 Hz, l'écart entre jeu doux et jeu fort est de 17,6 dB à GAIN 2 et de 4,9 dB à GAIN 7. Repliement : −65,6 dB au pire (44,1 kHz).

**Boutons** : GAIN, MASTER, BASS, MIDDLE, TREBLE, PRESENCE, entrée I ou II. Pas de RESONANCE : la référence n'en a pas. C'est la façade déjà dessinée.

**Son cabinet.** Un 4x12 britannique, dans une vraie réponse impulsionnelle CC0 ou CC BY 4.0.
- Une collection CC BY 4.0 qui contient un 4x12 fermé est repérée. **À vérifier avant de la prendre** : que ce soit une vraie mesure, quels haut-parleurs, et l'accord de l'auteur sur le son.
- La meilleure collection trouvée de 4x12 à haut-parleurs de 25 W interdit la redistribution : elle ne peut pas entrer dans le dépôt.
- Si rien ne convient, SOVEREIGN sort avec le 4x12 actuel et on le dit. **Pas de cabinet synthétique.**
- **Résultat de la recherche (2026-12-24)** : la collection repérée est calculée par un modèle, pas mesurée, donc écartée. Aucune vraie mesure d'un 4x12 britannique sous CC0 ou CC BY n'a été trouvée. SOVEREIGN garde le 4x12 actuel.

### 4.4 Les égaliseurs, calculés

Réponse de l'égaliseur seul, en dB, calculée avec `ToneStack` et les valeurs ci-dessus (REGENT : pente 150 kΩ, basses 1 MΩ).

| Boutons (B / M / T) | Ampli | 80 Hz | 200 Hz | 400 Hz | 650 Hz | 1 kHz | 2,5 kHz | 6 kHz |
|---|---|---|---|---|---|---|---|---|
| 5 / 5 / 5 | FORGE | −9,1 | −12,6 | −15,9 | −15,5 | −13,0 | −7,8 | −5,5 |
| 5 / 5 / 5 | RAMPART | −5,0 | −6,0 | −8,7 | −9,4 | −8,2 | −5,2 | −4,4 |
| 5 / 5 / 5 | SOVEREIGN | −3,9 | −4,3 | −6,7 | −8,0 | −7,6 | −5,0 | −4,0 |
| 5 / 5 / 5 | REGENT | −13,5 | −20,8 | −24,1 | −19,1 | −14,9 | −8,7 | −6,3 |
| 2 / 4 / 7 | REGENT | −21,0 | −21,5 | −19,6 | −15,7 | −12,0 | −6,1 | −3,7 |

La dernière ligne explique la recette de REGENT : aux réglages que ses utilisateurs publient, l'égaliseur retire environ 17 dB de graves par rapport aux aigus **avant** la saturation.

### 4.5 Ce qu'un essai a déjà montré

Un essai jetable a monté les trois circuits avec les blocs actuels. Il ne fixe pas le son : il vérifie que c'est faisable. À 48 kHz : sinus de 110 Hz pour les deux premières lignes, près de 3 kHz pour le repliement, bruit pour le processeur. Égaliseur à midi, sauf REGENT (2 / 4 / 7). Un tiret : pas mesuré dans cet essai.

| | FORGE III | RAMPART | REGENT | SOVEREIGN |
|---|---|---|---|---|
| Écart de sortie entre jeu doux (−30 dBFS) et fort (−12 dBFS), GAIN à 7 | 0,3 dB | 0,1 dB | 0,1 dB | 1,6 dB |
| Même mesure, GAIN à 4 | — | −0,2 dB | 0,2 dB | 11,7 dB |
| Repliement, GAIN 7 | — | −65 dB | −61 dB | −77 dB |
| Repliement, tout à 10 | — | −63 dB | −63 dB | −76 dB |
| Processeur, un cœur | 5,4 % | 6,9 % | 6,1 % | 5,4 % |

Ce qu'on en retient :
- La cible de −60 dB de repliement est tenue, mais **REGENT n'a que 1 dB de marge**.
- RAMPART et REGENT saturent déjà complètement à GAIN 4, donc trop tôt. La course du bouton sera étalée (§7.3).
- SOVEREIGN répond au jeu, comme voulu.
- Un ampli de plus coûte peu, car un seul tourne à la fois.

## 5. Dans le plugin

### 5.1 Changer d'ampli

Un clic sur le logo change le modèle, comme prévu au design system. Le fondu dure 10 ms, comme un changement de canal ; l'ampli qui arrive part d'un état vide. Hors du fondu, seul l'ampli choisi tourne.

**Latence** : tous les modèles ont la latence de FORGE (7 échantillons à 48 kHz), quitte à retarder les plus courts.

### 5.2 Paramètres

Les identifiants suivent `a_<ampli>_<bouton>`. Tous existent en permanence. Aucun identifiant actuel ne change.

| Ampli | Paramètres |
|---|---|
| Commun | `a_model` : `forge` (défaut), `rampart`, `regent`, `sovereign` ; `a_cab_model` |
| RAMPART (12) | `channel`, `rhythm_pre`, `rhythm_post`, `crunch`, `bright`, `lead_pre`, `lead_post`, `low`, `mid`, `high`, `resonance`, `presence` |
| REGENT (18) | `lead_on`, `volume`, `treble`, `bass`, `middle`, `master`, `lead_drive`, `lead_master`, `presence`, `bright`, `shift`, `deep`, `geq_on`, `geq_80`, `geq_240`, `geq_750`, `geq_2200`, `geq_6600` |
| SOVEREIGN (7) | `input`, `gain`, `master`, `bass`, `middle`, `treble`, `presence` |

Les paramètres d'un ampli entrent dans le plugin **avec cet ampli**, pas avant. Un projet enregistré sans `a_model` s'ouvre avec FORGE et sonne pareil. L'EQ graphique de REGENT a ses propres valeurs : changer d'ampli ne touche jamais aux réglages d'un autre.

### 5.3 Niveaux

- À réglages par défaut, les quatre amplis sortent à **1 dB près** au même volume moyen, sur les notes du dépôt, après le cabinet.
- **Canal clair de FORGE** : il sort 12 à 14 dB plus bas que le canal lead sur les notes du dépôt, et 17 dB plus bas sur un riff réel. **Décision** : MASTER du canal I à 8 par défaut au lieu de 5. L'écart tombe entre 0 et 5 dB, sans écrêter (crêtes de −5 à −9 dBFS). C'est un changement de **valeur par défaut** : les projets enregistrés gardent la leur.

### 5.4 Façades

SOVEREIGN a eu un premier dessin, remplacé le 2026-12-24 par une façade approuvée par l'auteur : toile en ceinture fléchée, tête vert épinette, panneau d'étain, et deux vraies prises (un clic y déplace le câble). RAMPART et REGENT restent à dessiner avec le kit commun et la méthode visuelle du projet, puis à montrer à l'auteur avant d'entrer dans la fenêtre :
- **RAMPART** : tête noire, façade ajourée, panneau sobre, une rangée de boutons ; deux lampes de canal.
- **REGENT** : petite tête en bois ou en tolex crème, grille tressée, boutons à tirette, cinq curseurs à droite.

Même *genre* de façade que les vrais, jamais la disposition ni le logo d'un vrai.

## 6. Presets de départ

Noms neutres, sans groupe ni chanson. Provenance : **publié** (réglages écrits ou imprimés pour cet enregistrement), **secondaire** (repris par un site, sans source solide), **estimé** (vrai matériel connu, boutons à trouver à l'oreille).

| # | Nom | Ampli | Provenance |
|---|---|---|---|
| 01 | DROP D CRUSH | FORGE | Réglages de l'auteur, publiés avec son accord |
| 02 | DROP C MACHINE | RAMPART | estimé |
| 03 | DROP A WEIGHT | RAMPART | estimé |
| 04 | THRASH GALLOP | REGENT | publié, sauf l'EQ |
| 05 | DOWNPICK | REGENT | publié, sauf l'EQ |
| 06 | PROG RHYTHM | REGENT | secondaire |
| 07 | PROG LEAD | REGENT | estimé |
| 08 | GROOVE BITE | REGENT | estimé |
| 09 | THREE CHORDS | SOVEREIGN | secondaire |
| 10 | HEAVY MIDS | SOVEREIGN | publié pour un ampli proche |
| 11 | NORTHERN DEATH | SOVEREIGN + EMBER | estimé |
| 12 | GLASS CLEAN | FORGE, canal I | estimé |

Points de départ connus (boutons de 0 à 10, EQ en dB) :

| # | Réglages |
|---|---|
| 04 | VOLUME 9,5 · TREBLE 7 · BASS 2 · MIDDLE 4 · MASTER 4 · LEAD DRIVE 5 · LEAD MASTER 3,75 · PRESENCE 4,5 · EQ en « V », à trouver |
| 05 | VOLUME 9 · TREBLE 7 · BASS 1,75 · MIDDLE 4 · MASTER 4,5 · LEAD DRIVE 7 · LEAD MASTER 5 · PRESENCE 4,5 · EQ en « V », à trouver |
| 06 | Gain 8 · TREBLE 6 · MIDDLE 4 · BASS 5 · PRESENCE 3 · EQ +5 / −4 / −7 / +5 / +6, à revérifier dans le manuel du fabricant |
| 08 | LEAD DRIVE 7,5 · TREBLE 6,5 · BASS 2,5 · PRESENCE 4,5 · MIDDLE plus haut que 3,5 : ce guitariste dit monter ses médiums |
| 09 | GAIN 7,5 · BASS 5 · MIDDLE 6 · TREBLE 7 · PRESENCE 6 · MASTER 5,5 |
| 10 | PRESENCE 4,5 · BASS 0 · MIDDLE 10 · TREBLE 3, relevé sur un ampli à deux volumes : GAIN est à trouver |

L'écran du haut tient 14 caractères : le 05 s'appelle DOWNPICK. Les EQ des presets 04 à 08 et tout le 07 sont des réglages de départ, faits à la mesure et pas encore à l'oreille.

Dans les feuilles de studio des presets 04 et 05, les colonnes ne sont pas nommées. L'ordre des boutons est déduit de celui de l'ampli.

**Ce qu'un preset règle** : les pédales et leur ordre, l'ampli, le cabinet. Jamais la calibration, l'accordeur ni le volume de sortie. **Décision** : il règle aussi CLAMP, car un son très saturé sans gate siffle.

Avec ces presets, le nom et les flèches ‹ › de la barre du haut deviennent actifs.

## 7. Tests

### 7.1 Avant tout : FORGE ne bouge pas

Le premier commit ajoute l'empreinte de rendus de FORGE : ses trois canaux, GAIN à 2, 5, 7 et 10, EQ allumé et éteint, à 44,1, 48 et 96 kHz, sur les notes du dépôt. Tous les commits suivants doivent la retrouver, sous −120 dB d'écart sur toutes les plateformes. L'égalité à l'octet près se vérifie sur la machine de travail, avant et après chaque changement : les fonctions mathématiques du système peuvent changer le dernier bit d'une machine à l'autre.

### 7.2 Ressembler à la référence

La mesure se fait contre des **captures `.nam` d'amplis réels**, lues hors ligne, sur la même prise sèche, avec le même cabinet et à volume égal.

| Critère | Cible |
|---|---|
| Équilibre par tiers d'octave, 80 Hz à 6 kHz, mêmes positions de boutons | à ±3 dB, et ±1,5 dB en moyenne |
| Bouger un bouton d'égaliseur | même sens et même zone de fréquences que la référence |
| Écart de sortie entre jeu doux et jeu fort | à 2 dB près |
| Fin d'un palm mute sous 150 Hz | à 20 % près en durée |

- **RAMPART** : des captures d'une réédition existent, tête seule, avec la position des boutons dans le nom des fichiers. C'est la référence.
- **REGENT et SOVEREIGN** : captures à choisir au début de leur étape. Sans capture fiable, l'écart n'est pas mesuré et le document le dit.
- La licence des captures trouvées pour RAMPART interdit de les redistribuer. Toutes les captures restent locales, comme les prises de l'auteur : **aucun test du dépôt n'en dépend**. Seuls les écarts mesurés sont publiés.

### 7.3 Critères propres à Boréal

Pour chaque ampli, à 44,1, 48, 96 et 192 kHz :
- **Égaliseur** : à 0,5 dB près de l'analyse du circuit, sous 5 kHz ;
- **Course du gain** : à GAIN 2, l'écart entre jeu doux et jeu fort dépasse 6 dB ; à 7, il est sous 1 dB pour RAMPART et REGENT, et entre 1 et 6 dB pour SOVEREIGN. Entre les deux, il baisse sans remonter ;
- **Repliement** : sous −60 dB, tout à 10 compris ;
- **Changement d'ampli, de canal, d'entrée, de bouton** : aucun clic ;
- **Robustesse** : ni NaN, ni infini, ni dénormal ; même sortie en blocs de 16 et de 2048 ; aucune allocation dans le fil audio ;
- **Latence** : celle de FORGE ;
- **Processeur** : au plus 1,5 fois FORGE, fondu entre deux amplis non compris. Le pire bloc pendant un fondu reste sous 50 % du temps réel en blocs de 64 ;
- **Projets** : un projet d'avant s'ouvre avec le même son ; un projet avec RAMPART ouvert dans une version qui ne le connaît pas garde ses réglages (champ `kept`).

### 7.4 L'oreille de l'auteur

Après chaque ampli, trois comparaisons à volume égal, chacune avec une question précise :
1. l'ampli et FORGE, sur la même prise ;
2. l'ampli et la capture de la référence, sans dire lequel est lequel ;
3. deux versions du point le plus incertain (le serrage des graves pour RAMPART, l'EQ pour REGENT, le cabinet pour SOVEREIGN).

L'ampli suivant ne commence pas sans son accord. **Il manque** deux courtes prises sèches, en drop C et en drop A : les prises actuelles ne descendent pas sous le ré grave. Ça ne bloque que le réglage final des presets 02 et 03.

## 8. Approches considérées

**Modéliser les amplis**
- *Changer seulement l'égaliseur de FORGE* : rapide, mais les trois amplis satureraient pareil.
- *Simuler chaque composant* (circuit résolu à chaque échantillon) : le plus fidèle, mais coûteux, et il faut un schéma sûr à 100 %.
- **Les étages du vrai circuit, avec les blocs de FORGE** (retenu) : garde l'ordre et les valeurs qui font le caractère, pour un coût connu.
- *Captures `.nam` seulement* : très ressemblant, mais les boutons sont figés. Elles servent ici de référence et auront leur étape.

**Les boutons**
- *Les mêmes six boutons partout* : simple, mais un réglage publié ne se transpose plus.
- **Les boutons de la référence** (retenu).

**L'ordre**
- **RAMPART, REGENT, SOVEREIGN** (retenu) : le métal d'abord, et RAMPART a déjà sa référence mesurable.
- *SOVEREIGN d'abord* : façade déjà dessinée, mais son cabinet n'est pas trouvé.

## 9. Ordre de construction

1. **Socle** : empreinte de FORGE, blocs réglables, choix du modèle, outil de comparaison dans `boreal-render`.
2. **RAMPART** : son, écoute, façade, paramètres, presets 02 et 03. Les presets 01 et 12 et la barre des presets viennent avec lui.
3. **REGENT** : son, écoute, façade, paramètres, presets 04 à 08.
4. **SOVEREIGN** : son, cabinet, écoute, paramètres, presets 09 à 11.

Chaque étape finit par un installeur à essayer. Tout passe en local, Windows compris, avant une poussée (règle R44).

## 10. Risques

| Risque | Ce qu'on fait |
|---|---|
| Aucun vrai ampli sous la main | Captures comme référence, écarts publiés, oreille de l'auteur |
| Valeurs P et E fausses | Vérification sur schéma au début de chaque étape, puis mesure |
| Les captures viennent de rééditions et d'un seul exemplaire | On vise une ressemblance, pas une copie |
| Repliement de REGENT, 1 dB de marge | Passe-bas entre les étages, ou 8x sur les deux derniers |
| Pas de cabinet britannique libre | Cabinet actuel, annoncé comme tel |

## 11. Décidé par l'auteur

1. **Noms** : RAMPART et REGENT.
2. **Canal clair de FORGE** : MASTER à 8 par défaut.
3. **Un preset règle aussi CLAMP.**
4. **Les réglages de l'auteur sont publiés** comme preset 01, sans nom.

## 12. Laissé au constructeur

Le découpage des fichiers, les constantes marquées E, la forme exacte de l'étage froid et du croisement, la façon de rattraper la latence, et l'outil qui compare une capture à un rendu.
