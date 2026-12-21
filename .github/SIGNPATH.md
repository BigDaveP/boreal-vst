> In English, in one line: release builds (`v*` tags) are signed through SignPath Foundation (free for open source); until the author has applied and added the secret and variables below, the release workflow stays green and attaches an unsigned installer.

# Signature de l'installeur avec SignPath Foundation

Les installeurs des versions publiées (tags `v*`) sont signés par **SignPath Foundation** (gratuit pour les projets libres). Windows affiche alors « SignPath Foundation » comme éditeur et l'avertissement SmartScreen disparaît. Le workflow `.github/workflows/release.yml` prépare tout ; il reste ces étapes, qui se font de ton côté.

Tant que ce n'est pas fait, `release.yml` reste vert : il joint l'installeur **non signé** à la version en brouillon et écrit un avertissement dans le journal.

## À faire, dans l'ordre

1. **Publier d'abord une version non signée.** SignPath exige un projet déjà publié : pousse un tag `vX.Y.Z` (la version doit être celle de `Cargo.toml`), laisse `release.yml` produire l'installeur non signé, puis publie le brouillon de la release sur GitHub.
2. **Activer l'authentification multifacteur (MFA)** sur ton compte GitHub (Settings → Password and authentication). SignPath Foundation l'exige.
3. **Faire la demande** sur <https://signpath.org/apply> : projet `boreal-vst`, licence GPL-3.0-or-later, dépôt public, lien vers la release de l'étape 1. Le formulaire demande aussi d'accepter leur politique de code (conditions d'utilisation de la fondation). La demande peut être refusée si le projet est trop jeune : on garde alors l'installeur non signé et on réessaie plus tard.
4. **Installer le connecteur GitHub** de SignPath (l'application « SignPath » sur ton dépôt, proposée dans l'interface SignPath après l'approbation), pour que SignPath puisse lire les artefacts des workflows.
5. **Créer la configuration dans SignPath** (organisation de la fondation) :
   - un projet dont le *slug* est celui que tu mets dans `SIGNPATH_PROJECT_SLUG` (ci-dessous) ;
   - une configuration d'artefact pour un fichier `.exe` (Authenticode) ; la valeur par défaut convient si l'artefact téléversé ne contient que `Boreal-Setup-<version>.exe` ;
   - une **politique de signature** dont le slug est exactement `release-signing` (c'est la valeur écrite dans `release.yml`), configurée pour **approuver chaque signature à la main** et pour n'accepter que les builds des tags `v*` sur les exécuteurs hébergés par GitHub.
6. **Créer le secret et les variables** du dépôt (Settings → Secrets and variables → Actions) :

   | Nom | Où | Contenu |
   |---|---|---|
   | `SIGNPATH_API_TOKEN` | *Secrets* | le jeton d'API d'un utilisateur SignPath autorisé à soumettre des demandes de signature (créé dans SignPath, profil → API tokens). Ne l'écris jamais dans un fichier ni dans un message. |
   | `SIGNPATH_ORGANIZATION_ID` | *Variables* | l'identifiant de l'organisation, affiché dans SignPath (Organization → Overview) |
   | `SIGNPATH_PROJECT_SLUG` | *Variables* | le slug du projet créé à l'étape 5 |

7. **Pousser un nouveau tag** `vX.Y.Z`. Le workflow envoie l'installeur à SignPath et attend ; **approuve la demande** dans SignPath (courriel ou tableau de bord). Le workflow vérifie ensuite la signature (`Get-AuthenticodeSignature` doit répondre `Valid`) et joint l'installeur signé à la release en brouillon.
8. **Publier le brouillon** à la main sur GitHub.

## Bon à savoir

- Seuls les exécuteurs hébergés par GitHub sont acceptés par SignPath : ne mets pas `runs-on` sur une machine à toi dans `release.yml`.
- Si le jeton expire ou est retiré, `release.yml` n'échoue pas : il retombe sur l'installeur non signé, avec l'avertissement « Installer not signed » dans le journal. Regarde-le avant de publier.
- Les installeurs construits à chaque push (`ci.yml`) ne sont jamais signés.
