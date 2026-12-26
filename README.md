# Omayt 2.0

Cliente de YouTube para o terminal do Omarchy, reescrito integralmente em Rust. O executável `omayt` consulta a API InnerTube do YouTube diretamente para buscas, canais e resolução de streams, usa `mpv` e `ffmpeg` para reprodução e mídia local, compila offline sem crates externas e proíbe blocos `unsafe`.

**[O que há de novo no 2.0](#o-que-há-de-novo-no-omayt-20)** · **[Benchmarks](#benchmarks)** · [Ícones](#ícones) · [Uso](#uso) · [Como reproduzir](#como-reproduzir)

Na comparação direta com a última versão em Python (1.7.0) em terminal de **80 colunas por 24 linhas**, o menu principal aparece em **4,51 ms** contra **119,06 ms** no Python (**26,4× mais rápido**), enquanto a memória residente cai de **43,11 MiB para 4,02 MiB** (**91% menos RAM**). Na abertura de vídeos do YouTube, a nova resolução direta via InnerTube entrega os streams ao `mpv` em **~0,45 s** na API e inicia a reprodução a frio em **~1,0 a 1,7 s** (contra **~8,6 a 9,1 s** quando a extração dependia do `yt-dlp`).

## O que há de novo no Omayt 2.0

A versão 2.0 substitui o cliente original em Python por um binário nativo em Rust (edição 2021, MSRV 1.75) mantendo compatibilidade total com os diretórios `~/.config/omayt`, `~/.cache/omayt` e `~/Videos/omayt`.

### Desempenho e arquitetura nativa
- **Binário único sem dependências externas de compilação:** escrito apenas com a biblioteca padrão do Rust (`#![forbid(unsafe_code)]`), ThinLTO e strip ativados no perfil `release`. Dispensa interpretador Python em tempo de execução e remove o antigo processo auxiliar `ytdlp_worker.py`.
- **Inicialização e comandos quase instantâneos:** `--version` caiu de **128,31 ms para 0,71 ms** (**181×**), `--help` de **127,94 ms para 0,72 ms** (**177×**), listagem de 300 resultados salvos de **130,63 ms para 1,27 ms** (**103×**) e abertura da biblioteca local com 300 arquivos de **168,09 ms para 9,55 ms** (**17,6×**).
- **Redesenho sob demanda no terminal:** em janelas compactas (`80 × 24`), o menu só escreve no PTY quando há tecla pressionada ou mudança de tamanho, reduzindo o tráfego ocioso de **55.622 bytes/s** (Python 1.7.0) para **0 bytes/s**. Conversão civil de datas via leitura direta de TZif (sem invocar `date`) e cálculo próprio de largura de células Unicode/ANSI.

### Carregamento rápido de vídeos e músicas
- **Resolução direta de streams na InnerTube (`/youtubei/v1/player`):** o Omayt consulta diretamente o cliente `IOS_PRODUCER` via `curl` e obtém os streams MP4 H.264 até 1080p (`itag=137`) e áudio M4A (`itag=140`) em **~440 a 500 ms**, sem iniciar Python, sem baixar a página HTML do vídeo e sem solver JavaScript. Vídeos comuns, clipes VEVO e transmissões ao vivo abrem a frio em **~1,0 a 1,7 s** (e em **~0,45 a 0,8 s** quando já estão em cache). O `yt-dlp` permanece como fallback automático para vídeos restritos e para downloads.
- **Pré-busca dos 3 primeiros itens e pré-busca ao navegar na lista:** ao carregar uma busca, os três primeiros resultados têm seus streams resolvidos em segundo plano; ao parar o cursor sobre qualquer outro vídeo no `fzf` por mais de **180 ms**, um processo leve em background já prepara e grava a URL no cache antes do `Enter`.
- **Ajustes de latência e recuperação no MPV:** reprodução com `--hls-bitrate=max` e `--demuxer-lavf-o=http_persistent=1`. O monitor `check_window` vigia o `stderr` do `mpv` quando há `--audio-file` externo; se o YouTube invalidar uma URL assinada antes do vencimento, o Omayt descarta a entrada do cache e reabre automaticamente via `--ytdl=yes`, evitando vídeo mudo.
- **Indicador interativo de preparação:** se uma resolução demorar mais de 150 ms, o terminal exibe um spinner com cronômetro e permite cancelar na hora com `q`, `Esc` ou `Ctrl+C` restaurando o estado do TTY.

### Áudio em português (original e dublado)
- **Busca híbrida rápida para vídeos dublados:** quando a interface está em português (`pt`) e o vídeo possui múltiplas trilhas com áudio original estrangeiro, o Omayt consulta o manifesto HLS do cliente `VISIONOS` usando o `visitorData` da sessão, extrai a faixa dublada em português de maior qualidade (`GROUP-ID="234"`, AAC 134 kbps) sem audiodescrição e a combina ao vídeo MP4 1080p em **~3,6 s a frio** (contra **~8,6 s** no fluxo antigo via `yt-dlp`).
- **Seletor completo no fallback e nos downloads (`yt-dlp` + `mpv`):** prioriza `pt-BR` > `pt` > `pt-*` > `por` sem compressão DRC, ignora faixas de audiodescrição (`desc`), detecta automaticamente `node`, `quickjs` ou `bun` para `--js-runtimes`, usa `youtube:player_client=tv_downgraded,default,-tv_samsung;lang=pt`, alinha o `User-Agent` entre vídeo e áudio externo e passa `--alang=pt-BR,pt-br,pt,por,pt-PT,pt-pt` ao `mpv`.

### Busca e canais na InnerTube
- **Atalho `Alt+C` para abrir o canal:** em qualquer resultado de busca ou histórico, `Alt+C` abre imediatamente os vídeos do canal usando o `channel_id` já conhecido.
- **Formatos flexíveis de canal sem falsos positivos:** aceita `@handle` com ou sem barra (`@canal` e `@canal/`), IDs `UC...` de 24 caracteres, `channel/UC...`, `c/Nome/termo`, `user/Nome/termo` e URLs completas de canais do YouTube (com decodificação percentual), distinguindo-os de termos normais com barra como `AC/DC`, `24/7 lofi`, `CI/CD`, `TCP/IP` e `GNU/Linux`.
- **Correspondência sem acentos e novos renderizadores do YouTube:** `caze tv/` encontra `CazéTV` com prioridade para canais verificados e `@handle` exato. Suporta `lockupViewModel`, `shortsLockupViewModel`, `reelItemRenderer`, `gridVideoRenderer`, `playlistVideoRenderer` e tokens de paginação dentro de `commandExecutorCommand`.
- **Filtros precisos dentro de canais:** o filtro `views` aciona o chip nativo `"Em alta" / "Popular"` do canal no servidor; o filtro `short` consulta a aba dedicada `/shorts`; canais musicais `"Artista - Topic"` sem aba de vídeos caem automaticamente para a playlist de uploads `VLUU...`; filtros de data (`today`, `week`, `month`, `year`) avaliam datas relativas; lives agendadas/estreias em PT, EN e FR são filtradas e contagens abreviadas (`450 mil`, `1,2 mi`, `12.3K`) são convertidas corretamente para ordenação.

### Prévia Sixel em disco, ícones, Modo Música e Biblioteca
- **Cache em disco de miniaturas `.sixel`:** cada miniatura convertida para Sixel é gravada por largura do painel em `thumbs_hd` e `library_covers`, reduzindo prévias repetidas de **~57,5 ms para ~2,9 ms** (**20× mais rápido**).
- **Seletor entre Nerd Fonts e Emoji (`7 → i`):** escolha persistente em `settings.json`, aplicada na hora ao menu, explorador, filtros, biblioteca, prévias e player.
- **Histórico separado da última busca e edição aprimorada:** abrir o histórico (`3`, `Ctrl+H` ou `-H`) opera em leitura e não sobrescreve `last_list.json`, preservando a busca, o filtro e a página da opção `2`. Caixas de diálogo aceitam `Ctrl+W`, `Alt+Backspace`, `Ctrl+V` e `Backspace` respeitando grafemas Unicode compostos.
- **Fila contínua no Modo Música e FFT 60 FPS otimizada:** tocar músicas de uma busca no YouTube (`4 · Modo música` ou `Alt+A`) avança automaticamente pela lista e aceita `n` (próxima) e `b` (anterior) no visualizador estéreo de 60 FPS, que pré-calcula fatores twiddle e janela de Hann uma única vez.
- **Biblioteca local e segurança reforçadas:** indexação incremental por `(inode, tamanho, mtime_ns)` com `ffprobe` paralelo, suporte a symlinks válidos com detecção de ciclo `(dev, ino)`, tolerância a subpastas sem permissão, limpeza de capas órfãs, sanitização de sequências ANSI/OSC vindas de títulos remotos, fallback para diretório temporário privado (`0700`) se `XDG_*` estiver somente leitura e preservação intacta das configurações globais de `mpv` e `yt-dlp`.

## Compilar e executar

No Omarchy ou Arch Linux, instale os pacotes que faltarem. Quem já tem Cargo e Rust pelo rustup pode omitir o pacote `rust`.

```bash
omarchy pkg add rust fzf yt-dlp mpv ffmpeg curl
cargo build --release --locked --offline
./target/release/omayt
```

O projeto requer Rust 1.75 ou posterior, uma sessão Linux com `stty` e `fzf` recente. Com Bash, a interface acompanha os eventos de redimensionamento do terminal. Se o monitor falhar, a interface verifica as dimensões uma vez por segundo.

O Omayt faz buscas, listagem de canais, paginação e resolução direta de streams de vídeo e áudio na API JSON InnerTube do YouTube em Rust (usando `curl` como transporte HTTPS, sem Python embutido). O `yt-dlp` é usado para downloads e permanece como reserva automática caso uma busca ou vídeo restrito exija extração complementar. O antigo processo auxiliar Python (`ytdlp_worker.py`) foi removido.

| Recurso opcional | Ferramentas |
| --- | --- |
| Capas e miniaturas | Sixel com FFmpeg, `kitten icat` em Kitty/Ghostty ou `chafa` |
| Copiar e colar | `wl-copy` e `wl-paste` do wl-clipboard, ou `xclip` para copiar |
| Espectro de áudio | `parec` ou `pw-record` com acesso ao monitor de saída |
| Notificações | `notify-send` |

## Instalar

O binário local pode ser executado sem instalação. Para instalar em `~/.local/bin/omayt` com atalho e ícones, use `./install.sh --no-config`. Isso substitui o executável anterior nesse caminho. A instalação inclui os modelos Papercraft e Arcade quando o Omarchy está presente.

Para também aplicar a configuração de yt-dlp e ytfzf do instalador original, use `./install.sh`. O script faz uma cópia do arquivo de configuração do yt-dlp antes de acrescentar opções e conserva um `conf.sh` existente. A execução normal do aplicativo mantém os arquivos globais de MPV e yt-dlp intactos. O comando `omayt --fix-ytdlp` e a opção `f` nos ajustes acrescentam as configurações de codec, cliente do YouTube e VA-API.

O pacote Arch pode ser criado com `(cd packaging && makepkg -s)` a partir deste checkout. A receita local fornece o comando `omayt` e declara conflito com o pacote original.

## Uso

```bash
omayt                          # menu
omayt "omarchy linux"          # pesquisa
omayt "@canal/"                # vídeos do canal
omayt "canal/termo"            # pesquisa dentro do canal
omayt --lang pt -F views jazz  # idioma desta sessão e filtro inicial
omayt --no-menu                # explorador e última busca
omayt -H                       # histórico de reprodução
omayt -b                       # biblioteca local
omayt --help
```

Os filtros disponíveis são `all`, `today`, `week`, `month`, `year`, `views`, `short`, `medium`, `long` e `live`. No menu, use as setas ou `j/k`, os números de 1 a 7, `/` para buscar e `q` para sair. O item 5 aceita links e IDs.

A opção **2** retoma os resultados da última busca, com o filtro e a paginação. Se não houver resultados salvos, ela abre o explorador vazio. A opção **3** mostra o histórico de reprodução. Consultar o histórico pelo menu, por `Ctrl+H` ou por `-H` preserva a última busca. Se uma versão anterior já tiver substituído a busca pelo histórico, faça uma nova busca para ativar a retomada.

| Tela | Atalhos |
| --- | --- |
| Busca | Enter abre o item. Ctrl+S pesquisa. Alt+F escolhe o filtro. Alt+M carrega mais 30. Ctrl+F alterna o filtro local. |
| Resultados | Alt+A toca áudio. Alt+W abre o MPV. Alt+D baixa MP4, MP3 ou M4A. Alt+C abre o canal. Alt+L copia o link. Ctrl+B abre a biblioteca. Ctrl+H abre o histórico. |
| Biblioteca | Alt+T alterna a aba. Alt+S ordena. Alt+P toca a partir da seleção. Alt+E edita tags. Alt+R repara capas e metadados. Alt+D exclui com confirmação. Alt+O abre a pasta. |
| Áudio | Espaço pausa. ← e → avançam ou recuam 5 s. ↑ e ↓ ajustam o volume. `m` silencia. `v` troca o estilo. `n` e `b` navegam na playlist. `q` encerra. |

### Ícones

Abra **7 · Ajustes & diagnóstico** e pressione **`i`** para alternar. A linha **Ícones** mostra o estilo ativo e, quando há espaço, uma amostra. Pressione `q` para voltar ao menu. A mudança vale imediatamente para o menu, a busca, os filtros, a biblioteca, as prévias e o player.

| Estilo | Quando usar | Valor em `settings.json` |
| --- | --- | --- |
| **Nerd Fonts** (padrão) | Seu terminal já usa uma Nerd Font e você prefere ícones nas cores do tema. | `"icons": "nerd"` |
| **Emoji** | Você prefere 🔍 para buscar, 🎵 para música e 📥 para downloads. Basta uma fonte com suporte a emojis. | `"icons": "emoji"` |

O Omayt salva a preferência em `~/.config/omayt/settings.json` ou em `$XDG_CONFIG_HOME/omayt/settings.json`. Janelas muito estreitas ocultam os ícones para preservar os atalhos e os nomes das opções.

### Animações e música

Use uma janela de pelo menos **54 colunas por 27 linhas** para ver o logotipo animado e os dois equalizadores. Em janelas menores, o menu abrevia os nomes e oculta detalhes conforme o espaço disponível. O player ajusta a largura da barra de progresso, agrupa os atalhos em até duas linhas e reserva o espaço restante para o espectro. Abaixo de 12 colunas ou 5 linhas, exibe apenas a saída e o título, se couberem.

Abra **4 · Modo música** ou use **Alt+A** em um resultado. O Omayt calcula o espectro estéreo internamente e programa a animação a 60 quadros por segundo, sem precisar instalar o executável `cava`. Use `v` ou Tab para alternar entre barras clássicas, espelho estéreo e graves centralizados. A velocidade das barras acompanha o tempo decorrido e o FPS efetivo depende do terminal. A captura usa primeiro `parec` e tenta `pw-record` se o primeiro falhar. O monitor inclui todos os sons da saída do sistema. Se o monitor ficar sem sinal durante a reprodução, a animação passa a usar ondas simuladas, como no Python.

## Dados e compatibilidade

- A versão Rust usa os mesmos históricos, ajustes de idioma e arquivos de sessão da versão original em `~/.config/omayt` e `~/.cache/omayt`. Respeita `XDG_CONFIG_HOME`, `XDG_CACHE_HOME` e `XDG_STATE_HOME`. Para testar com dados separados, defina essas variáveis antes da execução.
- Os downloads ficam em `~/Videos/omayt` ou na pasta definida por `OMAYT_DOWNLOAD_DIR`. A biblioteca inclui um nível de subpastas. A edição e o reparo usam FFmpeg e verificam o resultado com ffprobe antes de substituir o arquivo.
- A interface usa `--lang`, `OMAYT_LANG`, a preferência salva, o idioma do Omarchy ou o locale, nessa ordem. Há traduções em português, francês e inglês. Em português, o seletor de áudio prioriza faixas dubladas ou originais `pt-BR`, `pt`, `pt-PT` e `por` (ignorando audiodescrição e priorizando faixas sem compressão DRC), habilita automaticamente `node`/`quickjs`/`bun` no `yt-dlp` com `tv_downgraded` e configura `--alang` no MPV.
- O cache em memória compartilha até 100 URLs temporárias de reprodução e agrupa consultas simultâneas do mesmo vídeo, idioma e modo. O Omayt também mantém um cache em disco por até quatro horas. Streams ao vivo ficam fora dos dois caches.
- `OMAYT_NO_PREFETCH=1` desliga a busca antecipada de miniaturas e do próximo stream. `OMAYT_DISABLE_DIRECT_RESOLVE=1` delega a resolução ao MPV. Os controles de áudio dependem do socket IPC local do MPV.

## Verificação

```bash
cargo fmt --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
```

Os testes automatizados usam arquivos temporários e simulam as respostas de rede. Os testes de mídia exigem FFmpeg, ffprobe e yt-dlp instalados e não acessam o YouTube.

Para comparar os quadros ANSI com a implementação Python original e testar o executável em um pseudoterminal, execute os comandos abaixo. A comparação com o Python verifica o logotipo animado, as opções que continuam iguais e as barras do espectro. Testes próprios em Rust verificam as novas molduras, os atalhos e os limites de cada janela. O teste em pseudoterminal usa Python 3.11 ou posterior, fzf, MPV com saída de áudio nula e um sinal estéreo gerado pelo FFmpeg.

```bash
OMAYT_PYTHON_ORACLE=../omayt/omayt cargo test --offline --locked oracle -- --ignored
cargo build --release --offline --locked
python3 tests/tui.py ./target/release/omayt
```

## Benchmarks

O ganho mais perceptível está na abertura do menu e nas ações que iniciam um processo a cada seleção. Gerar a lista de 300 vídeos salvos levou **1,27 ms** em Rust e **130,63 ms** em Python. Na prévia Sixel, as duas implementações precisam lidar com imagens e a vantagem foi menor.

Foram **1.260 execuções medidas** em três séries. Os arquivos CSV contêm todos os tempos individuais, na ordem de execução.

| Série | Cenários | Amostras | Dados brutos |
| --- | --- | ---: | --- |
| Comandos locais | 10 operações × 3 versões × 30 | 900 | [Tempo real e CPU](benchmarks/1.8.0.csv) |
| Menu interativo | 2 tamanhos × 3 versões × 30 | 180 | [Tempo, memória e saída](benchmarks/menu-1.8.0.csv) |
| Estilos de ícones | 2 tamanhos × 3 configurações × 30 | 180 | [Nerd Fonts e Emoji](benchmarks/icons-1.8.0.csv) |

**Escopo.** Os testes usam arquivos locais e processos novos. Eles incluem o custo de iniciar o programa. A latência da rede, a extração de URLs reais, o início da reprodução no YouTube e a velocidade de download ficam fora dessas medições.

### Abertura do menu e memória

O cronômetro começa antes de criar o pseudoterminal (PTY) e termina quando chega o primeiro quadro ANSI completo. O teste usa 100 itens no histórico e 300 resultados salvos. O **p50** é a mediana. O **p95** é o 29º menor tempo entre 30 amostras. A coluna **RSS** mede a memória residente do processo principal logo após esse quadro, incluindo páginas compartilhadas. Exclui processos auxiliares, como o monitor de redimensionamento em Bash.

| Terminal e versão | Mín. (ms) | p50 (ms) | p95 (ms) | Máx. (ms) | RSS (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 80 × 24 · Python 1.7.0 | 111,883 | 119,064 | 128,458 | 128,978 | 43,11 |
| 80 × 24 · Rust 1.7.0 | 4,173 | 4,783 | 5,704 | 11,733 | 4,06 |
| 80 × 24 · Rust 1.8.0 | 4,144 | 4,506 | 7,169 | 12,314 | 4,02 |
| 160 × 32 · Python 1.7.0 | 115,967 | 118,499 | 129,622 | 129,979 | 43,24 |
| 160 × 32 · Rust 1.7.0 | 4,247 | 4,896 | 5,924 | 13,392 | 4,26 |
| 160 × 32 · Rust 1.8.0 | 4,317 | 4,824 | 11,929 | 12,159 | 4,19 |

Em **80 × 24**, o primeiro quadro chegou **26,42×** mais rápido que em Python, com cerca de **91% menos memória residente**. Em **160 × 32**, o ganho mediano foi de **24,56×**. A 1.8.0 teve mediana ligeiramente menor que a 1.7.0 em Rust, mas o p95 aumentou nos dois tamanhos. Em 160 × 32 passou de 5,924 ms para 11,929 ms.

### Quanto o menu escreve no terminal

A primeira coluna de bytes inclui a entrada na tela alternativa. A segunda é a mediana de três janelas de um segundo sem teclado nem redimensionamento, após o primeiro quadro.

| Terminal e versão | Até o primeiro quadro (bytes) | 1 s sem interação (bytes) |
| --- | ---: | ---: |
| 80 × 24 · Python 1.7.0 | 3.994 | 55.622 |
| 80 × 24 · Rust 1.7.0 | 4.053 | 60.525 |
| 80 × 24 · Rust 1.8.0 | 3.672 | 0 |
| 160 × 32 · Python 1.7.0 | 10.150 | 141.806 |
| 160 × 32 · Rust 1.7.0 | 10.209 | 152.865 |
| 160 × 32 · Rust 1.8.0 | 9.759 | 146.115 |

A 1.8.0 só redesenha o menu compacto quando muda a seleção, o tamanho da janela ou a tela ativa. Em 80 × 24 isso eliminou **60.525 bytes por segundo** em relação à 1.7.0 em Rust durante o teste. Em 160 × 32, o logotipo e os equalizadores continuam animados. Esses números medem a saída enviada ao PTY. O emulador e a GPU determinam quando o quadro chega ao monitor.

#### Nerd Fonts e Emoji

Para comparar os estilos, o teste alterna entre a 1.8.0 anterior ao seletor e a versão atual com cada uma das duas preferências salvas. Ele verifica o símbolo de busca no primeiro quadro de cada execução.

| Terminal e estilo | p50 (ms) | p95 (ms) | RSS (MiB) | 1º quadro (bytes) | 1 s ocioso (bytes) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 80 × 24 · Antes do seletor | 11,394 | 12,431 | 4,05 | 3.672 | 0 |
| 80 × 24 · Nerd Fonts | 11,299 | 12,714 | 4,07 | 3.672 | 0 |
| 80 × 24 · Emoji | 11,396 | 12,061 | 4,06 | 3.661 | 0 |
| 160 × 32 · Antes do seletor | 10,945 | 12,387 | 4,23 | 9.759 | 146.115 |
| 160 × 32 · Nerd Fonts | 11,682 | 12,977 | 4,22 | 9.759 | 146.115 |
| 160 × 32 · Emoji | 11,462 | 12,286 | 4,24 | 9.748 | 145.950 |

A diferença entre Nerd Fonts e Emoji foi de **0,097 ms** em 80 × 24 e **0,220 ms** em 160 × 32 nas medianas. Em 160 × 32, a versão com o seletor levou de 0,52 a 0,74 ms a mais que a anterior nessa rodada.

A mesma versão anterior ao seletor abriu em 4,506 ms na primeira série e em 11,394 ms nesta, em 80 × 24. A variação entre rodadas superou a diferença entre os estilos. Para avaliar o custo dos ícones, compare as linhas desta tabela para o mesmo tamanho de terminal.

### Tempo por comando

Tempos medianos em milissegundos, do início do processo até a saída. **Economia** é a diferença entre as medianas. **Python ÷ Rust** é a razão entre elas. As contas usam os valores antes do arredondamento.

| Operação | Python 1.7.0 | Rust 1.8.0 | Economia (ms) | Python ÷ Rust |
| --- | ---: | ---: | ---: | ---: |
| `--version` | 128,314 | 0,708 | 127,605 | 181,14× |
| `--help` | 127,943 | 0,722 | 127,221 | 177,09× |
| Histórico · 100 | 129,559 | 0,919 | 128,640 | 140,90× |
| Histórico · 2.000 | 157,546 | 3,960 | 153,585 | 39,78× |
| Lista · 30 | 128,925 | 0,860 | 128,065 | 149,95× |
| Lista · 300 | 130,625 | 1,269 | 129,356 | 102,96× |
| Lista · 2.000 | 142,911 | 4,047 | 138,864 | 35,31× |
| Sixel · primeira conversão | 208,538 | 51,216 | 157,322 | 4,07× |
| Sixel · repetição | 131,099 | 51,322 | 79,777 | 2,55× |
| Biblioteca · 300 | 168,093 | 9,547 | 158,546 | 17,61× |

- **Histórico** executa `--internal-history`. O limite normal de gravação é 100 vídeos. O arquivo sintético de 2.000 itens testa a leitura de um histórico maior.
- **Lista** executa `--internal-search` sem consulta e formata os resultados que já estão em `last_list.json`. Ao passar de 30 para 2.000 itens, o tempo mediano da 1.8.0 aumentou de 0,860 para 4,047 ms.
- **Sixel** executa `--internal-preview` com o mesmo JPEG local de 640 × 360 e um painel de 60 × 32. Na primeira conversão o teste remove o arquivo `.sixel` antes de cada amostra. Na série da 1.8.0 acima, apenas o Python reutilizava o `.sixel` salvo em disco; a partir da 2.0, o Rust também grava e reutiliza o `.sixel` por dimensão de painel (~2,9 ms nas repetições).
- **Biblioteca** executa `-b` com 300 arquivos MP3 sintéticos e metadados em cache. Um substituto do `fzf` consome as linhas e sai. O tempo inclui a montagem do índice e o envio da lista.

### Evolução do Rust 1.7.0 para o 1.8.0

Medianas em ms. A variação é `100 × (tempo novo ÷ tempo anterior − 1)`. Um número negativo indica menos tempo.

| Operação | Rust 1.7.0 | Rust 1.8.0 | Variação do tempo |
| --- | ---: | ---: | ---: |
| `--version` | 0,884 | 0,708 | -19,86% |
| `--help` | 0,878 | 0,722 | -17,71% |
| Histórico · 100 | 1,140 | 0,919 | -19,34% |
| Histórico · 2.000 | 4,058 | 3,960 | -2,42% |
| Lista · 30 | 0,985 | 0,860 | -12,68% |
| Lista · 300 | 1,541 | 1,269 | -17,69% |
| Lista · 2.000 | 4,912 | 4,047 | -17,62% |
| Sixel · primeira conversão | 50,992 | 51,216 | +0,44% |
| Sixel · repetição | 51,088 | 51,322 | +0,46% |
| Biblioteca · 300 | 9,512 | 9,547 | +0,37% |

As listas de 300 e 2.000 itens levaram cerca de **18% menos tempo**. A 1.8.0 reaproveita os objetos JSON e evita copiar o texto completo antes de enviá-lo ao `fzf`. A prévia e a biblioteca variaram menos de 0,5% para cima. Diferenças pequenas, especialmente em comandos de menos de 1 ms, podem refletir a carga do sistema.

<details>
<summary><strong>Dispersão dos tempos de execução</strong></summary>

Cada célula mostra **mínimo / p95 / máximo**, em ms. Os valores extremos permanecem na amostra. No histórico de 2.000 itens, por exemplo, o Python teve mediana de 157,546 ms e máximo de 338,917 ms.

| Operação | Python 1.7.0 | Rust 1.7.0 | Rust 1.8.0 |
| --- | ---: | ---: | ---: |
| `--version` | 125,770 / 131,037 / 131,134 | 0,585 / 1,143 / 1,263 | 0,531 / 0,958 / 1,109 |
| `--help` | 126,444 / 130,334 / 132,719 | 0,564 / 1,264 / 1,333 | 0,520 / 0,962 / 1,066 |
| Histórico · 100 | 127,116 / 132,753 / 135,377 | 0,818 / 1,521 / 1,609 | 0,749 / 1,527 / 1,543 |
| Histórico · 2.000 | 150,709 / 304,930 / 338,917 | 3,815 / 5,603 / 6,086 | 3,689 / 4,367 / 5,698 |
| Lista · 30 | 122,219 / 137,611 / 159,661 | 0,679 / 1,102 / 1,113 | 0,624 / 1,076 / 1,149 |
| Lista · 300 | 123,891 / 145,765 / 153,664 | 1,166 / 1,758 / 1,784 | 1,048 / 1,513 / 1,593 |
| Lista · 2.000 | 136,294 / 149,630 / 155,707 | 4,603 / 5,287 / 5,330 | 3,707 / 4,338 / 5,470 |
| Sixel · primeira conversão | 204,586 / 215,638 / 216,965 | 49,360 / 52,553 / 54,322 | 49,935 / 54,354 / 54,773 |
| Sixel · repetição | 128,008 / 137,615 / 139,123 | 49,583 / 52,547 / 53,110 | 50,066 / 53,645 / 56,108 |
| Biblioteca · 300 | 150,225 / 186,481 / 186,738 | 8,586 / 11,456 / 11,889 | 8,258 / 10,547 / 10,773 |

</details>

<details>
<summary><strong>Tempo de CPU por comando</strong></summary>

Mediana da soma do tempo de usuário e de sistema em cada execução, em ms. O teste calcula a diferença de `getrusage(RUSAGE_CHILDREN)` antes e depois de cada comando. O total pode ultrapassar o tempo de relógio quando processos ou threads trabalham em paralelo, como na conversão de imagens.

| Operação | Python 1.7.0 | Rust 1.7.0 | Rust 1.8.0 |
| --- | ---: | ---: | ---: |
| `--version` | 127,118 | 0,697 | 0,634 |
| `--help` | 126,628 | 0,737 | 0,642 |
| Histórico · 100 | 128,094 | 0,990 | 0,835 |
| Histórico · 2.000 | 155,673 | 3,885 | 3,768 |
| Lista · 30 | 127,812 | 0,833 | 0,770 |
| Lista · 300 | 128,985 | 1,360 | 1,137 |
| Lista · 2.000 | 140,596 | 4,649 | 3,849 |
| Sixel · primeira conversão | 209,447 | 54,230 | 54,468 |
| Sixel · repetição | 129,770 | 54,291 | 54,460 |
| Biblioteca · 300 | 166,994 | 9,431 | 9,477 |

</details>

### Por que o Omayt em Rust é mais rápido

Os números comparam **duas implementações do Omayt**. Além da linguagem, elas diferem na inicialização, no uso do cache e no trabalho que cada comando executa. Os testes medem o efeito combinado dessas escolhas.

| Área | Decisão técnica | Efeito no uso |
| --- | --- | --- |
| [Inicialização](src/main.rs) | O executável nativo traz a ajuda incorporada com `include_str!` e responde a `--help` e `--version` antes de preparar os diretórios. | Evita iniciar o interpretador, importar os módulos da aplicação Python e preparar arquivos para comandos curtos. |
| [Listas e histórico](src/explorer.rs) | O Rust valida os IDs no próprio vetor. A 1.8.0 abre o histórico em modo de leitura, enquanto as versões anteriores gravavam a lista sobre a última busca. | Reduz cópias e escritas em disco e preserva a busca, o filtro e a paginação. |
| [JSON](src/json.rs) e [busca](src/youtube.rs) | A 1.8.0 transfere a propriedade das listas com `take` e `into_list`. O serializador escreve trechos inteiros entre caracteres escapados. | Reutiliza as estruturas que já estão na memória ao entregar resultados. |
| [Terminal](src/terminal.rs) e [menu](src/menu.rs) | A escrita para o `fzf` usa uma referência ao texto. O menu mantém as linhas estáticas e recalcula a disposição quando necessário. | Evita duplicar o buffer inteiro e enviar quadros idênticos em janelas compactas. |
| [Datas](src/config.rs) e [largura do texto](src/terminal/width.rs) | A conversão de datas lê TZif diretamente. O cálculo de largura tem um caminho curto para texto latino e conta as células de caracteres largos. | Dispensa processos `date` e mantém o alinhamento de títulos acentuados e emojis. |
| [Biblioteca](src/media.rs) | O cache identifica arquivos por inode, tamanho e data de modificação com nanossegundos. Arquivos novos ou alterados passam pelo `ffprobe` em grupos de até quatro. | Reabrir a biblioteca evita analisar todas as faixas novamente. |
| [Compilação](Cargo.toml) | Perfil `release` com ThinLTO e remoção de símbolos. O cliente usa a biblioteca padrão do Rust e proíbe `unsafe` no código da aplicação. | Compila offline sem crates externas. Ferramentas de mídia continuam sendo dependências do sistema. |

### Parâmetros do backend

Estes valores vêm do código. São limites e políticas de execução, separados dos tempos medidos acima.

| Componente | Parâmetro | Comportamento |
| --- | --- | --- |
| [InnerTube](src/innertube.rs) | 5 s para conectar, 10 s no total por requisição | `curl` usa HTTPS com compressão. Erros de rede com códigos 6, 7, 28, 35, 52 ou 56 retornam diretamente. |
| [Busca e canais](src/youtube.rs) | 30 resultados por página | `search`, `browse` e `navigation/resolve_url` consultam o YouTube. A paginação usa o token `continuation`. Se a API falhar, o cliente pode recorrer ao `yt-dlp`. |
| [Cache de busca](src/youtube.rs) | Até 20 buscas por 300 s e 2.000 vídeos no índice | A chave considera idioma, filtro, consulta e limite. Um resultado válido em cache evita outra consulta. |
| [Miniaturas](src/preview.rs) | Até 60 itens antecipados, 6 transferências paralelas | O cliente prioriza a URL da busca, valida o JPEG e publica o arquivo por renomeação. |
| [Streams](src/player/streams.rs) | Até 100 entradas em memória por sessão | Consultas simultâneas para a mesma chave compartilham o resultado. A remoção prioriza a entrada usada há mais tempo. |
| [URLs de reprodução](src/player.rs) | Até 4 h, com margem para expiração | O cache descarta transmissões ao vivo e exige mais de 120 s de validade restante. A resolução consulta primeiro `/youtubei/v1/player` (`IOS_PRODUCER` e `VISIONOS` para dublagens PT), recorre ao `yt-dlp` apenas como fallback e entrega a mídia ao MPV. |

### Áudio e resposta visual

| Métrica | Valor | Origem |
| --- | ---: | --- |
| Taxa de quadros observada | **60,0 FPS** | [Teste em PTY](tests/tui.py) com 60 intervalos, janela 160 × 32, áudio estéreo sintético e MPV com saída nula |
| Período programado | 16,67 ms | [Agendador de áudio](src/audio.rs) a 60 Hz, com descarte de prazos perdidos |
| Captura | 16.000 Hz, 2 canais, PCM de 16 bits | [Monitor de áudio](src/audio/spectrum.rs) |
| Janela de análise | 512 amostras por canal, 32 ms | FFT com coeficientes de Hann calculados uma vez |
| Atualização do sinal | 256 amostras por canal, 16 ms | Sobreposição de 50% entre janelas |
| Resolução da FFT | 31,25 Hz | 16.000 ÷ 512, antes do agrupamento logarítmico nas barras |
| Desenho | Até 72 barras | [Renderizador](src/audio/draw.rs) reutiliza gradientes e atalhos até o próximo redimensionamento |

## Como reproduzir

| Ambiente da medição | Versão ou configuração |
| --- | --- |
| Processador | Intel Core i5-1135G7, 4 núcleos e 8 threads |
| Sistema | Omarchy 4.6.1, Linux 7.3.8-4-omarchy, x86-64 |
| Compilador e interpretador | rustc 1.100.1, LLVM 23.1.5, CPython 3.14.10 |
| Mídia | FFmpeg 9.1, libsixel 1.10.5, MPV 0.42.0 |
| Revisões comparadas | [Python 1.7.0](https://github.com/sabb4th/omayt/commit/2f1b241791d5ecbfa03544f5d1fbd2ee26ae0199), [Rust 1.7.0](https://github.com/sabb4th/omayt-rust/commit/acb831c7923b794037e962c92e9f2ff4f7e78090) e [Rust 1.8.0](https://github.com/sabb4th/omayt-rust/commit/fbb6efba269edbce32e5b74eb04d71183b226fd7) |
| Série de ícones | A referência `baseline` usa a revisão `fbb6efb`. As linhas `nerd` e `emoji` usam o mesmo binário deste checkout com o seletor em Ajustes. |

[`tests/bench.py`](tests/bench.py) e [`tests/bench_menu.py`](tests/bench_menu.py) alternam a ordem das versões, usam um `HOME` temporário por implementação e descartam duas execuções de aquecimento por cenário. Os testes mantêm os caches do sistema operacional. O primeiro aquecimento verifica as saídas dos comandos, incluindo a ordem dos IDs, a presença de Sixel e o tamanho do índice da biblioteca. As miniaturas ficam disponíveis localmente também para o Python, que pode usar `urllib` diretamente.

Para reproduzir as séries no Linux, tenha os dois repositórios com as revisões acima, Python 3.12 ou posterior, FFmpeg, ffprobe e `libsixel.so.1`. O teste de memória precisa de acesso a `/proc/<pid>/smaps_rollup`. Execute na raiz deste projeto com o repositório Python em `../omayt`.

```bash
(
set -eo pipefail
work=$(mktemp -d)
git -C ../omayt show 2f1b241:omayt > "$work/omayt.py"
for rev in acb831c fbb6efb; do
    mkdir "$work/$rev"
    git archive "$rev" | tar -xf - -C "$work/$rev"
    cargo build --release --offline --locked --manifest-path "$work/$rev/Cargo.toml"
done
old="$work/acb831c/target/release/omayt"
new="$work/fbb6efb/target/release/omayt"
python3 tests/bench.py "$new" "$work/omayt.py" 30 --previous "$old" --csv "$work/cli.csv"
python3 -B tests/bench_menu.py "$new" "$work/omayt.py" "$old" > "$work/menu.csv"

cargo build --release --offline --locked
python3 -B tests/bench_menu.py --icons ./target/release/omayt --baseline "$new" > "$work/icons.csv"
python3 tests/tui.py ./target/release/omayt
echo "$work"
)
```

Nos CSV, `python` é a implementação original, `previous` é o Rust 1.7.0 e `rust` é o Rust 1.8.0. O campo `wall_ns` está em nanossegundos. `user_us` e `system_us` estão em microssegundos e `rss_kib` em KiB. Um campo vazio em `idle_bytes_1s` indica que aquela execução mediu somente a abertura.

<details>
<summary><strong>Medições anteriores e diferenças de metodologia</strong></summary>

A tabela abaixo preserva os números publicados na versão 1.7.0. A rodada original usou 20 execuções após dois aquecimentos. O teste antigo podia reutilizar a lista gravada pelo histórico e permitia tentativas de buscar imagens pelo Python. Por isso, não se deve comparar essas colunas diretamente com a série atual.

| Operação | Python (ms) | Rust inicial (ms) | Rust 1.7.0 (ms) | Ganho sobre o Python |
| --- | ---: | ---: | ---: | ---: |
| `--version` | 138,1 | 0,7 | 0,7 | 194× |
| `--help` | 135,7 | 0,8 | 0,8 | 170× |
| Histórico (2000 itens) | 444,0 | 21,0 | 11,6 | 38× |
| Lista de busca (300 itens) | 183,9 | 11,1 | 5,9 | 31× |
| Prévia de vídeo | 152,6 | 8,5 | 5,4 | 28× |
| Biblioteca (300 arquivos) | 186,2 | 12,6 | 13,8 | 14× |

Antes da comparação em três versões, uma rodada local de 40 execuções por binário mediu apenas as versões Rust, com quatro aquecimentos e ordem alternada. Os valores abaixo são medianas de processos completos.

| Operação | Rust 1.7.0 (ms) | Rust 1.8.0 (ms) | Variação |
| --- | ---: | ---: | ---: |
| Histórico de 2.000 itens | 4,463 | 4,111 | −7,9% |
| Lista salva de 300 itens | 1,326 | 1,166 | −12,1% |

</details>

[Licença MIT](LICENSE)
