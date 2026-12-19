# Inventário de features de NOTAS (app GTK + plugin Luau)

Leitura só do código, em `/tmp/pold/Postil-main`. `[NOVO]` = não aparece em `README.md` nem em `plugin/README.md`. Abreviações: `pn` = `plugin/app/pagina_notas.py`, `ed` = `plugin/app/editor.py`, `arm` = `plugin/app/armazem.py`, `nt` = `plugin/app/notas.py`, `cfg` = `plugin/app/configuracoes.py`, `exp` = `plugin/exportar.py`, `pdf` = `plugin/app/exportar_pdf.py`. Luau: `store.luau` (st), `editor.luau` (edl), `formatar.luau` (fmt), `config.luau`, `ajustes.luau`.

## Observações transversais

- **[NOVO] O plugin Luau não implementa pastas nem ordem manual.** `st.notas()` só ordena `recentes`, `nome` e `criacao` (st:247-300). Só o app Python tem pastas e `manual`. O plugin preserva as chaves `pastas` e `manual` do JSON ao regravar, por não filtrar chaves desconhecidas.
- **[NOVO] O app só lê `estilo_cor` e `abrir_em_previa` na criação da `PaginaNotas`.** Ele nunca relê `config.json` durante a sessão (pn:76,78).
  - Por isso `Configuracoes` empurra `estilo_cor` direto nas janelas abertas (cfg:195-196).
  - `abrir_em_previa` só vale para a próxima janela ou página criada.
- **[NOVO] O padrão de `estilo_cor` difere entre as duas implementações.** No app é `"barra"` (pn:78); no plugin é `"ambos"` (config.luau:18).
- **[NOVO] Pasta das notas:** o padrão no código é `$XDG_DOCUMENTS_DIR/Notes` (arm:109, config.luau:13). O README cita `~/Documentos/Notas`.

## 1. Lista de notas

- **Busca** (README) — `SearchEntry` "Buscar notas".
  - Normaliza para minúsculas e sem acentos (arm:94-97).
  - Compara com **título + subtítulo** (prévia de até 240 caracteres), **não com o texto inteiro** [NOVO]. pn:275-282.
  - Ctrl+F foca a busca. nt:410.
- **Ordenações** (README) — arm:36 e 295-335.
  - `recentes` (mtime, padrão), `nome` (título em minúsculas), `criacao` (campo `criada`, ou mtime se não existir) e `manual` ("Manual (arrastar)").
  - Fixadas sempre vêm primeiro, com desempate por nome de arquivo.
  - **[NOVO]** No `manual`, notas ainda não arrastadas ficam acima, das mais novas para as mais antigas (arm:322-324).
  - A escolha vai para `.notas.json "ordem"` e tem precedência sobre `ordem_notas` do config (arm:172-175, 250-255).
  - Menu ⋮ → "Ordenar por". pn:123-127.
- **Fixadas** (README) — ícone de pin na linha, bloco no topo. Ctrl+P ou botão no cabeçalho. pn:322-324, 838-849; arm:399-410.
- **Cores** (README) — 8 cores: vermelho `#f0606a`, laranja `#f59e4b`, amarelo `#f4cf52`, verde `#4fcf8f`, azul `#5aa6ff`, roxo `#b18cff`, rosa `#f479b8`, cinza `#a0a7b4` (arm:25-34).
  - Seletor de bolinhas, com "Sem cor", na linha abaixo do título (pn:798-820) e no menu de contexto da nota (pn:431-442).
  - O nome de cada cor vem de `rotulos`, com limite de 30 caracteres (arm:157-171).
- **Filtro por cor** — chips "Todas" mais uma bolinha por cor **em uso**. Clicar na cor ativa a desliga. pn:254-273.
- **Estilos de cor** (README) — `barra` (só a faixa de 3px), `ambos` (faixa e fundo) e `fundo` (só o fundo).
  - Fundo com alpha 0.10; hover 0.16; selecionado 0.24 (comum.py CSS).
  - pn:308-317; cfg:192-199.
- **Separar por dia** (README) — preferências `notas_modo` ("cartoes"|"dia") e `notas_dia_por` ("criacao"|"edicao"), em `.notas.json "prefs"` (arm:177-190).
  - Fixadas formam um bloco "Fixadas" no topo.
  - Cada dia tem separador com nome em maiúsculas e contagem.
  - **[NOVO]** Nomes do separador (comum.py:329-366): Hoje, Ontem, nome do dia da semana (2 a 6 dias atrás), "22 out", e com ano se o ano for diferente.
  - **[NOVO]** Nesse modo a linha mostra só a hora `HH:MM` (pn:284-306, 326-328).
  - **[NOVO]** Com separação por dia a ordem é sempre a data, então soltar nota em nota só cria pasta (pn:360-364).
- **[NOVO] Linha da nota** (pn:308-350):
  - título em negrito;
  - tempo relativo: "agora", "há N min", "há N h", "ontem", "há N dias", "3 nov" (+ano) (comum.py:139-156);
  - com a pasta "Todas" ativa e a nota numa pasta, o texto vira "Pasta · tempo";
  - subtítulo em até 2 linhas, ou "Sem texto" se não houver.
