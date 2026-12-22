# Boréal : accordeur en direct, fenêtre réorganisée, gate qui agit en jouant

Complète `2026-12-20-boreal-design.md` (§5.2, §5.8, §6.4). En cas de conflit, ce document l'emporte.

## 1. L'intention

L'auteur a installé Boréal sur Windows et a joué avec. Trois choses l'ont gêné :

- **Accordeur** : il voyait des chiffres (numéros de corde) au lieu de E, A, D. En concert, il laisse l'accordeur allumé et y jette un œil ; ici il faut l'ouvrir.
- **Fenêtre** : elle fait brouillon, et le bas (rack vide) prend de la place pour rien. Il veut un pédalier plus gros.
- **Gate** : avec beaucoup de distorsion, le bruit s'entend *pendant* qu'il joue. CLAMP n'est qu'une porte : elle est grande ouverte dès qu'il joue.

## 2. Objectifs, non-objectifs, anti-objectifs

**Objectifs**
- Lire la note jouée en un coup d'œil, sans clic, sans couper le son.
- Pédales 50 % plus grosses, ampli centré, plus de zone vide.
- Baisser le bruit pendant le jeu sans abîmer les notes tenues ni les harmoniques.

**Non-objectifs** : nouveaux amplis, nouvelles pédales, rack, réordonnancement des pédales, application autonome.

**Anti-objectifs**
- Changer le son que l'auteur aime. À la même position des boutons, une corde qui sonne fort sort comme avant (§5.3).
- Ajouter de la latence.
- Rendre illisibles les projets déjà enregistrés : aucun identifiant de paramètre ne change.

## 3. L'accordeur

**Toujours en marche.** L'analyse tourne en permanence, que la TN-1 soit ouverte ou non. Elle écoute le signal calibré, avant CLAMP. Ouvrir la TN-1 garde son rôle : la grande vue, et le son coupé (prise OUTPUT) ou non (prise BYPASS).

**Deux affichages permanents**
- **Barre du haut**, à droite du nom de preset : un afficheur VFD avec la note et son octave en grosses lettres (`D2`, `F#3`), et 15 segments pour l'écart : vert au centre, ambre près, rouge loin. Un clic ouvre la TN-1.
- **La TN-1 sur le pédalier** s'allume en direct : lettre, aiguille, flèches, CHECK. Mêmes lumières que la grande vue.

Sans note claire, la dernière lecture reste 1 s, puis l'afficheur montre `--` et la petite pédale s'éteint.

Une nouvelle note s'affiche après 70 ms de lecture, ou 120 ms si elle est exactement à une octave de la note affichée ; un silence de 60 ms ou moins met ce compte en pause, une autre note le remet à zéro.

