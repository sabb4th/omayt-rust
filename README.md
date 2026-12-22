# Omayt 1.8.0 em Rust

Cliente de YouTube para o terminal do Omarchy. O executável `omayt` é escrito em Rust e usa os programas do sistema para consultar o YouTube, reproduzir mídia e ler metadados. A compilação funciona offline e não precisa de crates externas.

## Compilar e executar

No Omarchy ou Arch Linux, instale os pacotes que faltarem. Quem já tem Cargo e Rust pelo rustup pode omitir o pacote `rust`.

```bash
omarchy pkg add rust fzf yt-dlp mpv ffmpeg curl
cargo build --release --locked --offline
./target/release/omayt
```

O projeto requer Rust 1.75 ou posterior, uma sessão Linux com `stty` e `fzf` recente. Com Bash, a interface acompanha os eventos de redimensionamento do terminal. Se o monitor falhar, a interface verifica as dimensões uma vez por segundo.

O Omayt faz buscas, listagem de canais e paginação diretamente na API JSON InnerTube do YouTube em Rust (usando `curl` como transporte HTTPS, sem Python embutido). O `yt-dlp` continua instalado apenas como reserva caso uma busca falhe na API, além de ser usado na resolução de streams/reprodução e downloads. O processo auxiliar Python (`ytdlp_worker.py`) foi removido.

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
| Resultados | Alt+A toca áudio. Alt+W abre o MPV. Alt+D baixa MP4, MP3 ou M4A. Alt+L copia o link. Ctrl+B abre a biblioteca. Ctrl+H abre o histórico. |
| Biblioteca | Alt+T alterna a aba. Alt+S ordena. Alt+P toca a partir da seleção. Alt+E edita tags. Alt+R repara capas e metadados. Alt+D exclui com confirmação. Alt+O abre a pasta. |
| Áudio | Espaço pausa. ← e → avançam ou recuam 5 s. ↑ e ↓ ajustam o volume. `m` silencia. `v` troca o estilo. `n` e `b` navegam na playlist. `q` encerra. |

### Animações e música

Use uma janela de pelo menos **54 colunas por 27 linhas** para ver o logotipo animado e os dois equalizadores. Em janelas menores, o menu abrevia os nomes e oculta detalhes conforme o espaço disponível. O player ajusta a largura da barra de progresso, agrupa os atalhos em até duas linhas e reserva o espaço restante para o espectro. Abaixo de 12 colunas ou 5 linhas, exibe apenas a saída e o título, se couberem. Para exibir os ícones, use uma Nerd Font.

Abra **4 · Modo música** ou use **Alt+A** em um resultado. O Omayt calcula o espectro estéreo internamente e programa a animação a 60 quadros por segundo, sem precisar instalar o executável `cava`. Use `v` ou Tab para alternar entre barras clássicas, espelho estéreo e graves centralizados. A velocidade das barras acompanha o tempo decorrido e o FPS efetivo depende do terminal. A captura usa primeiro `parec` e tenta `pw-record` se o primeiro falhar. O monitor inclui todos os sons da saída do sistema. Se o monitor ficar sem sinal durante a reprodução, a animação passa a usar ondas simuladas, como no Python.

## Dados e compatibilidade

- A versão Rust usa os mesmos históricos, ajustes de idioma e arquivos de sessão da versão original em `~/.config/omayt` e `~/.cache/omayt`. Respeita `XDG_CONFIG_HOME`, `XDG_CACHE_HOME` e `XDG_STATE_HOME`. Para testar com dados separados, defina essas variáveis antes da execução.
- Os downloads ficam em `~/Videos/omayt` ou na pasta definida por `OMAYT_DOWNLOAD_DIR`. A biblioteca inclui um nível de subpastas. A edição e o reparo usam FFmpeg e verificam o resultado com ffprobe antes de substituir o arquivo.
- A interface usa `--lang`, `OMAYT_LANG`, a preferência salva, o idioma do Omarchy ou o locale, nessa ordem. Há traduções em português, francês e inglês. Em português, o seletor de áudio prioriza faixas `pt`, `pt-BR` e `pt-PT` quando disponíveis.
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

## Remoção do Python embutido e uso atual do `yt-dlp`

O processo auxiliar Python (`ytdlp_worker.py` / `backend.rs`) foi removido. No uso normal, o executável `omayt` não inicia `python3` nem `date`:

| Etapa | Como funciona agora |
| --- | --- |
| Busca de vídeos | Direto na API JSON InnerTube do YouTube em Rust (`POST /youtubei/v1/search` via `curl --compressed`) |
| Resolução e busca em canais | Direto via InnerTube (`/youtubei/v1/navigation/resolve_url` e `/youtubei/v1/browse`) |
| Paginação (`Alt+M` / `Ctrl+E`) | Token `continuation` nativo do InnerTube (pede só a próxima página, sem rebuscar itens já exibidos) |
| Datas e timestamps | Rust puro com leitura direta de TZif (`/etc/localtime` / `TZ`), sem subprocesso `date` |
| Miniaturas | URL exata devolvida pela busca, com download em lote único (`curl --parallel --parallel-max 6`) |
| Reserva de busca | `yt-dlp` CLI apenas se a API InnerTube falhar por erro HTTP ou formato inesperado (com `--playlist-items` e `--socket-timeout 10`) |
| Reprodução e downloads | `yt-dlp` e `mpv` / `ffmpeg` (o projeto não usa crates externas e o YouTube rotaciona assinaturas JS de streams) |