- **[NOVO] Título e subtítulo da lista** (arm:278-293):
  - ignora linhas só de `-|: ` (inclui `---` e `-` solto);
  - cercas ``` são removidas e o conteúdo do código entra cru;
  - tabela vira células separadas por " · ";
  - imagem vira o alt, ou "🖼 imagem";
  - nota com nome padrão de data usa a 1ª linha limpa como título (ou "Nova nota"); nota com nome próprio usa o nome do arquivo;
  - subtítulo = demais linhas unidas por "  ·  ", cortado em 240 caracteres com "…".
- **[NOVO] Cache de resumos** por `(mtime_ns, size)` (arm:295-320).
- **[NOVO] Ignorados na lista** (arm:298-300): arquivos que começam com `.`, sem a extensão configurada, ou só com a extensão.
- **[NOVO] Seleção na lateral e na janela:**
  - na lateral usa `row-activated` e reabrir a mesma nota também entra no detalhe;
  - na janela grande usa `row-selected`.
  - pn:148-149, 358-366.
- **Nota nova** (README: Ctrl+N) — cria o arquivo na hora (arm:346-358).
  - **[NOVO]** Limpa a busca e o filtro de cor, nasce na pasta aberta (se for uma pasta real) e foca o campo de título (pn:898-907).
- **[NOVO] Atualização periódica:** a cada 30 s relê "há N min" e o dia (nt:626-633; pn:1037-1039).
- **[NOVO] Monitor da pasta** (`Gio.FileMonitor`, debounce 400 ms, nt:603-625):
  - recarrega a lista e a nota aberta se ela não estiver suja e o disco divergir;
  - o cursor é preservado.
  - pn:1024-1035.

## 2. Pastas

Todas na README do plugin. Os arquivos `.md` continuam todos na mesma pasta do disco; a pasta é metadado (arm:191-196).

- **Criar** — ícone `folder-new`, menu ⋮ → "Nova pasta…" ou ação `win.nova-pasta` (pn:670-678; nt:451-456).
  - Diálogo com campo "Nome da pasta".
  - O botão só habilita com texto não vazio (pn:655-668).
  - Nome com `strip()[:60]`, vazio vira "Nova pasta" (arm:216-221).
  - **[NOVO]** O id é `p{epoch hex}{4 hex aleatórios}`.
  - Criada pelo menu, vira o filtro ativo. Criada a partir de uma nota, move a nota para ela.
- **Renomear** — botão direito na pasta (coluna ou chip) → "Renomear…", ou ⋮ → "Renomear esta pasta…". Também limitado a 60 caracteres. pn:638-653, 680-685; arm:223-228.
- **Excluir** — pn:687-728.
  - Vazia: aviso "A pasta está vazia".
  - Com notas: "Excluir pasta" deixa as notas em "Sem pasta" e mostra toast "Pasta excluída" com **Desfazer**.
  - Com notas: "Excluir com as notas" manda todas para as notas antigas, fecha a nota aberta se estiver na pasta e avisa "N notas nas notas antigas". **[NOVO]** Sem Desfazer.
  - "Renomear esta pasta" e "Excluir esta pasta" só ficam habilitados com uma pasta real selecionada (nt:485-491).
- **Coluna de pastas** (janela grande) — pn:478-545.
  - Itens: "Todas as notas" (com contagem), "Sem pasta" (**[NOVO]** só aparece se existir pelo menos uma pasta) e as pastas, cada uma com contagem.
  - Mostrar/esconder pelo botão ao lado de "Nova nota" ou **F9** (nt:457-460). O estado persiste em `janela.json` (`pastas_visiveis` na janela, `lateral_pastas` na lateral).
  - **[NOVO]** O filtro de pasta não persiste; se a pasta selecionada deixar de existir, volta para "Todas" (pn:~505).
- **Chips na lateral** — `Chips` (comum.py:279-305). "Todas" mais as pastas, mais botão de nova pasta. Não há chip "Sem pasta". Cada chip é alvo de drop (pn:512-523).
- **Mover nota** — pn:600-609.
  - Arrastar a nota até a pasta ou chip, usar a migalha de pasta em cima do título (menu com check na atual e "Nova pasta…"), ou o menu da nota ("MOVER PARA", "Mover para uma pasta nova…").
  - Toast "Movida para “X”" com **Desfazer**.
  - Salva a nota antes de mover, se for a aberta.
- **Arrastar para reordenar** — pn:352-420, 557-598.
  - Nota na borda de cima/baixo de outra (<28% / >72% da altura) = `reordenar` (arm:375-389): a lista vira "manual", partindo da ordem da tela.
  - Nota no meio de outra = diálogo "Nova pasta com as duas notas". Cria a pasta, move as duas e mostra toast com botão "Abrir".
  - Pasta sobre pasta, na metade de cima ou de baixo = `reordenar_pasta` (arm:198-207).
  - **[NOVO]** Feedback visual por CSS: `soltar-antes`, `soltar-depois` e `alvo-soltar` (comum.py CSS).
  - **[NOVO]** Pastas arrastáveis levam o prefixo `\x01pasta:` no valor do drag (pn:19, 535-538). Chips da lateral não são arrastáveis.

## 3. Editor

### Estilo ao vivo (README) — ed:41-72, 142-225

- Tags (escala/peso):
  - h1 (1.75, 800), h2 (1.45, 750), h3 (1.22, 700), h4 (1.06, 700);
  - níveis 5 e 6 usam o estilo h4 (`min(len,4)`).
- Negrito `**`/`__`, itálico `*`/`_`, riscado `~~`, código inline e bloco com cerca, citação, listas, tarefas, link.
  - Tarefa marcada fica riscada e esmaecida.
  - Tabela vira monoespaçada, com o cabeçalho em negrito.
  - Os símbolos (`**`, `#`, `>`) são esmaecidos (tag `marca`).
- **[NOVO]** Linha de `---`/`***`/`___` fica esmaecida. Linha de imagem fica esmaecida e vira figura.
- **[NOVO]** Re-realce 30 ms depois de cada mudança. Também refaz ao trocar claro/escuro (ed:109-111, 134-137).
- **[NOVO]** O texto é centralizado numa coluna de até 820 px; margem mínima 36 px; margem inferior 160 (ed:76-80, 124-132).
- **[NOVO]** Undo nativo do TextView (`enable_undo`). Abrir outra nota usa `begin_irreversible_action`, então o Ctrl+Z não atravessa notas (ed:232-239).