**Toujours la vraie note, jamais un chiffre**
- Un D joué affiche D, dans tous les modes. `#` pour les altérations.
- GUITAR et BASS gardent leur utilité : ils visent la corde la plus proche de l'accordage choisi. Ils affichent la **lettre** de cette corde au lieu de son numéro. Une corde visée altérée (E♭) s'affiche en dièse (D#).
- Les positions CHROMATIC ♭1 et ♭2 transposaient l'affichage : un D s'y lisait E. MODE les saute, et un réglage enregistré sur l'une d'elles revient à CHROMATIC. Le dessin de la pédale ne change pas.

**Au premier lancement après la mise à jour**, le mode revient une fois à CHROMATIC, pour que l'auteur ne retombe pas sur le mode GUITAR qu'il a enregistré sans le vouloir.

## 4. La fenêtre

Reste 1200 × 870. De haut en bas :

| Zone | Aujourd'hui | Nouveau |
|---|---|---|
| Barre du haut | 0 à 56 | 0 à 56, avec l'accordeur en direct |
| Pédalier | 56 à 338 | 56 à 430 |
| Ampli et baffle | 338 à 672 | 430 à 870, centrés, à 120 % |
| Rack | 672 à 870 (vide) | retiré tant qu'aucun effet n'existe |

- Pédales à **150 %** (150 px de large pour une compacte). Boutons, zones de clic, câbles et étiquettes suivent la même échelle.
- Le câble va de la dernière pédale à l'entrée de l'ampli par la droite, sans passer sur les boutons.
- Les images sont regénérées à la nouvelle taille (pas d'agrandissement flou), nettes jusqu'au zoom de 150 %.
- **Pour plus tard** : huit pédales tiennent sur une rangée à 100 %, donc le pédalier passera de 150 à 100 % selon leur nombre. Deux amplis tiendront côte à côte à 100 %. Le rack reviendra en tiroir repliable. Rien de cela n'est construit ici.

Référence visuelle : la maquette montrée à l'auteur le 22 décembre 2026 ; elle devient l'image attendue du test de rendu.

## 5. Le gate

### 5.1 Ce que CLAMP fait maintenant

CLAMP écoute toujours la **guitare propre**, à son entrée, et agit à deux endroits : à l'entrée (avant EMBER et l'ampli) et **après le baffle**, là où le bruit amplifié se trouve. C'est le branchement « 4 câbles » d'un vrai gate, fait sans câble.

1. **À l'entrée, un expandeur doux** remplace la porte : plus la corde descend vers le seuil, plus le signal baisse. Pas de coupure sèche.
2. **À la sortie, un deuxième expandeur** suit la même corde.
3. **À la sortie, un filtre qui se referme** : quand la corde s'éteint, les aigus de la sortie ne sont plus que du souffle. Le filtre descend de 16 kHz (corde forte) jusqu'à 1,8 kHz (corde éteinte), et se rouvre à l'attaque. Il suit le **niveau** de la corde, pas ses aigus : la guitare de l'auteur est sombre (la bande 2,5-6 kHz est près de 50 dB sous le total), un filtre qui suivrait les aigus se refermerait sur des notes pleines.

### 5.2 Les boutons

Les mêmes, avec les mêmes identifiants et les mêmes plages :
- **THRESH** : jusqu'où la corde peut descendre avant que le gate la retienne. Bas, il ne nettoie que les silences ; monté, il nettoie aussi les arrêts et les fins de notes pendant le jeu.
- **DECAY** : la vitesse à laquelle le gate se referme.
- La lampe CHECK garde son comportement actuel.

CLAMP éteinte : aucun des trois effets, le signal passe tel quel.

### 5.3 Ce qui doit être vrai

*Révisé le 22 décembre 2026 après l'écoute de l'auteur. La première version commençait à baisser tout le son 10 dB au-dessus de THRESH et mangeait la résonance grave des palm mutes. L'auteur a retenu la version où le gate ferme d'abord les aigus et ne touche au corps que sous THRESH (« −42 est bon, −36 coupe encore »).*

Valeurs retenues (niveau de la corde par rapport à THRESH) :
- **Expandeur d'entrée** : rien au-dessus de THRESH, pente 0,5 en dessous.
- **Expandeur de sortie** : rien au-dessus de THRESH, pente 0,5 en dessous, puis 3 dB de plus par dB à partir de 6 dB sous THRESH, pour de vrais silences.
- **Filtre de sortie** : 1,8 kHz à THRESH, une octave plus haut tous les 4 dB ; il disparaît du chemin entre 3 et 6 dB au-dessus de THRESH.

Critères :
- **Le jeu reste entier.** Corde au-dessus de THRESH : le corps (sous 1 kHz) perd au plus 0,5 dB. Cela vaut pour les cordes graves et moyennes ; une note aiguë (à partir du ré 4 environ) qui s'éteint juste à THRESH peut perdre environ 1,4 dB, à cause du filtre choisi à l'oreille. Corde 6 dB ou plus au-dessus : rien ne change.
- **Une note ou un accord qui meurt descend d'un seul geste** : jamais de remontée de plus de 0,5 dB, jamais plus de 6 dB de chute en 20 ms. Vaut aussi pour les accords de puissance, jusqu'au drop A. Un battement plus lent (tierce grave, drop B) peut encore faire bouger le gate une fois sous THRESH.
- **Les silences sont vrais** : souffle 10 dB sous THRESH, au moins 25 dB de moins sur 1,8 à 8 kHz ; 20 dB sous THRESH, au moins 55 dB. Entre les deux, la fermeture est progressive (environ 14 dB à 6 dB sous THRESH) : c'est le prix des courbes choisies à l'oreille.
- **Le souffle sous une note qui meurt** : guitare bruyante (bruit simulé de −62 dBFS), note sombre arrivée à THRESH : au moins 6 dB d'aigus en moins que sans gate. Au-dessus de THRESH + 6 dB, le gate ne corrige pas le souffle sous la note : il y est transparent, et c'est ce que l'auteur a choisi. Ce point remplace l'ancien critère de 2 dB.
- **L'attaque après un silence passe** : à THRESH −42, note de −20 dBFS, les 10 premières ms perdent au plus 1,5 dB.
- **DECAY règle bien la fermeture** sur toute sa plage : 60 dB de chute en `decay_ms`, de 5 à 500 ms, à 15 % ou 5 ms près, une fois passé le maintien fixe de l'écoute.
- **Sur le vrai riff de l'auteur** (prise sèche, ses réglages, DECAY 188), THRESH à −42 : les aigus des arrêts (corde sous −48 dBFS) baissent d'au moins 10 dB sur la prise entière et 4 dB dans le riff seul (l'écoute maintenue assez longtemps pour ne pas hacher les accords retarde la fermeture dans les arrêts très courts), les moments joués (au-dessus de −30 dBFS) ne bougent pas, et le corps perd au plus 0,5 dB tant que la corde est au-dessus de −48 dBFS. Cette prise reste locale : un test du dépôt reproduit la situation avec un signal fabriqué.
- Aucune latence ajoutée. L'écoute de la corde est retardée de la latence d'EMBER et de l'ampli, pour que la sortie se referme au bon moment.

La vraie guitare de l'auteur est très silencieuse (−94 dBFS). Ce qu'il entend vient surtout du gain d'EMBER et de l'ampli, qui remonte les petits bruits de cordes. La validation finale se fait à son oreille.

## 6. Approches considérées

**Gate**
- *Porte à l'entrée seulement* (aujourd'hui) : simple, mais n'agit jamais pendant le jeu.
- *Porte à la sortie pilotée par la guitare* : coupe mieux les silences, ne fait rien sous une note tenue.
- **Deux expandeurs et un filtre** (retenu) : agit pendant la descente de la note. Plus de réglage interne à faire, caché à l'utilisateur.
- *Réduction de bruit spectrale* : plus efficace sur le papier, mais ajoute de la latence et des artéfacts.

**Accordeur**
- **Afficheur en haut et pédale allumée** (retenu) : lisible de loin, et fidèle à une vraie pédale.
- *Pédale seulement* : trop petite pour un coup d'œil en jouant.

**Fenêtre**
- **Retirer le rack et agrandir** (retenu).
- *Rétrécir la fenêtre* : ne répond pas à la demande d'un pédalier plus gros.

## 7. Tests

- Accordeur : chaque corde en accordage D standard affiche sa lettre, dans les trois familles de modes ; la note est lue TN-1 fermée ; le son n'est jamais coupé TN-1 fermée ; coût processeur de l'analyse permanente mesuré et noté.
- Fenêtre : images de référence au repos, en accord, TN-1 ouverte, à 75, 100 et 150 % ; chaque bouton répond à sa nouvelle place.
- Gate : les critères de 5.3, à 44,1, 48 et 96 kHz et en blocs de 64 ; aucune allocation dans le fil audio ; latence inchangée.
- Projet enregistré avec la version actuelle : s'ouvre avec les mêmes valeurs.
- Tout passe en local, Windows compris, avant toute poussée (règle R44).

## 8. À corriger en premier

Trois défauts mineurs laissés par la revue précédente, dans `crates/boreal-gui/src/app.rs` : la lecture de `hidden` avant le verrou (le son peut rester coupé, Linux) ; un enregistrement raté qui peut écraser la valeur plus récente d'une autre instance ; resélectionner l'option affichée n'écrit rien même si une autre instance a changé le fichier.

## 9. Laissé au constructeur

Le découpage des fichiers, les constantes de temps du gate, la façon d'exporter les images, la forme exacte des segments de l'afficheur (selon la maquette).
