# Sélecteur de pédales : plan

Conception : `docs/superpowers/specs/2026-12-22-boreal-pedalier-avant-apres-design.md`, §3 (images `selecteur-*.png`). Exécution dans la même session, une tâche à la fois, tests d'abord.

**Contraintes** : le son du pédalier par défaut ne change pas d'un octet ; aucun identifiant existant ne change ; le fil audio ne lit qu'un atomique ; aucune pédale sans son ne paraît dans le sélecteur ; aucun nom provisoire dans une sauvegarde avant l'accord de l'auteur.

**Choix faits ici**
- La fenêtre de jeu garde l'ampli où il est et les pédales à 150 % tant qu'elles entrent. Les pédales d'après l'ampli sont à droite, après un espace ; quand une rangée les ferait trop petites, chaque partie a la sienne. Remplace la disposition en trois zones du §3.
- Les câbles sont dessinés en direct : les images `floor_cables*` disparaissent.
- L'essai (« Avec / Sans ») ne touche ni la sauvegarde ni les paramètres. Fermer le sélecteur l'annule.

| Tâche | Fichiers | Preuve |
|---|---|---|
| 1. Pédalier : `Place`, `usual_place`, `insert`, `remove`, `move_to`, essai `SharedBoard::try_out` | `gui/src/board.rs` | tests du module |
| 2. Catalogue : catégories, tri, recherche sans accents, favorites | `gui/src/catalog.rs`, `favorites.rs` | tests du module, cent pédales |
| 3. Disposition et câbles | `gui/src/layout.rs`, `views/cables.rs`, `tools/art/export.py` | tests : rien ne se chevauche, 1 à 12 pédales |
| 4. Fenêtre de jeu : pédalier vivant, glisser-déposer | `views/floor.rs`, `app.rs` | `tests/board_view.rs` |
| 5. Sélecteur | `views/browser.rs`, `app.rs` | `tests/browser.rs`, captures |
| 6. Suite complète, CLAP, VST3, Windows | | sorties des validateurs |

**À surveiller** : projet chargé pendant un essai ; pédale d'une version plus récente sur le pédalier ; fenêtre fermée en plein glissement ; `T` ou Échap tapés dans la recherche ; plus de pédales que de place.