### Barra de ferramentas (README) — pn:21-62

Botões na ordem:

- **B**, *I*, ~~S~~ e `</>`;
- H (título), • lista, 1. lista numerada, ☐ lista de tarefas, ❝ citação;
- link, ⊞ tabela, — linha divisória.

Detalhes:

- **[NOVO]** A barra é escondida no modo leitura (pn:789-796).
- **[NOVO]** Na lateral rola na horizontal (pn:215-222).
- `focus_on_click=False`.

### Atalhos de formatação — nt:420-440

- Ctrl+B = `**`. Ctrl+I = `*`. Ctrl+K = link.
- **[NOVO]** Ctrl+Shift+X = riscado `~~`. Ctrl+Shift+C = código `` ` ``.
- **[NOVO]** Ctrl+1/2/3 = título nível 1/2/3 (ed:343-355). O mesmo nível de novo remove o título.
- Ctrl+Enter marca/desmarca a tarefa da linha (README).
  - **[NOVO]** Se a linha não é tarefa, vira `- [ ] ` e troca o prefixo de bloco existente (ed:357-375, 394-397).
- O botão H circula nada → `#` → `##` → `###` → nada (ed:343-355). **[NOVO]**

### Comportamento das ferramentas

- **Envolver (negrito etc.)** (ed:242-270): sem seleção insere o par e deixa o cursor no meio.
  - **[NOVO]** Selecionando texto que já tem os marcadores dentro, ou imediatamente ao redor, **remove** os marcadores.
- **Link** (ed:272-290): `[sel](https://)` com `https://` selecionado. Sem seleção insere `[](https://)` com o cursor entre os colchetes. **[NOVO]**
- **Prefixar** (ed:310-340): age nas linhas da seleção.
  - Troca o prefixo de bloco existente.
  - Se todas as linhas não vazias já têm o prefixo, remove.
  - Lista numerada renumera 1, 2, 3…
  - Linhas vazias em seleção multilinha são puladas.
  - Mantém o recuo.
- **Divisória** (ed:377-386): insere `---` (com `\n` antes se o cursor não está no começo da linha). **[NOVO]**
- **Tarefas**: README cita só "marcar/desmarcar".

### Listas e recuo

- **Enter** continua a lista (ed:410-432):
  - marcadores `-*+`, `- [ ]` (o novo vem desmarcado), numerados (incrementa) e citação `> `;
  - em item vazio, termina a lista apagando o prefixo (README, "Enter continua listas").
  - **[NOVO]** Só age com Enter puro e sem seleção.
- **[NOVO] Tab / Shift+Tab** (ed:434-453): em linhas de lista ou citação, recua ou desrecua 2 espaços, também para várias linhas da seleção. Fora de listas devolve `False` e o Tab normal funciona.
- **[NOVO]** O atalho Tab está nos atalhos do diálogo "Ctrl+?" (nt:507-525).

### Modo leitura (README: Ctrl+E) — pn:778-796; ed:680-846

- Renderiza o Markdown em um TextView somente leitura.
  - Cabeçalhos, **[NOVO]** `─`×36 para `---`, citação com `▎ `, listas com `•`, tarefas `☐`/`☑`, código em bloco.
  - **[NOVO]** Link clicável, abre no navegador (`https://` é prefixado se faltar `://`), cursor `pointer`.
  - Tabelas viram grade de widgets. Imagens viram figuras.
- **[NOVO]** Nota vazia mostra "*Nota vazia — Ctrl+E para escrever.*".
- **[NOVO] Duplo clique** no texto formatado volta para a edição (pn:229-233).
- **[NOVO]** Entrar no modo leitura salva antes (pn:783-786).
- `abrir_em_previa` (padrão `False`) define o modo inicial (pn:76). No plugin, abre em prévia só se o texto não for vazio e não for nota nova (edl:207).

### Salvamento — pn:851-896

- Auto-save 700 ms após a última edição (pn:851-863).
- Título renomeia 1200 ms depois do último caractere (pn:876-881), ou no Enter, ao trocar de nota, ao fechar a janela, ou ao sair (nt:636-640, 783-790).
- **[NOVO]** Ctrl+S salva e mostra toast "Salvo" por 1 s (nt:412).
- Enter no campo de título move o foco para o editor (pn:202-203).
- **[NOVO]** Barra de status: "Salvando…/Salvo · N palavras · editada <tempo relativo>" (pn:822-831).
- **[NOVO]** Gravação atômica do `.md` por arquivo temporário oculto `.<nome>.tmp` mais `os.replace` (arm:272-276).

### Título e nome de arquivo

