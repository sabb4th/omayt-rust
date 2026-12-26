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

La version 2.0 remplace l'implémentation Python précédente par un exécutable natif écrit en Rust (édition 2021, MSRV 1.75), compilé hors ligne uniquement avec la bibliothèque standard (`#![forbid(unsafe_code)]`, aucune crate externe). Cette mouture reprend l'ensemble du projet tout en conservant une compatibilité complète en lecture et en écriture avec les fichiers existants dans `~/.config/omayt`, `~/.cache/omayt` et `~/Videos/omayt`.

### Justification technique de la réécriture

Dans une interface de terminal couplée à `fzf`, chaque déplacement du curseur lance un sous-processus d'aperçu, chaque changement de filtre reconstruit la liste et le mode audio exécute une analyse spectrale stéréo continue à 60 Hz. Sous l'architecture Python, deux limites structurelles freinaient la réactivité. D'une part, chaque commande courte ou rafraîchissement de panneau subissait le coût fixe d'amorçage de l'interpréteur CPython (~120 ms et ~43 Mio de mémoire résidente par processus). D'autre part, le recours exclusif à `yt-dlp` pour parcourir les chaînes et extraire les flux imposait le chargement du paquet Python, le téléchargement de la page HTML de la vidéo, l'exécution d'un solveur JavaScript externe et la négociation de plusieurs profils clients avant le lancement de `mpv`, soit 8,6 s à 9,1 s à froid.

Le passage à Rust lève ces deux verrous. Le binaire compilé démarre en moins d'une milliseconde pour les opérations locales et intègre un client HTTP/JSON dédié à l'API InnerTube de YouTube (`curl` assurant le transport TLS), qui prend en charge la recherche, la navigation dans les chaînes, la pagination et la résolution primaire des flux vidéo et audio. Le processus auxiliaire `ytdlp_worker.py` est supprimé ; `yt-dlp` reste installé uniquement pour les téléchargements et comme solution de repli automatique sur les vidéos soumises à une restriction d'âge ou de région.

### Latence de démarrage, empreinte mémoire et écritures terminal

