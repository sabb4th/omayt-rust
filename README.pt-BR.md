<div align="center">

<img src="./omayt.png" alt="Logo do omayt" width="104" />

# omayt

**Cliente visual do YouTube para terminal, feito para o [Omarchy Linux](https://omarchy.org). Sem precisar de chave de API.**

[English](./README.md) • **Português (Brasil)** • [Français](./README.fr.md)

[![Version](https://img.shields.io/badge/version-v1.7.0-89b4fa?style=for-the-badge)](https://github.com/sabb4th/omayt/releases)
[![Platform](https://img.shields.io/badge/platform-Omarchy%20%7C%20Arch%20Linux-a6e3a1?style=for-the-badge)](https://omarchy.org)
[![Python](https://img.shields.io/badge/python-Zero%20pip%20deps-94e2d5?style=for-the-badge)](./omayt)
[![License](https://img.shields.io/badge/license-MIT-f9e2af?style=for-the-badge)](./LICENSE)

<br />

<a href="./assets/screenrecording-2026-12-12_14-36-27.mp4"><img src="./assets/demo.gif" alt="Prévia animada do menu principal do omayt com o tema Ethereal" width="800" /></a>

**[Assista à demonstração (MP4)](./assets/screenrecording-2026-12-12_14-36-27.mp4)**

</div>

---

## 🚀 Começo rápido

```bash
git clone https://github.com/sabb4th/omayt.git && cd omayt && ./install.sh
omayt                      # menu interativo
omayt "omarchy linux"      # busca direta no YouTube
omayt "raimundo/"          # todos os vídeos de um canal
omayt -b                   # abre a Biblioteca de downloads
```

---

## 🎨 Temas do Omarchy

O menu, o `fzf`, o painel de prévia e o visualizador Cava acompanham o tema ativo do Omarchy. O `omayt` lê `~/.local/state/omarchy/current/theme/colors.toml` ao iniciar.

| | |
| :---: | :---: |
| [![Menu principal do omayt com o tema Last Horizon](./assets/screenshot-2026-12-12_14-35-26-omayt.png)](./assets/screenshot-2026-12-12_14-35-26-omayt.png)<br>**Last Horizon** | [![Menu principal do omayt com o tema Tokyo Night](./assets/screenshot-2026-12-12_14-35-51-omayt.png)](./assets/screenshot-2026-12-12_14-35-51-omayt.png)<br>**Tokyo Night** |
| [![Menu principal do omayt com o tema Gruvbox](./assets/screenshot-2026-12-12_14-36-10-omayt.png)](./assets/screenshot-2026-12-12_14-36-10-omayt.png)<br>**Gruvbox** | [![Menu principal do omayt com o tema Retro 82](./assets/screenshot-2026-12-12_14-37-01-omayt.png)](./assets/screenshot-2026-12-12_14-37-01-omayt.png)<br>**Retro 82** |

*As capturas e o vídeo foram feitos na v1.6.9.*

---

## ✨ Destaques

- **Zero chave de API, zero `pip`:** Um único executável Python usando `yt-dlp`, `fzf`, `mpv` e `ffmpeg`.
- **Thumbnails HD (Sixel / Kitty):** Prefetch paralelo com encoding direto em `libsixel.so.1` (Foot) e `kitten icat` (Kitty/Ghostty), com fallback `chafa`.
- **Aceleração VA-API & Anti-403:** Exclui AV1 (`[vcodec!^=av01]`), prioriza **H.264/VP9** na GPU e contorna bloqueios 403 do perfil `tv_samsung` com `Ad-Wait Guard`.
- **Visualizador Cava 60 FPS embutido (`Alt+A`):** Motor FFT Radix-2 em Python puro capturando PipeWire/PulseAudio, com 3 estilos (`v`) e controle IPC do `mpv`.
- **Downloads & Biblioteca offline (`Alt+D` / `Ctrl+B` / `omayt -b`):** Baixe **MP4 (1080p)**, **MP3 (V0)** ou **M4A (AAC)** com capa embutida (quadrada 1:1 para músicas), tags e capítulos; filtre por aba (`Todos` / `Vídeos` / `Músicas`), toque playlists (`Alt+P`), repare metadados antigos (`Alt+R`) ou edite tags (`Alt+E`).
- **Busca por canal, filtros & i18n:** `canal/` e `canal/termo`, filtros `Alt+F`, paginação +30 (`Alt+M`) e interface completa em **Português / Inglês / Francês** seguindo o idioma do Omarchy.

---

## 📦 Instalação

**Dependências (Omarchy / Arch Linux):**

```bash
omarchy pkg add fzf yt-dlp mpv ffmpeg libsixel
```

*Opcionais:* `wl-clipboard`, `libnotify`, `chafa`, PipeWire/PulseAudio (`pw-record` / `parec`).

- **Script instalador:** `./install.sh` (instala em `~/.local/bin/omayt` e configura o `yt-dlp`)
- **Pacote Arch:** `makepkg -si`

---

## ⌨️ Atalhos essenciais

| Contexto | Tecla | Ação |
| :--- | :--- | :--- |
| **Busca TUI** | `Enter` / `Alt+A` | Assistir no **MPV (VA-API)** / ouvir no **Cava** |
| | `Ctrl+S` / `Alt+F` / `Alt+M` | Buscar no YouTube / filtrar / carregar +30 |
| | `Alt+D` / `Alt+L` | Baixar (MP4/MP3/M4A + capa e tags) / copiar link |
| | `Ctrl+B` / `Ctrl+H` | Abrir **Biblioteca de downloads** / **Histórico** |
| **Biblioteca TUI** | `Enter` / `Alt+A` / `Alt+W` | Reproduzir / Cava / janela MPV |
| | `Alt+T` / `Alt+S` / `Alt+P` | Trocar aba (Todos/Vídeos/Músicas) / ordenar / tocar tudo |
| | `Alt+R` / `Alt+E` / `Alt+D` | Reparar capa e tags / editar metadados / excluir |
| **Player Cava** | `Espaço` / `←` `→` / `↑` `↓` | Play-pause / avançar ±5s / volume (`m` mudo, `v` estilo, `n`/`b` playlist) |

---

## 🚀 CLI & armazenamento local

```bash
omayt --filter views "omarchy linux"   # busca já filtrada
omayt --lang en|pt|fr                  # força o idioma em uma execução
omayt -H / --history                   # abre o histórico
omayt -b / --library                   # abre a Biblioteca de downloads
omayt --fix-ytdlp                      # aplica otimizações globais no yt-dlp e mpv
```

- **Downloads:** `~/Videos/omayt/` (customizável com `OMAYT_DOWNLOAD_DIR`)
- **Cache e config:** `~/.cache/omayt/` e `~/.config/omayt/` (gerenciáveis em `[7] Ajustes & diagnóstico`)

---

## 🆕 Novidades da v1.7.0

- O instalador e o pacote Arch adicionam **Omayt** ao menu de aplicativos e abrem o programa no terminal.
- No Omarchy, os ícones **Papercraft** e **Arcade** usam as cores do tema ativo. O script atualiza os ícones durante a instalação. Pelo pacote Arch, o estilo selecionado entra na próxima atualização dos ícones do Omarchy. A instalação também inclui um ícone colorido padrão.

### v1.6.9

- **Correção de HTTP 403 no modo música:** Removido o atalho de clients `ios`/`android` que retornava URLs de áudio 403 em vídeos de música/VEVO; a resolução in-process agora usa `default,-tv_samsung` diretamente e versiona o cache (`v: 2`) para ignorar entradas antigas.
- **Mantém todas as otimizações da v1.6.8:** Resolução direta via `yt_dlp` (`--no-ytdl` no `mpv`), cache de URLs de stream, prefetch em background do próximo item, cache de cookies do Chrome, IPv4 e buffer de baixa latência no `mpv`.

---

## 📄 Licença

[MIT](./LICENSE)

Ao selecionar **Português (Brasil)** nas configurações de idioma do Omayt, a reprodução e os downloads priorizam a faixa de áudio em português (incluindo pt-BR e pt-PT) disponibilizada pelo YouTube. Quando ela não existe, usam o áudio padrão disponível. Isso não traduz vídeos nem restringe os resultados da busca a canais em português.
