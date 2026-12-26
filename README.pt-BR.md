<div align="center">

<img src="./omayt.png" alt="Logo do omayt" width="104" />

# omayt

**Cliente visual do YouTube para terminal, feito para o [Omarchy Linux](https://omarchy.org). Sem precisar de chave de API.**

[English](./README.md) • **Português (Brasil)** • [Français](./README.fr.md)

[![Version](https://img.shields.io/badge/version-v2.0.0-89b4fa?style=for-the-badge)](https://github.com/sabb4th/omayt/releases)
[![Platform](https://img.shields.io/badge/platform-Omarchy%20%7C%20Arch%20Linux-a6e3a1?style=for-the-badge)](https://omarchy.org)
[![Rust](https://img.shields.io/badge/rust-Zero%20crates%20externas-fab387?style=for-the-badge)](./Cargo.toml)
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

- **Zero chave de API, zero crates externas:** Um único binário nativo em Rust (`#![forbid(unsafe_code)]`, compilação offline) consultando a InnerTube do YouTube ao lado de `fzf`, `mpv`, `ffmpeg`, `curl` e `yt-dlp`.
- **Thumbnails HD (Sixel / Kitty):** Prefetch paralelo com cache `.sixel` em disco (Foot) e `kitten icat` (Kitty/Ghostty), com fallback `chafa`.
- **Aceleração VA-API & abertura rápida:** Resolução direta de streams na InnerTube (`IOS_PRODUCER` + `VISIONOS`), exclusão de AV1 (`[vcodec!^=av01]`), prioridade para **H.264/VP9** na GPU e contorno dos bloqueios 403 do perfil `tv_samsung` com `Ad-Wait Guard`.
- **Visualizador Cava 60 FPS embutido (`Alt+A`):** Motor FFT estéreo Radix-2 nativo em Rust capturando PipeWire/PulseAudio, com 3 estilos (`v`) e controle IPC do `mpv`.
- **Downloads & Biblioteca offline (`Alt+D` / `Ctrl+B` / `omayt -b`):** Baixe **MP4 (1080p)**, **MP3 (V0)** ou **M4A (AAC)** com capa embutida (quadrada 1:1 para músicas), tags e capítulos; filtre por aba (`Todos` / `Vídeos` / `Músicas`), toque playlists (`Alt+P`), repare metadados antigos (`Alt+R`) ou edite tags (`Alt+E`).
- **Busca por canal, filtros & i18n:** `canal/`, `@handle`, URLs completas de canal e `canal/termo`, atalho `Alt+C` para abrir o canal do vídeo selecionado, filtros `Alt+F`, paginação +30 (`Alt+M`) e interface completa em **Português / Inglês / Francês** seguindo o idioma do Omarchy.

---

## 📦 Instalação

**Dependências (Omarchy / Arch Linux):**

```bash
omarchy pkg add rust fzf yt-dlp mpv ffmpeg curl
```

*Opcionais:* `wl-clipboard`, `libnotify`, `chafa`, PipeWire/PulseAudio (`pw-record` / `parec`).

- **Script instalador:** `./install.sh` (compila ou usa o binário pré-compilado da release, instala em `~/.local/bin/omayt` e configura o `yt-dlp`)
- **Pacote Arch:** `(cd packaging && makepkg -si)`

---

## ⌨️ Atalhos essenciais

| Contexto | Tecla | Ação |
| :--- | :--- | :--- |
| **Busca TUI** | `Enter` / `Alt+A` | Assistir no **MPV (VA-API)** / ouvir no **Cava** |
| | `Ctrl+S` / `Alt+F` / `Alt+M` | Buscar no YouTube / filtrar / carregar +30 |
| | `Alt+D` / `Alt+C` / `Alt+L` | Baixar (MP4/MP3/M4A + capa e tags) / abrir canal / copiar link |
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
- **Cache e config:** `~/.cache/omayt/` e `~/.config/omayt/` (gerenciáveis em `[7] Ajustes & diagnóstico`, compatíveis com a v1.x)

---

## 🆕 O que há de novo na v2.0.0

A versão 2.0 reescreve todo o `omayt` de Python para **Rust** nativo (edição 2021, MSRV 1.75, `#![forbid(unsafe_code)]`, sem crates externas e com compilação offline), preservando todos os seus históricos, preferências e downloads existentes.

- **Abertura 26× mais rápida e 91% menos memória:** Em terminal `80 × 24`, o primeiro quadro do menu caiu de **119,06 ms** no Python 1.7.0 para **4,51 ms**, e a memória residente caiu de **43,11 MiB para 4,02 MiB**. O comando `--version` responde em **0,71 ms** (**181×** mais rápido), montar uma lista de 300 vídeos leva **1,27 ms** (**103×**), abrir a biblioteca local com 300 faixas leva **9,55 ms** (**17,6×**) e o menu compacto parado emite **0 bytes/s** no terminal.
- **Carregamento rápido de vídeos e músicas direto na InnerTube:** O `omayt` agora consulta `/youtubei/v1/player` (`IOS_PRODUCER`) diretamente em Rust, obtendo os streams MP4 1080p H.264 e áudio M4A em **~440 a 500 ms** sem iniciar Python, sem baixar a página HTML do vídeo e sem solver JavaScript. Vídeos comuns, clipes VEVO e lives abrem a frio no `mpv` em **~1,0 a 1,7 s** (e em **~0,45 a 0,8 s** com cache aquecido), contra **~8,6 a 9,1 s** quando dependiam do `yt-dlp`. Os 3 primeiros resultados são pré-carregados ao abrir uma busca, e parar o cursor por **180 ms** sobre qualquer vídeo no `fzf` já prepara o stream em segundo plano antes do `Enter`. O `yt-dlp` continua como fallback automático para vídeos restritos e para downloads.
- **Prioridade aprimorada para áudio em português (original e dublado):** Com o idioma em português (`pt`), vídeos estrangeiros com múltiplas trilhas consultam automaticamente o manifesto HLS do cliente `VISIONOS` com o `visitorData` da sessão para extrair a faixa dublada em português de maior qualidade (`GROUP-ID="234"`, AAC 134 kbps, ignorando audiodescrição) junto ao vídeo MP4 1080p em **~3,6 s a frio** (contra **~8,6 s** via `yt-dlp`). No fallback e nos downloads, o seletor prioriza `pt-BR` > `pt` > `pt-*` > `por` sem DRC, usa `tv_downgraded` com detecção automática de `node`/`quickjs`/`bun` e passa `--alang=pt-BR,pt-br,pt,por,pt-PT,pt-pt` ao `mpv`.
- **Busca e canais direto na InnerTube (sem `ytdlp_worker.py`):** Buscas, canais e paginação (+30) rodam direto em Rust. Novo atalho **`Alt+C`** para abrir o canal do vídeo selecionado; busca de canais sem diferenciar acentos (`caze tv/` encontra `CazéTV`); suporte a `@handle` com ou sem barra, IDs `UC...` e URLs completas de canais (sem confundir buscas como `AC/DC` ou `24/7 lofi`); ordenação pelo chip nativo `"Em alta"` no filtro `views`, aba `/shorts` no filtro `short`, fallback `VLUU...` em canais `Artista - Topic` e leitura de contagens abreviadas (`450 mil`, `1,2 mi`).
- **Cache `.sixel` em disco, seletor de ícones e melhorias de uso:** Miniaturas `.sixel` salvas em disco reduzem prévias repetidas de **~57,5 ms para ~2,9 ms** (**20×** mais rápido); seletor persistente entre **Nerd Fonts** e **Emoji** em `[7] Ajustes → i`; histórico de reprodução separado que preserva a opção `[2] Retomar última busca`; fila contínua no Modo Música do YouTube (`n`/`b`); spinner com cancelamento por `q`/`Esc`; e indexação incremental da biblioteca local por `(inode, tamanho, mtime_ns)` com `ffprobe` paralelo.

### v1.7.0

- O instalador e o pacote Arch adicionam **Omayt** ao menu de aplicativos e abrem o programa no terminal.
- No Omarchy, os ícones **Papercraft** e **Arcade** usam as cores do tema ativo. O script atualiza os ícones durante a instalação. Pelo pacote Arch, o estilo selecionado entra na próxima atualização dos ícones do Omarchy. A instalação também inclui um ícone colorido padrão.

### v1.6.9

- **Correção de HTTP 403 no modo música:** Removido o atalho de clients `ios`/`android` que retornava URLs de áudio 403 em vídeos de música/VEVO; a resolução in-process agora usa `default,-tv_samsung` diretamente e versiona o cache (`v: 2`) para ignorar entradas antigas.
- **Mantém todas as otimizações da v1.6.8:** Resolução direta via `yt_dlp` (`--no-ytdl` no `mpv`), cache de URLs de stream, prefetch em background do próximo item, cache de cookies do Chrome, IPv4 e buffer de baixa latência no `mpv`.

---

## 📄 Licença

[MIT](./LICENSE)

Ao selecionar **Português (Brasil)** nas configurações de idioma do Omayt, a reprodução e os downloads priorizam a faixa de áudio em português (incluindo pt-BR e pt-PT) disponibilizada pelo YouTube. Quando ela não existe, usam o áudio padrão disponível. Isso não traduz vídeos nem restringe os resultados da busca a canais em português.
