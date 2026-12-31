# Installeurs de Boréal

Windows ci-dessous ; [macOS](#macos) et [Linux](#linux) à la fin.

## Windows

Inno Setup 6, assistant en **français et en anglais** (la langue se choisit au premier écran).

- Installe l'application `Boreal.exe` dans `C:\Program Files\Boreal\`, avec un raccourci « Boréal » dans le menu Démarrer (composant « Boréal seul, sans logiciel de musique », coché par défaut).
- Installe `Boreal.vst3` dans `C:\Program Files\Common Files\VST3\` et `Boreal.clap` dans `C:\Program Files\Common Files\CLAP\` (composants « VST3 (Ableton Live) » et « CLAP (SoundCraft) », cochés par défaut), plus la licence et le désinstalleur dans `C:\Program Files\Boreal\`.
- Écrit `C:\ProgramData\Boreal\install.toml` (`language = "fr"` ou `"en"`), que le plugin lit pour choisir sa langue au premier lancement (`boreal-gui`, `i18n::resolve_lang`).
- Le désinstalleur retire les plugins et `install.toml`, **jamais** `%APPDATA%\Boreal\settings.toml` (la calibration de l'utilisateur) ni ce qui est à côté : ses pédales, sa dernière session, sa carte de son.
- `AppId` fixe : une version plus récente installée par-dessus remplace l'ancienne.

## Fichiers

| Fichier | Rôle |
|---|---|
| `boreal.iss` | le script Inno Setup (UTF-8 avec BOM : le nom a un accent) |
| `assets/` | images de l'assistant (`wizard-*.bmp`, 100 % à 200 %) et `boreal.ico` (16 à 256), **générées** par `cargo xtask art` (ne pas modifier à la main ; `cargo xtask art --check` les vérifie sur la CI Linux) |
| `build.ps1` | construit `target\installer\Boreal-Setup-<version>.exe` (cherche Inno Setup 6, l'installe avec Chocolatey sinon) |
| `check-syntax.ps1` | analyse la syntaxe de tous les `installer/*.ps1` sans les exécuter (`pwsh -NoProfile -File installer/check-syntax.ps1`) ; la CI Linux le lance, à lancer aussi avant de pousser |
| `test-install.ps1` | tests d'installation silencieuse, lancés par la CI Windows : `/LANG=french` et `/LANG=english`, désinstallation, installation par-dessus, `/COMPONENTS=vst3` |

## Construire à la main (Windows)

```powershell
cargo xtask bundle boreal-plugin --release
cargo build -p boreal-app --release --features asio
Copy-Item target\release\Boreal.exe target\bundled\
.\installer\build.ps1 -Version 0.1.0
```

`--features asio` télécharge le SDK ASIO de Steinberg (GPL v3) et demande LLVM (`LIBCLANG_PATH`). Il faut aussi que `CXXFLAGS` et `BINDGEN_EXTRA_CLANG_ARGS` donnent la racine du SDK (`-I<dossier temporaire>/asio_sdk`), comme dans `.github/workflows/ci.yml`. Sans `--features asio`, l'application offre seulement WASAPI.

La version doit être numérique (`x.y.z`) : les informations de version du `.exe` n'acceptent que des nombres. La CI prend celle de `Cargo.toml`.

## Signature

Les installeurs des tags `v*` sont signés par SignPath Foundation (`.github/workflows/release.yml`, étapes de l'auteur dans `.github/SIGNPATH.md`). Ceux de la CI ne sont pas signés.

## macOS

`macos/build.sh <version>` construit `target/installer/Boreal-Mac.pkg`, universel (Apple Silicon et Intel), en français et en anglais selon la langue du Mac, avec trois composants : l'application (`/Applications/Boreal.app`), le VST3 et le CLAP (`/Library/Audio/Plug-Ins/`). `macos/test-install.sh` l'installe, ouvre l'application, réinstalle par-dessus, puis installe le VST3 seul. Il change le système : seulement sur une machine de CI. Les Mac de GitHub n'ont pas de processeur graphique : `macos/software-gl.m` y fait dessiner la fenêtre par logiciel, pour l'essai seulement.

Rien n'est signé par Apple, donc macOS bloque l'ouverture jusqu'à **Ouvrir quand même**. Signer demande un compte Apple Developer payant, deux certificats (Developer ID Application et Developer ID Installer) et la notarisation.

`Info.plist` contient `NSMicrophoneUsageDescription` : sans cette phrase, macOS ne donne aucun son à l'application.

## Linux

`linux/build.sh <version>` construit trois paquets, pour tous les comptes, et une archive :

| Fichier | Pour |
|---|---|
| `Boreal-Linux.deb` | Ubuntu, Debian, Mint |
| `Boreal-Linux.rpm` | Fedora, openSUSE |
| `Boreal-Linux.pkg.tar.zst` | Arch, Manjaro, EndeavourOS, CachyOS |
| `Boreal-Linux.tar.gz` | les autres, dans le dossier personnel, avec `install.sh` et `uninstall.sh` |

`linux/test-install.sh deb|rpm|arch|tar <version>` installe, ouvre et désinstalle. Les paquets ne sont pas signés : `zypper` demande `--allow-unsigned-rpm`, et sur Fedora `rpm -i` refuse le fichier alors que `dnf install` l'accepte (vérifié sur Fedora 45).

Un programme demande la glibc de la machine qui l'a construit, ou une plus récente : la CI construit donc dans Ubuntu 22.04 (glibc 2.35).

Le workflow `unix-installers.yml` construit et essaie les installeurs macOS et Linux, pour `ci.yml` comme pour `release.yml`. Les noms des fichiers ne changent jamais : le README et le site y mènent.

## Quand la CI tourne

`ci.yml` tourne sur les pull requests, les pushs sur `main` et à la demande (onglet Actions → CI → Run workflow, sur n'importe quelle branche) ; elle ne tourne plus à chaque push d'une branche de travail, pour économiser les minutes GitHub Actions. Un nouveau push annule l'exécution en cours de la même branche.
