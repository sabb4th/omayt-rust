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

A versão 2.0 substitui a implementação anterior em Python por um executável nativo escrito em Rust (edição 2021, MSRV 1.75), compilado offline apenas com a biblioteca padrão (`#![forbid(unsafe_code)]`, sem crates externas). Esta versão assume integralmente o projeto e mantém compatibilidade de leitura e escrita com os arquivos já existentes em `~/.config/omayt`, `~/.cache/omayt` e `~/Videos/omayt`.

### Motivação técnica da reescrita

Em uma interface de terminal acoplada ao `fzf`, cada mudança de linha na lista aciona um subprocesso de prévia, cada troca de filtro reconstrói a listagem e o modo de áudio executa análise espectral contínua a 60 Hz. Na arquitetura em Python, duas restrições limitavam a resposta do programa. A primeira vinha do custo fixo de inicialização do interpretador CPython (~120 ms e ~43 MiB de memória residente por invocação), percebido a cada comando curto ou atualização de painel. A segunda decorria da dependência exclusiva do `yt-dlp` para abrir streams e consultar canais: antes de iniciar o `mpv`, era necessário carregar o pacote Python, baixar a página HTML do vídeo, executar um solver JavaScript externo e negociar múltiplos perfis de reprodução, processo que consumia entre 8,6 s e 9,1 s a frio.

A migração para Rust remove esses dois gargalos estruturais. O binário nativo inicia em menos de um milissegundo para operações locais e incorpora um cliente HTTP/JSON próprio para a API InnerTube do YouTube (com `curl` como transporte TLS), responsável pelas buscas, pela navegação em canais, pela paginação e pela resolução primária dos streams de vídeo e áudio. O processo auxiliar `ytdlp_worker.py` foi eliminado; o `yt-dlp` permanece instalado apenas para downloads de mídia e como contingência automática em vídeos sujeitos a restrição de idade ou bloqueio regional.

### Latência de inicialização, memória e escrita no terminal

Nas medições locais em Linux (medianas p50 de 30 execuções por cenário, com processo novo a cada chamada, 100 itens no histórico e 300 resultados em cache), a redução de custo abrange tempo de resposta, memória residente (RSS) e volume de dados enviados ao pseudoterminal (PTY):

| Métrica avaliada | Python 1.7.0 | Rust 2.0.0 | Relação / variação |
| :--- | ---: | ---: | ---: |
| Primeiro quadro do menu (`80 × 24`, p50) | 119,06 ms | 4,51 ms | 26,4× mais rápido |
| Memória residente do processo principal (RSS) | 43,11 MiB | 4,02 MiB | -90,7% de RAM |
| Comando curto (`omayt --version`, p50) | 128,31 ms | 0,71 ms | 181,1× mais rápido |
| Formatação de lista salva (300 vídeos, p50) | 130,63 ms | 1,27 ms | 103,0× mais rápido |
| Abertura da biblioteca local (300 faixas, p50) | 168,09 ms | 9,55 ms | 17,6× mais rápido |
| Prévia Sixel repetida (painel `60 × 32`) | 131,10 ms | 2,86 ms | 45,8× mais rápido |
| Tráfego no PTY em repouso (`80 × 24`, 1 s) | 55.622 B/s | 0 B/s | Redesenho restrito a eventos |
| Abertura de vídeo comum a frio até o `mpv` | ~8,6 a 9,1 s | ~1,0 a 1,7 s | ~5× a 8× mais rápido |

Em janelas compactas (`80 × 24`), o laço de interface bloqueia até receber entrada do teclado ou alteração nas dimensões da janela, sem retransmitir quadros idênticos ao emulador de terminal. A conversão de carimbos Unix para datas civis locais interpreta diretamente as tabelas TZif do sistema (sem criar subprocessos `date`), e o cálculo de largura visual trata sequências ANSI, marcas combinantes e caracteres largos em código nativo.

### Resolução direta de streams e abertura de vídeos