- **[NOVO]** Nome padrão: `YYYY-MM-DD HH.MM.SS` (arm:23, 346-358). Nesse caso o campo de título fica vazio e o placeholder mostra a 1ª linha (pn:758-767).
- **[NOVO]** `limpar_titulo`: troca `/`, `\` e caracteres de controle por espaço; faz `strip`; remove pontos iniciais; limita a **80** caracteres (arm:100-103).
- **[NOVO]** Nome ocupado ganha " (2)", " (3)"… (arm:337-344).
- **[NOVO]** Renomear (arm:360-373): título vazio ou igual ao atual não faz nada.
  - Move as chaves `notas[...]` e `manual` e invalida o cache de resumo.
  - Se o nome já existe, vira "Nome (2)".
- **[NOVO]** Extensão configurável pela chave `extension` do `config.json` (padrão `md`). **Sem UI** (arm:112; st:141).

### Mudança de seção

- Abrir outra nota salva a atual primeiro (pn:746-777).
- Ao abrir, o cursor vai para o início.

## 4. Imagens (README) — imagens.py

- **Colar** (Ctrl+V): só intercepta se o clipboard tem textura (imagem) ou lista de arquivos; texto segue o paste normal (ed:557-562, imagens.py:80-93).
  - Arquivos que não são imagem: cola o texto (ed:572-578).
  - **[NOVO]** Insere `![](anexos/arquivo)`, uma linha por imagem. Antepõe `\n` se o cursor não estiver no começo da linha e termina com `\n`, para o texto seguinte não grudar na imagem (ed:579-592).
- **Salvamento** (imagens.py):
  - Textura vira `anexos/imagem-AAAA-MM-DD-HHMMSS.png`.
  - **[NOVO]** Arquivos copiados do gerenciador mantêm `stem` e extensão em minúsculas, com limpeza do nome (`[^\w.-]+` → `-`) e sufixo `-2`, `-3` se colidir.
  - **[NOVO]** Arquivo já dentro da pasta de notas **não** é copiado: o caminho relativo é usado direto (imagens.py:66-77).
  - **[NOVO]** A URL do caminho relativo é codificada com `quote` (imagens.py:54-56).
  - Extensões aceitas: png jpg jpeg gif webp bmp svg avif tif tiff (imagens.py:27).
- **Regex de linha de imagem** (imagens.py:26): `^\s*!\[alt\]\(<?alvo>?\)\s*$`. Só vale imagem sozinha na linha.
- **Resolução** (imagens.py:32-42): `file://`, caminho absoluto, ou relativo à pasta de notas. **[NOVO]** URLs http(s) não são baixadas.
- **Exibição** (imagens.py:228-300):
  - largura máxima = coluna do texto; altura máxima **420 px** (`ALTURA_MAXIMA`); espaço de 8 px acima e abaixo;
  - cache de texturas por mtime;
  - a figura é um overlay do TextView, sem caracteres no buffer.
- **Cliques** (imagens.py:123-181):
  - clique esquerdo = abrir com o app padrão;
  - botão direito = menu "Abrir imagem", "Copiar imagem" e, **só no editor**, "Excluir imagem" (README descreve todos).
  - **[NOVO]** Dica: "Clique para abrir · botão direito para mais opções".
- **[NOVO] Excluir imagem**: remove só a linha da nota; o arquivo continua em `anexos/`; Ctrl+Z traz a linha de volta (ed:593-608). Também aparece no menu de contexto do texto, se a linha clicada é de imagem (ed:644-649).
- **[NOVO]** Menu de contexto do texto ganha "Colar imagem" quando o clipboard tem imagem (ed:651-655).
- **[NOVO]** No Arquivo, a imagem aparece no leitor, sem o menu de Excluir.

## 5. Tabelas (README) — tabelas.py, ed:455-555

- **Botão ⊞** (ed:535-554): modelo de 3 colunas ("Coluna 1/2/3", separador `---`, linha vazia).
  - **[NOVO]** Se a linha atual tem texto, insere uma linha em branco antes.
  - **[NOVO]** Seleciona o texto do 1º título.
- **Tab / Shift+Tab** (ed:478-505): realinha o bloco inteiro e vai para a próxima/anterior célula, selecionando o conteúdo.
  - **[NOVO]** Tab na última célula cria uma linha nova.
  - **[NOVO]** Pula a linha de separação.
  - **[NOVO]** Só age sem seleção.
- **Enter** (ed:507-533): cria linha nova embaixo; em linha vazia, **sai da tabela** e deixa uma linha em branco entre a tabela e o texto (porque, no Obsidian/GitHub, texto colado vira linha da tabela).
- **Alinhamento** (tabelas.py:47-110):
  - largura mínima de coluna = 3;
  - a largura considera acentos combinados (0) e CJK/emoji (2) [NOVO];
  - respeita `:---`, `---:` e `:---:`;
  - preenche células ausentes.
- **[NOVO]** Detecção: linha começa com `|` e tem mais de 1 caractere. A tabela de verdade exige cabeçalho seguido de separador (tabelas.py:21-45).
- **Leitura**: grade com cabeçalho, bordas finas, alinhamento por coluna. Células curtas ficam em 1 linha; só `largura > 28` quebra; `max_width_chars=32`. **[NOVO]**
- **Realce no editor** (ed:173-183): pipes esmaecidos, separador esmaecido, cabeçalho em negrito.

## 6. Texto → tarefa (README) — converter.py

Menu de contexto do editor, construído no botão direito e sensível ao clique (ed:622-678).

- **Seleção numa linha**: "Converter seleção em tarefa". O título é o texto sem Markdown. Se o resto da linha é só marcador de lista, remove a linha inteira (converter.py:93-120).
- **Seleção multilinha**:
  - "Converter seleção em uma tarefa" (1ª linha = título, resto = descrição sem recuo comum);
  - "Uma tarefa por item (N)", quando há mais de 1 grupo no nível de cima.
- **Sem seleção, na linha**:
  - "Converter item em tarefa" ou "Converter linha em tarefa", com " (com N subitens)" quando houver;
  - "Converter a lista em tarefas (N)", ou "…lista abaixo…" se a linha é um título tipo "**To do:**" com a lista logo abaixo. Aceita 1 linha em branco entre os dois. converter.py:72-90.
- **[NOVO]** Cada tarefa criada herda a **cor da nota**. O toast diz "Tarefa criada: <40 caracteres>" ou "N tarefas criadas", com **Desfazer** (6 s). Desfazer apaga as tarefas e reinsere o texto na posição original (pn:938-967).
- **Nota inteira → tarefa** (menu da nota, "Converter em tarefa") (pn:920-936).
  - Título vira a tarefa e o texto vira a descrição (sem a 1ª linha se o nome é padrão).
  - **[NOVO]** Herda a cor da nota.
  - **[NOVO]** **A nota é apagada direto do disco, sem arquivar e sem Desfazer** no app. O toast só tem o botão "Ver". Já o plugin oferece desfazer (st:888-917).
  - Plugin README: "virar tarefa".

## 7. Arquivo / lixeira (README) — arquivo.py, pagina_arquivo.py

