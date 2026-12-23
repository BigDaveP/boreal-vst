# Boréal

**Boréal** est un plugin VST3/CLAP de simulation d'amplis, de pédales, d'effets et d'accordeur, pour le métal, le rock et la guitare électro-acoustique. Ce design system décrit son apparence : il sert de référence pour coder l'interface (en Rust) et pour juger les maquettes.

## L'idée : un feu dans la nuit boréale

La forêt d'épinettes la nuit, une aurore boréale au-dessus, un feu de camp en dessous. Tout le système vient de cette image :

- **la nuit** : le fond bleu-noir (`bg-000` à `bg-400`), silencieux ;
- **le feu** (`ember-500`, orange) : les lampes, les voyants, la saturation, la signature ;
- **l'aurore** (`aurora-400`, vert-turquoise) : les afficheurs VFD, l'accordeur juste, les effets de temps (delay, reverb) ;
- **l'épinette noire** : le bois, l'acoustique, et le cœur du logo.

## Le logo

**La plaque émaillée** : « Boréal » en lettres attachées crème, avec son trait souligné, sur une plaque d'émail noir en forme de pilule, cerclée de chrome, avec un filet de laiton à l'intérieur. Une braise en cabochon termine le trait. On la visse sur la grille des amplis comme un vrai logo d'ampli, et elle tient dans la barre du haut du plugin.

**L'icône** reprend les matières de la plaque : un cercle de chrome, l'émail nuit, le filet de laiton, un ruban d'aurore, une épinette crème dessinée fidèlement (branches tombantes, aiguilles qui pendent), et la braise. À 24 px et moins, il reste le chrome, la nuit, l'épinette et un point de braise.

**Le script seul**, sans plaque, sert seulement là où la plaque ne rentre pas.

Les polices du logo sont converties en tracés : elles n'existent que dans le logo, jamais dans l'interface.

## La direction

- **Produit** : un rig complet (pédalier, deux amplis, rack) pour enregistrer sa guitare dans Ableton.
- **Usage** : en studio, guitare sur l'épaule, une main sur la souris. On doit comprendre le son d'un coup d'œil, sans lire.
- **Caractère** : du vrai matériel, usé juste ce qu'il faut, lourd et précis.
- **Le point lumineux** : le matériel lui-même. Les pédales et les amplis portent les couleurs et les matières ; la barre du haut et le fond restent dans la nuit.
- **La signature** : la braise (`ember-500`). Tout ce qui est allumé l'est avec la même lumière orange, comme la lampe d'un ampli.

## Principes

1. **Du matériel, pas des cartes.** Chaque élément est un objet réel vu comme on le voit en vrai : les pédales de dessus sur le pédalier, les amplis de face, le rack de face. Pas de panneaux arrondis à bordure, pas de bandeaux de couleur.
2. **Pas de texte que le vrai matériel n'aurait pas.** Le nom sérigraphié, les étiquettes des boutons, un afficheur 7 segments quand il faut un chiffre. Pas de sous-titres, pas de valeurs au repos : la valeur apparaît dans une bulle seulement quand on touche un knob.
3. **Les câbles montrent le chemin du son.** Du jack d'entrée au rack, on suit les câbles. Si un câble n'est pas branché, le son ne passe pas.
4. **Vintage dans les matières, moderne dans l'usage.** Tolex, plaque diamantée, panneau or brossé, jewels, chicken-heads ; mais glisser-déposer, A/B, MIDI learn, presets.
5. **Des modèles originaux.** Noms inventés (EMBER, ANVIL, FORGE, Sovereign). FORGE emprunte l'esprit des têtes américaines high-gain (plaque diamantée, égaliseur à curseurs, trois canaux) et Sovereign celui des têtes britanniques (panneau or, grille sel et poivre, logo script) ; jamais de marque, de logo ou de façade copiés d'un vrai fabricant.

## La fenêtre : trois zones

| zone | ce qu'on y voit | vue |
|---|---|---|
| **Floor** (le pédalier) | pédales dans l'ordre du signal, câbles de patch, la boîte **SPLIT** au bout | de dessus |
| **Stage** (la scène) | ampli **A** et ampli **B** avec leurs cabinets et leurs micros | de face |
| **Rack** | BLEND (mélange et panoramique A/B), puis delay, reverb, modulation, looper | de face |

La barre du haut contient seulement : le logo, l'afficheur VFD du preset, A/B, le diapason (accordeur), le looper, deux VU-mètres IN/OUT, le volume général et les réglages.

## Couleurs