Lors des mesures locales sous Linux (médianes p50 sur 30 exécutions à froid par scénario, avec 100 entrées d'historique et 300 résultats en cache), la réduction des coûts porte à la fois sur le temps de réponse, la mémoire résidente (RSS) et le débit envoyé au pseudoterminal (PTY) :

| Métrique mesurée | Python 1.7.0 | Rust 2.0.0 | Gain / variation |
| :--- | ---: | ---: | ---: |
| Première image du menu (`80 × 24`, p50) | 119,06 ms | 4,51 ms | 26,4× plus rapide |
| Mémoire résidente du processus principal (RSS) | 43,11 Mio | 4,02 Mio | -90,7 % de RAM |
| Commande courte (`omayt --version`, p50) | 128,31 ms | 0,71 ms | 181,1× plus rapide |
| Formatage d'une liste en cache (300 vidéos, p50) | 130,63 ms | 1,27 ms | 103,0× plus rapide |
| Ouverture de la bibliothèque locale (300 pistes, p50) | 168,09 ms | 9,55 ms | 17,6× plus rapide |
| Aperçu Sixel répété (panneau `60 × 32`) | 131,10 ms | 2,86 ms | 45,8× plus rapide |
| Trafic PTY au repos (`80 × 24`, 1 s immobile) | 55 622 o/s | 0 o/s | Redessin sur événement |
| Ouverture à froid d'une vidéo courante dans `mpv` | ~8,6 à 9,1 s | ~1,0 à 1,7 s | ~5× à 8× plus rapide |

Dans les fenêtres compactes (`80 × 24`), la boucle d'interface attend une saisie clavier ou un redimensionnement sans réémettre d'images identiques vers le terminal. La conversion des horodatages Unix en dates civiles locales lit directement les tables TZif du système (sans appeler `date`), et le calcul de largeur des colonnes traite nativement les séquences ANSI, les diacritiques combinants et les caractères larges.

### Résolution directe des flux et vitesse d'ouverture des vidéos

Lors de la lecture d'une vidéo ou d'une piste musicale, `omayt` interroge directement `/youtubei/v1/player` avec le profil `IOS_PRODUCER` en Rust. Cette requête fournit les URL directes vidéo MP4 H.264 jusqu'en 1080p (`itag=137`) et audio M4A AAC (`itag=140`) en 440 à 500 ms environ, sans télécharger la page HTML ni exécuter de solveur JavaScript. Les vidéos courantes, les clips VEVO (sans erreur HTTP 403) et les diffusions en direct démarrent dans `mpv` en 1,0 s à 1,7 s à froid, et en 0,45 s à 0,8 s lorsque l'URL figure déjà dans le cache de session.

Deux mécanismes de préchargement réduisent encore l'attente en navigation interactive. Dès réception d'une recherche, un fil d'arrière-plan résout les flux des trois premiers résultats. Lorsque vous parcourez le reste de la liste dans `fzf`, maintenir le curseur plus de 180 ms sur une ligne (délai anti-rebond évitant toute requête pendant un défilement rapide) déclenche un processus léger en arrière-plan qui résout et enregistre l'URL dans `stream_url_cache.json` avant la pression sur `Entrée` ou `Alt+A`.

Au lancement du lecteur, `mpv` reçoit `--hls-bitrate=max` et `--demuxer-lavf-o=http_persistent=1` afin de réutiliser les connexions HTTP et de sélectionner d'emblée le débit maximal des manifestes HLS. En présence d'une piste audio externe (`--audio-file`), `check_window` surveille la sortie d'erreur de `mpv` : si une URL signée expire prématurément, l'entrée obsolète est purgée du cache et la lecture reprend automatiquement via `--ytdl=yes`, évitant toute lecture muette. Au-delà de 150 ms d'extraction, un indicateur animé affiche le temps écoulé et autorise l'annulation immédiate par `q`, `Échap` ou `Ctrl+C` tout en restaurant l'état du TTY.

### Sélection des pistes audio originales et doublées en portugais

Lorsque la langue active est le portugais (`pt`), la sélection audio distingue trois situations selon les métadonnées renvoyées par l'API. Les vidéos tournées originellement en portugais et les vidéos à piste unique utilisent directement les flux MP4/M4A `IOS_PRODUCER`. Sur les vidéos étrangères multipistes, le client réutilise le `visitorData` de la session pour consulter le manifeste HLS du profil `VISIONOS`, sélectionne la piste doublée en portugais au débit le plus élevé (`GROUP-ID="234"`, AAC 134 kb/s), écarte l'audiodescription (`desc`) et associe cet audio à la vidéo MP4 1080p en ~3,6 s à froid (contre ~8,6 s auparavant avec `yt-dlp`).

Pour les téléchargements (`Alt+D`) et le repli `yt-dlp`, le sélecteur suit la hiérarchie `pt-BR`, `pt`, variantes `pt-*` et code ISO `por`, en privilégiant les pistes sans compression de dynamique (DRC) et hors audiodescription, avec détection automatique de `node`, `quickjs` ou `bun` (`--js-runtimes`), client `tv_downgraded`, alignement du `User-Agent` et passage de `--alang=pt-BR,pt-br,pt,por,pt-PT,pt-pt` à `mpv`.

### Recherche et navigation des chaînes via InnerTube

Les recherches, l'exploration des chaînes et la pagination par tranches de +30 résultats (`Alt+M`, via jetons `continuation` et en-tête `X-Goog-Visitor-Id`) passent directement par l'API InnerTube. Dans les résultats comme dans l'historique, le nouveau raccourci `Alt+C` ouvre l'ensemble des vidéos de la chaîne associée à l'élément sélectionné grâce au `channel_id` mis en cache.

L'analyseur accepte `@handle` avec ou sans barre oblique (`@chaîne` et `@chaîne/`), les identifiants `UC...` de 24 caractères, les chemins `channel/UC...`, `c/Nom/terme`, `user/Nom/terme` ainsi que les URL complètes de chaînes YouTube encodées en pourcentage, tout en traitant comme recherches ordinaires les requêtes contenant une barre oblique (`AC/DC`, `24/7 lofi`, `CI/CD`, `TCP/IP`, `GNU/Linux`). La résolution des noms de chaînes ignore les accents (`caze tv/` trouve `CazéTV`) et départage les résultats selon le badge de vérification et la correspondance exacte du `@handle`.

Le parseur prend en charge les schémas récents de YouTube (`lockupViewModel`, `shortsLockupViewModel`, `reelItemRenderer`, `gridVideoRenderer`, `playlistVideoRenderer` et continuations imbriquées dans `commandExecutorCommand`). Sur une chaîne, le filtre `views` active côté serveur le tri natif `"Populaire"`, le filtre `short` interroge l'onglet `/shorts`, les chaînes musicales `"Artiste - Topic"` dépourvues d'onglet vidéos basculent vers la liste `VLUU...`, les diffusions programmées en français, anglais et portugais sont filtrées et les compteurs abrégés (`450 mil`, `1,2 mi`, `12.3K`) sont convertis en entiers pour le tri.

### Aperçu graphique, mode musique et indexation de la bibliothèque

Les vignettes converties en Sixel sont désormais enregistrées sur disque par largeur de panneau dans `thumbs_hd` et `library_covers` ; revenir sur une vidéo évite de relancer FFmpeg et ramène le rendu de 57,5 ms à 2,86 ms (gain de 20× par rapport à un encodage Sixel sans cache). Dans `[7] Paramètres & diagnostics`, la touche `i` bascule de façon persistante entre les jeux d'icônes **Nerd Fonts** et **Emoji**. L'historique (`[3]`, `Ctrl+H` ou `-H`) fonctionne désormais en lecture seule sans écraser `last_list.json`, préservant la recherche, le filtre et la pagination de `[2] Reprendre la dernière recherche`. Les champs de saisie gèrent l'effacement par mot (`Ctrl+W`, `Alt+Retour arrière`), le collage (`Ctrl+V`) et la suppression sûre des graphèmes Unicode composés.

En mode musique (`[4]` ou `Alt+A`), le moteur FFT stéréo Radix-2 en Rust précalcule une seule fois la fenêtre de Hann et les facteurs twiddle pour tenir 60 images par seconde sans dépendre du binaire externe `cava`, avec file de lecture continue et navigation entre pistes (`n` et `b`) sur les résultats YouTube. Dans la bibliothèque locale (`~/Videos/omayt`), l'indexation incrémentale valide les fichiers par `(inode, taille, mtime_ns)`, exécute `ffprobe` par lots parallèles uniquement sur les fichiers nouveaux ou modifiés, suit les liens symboliques valides avec protection contre les cycles `(dev, ino)`, tolère les sous-dossiers illisibles et nettoie les jaquettes orphelines. Toutes les chaînes distantes sont purgées des séquences ANSI/OSC, les environnements `XDG_*` en lecture seule basculent vers un répertoire temporaire privé (`0700`) et l'exécution normale laisse intacts `~/.config/mpv/mpv.conf` et `~/.config/yt-dlp/config`.

---

## 📄 Licence

[MIT](./LICENSE)