Na reprodução de vídeos e faixas musicais, o Omayt consulta diretamente o endpoint `/youtubei/v1/player` com o perfil `IOS_PRODUCER` em Rust. A requisição retorna URLs diretas de vídeo MP4 H.264 até 1080p (`itag=137`) e áudio M4A AAC (`itag=140`) em cerca de 440 a 500 ms, sem baixar o HTML da página de exibição nem acionar interpretadores JavaScript. Vídeos regulares, clipes musicais VEVO (livres de erros HTTP 403) e transmissões ao vivo passam a abrir no `mpv` entre 1,0 s e 1,7 s a frio, ou entre 0,45 s e 0,8 s quando a URL já se encontra no cache da sessão.

Duas rotinas de pré-busca reduzem o tempo percebido durante o uso interativo. Ao concluir uma pesquisa, uma thread em segundo plano resolve antecipadamente os streams dos três primeiros resultados. Durante a navegação pelo restante da lista no `fzf`, manter o cursor estacionado sobre qualquer item por mais de 180 ms (janela de debounce que impede requisições durante rolagem contínua) dispara um processo leve em background para resolver e gravar a URL em `stream_url_cache.json` antes do acionamento de `Enter` ou `Alt+A`.

Na inicialização do player, o `mpv` recebe `--hls-bitrate=max` e `--demuxer-lavf-o=http_persistent=1` para reutilizar conexões HTTP e selecionar de imediato a maior taxa de bits disponível em manifestos HLS. Quando há trilha de áudio externa (`--audio-file`), o monitor `check_window` inspeciona o fluxo de erros do `mpv`: caso uma URL assinada expire antes do prazo anunciado, a entrada é invalidada no cache e a sessão reabre automaticamente via `--ytdl=yes`, o que evita reprodução de vídeo sem áudio. Em extrações que ultrapassem 150 ms, o terminal apresenta um indicador de progresso com cronômetro e aceita cancelamento imediato por `q`, `Esc` ou `Ctrl+C`, com restauração do estado original do TTY.

### Seleção de áudio em português original e dublado

Quando o idioma ativo é o português (`pt`), a seleção de áudio diferencia três casos a partir dos metadados retornados pela API. Em vídeos gravados originalmente em português ou em vídeos com faixa única de áudio, os fluxos MP4/M4A diretos do `IOS_PRODUCER` são reproduzidos sem etapas adicionais. Em vídeos estrangeiros com múltiplas trilhas de áudio, o cliente reaproveita o `visitorData` da sessão para consultar o manifesto HLS do perfil `VISIONOS`, extrai a trilha dublada em português de maior qualidade (`GROUP-ID="234"`, AAC 134 kbps), exclui trilhas de audiodescrição (`desc`) e acopla esse áudio ao vídeo MP4 1080p em cerca de 3,6 s a frio, ante os ~8,6 s do fluxo anterior via `yt-dlp`.

Nos downloads (`Alt+D`) e nas situações em que o fallback pelo `yt-dlp` entra em ação, o seletor obedece à hierarquia `pt-BR`, `pt`, variantes regionais `pt-*` e código ISO `por`, priorizando faixas sem compressão de faixa dinâmica (DRC) e descartando audiodescrição. O binário identifica automaticamente executáveis `node`, `quickjs` ou `bun` instalados para habilitar `--js-runtimes`, opera com `youtube:player_client=tv_downgraded,default,-tv_samsung;lang=pt`, exige identidade de `User-Agent` entre os fluxos de vídeo e áudio e repassa `--alang=pt-BR,pt-br,pt,por,pt-PT,pt-pt` ao `mpv`.

### Busca e navegação de canais via InnerTube

As pesquisas de vídeo, a navegação por canais e a paginação incremental de +30 resultados (`Alt+M`, mediante tokens `continuation` e cabeçalho `X-Goog-Visitor-Id`) são executadas diretamente na API InnerTube. Na lista de resultados e no histórico, o novo atalho `Alt+C` abre todos os vídeos do canal correspondente ao item selecionado utilizando o `channel_id` já registrado em cache.

