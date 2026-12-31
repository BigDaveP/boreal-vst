---
name: nouvelle-pedale
description: Use when someone wants to create, change, check or submit a guitar pedal (effect) for Boréal, describes a pedal sound they would like, or gets a failed rule (F, B, S, V, A, T, M, L) from `cargo xtask pedal`. Aussi quand on demande de créer, modifier, vérifier ou proposer une pédale.
---

# Créer une pédale pour Boréal

Une pédale est un seul fichier, `pedals/<auteur>.<pedale>/pedal.json`, sans aucun code. Le but n'est pas de passer les tests : c'est une pédale que la personne garde sur son pédalier.

Réponds dans la langue de la personne, sans jargon. Elle joue de la guitare ; elle ne programme pas forcément.

## À lire d'abord

- `docs/standard/pedales.md` : la fiche, la façade et toutes les règles.
- `docs/standard/blocs.md` : les blocs du circuit et leurs bornes.
- La pédale de `pedals/` la plus proche de ce qui est demandé. Pars de sa structure, pas de ses valeurs, et lis « Écarts connus » du standard : quelques-unes échouent encore à une règle.

## Étapes

1. **Comprendre le son.** S'il manque une de ces réponses, pose les questions en une seule fois : quel son, dans quel genre de musique ? Qu'est-ce qui manque aux pédales actuelles ? Quels gestes sur les boutons ? Sous quel nom publier, et la licence `CC-BY-4.0` convient-elle (chacun peut reprendre la pédale en la créditant) ? Un nom de pédale connue sert à comprendre le son ; il n'entre jamais dans le fichier.
2. **Choisir le nom.** Cherche « nom + effet + pedal » et « nom + effet + plugin » sur le web (règle M2). Déjà pris pour un effet du même genre, ou jeu de mots sur une pédale connue : propose-en trois autres, vérifiés aussi. Pas de réponse : continue avec le premier et dis-le en premier dans ton message. Si la personne en choisit un autre, change `name`, `id` et le dossier ensemble. Après la publication, ils ne changent plus.
3. **Dessiner le circuit** : une ligne par bloc, avec sa raison en mots de guitariste (« coupe les graves pour garder le palm mute serré »). Un bloc sans raison s'enlève.
4. **Écrire `pedal.json`.** 1 à 4 boutons ; le reste dans les vis.
5. **Vérifier :** `cargo xtask pedal pedals/<id>`. Corrige la cause, puis recommence jusqu'à zéro `FAIL`. Lis ensuite le tableau « what it does » : est-ce le son demandé ? Chaque bouton fait-il ce que dit son nom ? **Une pédale peut passer toutes les règles et être mauvaise** ; dans ce cas, reviens au circuit.
6. **Regarder** `target/pedals/<id>.png` pour vrai, à côté des pédales du même genre (`cargo xtask pedal pedals/burr` dessine BURR). Même couleur ou même dessin qu'une autre : change. Le critère est celui de https://github.com/erkamyaman/unslop-anything : cette façade pourrait-elle appartenir à n'importe quelle autre pédale ? Si oui, elle n'est pas finie.
7. **Faire écouter** `target/pedals/<id>.wav` : son clair sans la pédale, puis avec ; son saturé sans, puis avec. La phrase est en mi : pour un autre accordage, la vraie réponse vient de sa guitare. Tu ne peux pas entendre. Dis ce que les mesures montrent, et demande ce que la personne entend.
8. **Ajuster** d'après ses mots, une chose à la fois, et repasse à l'étape 5.
9. **Proposer la pédale** seulement quand la personne l'a écoutée et le demande.

## Ses mots, tes blocs

| Elle dit | Essaie |
|---|---|
| boueux, mou dans les graves | `highpass` plus haut **avant** le `clip` |
| criard, abeille dans une boîte | `lowpass` plus bas **après** le `clip` |
| mince | baisser le `highpass` d'avant, ou `peak` vers 200 à 400 Hz après |
| pas assez de mordant | `peak` vers 2 à 4 kHz après le `clip` |
| trop poli | `curve` `hard` ou `diode`, ou un second étage `gain` + `clip` |
| une salle, une église | `reverb`, puis `blend` avec `input` ; sorte `reverb` |
| plus haut, plus bas, une harmonie | `pitch`, puis `mix` avec `input` |
| ça respire mal, trop écrasé | moins de `gain`, ou `mix` avec `input` |
| donne le mal de mer | moins d'`amount` dans le `mod`, `lfo` plus lent |

## Quand une règle échoue

| Règle | Cause habituelle | Correction |
|---|---|---|
| S5 | trop d'aigus dans la saturation, ou presque plus de son à la sortie | `quality` `high` sur le premier `clip` et sur les `octave` ; `lowpass` avant le `clip` ; resserrer la plage du gain ou de la tonalité |
| S8 | saturation forte sans filtre après | `highpass`, `slope` 6, 30 Hz, après le dernier `clip` |
| V1 | volume d'origine mal choisi | changer `from` et `to` du bloc de volume, pour que 5 tombe juste |
| V2 | haut du bouton de volume trop fort | baisser `to` |
| V4 | `feedback` trop haut | baisser le maximum |
| V5 | les deux côtés s'annulent | moins de `spread`, ou plus de son propre |
| A3, B3 | mots trop longs | un mot plus court |

La correction va dans `pedal.json`. Les limites, les tests et la liste `gaps` ne changent pas pour faire passer une pédale : si une règle te paraît fausse, dis-le à la personne, chiffres à l'appui.

## « Je suis pressé »

Raccourcis les questions et les essais de couleur. Le nom vérifié, la commande sans `FAIL` et l'écoute par la personne restent : sans eux, la pédale lui revient à la validation, et elle perd une semaine.

## Ce que les blocs ne font pas

Agir à deux endroits du signal, écouter la guitare avant les autres pédales ou charger un enregistrement demande un bloc qui n'existe pas. Dis-le tout de suite, propose ce qui s'en approche, et n'ajoute pas de code à la place. Un nouveau bloc est une proposition à part, pour tout le projet.

## Pour proposer

Une branche, un commit qui ne contient que `pedals/<id>/`, une pull request avec : la phrase de la pédale, l'image, l'extrait, le rapport de `cargo xtask pedal` au complet, les réglages préférés de la personne, et ce que la recherche du nom a donné. Préviens-la : quelqu'un de Boréal l'écoute et répond en 7 jours au plus.