- **Apagar nota** (Ctrl+... não há atalho, `win.apagar` sem acelerador; botão lixeira) (arm:412-470; pn:909-918):
  - Sem texto e `apagar_vazias=True` (padrão): apaga de vez, toast "Nota vazia apagada" com Desfazer.
  - **[NOVO]** Com `apagar_vazias=False`, a nota vazia também vai para o arquivo.
  - Com texto: vai para `.arquivo/<nome>` (nome livre com " (2)") e entra em `meta["arquivo"]`, com toast "Movida para as notas antigas" e **Desfazer**.
  - **[NOVO]** Apagar não pede confirmação. O toast dura 4 s (`avisar`, nt:528-536).
  - **[NOVO]** O item guarda `id` (`epoch hex` + 4 hex), `tipo`, `arquivo`, `original`, `titulo`, `subtitulo`, `em`, `cor` e `info` (metadados completos, incluindo pasta e fixada).
- **Lista do Arquivo** (pagina_arquivo.py:66-105): mais recentes primeiro. Cada item mostra barra de cor, ícone (nota ou tarefa), título, tempo relativo e subtítulo. Contagem "N itens" ou "Nada aqui". **[NOVO]** Seleciona automaticamente o 1º item.
- **Prévia** (pagina_arquivo.py:113-133): leitor formatado, título grande, "Nota/Tarefa · apagada <tempo>". Item vazio mostra "*Sem texto*".
- **Restaurar** (README) (arquivo.py:32-51; pagina_arquivo.py:135-146):
  - **[NOVO]** O nome usa `original` e ganha " (2)" se já existir.
  - **[NOVO]** Os metadados guardados (cor, fixada, pasta) são restaurados. **[NOVO]** Se a pasta não existe mais, `listar()` mostra "Sem pasta" (arm:312-314).
  - Tarefas voltam para `.tarefas.json`.
  - Toast com "Abrir" (nota) ou "Ver" (tarefa).
- **Apagar para sempre** (README) — botão "Apagar para sempre" com diálogo de confirmação "Apagar para sempre? ... não vai poder ser recuperada" (pagina_arquivo.py:148-164). Remove o arquivo e o item.
- **Esvaziar** — botão no topo da lista, desabilitado se vazio, com confirmação (pagina_arquivo.py:166-172). Toast "N itens apagados para sempre".
- **Limpeza automática** (README: "limpeza das notas antigas") — `limpar_arquivo_dias` (padrão 0 = nunca, máximo 365) (cfg:152-153).
  - **[NOVO]** O app só executa a limpeza **quando o Noctalia não está rodando** (`noctalia_rodando()` retorna cedo, avisos.py:101-102).
  - **[NOVO]** Roda no máximo **1×/dia** (`estado["limpeza"]`, em `lembretes.json`) e apaga itens com `em < agora - dias·86400` (avisos.py:190-207).
  - **[NOVO]** O app confere a cada `INTERVALO` s, e 3 s depois de abrir (avisos.py:65-66).
  - O plugin faz o mesmo no serviço (servico.luau:107-114; st:1014-1036).
- **[NOVO]** Badge numérico na aba "Arquivo" com a contagem (nt:543-550). Na lateral, o título da aba é "Notas antigas" (nt:299-305).
- **Plugin**: no Luau, o botão Delete na lista do Arquivo pede confirmação clicável (home.luau:478-484). `confirmar_exclusao` só existe no plugin.

## 8. Exportação e importação

### Exportar do app (README) — pn:988-993; nt:566-601

- Botão de exportar no cabeçalho da nota: **Markdown (.md)**, **Texto (.txt)** e **PDF**. O PDF é uma linha com "PDF" (usa as opções salvas) e "…" (abre a janela avançada).
- O menu de contexto da nota também tem "Exportar como Markdown/Texto/PDF" e "Exportação avançada (PDF)…" (pn:459-462). **[NOVO]**
- **[NOVO]** Nome sugerido = título, com `/\:*?"<>|` trocados por `-`; pasta inicial = Downloads (nt:566-601).
- **[NOVO]** A extensão é acrescentada se faltar.
- **[NOVO]** Roda `exportar.py` em subprocesso. Toast "Exportada: <nome>" com botão "Abrir pasta". Erro: "Não deu para exportar: …" (6 s).
- **[NOVO]** O título usado é o do campo de título, ou o placeholder (1ª linha), ou "nota" (pn:988-993).

### `exportar.py` (README parcial)

- **[NOVO] `md`**: `com_titulo` insere `# Título` no topo se a 1ª linha não-vazia não começa com `#` (exp:153-159). Garante `\n` final.
- **[NOVO] `txt`** (`para_texto`, exp:200-227):
  - `- [x]` → `☑`, `- [ ]` → `☐`, `-` → `•`;
  - tira `#`;
  - `>` vira recuo de 2 espaços;
  - imagem vira "alt (alvo)"; link vira "texto (url)";
  - remove `**`, `__`, `*`, `_`, `~~`, `==`, `` ` ``;
  - `---` vira `─`×40;
  - mantém o conteúdo dos blocos de código, sem as cercas.
- **PDF** (README) (exp:529-577):
  - `python-markdown` (extras: `extra`, `sane_lists`, `toc`) se instalado; senão `para_html_simples` (exp:288-393).
  - **[NOVO]** Navegadores aceitos: google-chrome(-stable), chromium(-browser), microsoft-edge. Flags `--headless=new`, `--no-pdf-header-footer`, `--generate-pdf-document-outline`, perfil temporário. Timeout **90 s**.
  - **[NOVO]** Imagens locais são embutidas como `data:` URI (exp:395-418).
  - **[NOVO]** Sintaxe extra: `==marca==` vira `<mark>`, e URLs soltas viram links (exp:237-257).
- **[NOVO]** Formatos extras na CLI: `html` e `previa`; também `--listar-temas`, `--paginas-previa` (padrão 2). A CLI aceita todas as opções (exp:1-34).
- **[NOVO]** Precedência das opções: as de `config.json["pdf"]` são sobrescritas pelos flags da CLI (exp:626-629).
- **Opções do PDF** (README) (exp:114-125; pdf:59-76) — todas gravadas em `config.json["pdf"]` a cada mudança (pdf:289-296):

| Opção | Valores | Padrão |
|---|---|---|
| tema | claro, escuro, sepia, classico, moderno, nordico | `claro` |
| destaque | `auto`, uma das 8 cores, ou `#rrggbb` | `auto` |
| papel | A4, Letter (Carta), Legal (Ofício), A5 | `A4` |
| orientação | retrato, paisagem | `retrato` |
| margens (mm vertical/horizontal) | estreita 12/12, normal 20/18, larga 28/26 | `normal` |
| fonte | pequena 10pt, normal 11pt, grande 12.5pt | `normal` |
| imagens | 50%, 75%, 100% | `inteira` (100%) |
| capa | sim/não | não |
| sumário | sim/não | sim |
| números de página | sim/não | sim |
| cabeçalho | sim/não | não |
| info | sim/não | sim |
| legendas | sim/não | não |
| quebrar por seção | sim/não | não |

