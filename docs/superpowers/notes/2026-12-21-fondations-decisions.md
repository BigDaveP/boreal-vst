# Boréal, étapes 1 et 2 : décisions prises en route et points reportés

Ce document garde la trace des choix faits pendant la construction de la branche `feat/fondations` (plan `docs/superpowers/plans/2026-12-21-boreal-fondations-premier-son.md`), là où le plan ou la spec ne tranchaient pas. Chaque décision dit ce qu'elle coûte si elle était mauvaise.

## Décisions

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

## Points reportés

À faire **à l'étape 3** (interface, assistant de calibration, affichage de l'accordeur) :
- publier la lecture de l'accordeur vers l'interface sans verrou ; la ramener à A4 borné ; ignorer les lectures invalides (`nearest_note` sur f ≤ 0) ;
- l'assistant de calibration écrit dans un fichier temporaire puis renomme (aujourd'hui `save_to` écrit en place) ;
- tests de `CalibrationMeter` : branche −60 dBFS, arrondi à 0,5 dB, bloc à cheval sur 5 s ;
- `tuner_on` est enregistré avec le projet : un projet sauvegardé pendant l'accordage rouvre muet ;
- un accord donne une lecture stable sur E1 : prévoir un filtre de polyphonie pour l'affichage ;
- le commentaire « SM57-style » dans `tools/art/gear.py` est à reformuler.

À faire **à l'étape 5** (IR de l'utilisateur, mode Dual) :
- refuser les en-têtes WAV dont la fréquence sort de 8–768 kHz (**bloquant** avant de charger des IR de l'utilisateur) ;
- tests : pas de pré-délai après rééchantillonnage, WAV 24 bits stéréo et 32 bits entiers, IR de l'utilisateur conservée après un changement de fréquence ;
- décaler la phase du second convolueur en Dual pour que leurs paquets ne tombent pas sur le même bloc.

À faire **avant l'étape 6** (budget CPU bloquant) :
- mesurer le CPU avec des boutons automatisés (un essai a montré +43 % pour FORGE automatisé en continu) ;
- bloquer la CI sur un percentile élevé des blocs (R26) ;
- coefficients de l'égaliseur graphique recalculés à chaque échantillon suréchantillonné pendant une rampe.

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
- **CI** : le validateur VST3 est construit depuis le `HEAD` du SDK et les actions sont épinglées par étiquette, pas par sha ;
- **README** : pas de note pour Gatekeeper sur macOS.