A única referência restante a `python3` no código-fonte fica no teste opcional `#[cfg(test)]` de comparação visual (`src/oracle.rs`), que não entra no binário de produção.

## Velocidade da versão 1.7.0 comparada com a versão Python

Medições feitas com `tests/bench.py`, que cria um `HOME` temporário idêntico para as duas versões: 2000 vídeos no histórico, 300 resultados de busca em cache e 300 arquivos na biblioteca. O `fzf` e o `curl` são substituídos por stubs, portanto nenhuma medição acessa a rede. Cada valor é a mediana de 20 execuções (mais 2 de aquecimento), contando o processo inteiro do início ao fim.

| Operação | Python (ms) | Rust antes (ms) | Rust agora (ms) | Ganho sobre o Python |
| --- | ---: | ---: | ---: | ---: |
| `--version` | 138,1 | 0,7 | 0,7 | 194× |
| `--help` | 135,7 | 0,8 | 0,8 | 170× |
| Histórico (2000 itens) | 444,0 | 21,0 | 11,6 | 38× |
| Lista de busca (300 itens) | 183,9 | 11,1 | 5,9 | 31× |
| Prévia de vídeo | 152,6 | 8,5 | 5,4 | 28× |
| Biblioteca (300 arquivos) | 186,2 | 12,6 | 13,8 | 14× |

> A coluna **Rust antes** registra o binário antes desta rodada de otimizações; **Rust agora** e **Python** são da medição mais recente. Na biblioteca, a varredura de arquivos não foi alterada, então a diferença entre 12,6 ms e 13,8 ms é variação normal entre execuções.

### Otimizações aplicadas

**Busca, rede e cache:**
- Buscas, listagem de canais e paginação passaram para a API JSON InnerTube do YouTube em Rust ([`src/innertube.rs`](src/innertube.rs)), usando `curl` com `--compressed`, `-4` e timeouts curtos (`--connect-timeout 5 --max-time 10`).
- Paginação por token `continuation` evita rebuscar os itens anteriores a cada `Alt+M`; quando o fallback via `yt-dlp` entra em ação, ele usa `--playlist-items {início}:{fim}` e `--socket-timeout 10`.
- Cache curto de 5 minutos (`search_cache.json`, até 20 buscas) torna buscas repetidas ou trocas de filtro instantâneas.
- `videos_db.json` passou a ser limitado a 2000 entradas e só é regravado quando há itens novos.
- Erros de rede/DNS/timeout (`curl` 6, 7, 28, 35, 52, 56) retornam imediatamente sem aguardar uma segunda tentativa no `yt-dlp`.

**Miniaturas e prévia:**
- A prévia e o pré-carregamento usam a `thumb_url` exata devolvida pela busca e só recorrem a `hqdefault.jpg` / `mqdefault.jpg` se necessário, evitando 404 tentando `maxresdefault.jpg` às cegas.
- `prefetch_items` baixa as miniaturas em um único processo `curl --parallel --parallel-max 6` configurado via stdin (`-K -`), valida o cabeçalho JPEG e renomeia atomicamente.
- Quando `upload_ts` e `upload_date` não vêm preenchidos, a prévia exibe diretamente o `published_text` da busca.

**CPU, JSON e renderização local:**
- Datas e timestamps em Rust puro ([`src/config.rs`](src/config.rs)) com calendário civil e leitura única de TZif (`/etc/localtime` ou `TZ`), eliminando todos os subprocessos `date`.
- `width::cells` resolve texto latino (incluindo acentos) sem percorrer toda a tabela Unicode.
- `clean` e `visible_len` pulam a varredura de sequências ANSI quando o texto não contém caracteres de controle.
- As linhas da TUI são gravadas diretamente no buffer de saída, sem alocar uma `String` temporária por linha.
- O serializador JSON copia trechos sem escape em bloco e o parser faz busca por byte (com profundidade máxima de 128 para respostas aninhadas do YouTube).
- Na versão 1.8.0, consultar o histórico apenas lê os dados. O cache de busca reutiliza os resultados em memória e o envio das linhas ao `fzf` evita copiar o texto inteiro.
- O visualizador calcula a janela de Hann uma vez, reaproveita os gradientes e os atalhos até o próximo redimensionamento e agrupa mudanças de cor na mesma linha. O menu compacto só é redesenhado quando algo muda.

Para repetir a medição localmente (requer o checkout Python em `../omayt/omayt`):

```bash
cargo build --release --offline --locked
python3 tests/bench.py ./target/release/omayt ../omayt/omayt 20
```

Para medir uma busca real na rede com o seu terminal:

```bash
time ./target/release/omayt --internal-search "sua busca" >/dev/null
```

[Licença MIT](LICENSE)