- **[NOVO]** Detalhes das opções:
  - o destaque `auto` usa a cor da nota (`.notas.json`) e, se a nota não tem cor, a do tema (exp:179-197);
  - o sumário só aparece com 2 ou mais `##`/`###` (exp:437-443);
  - os números de página saem como "N / M" (exp:451-453);
  - o cabeçalho mostra título à esquerda e data à direita, e é omitido na 1ª página e na capa (exp:455-464);
  - as legendas numeram "Figura N" (exp:420-435);
  - "quebrar" faz `h2:not(:first-child) { break-before: page }` (exp:520);
  - a capa usa uma `@page capa` sem numeração.
- **[NOVO]** Temas com CSS extra: `classico` (centralizado, versalete, justificado), `moderno` (título em cartão colorido, barra lateral em `h2`). Cada tema tem cores e fontes próprias (exp:66-112).
- **[NOVO] Janela avançada** (pdf:97-375):
  - prévia ao vivo com debounce de 350 ms, via `exportar.py --formato previa` (PNG a 60 dpi, precisa de `pdftoppm`; `pdfinfo` dá o total de páginas);
  - 2 páginas lado a lado, ou 1 em paisagem;
  - botão "Abrir prévia" gera o PDF completo e abre no leitor;
  - botão "Exportar…" fecha o diálogo e salva;
  - "Voltar ao padrão" apaga `config.json["pdf"]` e remonta o painel;
  - pasta temporária de prévia removida 600 s depois de fechar (pdf:368-375).
- **Importar** (README) — pn:995-1022.
  - Botão na barra, ⋮ → "Importar arquivos (.md, .txt)…" ou Ctrl+O.
  - `FileDialog` múltiplo, filtro `*.md *.markdown *.txt`.
  - **[NOVO]** O nome da nota = `stem` do arquivo, passado por `limpar_titulo` (**limite de 80 caracteres**, arm:100-103). `errors="replace"` na leitura.
  - **[NOVO]** Abre a primeira importada e mostra toast "N notas importadas".
  - **[NOVO]** Plugin (arquivos.luau:88-125): `zenity` com `--file-selection --multiple`, filtros "Markdown e texto"/"Todos"; notificação "Notas importadas".
- **[NOVO] `importar.py`** (Dolphin/Nautilus) (importar.py:30-59):
  - nome com `/\:*?"<>|` trocados por `-`, ou "Nota importada" se vazio;
  - sem limite de 80;
  - não grava metadados (`criada` etc.);
  - usa `notify-send` para o resumo;
  - lê `notes_dir` do `config.json` (padrão igual ao do app).

## 9. Menus de contexto e coisas escondidas

- **Botão direito na nota** (lista) — pn:422-476.
  - Seletor de cor.
  - "Fixar no topo"/"Desafixar".
  - "MOVER PARA" (pastas, só se houver), "Mover para uma pasta nova…".
  - "Converter em tarefa".
  - Exportar como Markdown/Texto/PDF e "Exportação avançada (PDF)…". **[NOVO]**
  - "Apagar".
  - **[NOVO]** Exportar e apagar abrem a nota antes (`self.abrir(arquivo)`).
- **Botão direito na pasta** — "Renomear…", "Excluir…" (pn:638-653). Vale para a coluna de pastas, não para os chips. **[NOVO]**
- **Botão direito no "+"**: no app Python não existe; no plugin há "Nova nota", "Nova tarefa", "Nova nota da área de transferência" **[NOVO]** e "Importar arquivos (.md, .txt)…" (menus.luau:113-122).
- **Botão direito no texto do editor** — conversão em tarefa, "Excluir imagem" (linha de imagem), "Colar imagem" (clipboard com imagem). Menu extra por cima do menu padrão do GTK. ed:622-678.
- **Menu do plugin para nota** (menus.luau:38-53):
  - Abrir, Abrir na janela grande, Fixar/Desafixar;
  - **[NOVO]** "Copiar o texto" (copia o conteúdo inteiro);
  - cores, "Converter em tarefa", "Apagar (vai para o Arquivo se tiver texto)".
- **[NOVO] Migalha de pasta** em cima do título: botão `MenuButton` com o nome da pasta, que abre o menu de mover (pn:611-636).

## 10. Configurações

Tela `Adw.PreferencesDialog` (Ctrl+, na janela grande, só aparece na janela, não na lateral; nt:475-479). Páginas: **Notas**, **Cores**, **Tarefas**, **Jira**.

### Página Notas (cfg:102-155)

