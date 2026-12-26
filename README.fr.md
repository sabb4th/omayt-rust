<div align="center">

<img src="./omayt.png" alt="Logo omayt" width="104" />

# omayt

**Un client YouTube visuel pour le terminal, conçu pour [Omarchy Linux](https://omarchy.org). Aucune clé API requise.**

[English](./README.md) • [Português (Brasil)](./README.pt-BR.md) • **Français**

[![Version](https://img.shields.io/badge/version-v2.0.0-89b4fa?style=for-the-badge)](https://github.com/sabb4th/omayt/releases)
[![Platform](https://img.shields.io/badge/platform-Omarchy%20%7C%20Arch%20Linux-a6e3a1?style=for-the-badge)](https://omarchy.org)
[![Rust](https://img.shields.io/badge/rust-Z%C3%A9ro%20crate%20externe-fab387?style=for-the-badge)](./Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT-f9e2af?style=for-the-badge)](./LICENSE)

<br />

<a href="./assets/screenrecording-2026-12-12_14-36-27.mp4"><img src="./assets/demo.gif" alt="Aperçu animé du menu principal d’omayt avec le thème Ethereal" width="800" /></a>

**[Voir la démonstration (MP4)](./assets/screenrecording-2026-12-12_14-36-27.mp4)**

</div>

---

## 🚀 Démarrage rapide

```bash
git clone https://github.com/sabb4th/omayt.git && cd omayt && ./install.sh
omayt                      # menu interactif
omayt "omarchy linux"      # recherche YouTube directe
omayt "raimundo/"          # vidéos d'une chaîne
omayt -b                   # ouvrir la Bibliothèque de téléchargements
```

---

## 🎨 Thèmes Omarchy

Le menu, `fzf`, le panneau d’aperçu et le visualiseur Cava reprennent le thème Omarchy actif. Au démarrage, `omayt` lit `~/.local/state/omarchy/current/theme/colors.toml`.

| | |
| :---: | :---: |
| [![Menu principal d’omayt avec le thème Last Horizon](./assets/screenshot-2026-12-12_14-35-26-omayt.png)](./assets/screenshot-2026-12-12_14-35-26-omayt.png)<br>**Last Horizon** | [![Menu principal d’omayt avec le thème Tokyo Night](./assets/screenshot-2026-12-12_14-35-51-omayt.png)](./assets/screenshot-2026-12-12_14-35-51-omayt.png)<br>**Tokyo Night** |
| [![Menu principal d’omayt avec le thème Gruvbox](./assets/screenshot-2026-12-12_14-36-10-omayt.png)](./assets/screenshot-2026-12-12_14-36-10-omayt.png)<br>**Gruvbox** | [![Menu principal d’omayt avec le thème Retro 82](./assets/screenshot-2026-12-12_14-37-01-omayt.png)](./assets/screenshot-2026-12-12_14-37-01-omayt.png)<br>**Retro 82** |

*Les captures et la vidéo ont été réalisées avec la v1.6.9.*

---

## ✨ Points forts

- **Zéro clé API, zéro crate externe :** Un seul binaire natif en Rust (`#![forbid(unsafe_code)]`, compilation hors ligne) interrogeant directement InnerTube avec `fzf`, `mpv`, `ffmpeg`, `curl` et `yt-dlp`.
- **Vignettes HD (Sixel / Kitty) :** Préchargement parallèle avec cache `.sixel` sur disque (Foot) et `kitten icat` (Kitty/Ghostty), repli `chafa`.
- **Accélération VA-API & ouverture rapide :** Résolution directe des flux via InnerTube (`IOS_PRODUCER` + `VISIONOS`), exclusion d’AV1 (`[vcodec!^=av01]`), priorité **H.264/VP9** sur GPU et contournement des erreurs 403 `tv_samsung` via `Ad-Wait Guard`.
- **Visualiseur Cava 60 FPS intégré (`Alt+A`) :** Moteur FFT stéréo Radix-2 natif en Rust via PipeWire/PulseAudio, 3 styles (`v`) et contrôle IPC `mpv`.
- **Téléchargements & Bibliothèque hors ligne (`Alt+D` / `Ctrl+B` / `omayt -b`) :** Téléchargez en **MP4 (1080p)**, **MP3 (V0)** ou **M4A (AAC)** avec jaquette intégrée (carrée 1:1 pour la musique), tags et chapitres ; onglets (`Tous` / `Vidéos` / `Musique`), playlists (`Alt+P`), réparation (`Alt+R`) et édition de tags (`Alt+E`).
- **Chaînes, filtres & i18n :** Recherche `chaîne/`, `@handle`, URL complètes et `chaîne/sujet`, raccourci `Alt+C` pour ouvrir la chaîne de la vidéo sélectionnée, filtres `Alt+F`, pagination +30 (`Alt+M`) et interface complète **Français / Anglais / Portugais** synchronisée avec Omarchy.

---

## 📦 Installation

**Dépendances (Omarchy / Arch Linux) :**

```bash
omarchy pkg add rust fzf yt-dlp mpv ffmpeg curl
```

*Optionnel :* `wl-clipboard`, `libnotify`, `chafa`, PipeWire/PulseAudio (`pw-record` / `parec`).

- **Script d'installation :** `./install.sh` (compile ou utilise le binaire précompilé, installe dans `~/.local/bin/omayt` et configure `yt-dlp`)
- **Paquet Arch :** `(cd packaging && makepkg -si)`

---

## ⌨️ Raccourcis essentiels

| Contexte | Touche | Action |
| :--- | :--- | :--- |
| **Recherche TUI** | `Enter` / `Alt+A` | Regarder dans **MPV (VA-API)** / écouter dans **Cava** |
| | `Ctrl+S` / `Alt+F` / `Alt+M` | Rechercher / filtrer / charger +30 résultats |
| | `Alt+D` / `Alt+C` / `Alt+L` | Télécharger (MP4/MP3/M4A + jaquette & tags) / ouvrir la chaîne / copier le lien |
| | `Ctrl+B` / `Ctrl+H` | Ouvrir la **Bibliothèque** / l'**Historique** |
| **Bibliothèque TUI** | `Enter` / `Alt+A` / `Alt+W` | Lire / Cava / fenêtre MPV |
| | `Alt+T` / `Alt+S` / `Alt+P` | Onglet (Tous/Vidéos/Musique) / trier / tout lire |
| | `Alt+R` / `Alt+E` / `Alt+D` | Réparer jaquette & tags / éditer / supprimer |
| **Lecteur Cava** | `Espace` / `←` `→` / `↑` `↓` | Lecture-pause / ±5s / volume (`m` muet, `v` style, `n`/`b` playlist) |

---

## 🚀 CLI & stockage local

```bash
omayt --filter views "omarchy linux"   # recherche filtrée
omayt --lang en|pt|fr                  # forcer la langue pour un lancement
omayt -H / --history                   # ouvrir l'historique
omayt -b / --library                   # ouvrir la Bibliothèque
omayt --fix-ytdlp                      # appliquer les réglages globaux yt-dlp/mpv
```

- **Téléchargements :** `~/Videos/omayt/` (personnalisable via `OMAYT_DOWNLOAD_DIR`)
- **Cache et config :** `~/.cache/omayt/` et `~/.config/omayt/` (gérables dans `[7] Paramètres & diagnostics`, compatibles avec la v1.x)

---

## 🆕 Nouveautés de la v2.0.0

La version 2.0 réécrit intégralement `omayt` de Python vers **Rust** natif (édition 2021, MSRV 1.75, `#![forbid(unsafe_code)]`, aucune crate externe, compilation hors ligne), tout en conservant vos historiques, réglages et téléchargements existants.

- **Démarrage 26× plus rapide et 91 % de mémoire en moins :** En terminal `80 × 24`, l’affichage du menu passe de **119,06 ms** (Python 1.7.0) à **4,51 ms**, et la mémoire résidente chute de **43,11 Mio à 4,02 Mio**. `--version` répond en **0,71 ms** (**181×** plus rapide), l’affichage de 300 vidéos en cache prend **1,27 ms** (**103×**), la bibliothèque locale de 300 pistes s’ouvre en **9,55 ms** (**17,6×**) et le menu compact immobile émet **0 octet/s**.
- **Chargement rapide des vidéos et musiques via InnerTube :** `omayt` interroge désormais `/youtubei/v1/player` (`IOS_PRODUCER`) directement en Rust et résout les flux MP4 1080p H.264 + audio M4A en **~440–500 ms**, sans lancer Python ni solveur JS. Les vidéos, clips VEVO et directs s’ouvrent à froid dans `mpv` en **~1,0–1,7 s** (**~0,45–0,8 s** en cache), contre **~8,6–9,1 s** via `yt-dlp`. Les 3 premiers résultats sont préchargés automatiquement, ainsi que toute vidéo sélectionnée plus de **180 ms** dans `fzf`. `yt-dlp` reste en repli automatique pour les vidéos restreintes et les téléchargements.
- **Audio doublé en portugais accéléré :** Lorsque l’interface est en portugais (`pt`), les vidéos étrangères multipistes récupèrent automatiquement la piste doublée portugaise via le manifeste HLS `VISIONOS` en **~3,6 s à froid** (contre **~8,6 s** avec `yt-dlp`).
- **Recherche et chaînes directes sur InnerTube :** Suppression de `ytdlp_worker.py`, nouveau raccourci **`Alt+C`** pour ouvrir la chaîne de la vidéo choisie, recherche de chaînes insensible aux accents (`caze tv/` → `CazéTV`), prise en charge de `@handle`, des ID `UC...`, des URL complètes de chaînes, de l’onglet `/shorts`, du tri natif `"Populaire"` sur le filtre `views` et des chaînes `Artiste - Topic`.
- **Cache `.sixel` sur disque, styles d’icônes & ergonomie :** Les vignettes `.sixel` mises en cache réduisent les aperçus répétés de **~57,5 ms à ~2,9 ms** (**20×** plus rapide) ; sélecteur persistant **Nerd Fonts / Emoji** dans `[7] Paramètres → i` ; historique séparé préservant `[2] Reprendre la dernière recherche` ; file continue en Mode Musique (`n`/`b`) ; indexation incrémentale `(inode, taille, mtime_ns)` de la bibliothèque locale.

### v1.7.0

- Le script d’installation et le paquet Arch ajoutent **Omayt** au menu des applications et le lancent dans un terminal.
- Sous Omarchy, les icônes **Papercraft** et **Arcade** reprennent les couleurs du thème actif. Le script actualise les icônes à l’installation. Avec le paquet Arch, le style sélectionné s’applique à la prochaine actualisation des icônes d’Omarchy. Une icône en couleur par défaut est incluse.

### v1.6.9

- **Correction du HTTP 403 en mode musique :** Suppression du raccourci `ios`/`android` qui renvoyait des URLs audio 403 sur les vidéos musicales/VEVO ; la résolution directe utilise désormais `default,-tv_samsung` et versionne le cache (`v: 2`) pour ignorer automatiquement les anciennes entrées.
- **Conserve toutes les optimisations de la v1.6.8 :** Résolution directe via `yt_dlp` (`--no-ytdl` dans `mpv`), cache d'URLs de flux, préchargement en arrière-plan, cache des cookies Chrome, IPv4 et mise en mémoire tampon à faible latence.

---

## 📄 Licence

[MIT](./LICENSE)
