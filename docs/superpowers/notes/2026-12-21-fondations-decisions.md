# Boréal, étapes 1 à 3 : décisions prises en route et points reportés

Ce document garde la trace des choix faits pendant la construction, là où le plan ou la spec ne tranchaient pas. Chaque décision dit ce qu'elle coûte si elle était mauvaise.

- Étapes 1 et 2 : branche `feat/fondations`, plan `docs/superpowers/plans/2026-12-21-boreal-fondations-premier-son.md` (R1 à R29).
- Étape 3 : branche `feat/interface`, plan `docs/superpowers/plans/2026-12-21-boreal-interface-de-base.md` (R30 à R44, puis les décisions à lettre prises pendant les travaux).

## Décisions des étapes 1 et 2

| # | Décision | Pourquoi | Si c'était une erreur |
|---|---|---|---|
| R1 | `assert_no_alloc` est une dépendance optionnelle activée par la feature `testkit` ; `realfft` est une dépendance normale. | Une feature ne peut pas activer une dépendance de développement. | Retoucher `Cargo.toml`. |
| R2 | La CI est lue par l'API REST publique de GitHub plutôt que par `gh`. | Pas de jeton `gh` valide dans l'environnement de travail. | Moins de détails sur les échecs. |
| R3 | Choix du modèle par tâche selon sa difficulté. | Coût et vitesse. | Aucun sur le code. |
| R4 | Si aucune note DI redistribuable n'était trouvée, `tuner_real_notes` restait ignoré. | La spec veut de vraies notes, mais libres de droits. | Sans objet : les notes FreePats (CC0) ont été trouvées. |
| R5 | La mesure d'aliasing exclut ±6 cases autour de chaque harmonique, DC compris. | ±3 cases étaient trop étroites pour la fenêtre Blackman-Harris. | Détecteur un peu moins sensible près des harmoniques. |
| R6 | Les tests d'aliasing utilisent une fréquence sonde proche de 3 kHz (`aliasing_probe_hz`). | 3 kHz divise 48 kHz : les replis tomberaient sur les harmoniques et passeraient inaperçus. | La fréquence de test bouge de quelques Hz. |
| R7 | Le test anti-clic de CLAMP coupe un vrai signal à un instant hors zéro, avec un témoin négatif. | Le test du plan ne pouvait pas échouer. | Aucun. |
| R8 | « Bruit à −70 dBFS » = souffle gaussien réaliste. | Le gate doit fermer sur un vrai souffle d'ampli. | Aucun. |
| R9 | Le détecteur de CLAMP est RMS (5 ms), pas crête. | Nécessaire pour fermer sur le souffle (R8). | Le seuil se ressent ~3 dB plus bas qu'un gate crête. |
| R10 | La transition du suréchantillonneur suit la convention hiir : bande passante jusqu'à 21,6 kHz à 48 kHz. | Les replis restent au-dessus de 20 kHz. | Une constante. |
| R11 | EMBER garde ~40 dB de drive, avec un passe-bas avant l'écrêtage qui dépend du drive. | Couper le drive à 24 dB pour passer le test d'aliasing sacrifiait le son. | Plus de CPU. |
| R12 | L'alignement du chemin clair d'EMBER est vérifié par relecture du code. | Un test en boîte noire ne le distingue pas à DRIVE 0. | Une ondulation large de ±2 dB passerait inaperçue. |
| R13 | CPU de FORGE (3,5–4,8 % d'un cœur) accepté. | Le budget de la spec vise la chaîne Dual complète (< 25 %). | À revoir à l'étape 6 ; mesuré sous Windows à 5,5 % pour toute la chaîne. |
| R14 | « Au gain maximum » inclut MASTER : l'aliasing est testé sur les 3 canaux à GAIN 10 et MASTER 10. | La saturation de l'étage de puissance fait partie du gain maximum. | Plus de CPU (étage de puissance en 8x). |
| R15 | L'IR est normalisée à Σh² = 48000/fs (soit 1 à 48 kHz). | Garder le même volume de cabinet à toutes les fréquences d'échantillonnage. | Une ligne dans `Ir::prepared`. |
| R16 | Le travail du convolueur arrive par paquets tous les 64 échantillons ; accepté. | Mesuré sous Windows : le pire bloc reste à 61–67 % du temps réel. | Partitions non uniformes plus tard. |
| R17 | Les fréquences d'échantillonnage sont arrondies au Hz avant le rééchantillonnage. | `rubato` prend des entiers. | Négligeable. |
| R18 | Le test de l'accordeur utilise les prises jouées doucement ; seuil de 1 cent gardé. | Une attaque forte fait vraiment baisser la note de 1 à 5 cents. | Ajouter les prises fortes avec une fenêtre après l'attaque. |
| R19 | Le cabinet allumé est ~8 dB plus fort autour de 1 kHz que contourné ; corrigé au niveau de la chaîne (R21). | Conséquence de R15. | Un gain fixe dans `Cab`. |
| R20 | `load_user_ir` reçoit des échantillons déjà à la bonne fréquence. | Signature du plan ; l'étape 5 pourra passer à `Ir`. | Changer la signature à l'étape 5. |
| R21 | Atténuation fixe de −6 dB en sortie de chaîne. | Sans elle, le réglage par défaut écrêtait à +0,2 dBFS. | Une constante. |
| R22 | CLAMP et EMBER sont coupés par défaut. | Le plan ne donnait pas de valeur ; par défaut, c'est l'ampli et le cabinet. | Changer un défaut ne touche pas les identifiants. |
| R23 | L'accordeur n'analyse que lorsqu'il est allumé (première lecture après ~0,25 s). | Le plan exige seulement que l'analyse continue pendant la coupure. | Analyser en permanence (CPU). |
| R24 | Rust est épinglé à 1.100.1 (`rust-toolchain.toml`). | Le `stable` flottant cassait la CI à chaque nouvelle version. | Monter l'épingle. |
| R25 | Sans riffs DI, `render-all` rend les notes de `assets/di/notes` (et les riffs s'ils sont ajoutés). | Aucun riff libre n'a pu être téléchargé. | Aucun : les riffs ajoutés seront pris en compte. |
| R26 | `bench` affiche aussi le pire bloc ; seule la moyenne bloque la CI. | Exigence du plan ; le pire bloc dépend de la machine. | **À renforcer avant l'étape 6** (percentile 99,9 des blocs). |
| R27 | `render-all` calibre chaque fichier sur sa propre crête ; `render --cal` permet de forcer. | Les notes FreePats crêtent à 0 dBFS, 12 dB au-dessus de la référence. | Retirer l'autocalibration. |
| R28 | Clippy en CI vérifie aussi les tests (`--all-targets`). | Même vérification qu'en local. | Aucun. |
| R29 | Corrections de la revue finale : README de l'accordeur et nom « Tuner (mute) », fichier d'IR renommé, bytecode Python retiré, précision d'EMBER en f64, politique de licences, notes du README. Non corrigés : les lignes co-auteur de l'historique, les crêtes au-dessus de 0 dBFS à GAIN 10 / MASTER 10, l'écart de niveau entre canaux. | Le reste n'est pas bloquant pour ce jalon. | Voir les points reportés. |

## Décisions de l'étape 3

| # | Décision | Pourquoi | Si c'était une erreur |
|---|---|---|---|
| R30 | `tuner_on` n'est plus un paramètre. L'accordeur s'ouvre par l'interface et son état vit dans un atomique non enregistré. | Un projet enregistré pendant l'accordage rouvrait muet. | Un projet de l'étape 2 qui automatisait `tuner_on` perd cette piste. |
| R31 | Interface en français et en anglais. Ordre : le choix fait dans les réglages, sinon celui de l'installeur Windows (`C:\ProgramData\Boreal\install.toml`), sinon le français si le système est en français, sinon l'anglais. Les noms de paramètres vus par l'hôte restent en anglais. | Demande de l'auteur ; le projet est public. | Rien : les deux langues existent. |
| R32 | La barre du haut ne montre que ce qui marche : icône, plaque, VFD, diapason, VU, volume, réglages. A/B, ‹ › et looper arrivent avec leur fonction. | Pas de bouton mort. | Rien à défaire. |
| R33 | FORGE gagne un petit bouton **RES** et un interrupteur **EQ** ; les six grands boutons montrent le canal choisi. | Ces paramètres existaient sans place sur la façade. | Redessiner deux éléments. |
| R34 | L'accordeur est la pédale **TN-1**, toujours en tête du pédalier et hors des huit emplacements. Un clic, le diapason ou `T` l'ouvre en grand. 14 modes, affichage CENT ou STREAM. Il remplace l'aiguille prévue d'abord. | Choix de l'auteur, sur le modèle d'un vrai accordeur de pédalier. | Refaire la vue de l'accordeur. |
| R35 | Les PNG générés sont versionnés ; la CI Linux les régénère et échoue s'ils diffèrent. | Ni Python ni police à installer pour compiler. | Le dépôt grossit. |
| R36 | `UserSettings` vit dans `boreal-gui` (le plugin le réexporte) et porte aussi `a4_hz`, `vu_ref_dbfs`, `ui_scale` et `language`. | L'interface les lit et les écrit ; elle ne peut pas dépendre du plugin. | Déplacer un fichier. |
| R37 | Installeur Windows **Inno Setup 6**, en français et en anglais, construit par la CI : VST3 et CLAP dans les dossiers communs, langue écrite, désinstalleur. | Demande de l'auteur ; outil libre et bilingue. | Changer d'outil. |
| R38 | Signature par **SignPath Foundation** pour les tags `v*` seulement. La CI ne signe que si le secret existe. L'auteur fait la demande, approuve chaque signature et publie d'abord une version non signée. | L'avertissement de Windows doit disparaître ; gratuit pour un projet libre. | Refus possible : on garde l'installeur non signé et on réessaie plus tard. |
| R39 | Un seul **kit de pédales** (`tools/art/kit.py`) et des familles de boîtiers communes. | Même qualité pour toutes les pédales. | Redessiner une famille. |
| R40 | Le La de référence est une seule valeur (432 à 446 Hz). La TN-1 en montre le dernier chiffre, le VFD de la barre du haut la valeur entière pendant 1,5 s. | Un chiffre seul ne distingue pas 432 de 442. | Rien de plus que le texte du VFD. |
| R41 | Le mode et l'affichage de la TN-1 sont enregistrés dans `UserSettings` ; une valeur inconnue donne le défaut (chromatique ♭0, CENT). | Un accordeur garde son mode. | Deux champs à retirer. |
| R42 | TN-1 fidèle à la pédale de référence : prises **OUTPUT** (coupée pendant l'accordage) et **BYPASS** (toujours audible), guitare 7 cordes, basse 6 cordes, balayage de justesse, haute luminosité (STREAM/CENT tenu 2 s). Pas d'autre affichage que CENT et STREAM. | L'auteur la veut la plus fidèle possible, et veut pouvoir jouer pendant l'accordage. | Retirer la prise BYPASS. |
| R43 | Le panneau de réglages suit le standard **« Atelier »** : acier brossé, libellés en casse de phrase, nombres en VFD, un seul bouton à verrou, la calibration comme seule zone en couleur. Tout futur écran de réglages le suit. Le panneau gagne l'**entrée guitare** et la **ligne de l'hôte**. | Choix de l'auteur entre trois maquettes. | Revenir au premier panneau. |
| R44 | **Vérification locale d'abord** : `fmt`, `clippy`, tests, `art --check`, `actionlint` et la suite Windows sous Wine avant chaque push. La CI ne tourne que sur les PR, sur `main` et à la demande. | Demande de l'auteur (minutes de CI). | Ce que Wine ne reproduit pas n'est vu qu'à la CI. |

Décisions à lettre prises pendant les travaux, encore utiles à connaître :

| # | Décision | Pourquoi | Si c'était une erreur |
|---|---|---|---|
| R-m | Le titre de la fenêtre, « Boréal », reste écrit en dur dans `lib.rs`. C'est la seule exception à la règle « aucune chaîne affichée hors de `i18n.rs` ». | C'est le nom du produit, le même dans les deux langues. | Le déplacer dans `i18n.rs`. |
| R-t | Pas de push sans l'accord de l'auteur ; ce qui ne se teste que sous Windows est listé pour la CI. | Un push publie sur un dépôt public. | L'installeur est vérifié plus tard. |
| R-u | L'en-tête du plan de l'étape 3 attribue ce document à la tâche 10 : c'est une faute de frappe, c'est la tâche 11. | La tâche 11 le demande explicitement. | Aucun. |
| R-v | Licence confirmée par l'auteur : **GPL-3.0-or-later**. L'installeur l'affiche. | Les liaisons VST3 de nice-plug imposent la GPLv3. | Aucun. |
| R-w | La sortie BYPASS est une vraie deuxième prise, pas un interrupteur MUTE/THRU ; les autres vues (aiguille, chiffres) sont abandonnées. | Fidélité à la pédale de référence (R42). | Redessiner la façade de la TN-1. |
| R-x | La maquette « Atelier » est le standard de tous les écrans de réglages (R43). Le tampon ASIO n'y est pas réglable : il appartient à l'hôte. | Ni VST3 ni CLAP ne permettent de le changer. | Une tâche de plus. |
| R-y | Règle R44, demandée en cours d'étape. | Voir R44. | Voir R44. |
| R-z | Une **application autonome** (ASIO) entre dans la v1. La spec §1 disait le contraire. Elle aura sa propre spec, après cette étape. | Demande de l'auteur. | Une étape de plus. |
| R-aa | Logiciels visés élargis : REAPER, FL Studio, Cubase, Studio One, Bitwig, Cakewalk, puis OBS, Pro Tools (AAX), Logic et GarageBand (AU). Ordre : hôtes VST3 et CLAP, application autonome, AAX, AU. | Demande de l'auteur. | Seul l'ordre change. |
| (sans lettre) | `ChainSettings::tuner_thru` dans `boreal-dsp` sépare l'analyse de la coupure du son. | Un seul drapeau faisait les deux : en BYPASS, l'accordeur aurait cessé de lire. | Un champ à retirer. |
| R-bb | Toutes les instances du plugin partagent `settings.toml`. Un enregistrement relit le fichier, n'y change que le réglage touché, puis le remplace ; une fenêtre qui s'ouvre relit le fichier et donne ses valeurs à l'interface et au fil audio. Un fichier abîmé, absent ou illisible à ce moment ne change rien aux valeurs en place. La taille d'une fenêtre, elle, ne change pas quand une autre instance en choisit une autre. | Deux pistes annulaient mutuellement leurs réglages, calibration comprise. | Une instance dont on n'ouvre jamais la fenêtre garde ses anciennes valeurs jusqu'à la réouverture du projet. |
| R-cc | Tant que le fichier n'a pas de `ui_scale`, la première ouverture se fait à 100 %, ou à 75 % sous Windows si 1200 × 870 plus 80 pixels de barre de titre ne tient pas dans la zone de travail de l'écran. Rien n'est enregistré avant un choix, et le panneau montre la taille réelle. | Un portable 1080p à 125 % n'a que 816 pixels de haut. | Une constante. |
| R-dd | Sans bloc audio pendant 200 ms (ou deux fois la durée du dernier bloc s'il est plus long, 2 s au plus), les VU et l'échelle d'entrée retombent et l'accordeur s'éteint. Une mesure en cours peut être annulée. | L'hôte n'appelle plus le plugin quand l'effet est contourné : les aiguilles restaient figées. | Trois constantes dans `live.rs`. |
| (sans lettre) | La haute luminosité revient à la normale au chargement du plugin, pas à la réouverture de la fenêtre. | C'est l'équivalent de la mise sous tension de la vraie pédale. | Une ligne. |

## Vérification dans un vrai hôte (étape 3)

REAPER 7.86, en VST3 et en CLAP : la version Linux, et la version Windows sous Wine. L'interface s'ouvre à la bonne taille, les boutons tournent, l'accordeur lit la note, la calibration s'applique, et ouvrir puis fermer la fenêtre pendant la lecture ne casse rien. Trois défauts trouvés, **corrigés** et revérifiés dans REAPER :

- fermer la fenêtre avec la TN-1 ouverte (prise OUTPUT) laissait la sortie coupée : `nice-plug-egui` 0.6.0 déclare `editor_closed` mais ne l'appelle jamais. L'éditeur rend maintenant sa propre fenêtre (`BorealWindow`), que l'hôte détruit en la fermant : la fenêtre de baseview d'abord, puis le nettoyage. La TN-1 et les réglages se ferment, une mesure en cours s'arrête, un geste en cours est terminé auprès de l'hôte ;
- sous Linux, changer la taille de la fenêtre agrandissait le contenu mais pas la fenêtre, jusqu'à la réouverture : baseview ignore la demande quand la fenêtre est déclarée non redimensionnable. Elle est maintenant déclarée redimensionnable auprès de baseview, sous Linux et macOS seulement, et toujours pas auprès de l'hôte. macOS a le même code dans baseview, mais n'a pas été essayé. Au passage, 125, puis 75, puis 100 % donnait 871 pixels de haut au lieu de 870 (arrondis en chaîne) : la taille exacte est maintenant demandée à chaque fois ;
- la bulle de valeur d'un bouton se mettait en colonne dès que le texte s'élargissait pendant le geste : son texte est maintenant mis en page avant d'être placé.

Changer d'entrée guitare abandonne une crête mesurée sur l'ancienne entrée, et relance une mesure en cours.

Corrigé ensuite, après la revue de toute la branche :

- masquer la fenêtre sans la détruire, comme un hôte CLAP peut le faire, vaut fermeture : la sortie n'est plus coupée, la mesure s'arrête, le geste en cours est terminé ; la fenêtre remontrée repart comme une neuve (test avec la vraie fenêtre ; REAPER, lui, la détruit) ;
- après une taille refusée par l'hôte, revenir à 100 % donnait une fenêtre de 800 × 580 : la taille exacte est maintenant toujours demandée après un changement (test avec un hôte qui refuse) ;
- sous Linux, une fenêtre fermée dès son ouverture bloquait l'hôte pour toujours : baseview oublie une demande d'arrêt faite avant que sa boucle démarre. L'ouverture attend maintenant que cette boucle tourne ;
- dans REAPER pour Linux : deux instances (VST3 et CLAP) sur le même fichier gardent chacune les réglages de l'autre, et les VU, l'échelle et l'accordeur retombent quand l'effet est contourné.

Un clic n'a pas d'effet s'il arrive avant la première image de la fenêtre (environ 0,1 s ici, en rendu logiciel) : egui ne connaît encore aucun bouton. Laissé tel quel.

Les tests de `crates/boreal-plugin/tests/editor_window.rs` ouvrent la vraie fenêtre sous Linux, avec Xvfb s'il n'y a pas d'écran.

## Points reportés

Faits **à l'étape 3** :
- [x] lecture de l'accordeur publiée vers l'interface sans verrou, La borné, lectures invalides ignorées ;
- [x] la calibration écrit dans un fichier temporaire puis renomme ;
- [x] tests de `CalibrationMeter` : silence, arrondi à 0,5 dB, bloc à cheval sur 5 s ;
- [x] `tuner_on` n'est plus enregistré avec le projet (R30) ;
- [x] un accord n'affiche plus de note ;
- [x] commentaire de `tools/art/gear.py` reformulé sans nom de micro.

**Prochaine étape**, avec sa propre spec :
- application autonome avec ASIO (R-z) : pilote, périphérique, entrée, fréquence et tampon dans un panneau « Atelier ».

**Autres logiciels** (R-aa) :
- OBS charge le VST3 à partir de la version 33.1, encore en bêta en décembre 2026 : l'affichage de l'interface y reste à vérifier ;
- AAX : lire la licence dans le SDK avant de commencer ; la signature demande un compte et une clé matérielle ;
- AU : compilable sur la CI macOS, mais il faut un Mac pour valider à l'oreille ;
- vérifier Ableton Live, SoundCraft et les autres hôtes de la liste sur un vrai Windows.

À faire **à l'étape 4** (reste du pédalier) :
- accordages nommés et points de cordes dans l'accordeur.

À faire **à l'étape 5** (IR de l'utilisateur, mode Dual) :
- refuser les en-têtes WAV dont la fréquence sort de 8–768 kHz (**bloquant** avant de charger des IR de l'utilisateur) ;
- tests : pas de pré-délai après rééchantillonnage, WAV 24 bits stéréo et 32 bits entiers, IR de l'utilisateur conservée après un changement de fréquence ;
- décaler la phase du second convolueur en Dual pour que leurs paquets ne tombent pas sur le même bloc ;
- ampli B et boîte SPLIT dans la fenêtre.

À faire **avant l'étape 6** (budget CPU bloquant) :
- mesurer le CPU avec des boutons automatisés (un essai a montré +43 % pour FORGE automatisé en continu) ;
- bloquer la CI sur un percentile élevé des blocs (R26) ;
- coefficients de l'égaliseur graphique recalculés à chaque échantillon suréchantillonné pendant une rampe.

À faire **à l'étape 7** (WARP, HOWL) :
- CLAMP contre le souffle : il ferme dans les silences, mais la queue des notes le tient ouvert et le souffle s'entend dans les sons très saturés. À revoir : réglages par défaut, câblage à quatre câbles, expandeur. **Fait le 22 décembre 2026** : voir `2026-12-22-accordeur-fenetre-gate-decisions.md` ;
- redessiner ANVIL, WARP, HOWL et SPLIT avec le kit (R39) dans la maquette, ainsi que les aperçus du design system : la carte « Pedal » dessine encore les anciennes CLAMP et EMBER (`previews3.py`), et la carte « Tuner » montre l'ancienne aiguille et n'a pas de générateur dans le dépôt.

Sans échéance (tests à renforcer, documentation, confort) :
- **testkit** : `should_panic` sans `expected` ; pas de test de calibration absolue de `magnitude_db_at` ; `aliasing_db` panique sur une entrée vide et n'a pas de sens sous ~12 cases ; `aliasing_probe_hz` retombe en silence ; `assert_no_click` dépend de la phase ;
- **filtres et suréchantillonneur** : coefficients `Biquad` en f32 ; à 44,1 kHz, la bande 22–24 kHz se replie à −85 dB ; balayage 8x grossier ; contrôles de bornes dans `AllpassChain::tick` ;
- **CLAMP** : pas de test direct de l'hystérésis, du maintien ou de l'attaque ; pas de test de changement de fréquence ; plages non bornées dans `Clamp::set` et dupliquées dans `params.rs` ;
- **EMBER** : aliasing vérifié à 48 kHz seulement ; DRIVE 0 vérifié à 192 kHz seulement ;
- **FORGE** :
  - le sag n'est qu'une baisse de niveau (choix de son à juger à l'oreille) ;
  - chiffres de pente à corriger dans la documentation ;
  - `fast_tanh` change NaN en ±1 ;
  - le passe-bas de l'étage 0 est configuré mais jamais appliqué ;
  - marge de clic au changement de canal à 0,94 ;
  - le canal 1 a plus de distorsion à GAIN 0 qu'à GAIN 2 ;
- **cabinet** : pas de test de durée de fondu ni de bascule en plein fondu ; une IR très courte (1 échantillon) est étalée par le rééchantillonnage ; `ASSETS.md` n'a pas le sha256 des notes livrées ;
- **chaîne** : pas de test du fondu de la coupure de l'accordeur ; `chain_tuner_mutes` saute 192 kHz ; le commentaire de `Chain::reset` promet trop ; les pédales contournées consomment du CPU (voulu, pour une latence constante) ;
- **boreal-render** :
  - les tests d'arguments invalides ne distinguent pas une panique d'une vraie erreur ;
  - la vérification de crête ne regarde qu'un côté ;
  - le test `tune` ne regarde que les lignes E2 ;
  - plages plus larges que la spec ;
  - le décodage WAV et le rééchantillonnage sont dupliqués de `cab/ir.rs` ;
  - E4 en clean passe le seuil RMS de −40 dBFS par 0,03 dB ;
- **CI** : le validateur VST3 est construit depuis le `HEAD` du SDK ; les actions de `ci.yml` (droits en lecture seule) sont épinglées par étiquette, celles de `release.yml` par sha ;
- **README** : pas de note pour Gatekeeper sur macOS ;
- **accordeur (analyse)** :
  - une vérification de l'accord dans `tuner_rejects_noise_and_silence` ne teste plus rien ;
  - pas de test d'une corde très grave à fondamentale faible dans le bruit de secteur ;
  - la documentation de `nearest_note` ne dit pas que le La est borné ;
- **images et kit** :
  - des positions sont écrites à deux endroits (jacks de `window3`, zones cliquables, zone de prise des boutons, échelle d'entrée du panneau) ;
  - paramètre mort `kit_pedals(rest=False)` ; ombres de la TN-1 et de CLAMP identiques en double ;
  - un caractère absent de la police, ou une espace dans un texte en arc, fait planter le script ;
  - la lueur du VFD est écrite en dur dans `gear.py` ;
  - `vfd_font.json` peut s'écarter de `gear2.FONT` sans que rien ne le signale ;
  - la clé de cache des filmstrips du kit ignore l'échelle de la face ; mesure des textes dupliquée entre `kit.py` et `textpath.py` ;
  - noms peu cohérents (`jewel`, `led`), image `chan_lamp_off` prise au premier appel ; l'export vide son dossier de sortie sans prévenir ;
  - anneaux de graduation de FORGE à 1,8 px l'un de l'autre (à juger à l'œil) ;
- **interface, dessin** : pas de marge d'un demi-texel entre les images d'un filmstrip ; pas de mipmaps à 75 % ; textures décodées deux fois à l'ouverture sur un écran haute densité ;
- **interface, gestes** : un glisser commencé pendant un geste de molette ne fait rien ; le dépassement au-delà de 0 ou 1 est perdu ; pas de test de la molette en butée, d'un glisser qui traverse un autre bouton ni du volume de sortie ;
- **interface, tests** : le chemin « animations réduites » n'est testé qu'en partie ; pas de test que PITCH en butée n'écrit pas le fichier ; pas de capture du panneau à 75 % et 125 % ; le code de liaison avec l'hôte (`BorealApp`) n'a pas de test ;
- **interface, code** : `app.rs` est long ; l'accordeur et les réglages s'importent l'un l'autre ; clé de texte `Language` et champ `ScaleRequest::size` inutilisés ; `install_file()` rend un chemin vide au lieu d'un `Option` ; l'énumération privée `From` masque celle de Rust ; correspondance des prises de la TN-1 écrite deux fois ;
- **réglages** :
  - deux hôtes ouverts ensemble qui enregistrent dans la même milliseconde peuvent encore perdre un des deux changements ; un enregistrement efface les commentaires écrits à la main dans le fichier ;
  - le changement d'entrée est une coupure nette, qui peut cliquer ;
  - `ui_scale` écrit avec une décimale fait rejeter tout le fichier ;
  - sans dossier de configuration, rien n'est enregistré et rien ne le dit ;
  - une erreur d'enregistrement ne se voit pas quand la TN-1 est ouverte, et le message du système reste en anglais ;
  - « calibrée » touche « Entrée en direct » près de −40 dBFS ;
  - le dossier n'est pas synchronisé après le renommage ; un fichier tenu par un autre programme sous Windows peut bloquer l'interface environ 200 ms (un fichier en lecture seule échoue tout de suite) ; deux tests laissent un dossier temporaire ;
  - la ligne de l'hôte montre le bloc maximal annoncé, qui peut dépasser les blocs reçus ;
  - un hôte qui refuse une taille plus grande laisse une fenêtre à l'ancienne taille avec un contenu agrandi, donc coupé ; revenir à 100 % marche ;
  - la taille de la première ouverture suppose que la fenêtre suit l'échelle de Windows ; dans un hôte conscient du DPI par écran (première version) qui ne donne pas l'échelle au plugin, elle est plus petite que nécessaire ;
- **journal** : le plugin est compilé sans journal ; si la fenêtre ne peut pas s'ouvrir (OpenGL absent), elle reste vide et rien ne dit pourquoi ;
- **« réduire les animations »** : lu sous Windows seulement ; à faire sur macOS ;
- **installeur** : la fermeture proposée d'un hôte ouvert (`CloseApplicationsFilter`) n'a pas été essayée avec un hôte ouvert (sous Wine, l'installeur déclare bien les deux plugins au Restart Manager) : à vérifier sur un vrai Windows ; l'échec d'écriture de `install.toml` n'est que dans le journal ; la taille des images de l'assistant n'est pas comparée à leur nom ; petite image posée sur du blanc ; la page de licence française montre la GPL en anglais ; expression de version dupliquée entre `ci.yml` et `release.yml` ; Inno Setup non épinglé si la CI doit l'installer.