| Opção | Chave | Padrão | Efeito |
|---|---|---|---|
| Pasta | `notes_dir` | `$XDG_DOCUMENTS_DIR/Notes` | `FileDialog`; grava com `~`; **recria** todas as janelas; botão para abrir a pasta. cfg:157-175; nt:736-748 |
| Ordem | `ordem_notas` | `recentes` | Opções de `ORDENS` (inclui "Manual (arrastar)", **[NOVO]** que o plugin não tem). Grava em `.notas.json "ordem"` **e** em `config.json`. cfg:119-124 |
| Separar por dia | `prefs.notas_modo` | `cartoes` | cfg:126-134 |
| Dia de cada nota | `prefs.notas_dia_por` | `criacao` | "Quando foi criada" / "Última edição"; só habilitado se separar por dia. cfg:136-141 |
| Abrir notas já formatadas | `abrir_em_previa` | `false` | cfg:145-146 |
| Apagar direto notas vazias | `apagar_vazias` | `true` | Aplicado em tempo real em todas as janelas (cfg:148-151) |
| Limpar as notas antigas após | `limpar_arquivo_dias` | `0` (0–365) | cfg:152-153 |

### Página Cores (cfg:177-207)

- Nome de cada uma das 8 cores (EntryRow com ✓, não salva por letra). Aplica e recarrega todas as janelas, com toast.
- **"Como a cor aparece"** (`estilo_cor`): Só a faixa / Faixa e fundo / Só o fundo. Padrão do app: `barra`.

### Páginas Tarefas e Jira

Tarefas e Jira ficam fora do escopo de notas. Os lembretes do app dependem de `avisos.py`.

### Opções que só o plugin tem

(config.luau:12-35; ajustes.luau)

- `abrir_em` ("ultima" | "notas" | "tarefas"), `densidade` ("confortavel" | "compacta"), `linhas_previa` (2; 0 a 4), `animacoes`, `velocidade_animacao`, `mostrar_atalhos`, `confirmar_exclusao` (true).
- **[NOVO]** O app **não lê** nenhuma delas (grep em `plugin/app/` sem ocorrências).
- **[NOVO]** `extension` (sem UI), `jira_*`, `pdf` (sub-objeto).

### Armazenamento (arm:39-59, config.luau:134-156)

- `config.json` é compartilhado com o plugin. Gravação: `indent=1`, `ensure_ascii=False`, arquivo `.tmp` e `os.replace`.
- **[NOVO]** O plugin relê o `config.json` a cada 5 s (config.luau:109-112).

## 11. Atalhos de teclado do app (completo)

Ações em nt:409-440, 457-460, 475-478, 435-438. O diálogo "Ctrl+?" lista só parte deles (nt:507-525). **[NOVO]**

| Tecla | Ação |
|---|---|
| Ctrl+N | nova nota (ou tarefa) |
| Ctrl+F | foca a busca |
| Ctrl+S | salvar agora (toast "Salvo") **[NOVO]** |
| Ctrl+P | fixar |
| Ctrl+O | **importar arquivos** (no app); no README é "abrir na janela grande" (plugin) |
| Ctrl+E | leitura / edição |
| Ctrl+R | atualizar (notas, tarefas, arquivo, Jira) **[NOVO]** |
| Ctrl+W | fechar a janela (na lateral só esconde) **[NOVO]** |
| Ctrl+, | Configurações (só janela grande) |
| Ctrl+? | diálogo de atalhos **[NOVO]** |
| Alt+1…4 | Notas / Tarefas / Arquivo / Jira (**[NOVO]**; o plugin usa Ctrl+1…4) |
| F9 | mostrar/esconder as pastas |
| Ctrl+B / I / K | negrito / itálico / link |
| Ctrl+Shift+X / Ctrl+Shift+C | riscado / código **[NOVO]** |
| Ctrl+1/2/3 | título 1/2/3 **[NOVO]** (no app conflita com aba; no plugin, 1–4 são abas) |
| Ctrl+Enter | marca/desmarca tarefa na linha |
| Enter | continua lista / sai da lista em item vazio |
| Tab / Shift+Tab | recuo em listas; células em tabelas |
| Esc (lateral) | volta para a lista; na lista, esconde (README) |
| Duplo clique (leitura) | volta a editar **[NOVO]** |
| `win.apagar` | **sem atalho** (só botão e menu) **[NOVO]** |

### Atalhos do plugin Luau (parte de notas)

- **Lista** (home.luau:1601-1670): ↑/↓, Enter (abre; se a busca é um texto novo, cria "título"), Delete (apagar), Ctrl+N, Ctrl+P, Ctrl+O, Ctrl+1…4.
- **Editor** (edl:285-309):
  - Ctrl+E, Ctrl+P, Ctrl+S.
  - **[NOVO]** F2 foca o título e começa a renomear.
  - Ctrl+B, Ctrl+I, Ctrl+K (sem prévia).
  - **[NOVO]** O plugin só tem negrito, itálico e link como atalho.
  - Ctrl+Enter no editor do plugin não existe.

## 12. Plugin Luau: editor e formatação

- **Salvamento** (edl:20, 215-224): auto-save após **2 s** ociosos (`OCIOSO_SALVAR`). **[NOVO]**
- **Formatação por teclado** (fmt:1-188; README: depende do `ydotool`):
  - sem `ydotool` a barra não aparece;
  - **[NOVO]** recorta a seleção (Ctrl+X), digita o marcador, cola (Ctrl+V) e digita o marcador de fechamento;
  - **[NOVO]** marcadores com caracteres fora de `[%w %*#%-%>%.]` vão pela área de transferência (o clipboard original é restaurado no fim);
  - **[NOVO]** linha: digita a marca `*#*#*` para localizar o começo da linha (limite de 4000 passos de seta);
  - **[NOVO]** Ctrl+B/I/K soltam os modificadores depois de 0,15 s.