| rôle | tokens |
|---|---|
| Fond et interface | `bg-000` fenêtre · `bg-100` à `bg-400` pour les quelques contrôles logiciels · `line-100`, `line-control` |
| Texte d'interface | `ink-100` · `ink-200` · `ink-300` |
| Marque | `ember-500` feu : voyants allumés, pédale EMBER, accent du logo · `ember-300` LED et bulle de valeur · `aurora-400` aurore : afficheurs VFD, accordeur juste, effets de temps |
| Matières | `gear-tolex`, `gear-chrome-hi`/`-lo`, `gear-gold`/`-hi`, `gear-cream`, `gear-steel`, `gear-brass`, `gear-anvil`, `board` |
| Sérigraphie | `gear-ink` sur les boîtiers clairs, `ink-100` ou `ember-500` sur les sombres |
| Afficheurs | `led-red` 7 segments des pédales, `aurora-400` VFD du preset et du rack |
| États | `tune-ok`, `tune-off`, `meter-*` |

Règle : la couleur vient des objets. L'interface autour reste dans la nuit. L'orange et l'aurore ne servent jamais de décoration.

## Typographie

- **Archivo** (famille variable, OFL), seule police. Sa largeur variable couvre tout : **Expanded** (wdth 125, graisse 800 à 900) pour le logo et les noms de pédales et de rack, comme une vraie sérigraphie ; wdth 112 en majuscules pour les étiquettes de knobs ; largeur normale pour les menus et le texte. Italique pour les logos d'amplis.
- **Pas de police pour les chiffres et les noms de preset** : ils sont dessinés comme sur le vrai matériel. Le nom du preset (« 07 DROP C CHUG ») et les afficheurs du rack sont un **VFD** à matrice de points 5×7 en aurore ; les afficheurs des pédales (transposeur) sont de vrais **7 segments** rouges.

## Matières et rendu

- Poudre (powder coat) avec grain fin sur les pédales, tolex texturé sur les amplis, panneau or brossé, plaque diamantée, tissu de grille (noir ou basket-weave), chrome.
- Lumière venant du haut à gauche : ombres portées sous chaque objet, reflets en haut à gauche des knobs.
- Les halos lumineux existent seulement autour des lampes allumées.
- Dans le plugin, ces rendus deviennent des images pré-calculées, et chaque knob un *filmstrip* (128 images de rotation), pour que l'éclairage reste fixe quand il tourne.

## Espacement et formes

- Grille de 4px (`space-1` à `space-8`) pour l'interface ; le matériel suit ses proportions réelles (pédale compacte 104 à 116 × 170, pédale à bascule 116 à 128 × 200, ampli 548 × 168, unité de rack 50 de haut).
- Rayons : `radius-sm` contrôles logiciels, `radius-md` pédales, `radius-lg` fenêtre.

## Composants

| groupe | composants |
|---|---|
| Controls | **Knob** (5 types réels), **Button**, **Toggle** |
| Gear | **Pedal**, **AmpPanel**, **Cab**, **Rack**, **Routing** |
| Feedback | **Tuner**, **VUMeter** |
| Marque | **Logo**, **Cover** |
| Pages | **PluginWindow** : la fenêtre complète |

## Interaction

- Knob : glisser verticalement, **Shift** pour le réglage fin, **double-clic** pour la valeur par défaut. La valeur s'affiche pendant le geste.
- Footswitch : clic pour activer ou contourner. Lampe allumée = actif.
- Glisser une pédale pour la déplacer (les câbles suivent), glisser une unité de rack pour la réordonner, glisser le micro sur le haut-parleur.
- Clic sur le logo d'un ampli pour changer de modèle.
- Tout est automatisable dans Ableton et assignable en **MIDI learn** (clic droit), ce qui permet de piloter la wah et le pitch shifter avec une pédale d'expression.
- Raccourcis : `T` accordeur, `L` looper.
- Pas d'animation décorative : seules les aiguilles, LEDs et afficheurs bougent, parce qu'ils mesurent le son.
- **Les VU-mètres ont de l'inertie**, comme une vraie aiguille : un ressort amorti (ωn = 16,7 rad/s, ζ = 0,8), soit environ 300 ms pour monter et un léger dépassement de 1,5 % avant de se poser. L'aiguille de l'accordeur suit le même modèle, plus lent et sans dépassement (8 rad/s, ζ = 1). Avec « réduire les animations », les aiguilles sautent à leur valeur.

## Exceptions assumées

Textures, ombres portées et halos sont normalement à éviter dans une interface ; ici ils décrivent des matières réelles (le principe 1) et restent sur le matériel seulement.