O interpretador de consultas reconhece `@handle` com ou sem barra final (`@canal` e `@canal/`), identificadores `UC...` de 24 caracteres, caminhos `channel/UC...`, `c/Nome/termo`, `user/Nome/termo` e URLs completas de canais do YouTube com decodificação percentual, mas preserva como busca comum termos que contêm barra (como `AC/DC`, `24/7 lofi`, `CI/CD`, `TCP/IP` e `GNU/Linux`). A busca por nome de canal aplica normalização insensível a acentos (`caze tv/` localiza `CazéTV`) e utiliza o selo de verificação e a coincidência exata de `@handle` como critérios de desempate.

O analisador JSON contempla os formatos atuais de resposta do YouTube (`lockupViewModel`, `shortsLockupViewModel`, `reelItemRenderer`, `gridVideoRenderer`, `playlistVideoRenderer` e tokens de continuação aninhados em `commandExecutorCommand`). Na visualização de canais, o filtro `views` aciona no servidor o chip nativo de ordenação por popularidade (`"Em alta"` / `"Popular"`), o filtro `short` consulta a aba dedicada `/shorts`, canais musicais autogerados (`"Artista - Topic"`) sem aba de vídeos recorrem automaticamente à playlist de uploads `VLUU...`, transmissões agendadas ou estreias futuras em português, inglês e francês são filtradas e contagens abreviadas (`450 mil`, `1,2 mi`, `12.3K`) são convertidas em valores numéricos exatos para ordenação.

### Prévia gráfica, modo música e indexação da biblioteca

No painel de prévia, as imagens convertidas para Sixel ficam armazenadas em disco por largura de painel em `thumbs_hd` e `library_covers`; revisitar um vídeo dispensa nova chamada ao FFmpeg e reduz o tempo de renderização da miniatura de 57,5 ms para 2,86 ms (ganho de 20× em relação à conversão Sixel sem cache). Na tela `[7] Ajustes & diagnóstico`, a tecla `i` alterna de modo persistente entre ícones **Nerd Fonts** e **Emoji** em todos os módulos. O histórico de exibição (`[3]`, `Ctrl+H` ou `-H`) opera exclusivamente em leitura e não sobrescreve `last_list.json`, de forma que consultar o histórico preserva intactos os resultados, o filtro ativo e a paginação de `[2] Retomar última busca`. As caixas de entrada suportam exclusão por palavra (`Ctrl+W` e `Alt+Backspace`), colagem da área de transferência (`Ctrl+V`) e remoção segura de grafemas Unicode compostos.

No modo música (`[4]` ou `Alt+A`), o motor FFT Radix-2 estéreo em Rust pré-calcula uma única vez a janela de Hann e os fatores twiddle para sustentar 60 quadros por segundo sem depender do binário externo `cava`, e passa a oferecer fila de reprodução contínua com avanço e retrocesso de faixa (`n` e `b`) também nos resultados do YouTube. Na biblioteca local (`~/Videos/omayt`), o índice incremental valida arquivos pela tupla `(inode, tamanho, mtime_ns)`, executa o `ffprobe` em lotes paralelos apenas sobre itens novos ou alterados, percorre links simbólicos válidos com detecção de ciclos `(dev, ino)`, tolera subdiretórios sem permissão de leitura e remove capas órfãs. Todos os campos textuais recebidos da rede passam por filtragem de sequências de controle ANSI/OSC, diretórios `XDG_*` somente leitura acionam fallback automático em diretório temporário privado (`0700`) e o uso normal do aplicativo mantém inalterados os arquivos globais `~/.config/mpv/mpv.conf` e `~/.config/yt-dlp/config`.

---

## 📄 Licença

[MIT](./LICENSE)

Ao selecionar **Português (Brasil)** nas configurações de idioma do Omayt, a reprodução e os downloads priorizam a faixa de áudio em português (incluindo pt-BR e pt-PT) disponibilizada pelo YouTube. Quando ela não existe, usam o áudio padrão disponível. Isso não traduz vídeos nem restringe os resultados da busca a canais em português.