- **Barra do plugin** (edl:71-83, README parcial): bold, italic, strikethrough, code | heading (sempre `## `), list, list-numbers, list-check, quote | link. **[NOVO]** Não tem tabela, divisória nem Ctrl+1/2/3.
- **[NOVO]** Contorno do renderizador de markdown do Noctalia: insere linha em branco entre item de lista e subitem (edl:23-41). A caixa de texto do Noctalia rola ao contrário, então a altura é estimada por linhas visuais (edl:43-70).
- **[NOVO]** Botões do editor do plugin: abrir na janela, ver formatado, fixar, converter em tarefa, exportar (gaveta com chips Markdown/Texto/PDF; **PDF só aparece se houver Chrome/Chromium**), apagar. edl:322-340, 401-420.
- **[NOVO]** Exportar do plugin fecha o painel e usa o `zenity`; sem `zenity` mostra "Precisa do zenity (sudo apt install zenity)" (edl:145-157, 408-412; arquivos.luau:54-85). Sugestão em `~/Downloads/<nome>.<ext>`. Notifica ao terminar.
- **[NOVO]** Placeholder do corpo: "Comece a escrever…  (markdown: # título, - lista, **ênfase**)" (edl:355).
- **[NOVO]** Migração legada: `.pinned.json` vira `notas[nome].fixada=true` (st:112-122).

## 13. Formatos dos dados

### `.notas.json` (arm:124-144; st:6-8 e 98-110)

Salvo sem `indent`, `ensure_ascii=False`, atômico via `.notas.json.tmp`. Relido antes de cada mudança.

```
{ "notas":   { "<arquivo.md>": { "criada": <epoch>, "cor": "<id>", "fixada": true, "pasta": "<id>" } },
  "rotulos": { "<cor>": "<nome ≤30>" },
  "prefs":   { "notas_modo": "cartoes|dia", "notas_dia_por": "criacao|edicao", "jira_por_dia": bool },
  "ordem":   "recentes|nome|criacao|manual",
  "manual":  [ "<arquivo.md>", ... ],
  "pastas":  [ { "id": "p<hex>", "nome": "<≤60>" } ],
  "arquivo": [ { "id", "tipo": "nota", "arquivo", "original", "titulo", "subtitulo", "em", "cor", "info": {…} }
             | { "id", "tipo": "tarefa", "tarefa": {…}, "em", … } ] }
```

- **[NOVO]** `carregar()` converte tabelas vazias `[]` (o encoder do Noctalia grava assim) para o tipo certo e descarta pastas sem `id` ou `nome` string (arm:124-138).
- **[NOVO]** `pasta` em `notas[arquivo]` é ignorada se o `id` não existe em `pastas` (arm:312-314).

### Outros

- **`config.json`** (`~/.local/state/noctalia/plugins/data/pedro/notas-rapidas/`): chaves de §10 mais `pdf`. A pasta do estado vem de `XDG_STATE_HOME`.
- **`<estado>/notas-app/janela.json`** [NOVO] (nt:76, 84-101): `largura`, `altura`, `maximizada`, `ultima` (nota aberta), `aba`, `lateral_aba`, `lateral_largura`, `pastas_visiveis`, `lateral_pastas`, `divisorias{notas0,notas,tarefas,tarefas2,arquivo,jira,jira2}`.
- **`lembretes.json`** [NOVO] (avisos.py:25): estado de lembretes, resumo e `limpeza`.
- **Nota** = arquivo `.md` em UTF-8 na pasta de notas. `.arquivo/` guarda as arquivadas. `anexos/` guarda as imagens coladas.

## 14. Notas vazias

- **[NOVO]** `criar("")` cria na hora um arquivo vazio com o nome de data/hora (arm:346-358). **O app não apaga a nota vazia ao sair dela**: ela fica na lista com título "Nova nota" e subtítulo "Sem texto" (arm:278-293; pn:335).
- Apagar nota vazia depende de `apagar_vazias` (§7); sem texto significa `strip()` vazio (arm:418).
- No leitor mostra "*Nota vazia — Ctrl+E para escrever.*" (pn:793).
- Sem nota aberta: `StatusPage` "Nenhuma nota aberta — Escolha uma nota na lista ou crie uma nova com Ctrl+N" (pn:234-235).
- No plugin, a página vazia diz "Escolha uma nota — Ou crie uma nova com Ctrl+N" (edl:311-313).

## 15. Outras coisas não perguntadas, mas relevantes

- **[NOVO]** Ao abrir o app, reabre a última nota (`janela.json["ultima"]`) ou a 1ª da lista (nt:117-120).
- **[NOVO]** Linha de comando: `--abrir NOME.md`, `--nova`, `--tarefa ID`, `--jira CHAVE`, `--aba`, `--lateral`.
  - Ações D-Bus: `lateral-item "nota:<arquivo>"`, `janela`, `janela-aba` (nt:392-401, 703-722, 792-799, 808-831).
  - As do README ficam como estão.
- **[NOVO]** Fechar a janela grande salva a nota e o título pendente e grava o estado. A lateral só esconde (nt:636-653).
- **[NOVO]** Janela pequena (<760sp): as abas descem para uma barra inferior (nt:200-203).
- **[NOVO]** Encerramento por SIGTERM salva a nota e o título pendentes (nt:703-712, 783-790).
- **[NOVO]** Testes (`tests/test_armazem.py`) cobrem `sem_markdown`, `limpar_titulo`, `normalizar`, criação com nome livre, cor e fixada, renomear, apagar vazia e arquivada com desfazer, e tabelas vazias do Noctalia.
- **[NOVO]** O plugin Luau (`servico.luau`) não tem equivalente de pastas. Já o app Python não tem `densidade`, `linhas_previa` nem animações.
- Nada foi executado; só leitura.