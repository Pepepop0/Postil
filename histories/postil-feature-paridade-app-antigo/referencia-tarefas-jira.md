# Postil, tarefas, Jira e integração: inventário (código lido, não o README)

Convenções:
- `[NOVO]` = não aparece em `README.md` nem em `plugin/README.md`.
- `app/` = `plugin/app/`. `.luau` = `plugin/*.luau`.
- Existem duas implementações: Python (`app/`) e Luau (plugin do Noctalia). As diferenças entre elas estão sinalizadas.
- Não li `kit.luau`, `editor.luau` (nota), `ajustes.luau` e `store.luau` inteiros. Só li os trechos de tarefas, e eles não pertencem ao alvo.
- Não rodei nada. Nada abaixo foi executado.

## 1. Modelo de dados das tarefas

- **Arquivo `.tarefas.json`**: `{"versao":1,"tarefas":[...]}`. A gravação é atômica (`.tmp` + `os.replace`). `app/tarefas.py:24,72`. Luau: `store.luau:136`.
- **Campos**:
  - `id`, `titulo`, `descricao`, `prioridade` (1–4, padrão 4), `data` ("AAAA-MM-DD"), `hora` ("HH:MM"), `lembretes` (lista de "HH:MM"), `repetir`, `evento`, `cor`, `feita`, `feitaEm`, `criada`. `tarefas.py:1-10`.
  - [NOVO] `ultimaConclusao` é gravado ao concluir uma tarefa que repete. `tarefas.py:167-185`.
  - [NOVO] O `id` é `hex(time)` + 4 hex aleatórios (Python). `tarefas.py:36`.
- **Título vazio** vira "Nova tarefa". [NOVO] `tarefas.py:130-135`.
- **Recarga**: as mutações relêem o arquivo antes de gravar. [NOVO] `tarefas.py:130,153,167,190`.
- **Arquivo corrompido**: vira lista vazia. [NOVO] `tarefas.py:64`.
- **Limpeza de campos**: `None` ou `False` apagam `data/hora/cor/lembretes/repetir/evento/feitaEm`. `tarefas.py:153-165`. Luau usa `false` (`store.luau:639`).
- **Tarefa que repete sem data** começa hoje se hoje valer, senão na próxima ocorrência. `tarefas.py:145-150`; `store.luau:~521-550`.
- **Horários da tarefa** = `hora` ∪ `lembretes`, sem repetidos, ordenados. `tarefas.py:117`; `store.luau:617`.
- **Apagar**:
  - Sem descrição: some, com desfazer que reinsere na mesma posição.
  - Com descrição: vai para o arquivo (`tipo:"tarefa"`, subtítulo de até 240 caracteres).
  - `tarefas.py:190-221`; `store.luau:683`.
- **Converter nota ↔ tarefa**:
  - Nota→tarefa: título vira tarefa, texto vira descrição, com desfazer. `store.luau:888`.
  - Tarefa→nota: a tarefa é removida, sem arquivar. `store.luau:919`; `pagina_tarefas.py:373`.
  - O botão direito do editor de nota converte trechos em tarefas (`converter.py`).

## 2. Prazo, data efetiva, atraso e cores

- **Data efetiva**: tarefa que repete e ficou para trás volta para hoje se hoje for dia dela. Assim não vira "atrasada" todo dia. [NOVO] `tarefas.py:108`; `store.luau:608`.
- **Tipo de prazo** (`app/comum.py:159`; `datas.luau:109`). [NOVO]:

  | Condição | Tipo | Cor |
  |---|---|---|
  | data < hoje | atrasada | `#f0606a` |
  | hoje, mas a hora já passou | atrasada | `#f0606a` |
  | hoje | hoje | `#4fcf8f` |
  | amanhã | amanha | `#f59e4b` |
  | < 7 dias | semana | `#b18cff` |
  | ≥ 7 dias | futura | neutra |

- **Rótulo de data** (`comum.py:174`; `datas.luau:134`). [NOVO]:
  - "Hoje", "Amanhã", "Ontem".
  - Nome do dia se faltam de 2 a 6 dias.
  - Senão "3 nov", e "3 nov 2027" se for outro ano.
  - O sufixo " · HH:MM" aparece se houver hora.
- **Cabeçalho de grupo** (`comum.py:193`; `datas.luau:164`). [NOVO]: "Hoje · ter 27 out", "Amanhã · …", senão "Sexta · 3 nov".
- **Tempo relativo** (`comum.py:139`; `datas.luau:178`). [NOVO]: "agora", "há N min", "há N h", "ontem", "há N dias" (menos de 7), depois "3 nov" ou "3 nov 2027".
- **Atalhos de prazo** no detalhe e no menu. [NOVO] `pagina_tarefas.py:33`; `editor.luau:~640-665`.
  - Hoje, Amanhã, Fim de semana (= sábado, hoje incluso), Próx. semana (= próxima segunda, nunca hoje), Sem data (limpa data e hora).
  - O menu do app mostra só Hoje, Amanhã, Próx. semana e Sem data (`pagina_tarefas.py:309`).
- **Outra data**:
  - App: calendário em popover (`pagina_tarefas.py:479`).
  - Luau: campo em linguagem natural "Outra data: sexta, 15/11, em 3 dias…". Aceita hora junto. Se não entende, avisa "Não entendi a data". `editor.luau:~690-700`.
- **Hora**:
  - Aceita 15:00, 15h, 15h30. Número sozinho vira "Nh" no Luau (`editor.luau:~710-720`).
  - Hora vazia limpa a hora.
  - Definir hora sem data usa a data existente, senão a da fala, senão hoje (`pagina_tarefas.py:578-588`).
  - Erro no app: "Não entendi a hora (use 15:00, 15h ou 15h30)".

## 3. Repetição, lembretes, evento

- **Repetições**: diario "Todo dia", uteis "Dias úteis" (dom=1 … sáb=7, vale 2–6), semanal (mesmo dia da semana da base), mensal (mesmo dia do mês). `tarefas.py:25,83-98`; `store.luau:556,573`.
  - Nunca vale antes da data-base.
  - Mensal compara só o "dd". [NOVO] Em um mês curto, o dia 31 simplesmente não casa.
- **Próxima ocorrência**: procura até 400 dias; se nada achar, devolve dia+1. [NOVO] `tarefas.py:100`; `store.luau:595`.
- **Concluir tarefa que repete**: não fecha. Pula para a próxima data a partir de `max(data efetiva, hoje)`, com `feita=false`. Avisa "Feita! Próxima: …". `tarefas.py:167-185`; `store.luau:659`.
- **Concluir e desfazer**:
  - Sem repetição, grava `feita` e `feitaEm`. Reabrir apaga `feitaEm`.
  - O desfazer no app só vale sem repetição (`pagina_tarefas.py:352-361`).
  - No Luau, o desfazer de uma repetida restaura a data anterior (`home.luau:418-460`).
- **Lembretes múltiplos**: na linguagem natural, mais de um horário vira `lembretes` (todos, incluindo o primeiro). `hora` é o menor.
  - No detalhe, "Adicionar horários: 10h, 12h30, 18:00" (vírgulas viram " e ").
  - Ao adicionar, se não há hora, `hora` = o primeiro. Se não há data, vira hoje.
  - Ao tirar um lembrete, a lista só fica se restarem mais de 1 (`pagina_tarefas.py:590-606`).
  - [NOVO] O Luau oferece chips 09:00/12:00/18:00 quando não há lembretes (`editor.luau:~807`).
- **Evento** (`evento=true`):
  - Com data < hoje e sem repetição ("evento passado"), sai das pendentes.
  - Aparece em Concluídas → "Eventos passados".
  - `tarefas.py:125`; `store.luau:634`.
  - [NOVO] No Luau, o evento mostra um ícone no lugar do checkbox (`kit.luau:639`). No app GTK o checkbox continua e há o rótulo "Evento" (`pagina_tarefas.py:261`).
- **Notificação de lembrete** (`avisos.py:119-165`; `servico.luau:36-85`):
  - [NOVO] Dispara quando `agora ≥ horário − antecedência` e `agora − horário < 6 h`. Chave de dedupe: `id@data HH:MM`.
  - [NOVO] Lembrete sem data vale hoje.
  - [NOVO] Título: "⏰ título" ou "📅 título" (evento).
  - [NOVO] Corpo: `[Em N min · ] rótulo da data · lembrete n de m · nome da repetição · nome da prioridade`.
  - [NOVO] Avisos de tarefas que não existem mais são esquecidos.
  - Antecedência (`lembrete_antecedencia`): padrão 0 min, 0–240.
- **Intervalo de checagem**: [NOVO] 20 s. `avisos.py:26,65`; `servico.luau:140`.
- **Estado compartilhado**: `…/plugin/data/pedro/notas-rapidas/lembretes.json` (`avisados`, `resumo`, `limpeza`). `avisos.py:25`.
- **GNOME, notificação** (`avisos.py:146-165`):
  - [NOVO] Clicar abre a tarefa na lateral (`app.lateral-item` com `tarefa:ID`).
  - [NOVO] Botão "Concluir" (`app.concluir-tarefa`), ausente em evento.
  - [NOVO] A prioridade P1 usa notificação HIGH.
- **Resumo da manhã**:
  - Uma vez por dia, depois das 8h, e só se `resumo_matinal` ≠ false.
  - Conta pendentes com data efetiva ≤ hoje, sem eventos passados.
  - "Bom dia! — N tarefa(s) para hoje (M atrasada(s)). Super+N para ver." Só notifica se N > 0; marca o dia mesmo assim.
  - `avisos.py:167-188`; `servico.luau:87-105`.
  - [NOVO] A condição "só se N>0" e o texto exato.
- **Limpeza diária do arquivo**: remove itens com `em` anterior a `limpar_arquivo_dias`. Padrão 0 = nunca. `avisos.py:190-206`; `servico.luau:107-114`.
- **Quem avisa**: o app só avisa se o Noctalia não estiver rodando. Compara `WAYLAND_DISPLAY` lendo `/proc/*/environ`. Na dúvida, deixa com o Noctalia. [NOVO] `avisos.py:31-48`.

## 4. Prioridade e cores

- **Prioridades** (`comum.py:23`; `tema.luau`). [NOVO] nomes e cores:
  - P1 Urgente `#f0606a`, P2 Alta `#f59e4b`, P3 Média `#5aa6ff`, P4 Sem prioridade (sem cor).
  - O checkbox tem a cor da prioridade.
  - `Ctrl+P` na tarefa do Luau cicla `(p%4)+1`, então P4 volta para P1 (`editor.luau:~594`).
- **Cores** (8, `armazem.py:25-33`; `tema.luau`). [NOVO] hex:
  - vermelho `#f0606a`, laranja `#f59e4b`, amarelo `#f4cf52`, verde `#4fcf8f`, azul `#5aa6ff`, roxo `#b18cff`, rosa `#f479b8`, cinza `#a0a7b4`.
- **Nome dado às cores** (`meta["rotulos"]`). `#nome` na captura rápida aplica a cor. `tarefas.py:390-398`; `quickadd.luau:160-167`.
  - `#red`, `#orange`, `#yellow`, `#green`, `#blue`, `#purple`, `#pink`, `#gray` e `#grey` valem como cores em inglês. [NOVO] `tarefas.py:300`.
  - Cor desconhecida não é consumida e fica no título. [NOVO] `tests/test_quickadd.py`.

## 5. Visões

- **Hoje** (`tarefas.py:240`; `store.luau:735+`):
  - "Atrasadas" (`#f0606a`), "Hoje" e "Concluídas hoje" (só se `concluidas_em_hoje`, padrão true).
  - [NOVO] No app, o `concluidas_em_hoje` não é lido: `visao()` é chamado com o padrão `True` (`pagina_tarefas.py:193`). Só o Luau respeita.
- **Agenda de hoje** (`tarefas.py:259`). [NOVO]:
  - Cada tarefa aparece uma vez, no próximo horário ≥ agora (senão o último, no grupo "Já passou").
  - Grupos por "HH:MM" (cor `#5aa6ff`), ordenados, "Já passou" por último.
- **Em breve** (`tarefas.py:251`): um grupo por data futura, com `cabecalho_data`.
- **Todas** (`tarefas.py:275`): Atrasadas, Hoje, Próximos dias, Sem data.
- **Concluídas** (`tarefas.py:280`): "Concluídas" por `feitaEm` desc e "Eventos passados".
- **Ordem** nas pendentes (`tarefas.py:223`). [NOVO]: (data efetiva ou "9999", hora ou "99", prioridade, criada).
- **Contadores** (`tarefas.py:285`): "hoje" conta tudo com data efetiva ≤ hoje, incluindo atrasadas. "todas" conta as pendentes.
- **Visões no app**:
  - Coluna lateral com contadores só para Hoje e Todas (`pagina_tarefas.py:83`, `208-211`).
  - Na lateral viram chips, com "Agenda" e "Feitas" abreviados (`pagina_tarefas.py:128`).
  - Textos de vazio por visão (`pagina_tarefas.py:213`).
  - A visão "agenda" lista "Agenda de hoje" no app e "Agenda" no chip.
- **Visões no Luau** (`home.luau:27-33`):
  - Segmentado Hoje, Agenda, Em breve, Todas, Feitas.
  - [NOVO] Filtros extras: chips de prioridade P1–P3 e de cor (só as cores usadas), com "Limpar" (`home.luau:938-996`).
  - Enter/Return ao digitar adiciona a tarefa. Se a visão atual é "concluidas", troca para "todas" (`home.luau:389-416`).
  - [NOVO] A mensagem depois de adicionar diz "para <data>" ou "em Todas" se a visão atual não a mostra.
- **Adicionar no app**: na visão Hoje ou Agenda, tarefa sem data e sem repetição entra com `data = hoje`. [NOVO] `pagina_tarefas.py:177-188`.

## 6. Linguagem natural (quickadd) — todas as palavras

Fontes: `app/tarefas.py:297-460` e `quickadd.luau:35-260`. Os testes são `tests/test_quickadd.py`.

**Normalização**: minúsculas, sem acentos, e sem pontuação final `.,;!?`. A primeira palavra é tratada junto das vizinhas (p2, p3). [NOVO] `tarefas.py:304`; `quickadd.luau:21-27`.

| Grupo | Reconhece | Resultado |
|---|---|---|
| Repetição | `todo/todos/toda/todas` + `[os/as]` + `dia(s)` | diario |
| | idem + `dia(s) útil/úteis` | uteis |
| | idem + `semana(s)` | semanal |
| | idem + `mês/meses` | mensal |
| | idem + dia da semana | semanal + `data` = próxima ocorrência desse dia |
| | `diariamente`, `diario` | diario |
| | `semanalmente`, `semanal` | semanal |
| | `mensalmente`, `mensal` | mensal |
| | `dias úteis`, `dia útil` | uteis |
| Prioridade | `p1`–`p4`, `!1`–`!4` | prioridade (padrão 4) |
| Cor | `#cor`, `#nome`, `#red`… | cor |
| Datas | `hoje`, `hj` | hoje |
| | `amanhã`, `amn` | amanhã |
| | `depois de amanhã` (ou `amn`) | hoje+2 |
| | `próxima semana`, `prox semana` | a próxima segunda (nunca hoje) |
| | `fim de semana`, `fds` | sábado (hoje incluso) |
| | `em N dia(s)/semana(s)/mês(es)` | N×1/7/30 dias |
| | `daqui [a] N …` | idem |
| | `dia N` (1–31) | próxima ocorrência desse dia (hoje conta), olhando até 13 meses e pulando meses sem o dia |
| | `dom, seg, ter, qua, qui, sex, sab` | próxima ocorrência (hoje conta) |
| | nomes completos e `-feira` | idem |
| | `dd/mm`, `dd-mm`, `dd/mm/aa`, `dd/mm/aaaa` | data. Sem ano e já passou → ano seguinte. Ano <100 → +2000. Data inválida é ignorada. |
| Horas | `15h`, `15h30`, `15:30` | hora |
| | `às N` (com acento) ou `@ N` | hora, só se N ≤ 23 |
| | `as`/`@` + hora completa | hora |
| | `e` entre horários, como em "10h e 12h" | segunda hora (o "e" some) |
| | hora inválida (`25h`) | não é hora, fica no título |

**Regras** [NOVO]:
- "revisar as 3 propostas" não é hora, porque número solto só vale depois de `às` com acento.
- "dom/seg/ter/qua/qui/sex/sab" sozinhos viram dia da semana.
- "mensal/semanal" soltos viram repetição.
- Com `todo(a) <dia>`, se hoje é esse dia, `data` = hoje.
- Hora sem data e sem repetição: `data` = hoje, ou amanhã se `agora > última hora` (`HH:MM` comparado como texto no app).
- Horas múltiplas: `hora` = a menor, e `lembretes` guarda todas ordenadas.
- O título é o texto que sobra, com as palavras consumidas removidas.
- Exemplo `tests`: "Academia toda segunda 7h" dá `{"repetir":"semanal","data":HOJE,"hora":"07:00"}`.

**Chips ao digitar** [NOVO]:
- Prazo, prioridade (<4), cor, lembretes (≥2) e repetição.
- Sem nada reconhecido, o Luau mostra "Dica: “amanhã”, “sexta 9h”, “p1”, “#vermelho”".
- `app/pagina_tarefas.py:158-175`; `quickadd.luau:264`; `home.luau:938-949`; `workspace.luau:606-640`.

**Onde a linguagem natural entra**: captura do painel e da janela, lançador `td`, busca do GNOME (`td …`), "Outra data" e "Hora" no detalhe, lembretes ("x às 10h e 12h").

## 7. Concluir, desfazer, apagar e menus

- **Concluir no Luau** (`home.luau:418-460`). [NOVO] sequência:
  - O checkbox anima em 220 ms.
  - O som `complete.oga` toca se `som_concluir`.
  - Aos 420 ms a linha começa a sumir (240 ms).
  - Aos 260 ms depois, persiste.
  - Aviso com Desfazer: "Tarefa concluída" ou "Feita! Próxima: …".
  - Reabrir não tem animação.
- **Mesa** conclui após 500 ms de animação. [NOVO] `mesa.luau:48-56`.
- **Desfazer no app** (`pagina_tarefas.py:352-371`): toast com "Desfazer" de 4 s, e "Movida para as notas antigas" ou "Tarefa apagada".
- **Menu de tarefa** (Luau, `menus.luau:55-79`):
  - Abrir.
  - Concluir, Reabrir ou "Feita (vai para a próxima)".
  - Prazo: Hoje, Amanhã, Próxima semana, Sem data.
  - Prioridade P1–P4, com ✓ na atual.
  - "Mudar cor…" (abre uma gaveta de cores embaixo do cartão).
  - Converter em nota, Apagar.
- **Menu de tarefa** (app, `pagina_tarefas.py:300-346`):
  - Prazos, prioridades, bolinhas de cor.
  - [NOVO] O menu do app não tem "Concluir" nem "Abrir".

## 8. Painel lateral, janela grande e janela do app

### Painéis do Noctalia (`plugin.toml`)

- **Lateral `panel`**: 440 de largura, altura "fill", floating, `center_right`, teclado exclusivo. [NOVO] `capture_keys` = Up, Down, Return, KP_Enter, Delete, ctrl+Return, ctrl+n, ctrl+p, ctrl+o, ctrl+r, ctrl+1…4.
- **Detalhe `editor`**: mesmo tamanho e posição. `capture_keys` = alt+Left/Up/Down, ctrl+n/p/s/e/r/Return, F2, ctrl+b/i/k.
- **Janela grande `workspace`**: 1180×780, `center`. [NOVO]
  - Colunas: navegação 236, lista 400 e editor `1180−236−400−72` (`workspace.luau:22-24`).
  - Não redimensionável.
  - `capture_keys` = ctrl+n/s/e/p/r/Return, ctrl+1…5, ctrl+b/i/k.
- Os painéis só valem reiniciando o Noctalia (já dito no README).

### Atalhos do Luau

- **Lateral `home.luau`**: Up/Down, Return (abrir/criar/adicionar/restaurar), Delete, Ctrl+Return (concluir), Ctrl+N (nova nota; em Tarefas foca o campo), Ctrl+P (fixar), Ctrl+O, Ctrl+1/2/3/4 (abas), Ctrl+R (Jira). `home.luau:1601-1680`.
  - [NOVO] A janela grande, no código, tem Ctrl+1…5 = Notas / Hoje / Em breve / Arquivo / Jira, e Ctrl+R na planilha e no Jira (`workspace.luau:1055-1070`). O cabeçalho do arquivo diz 1…4.
  - O ctrl+O abre a nota ou tarefa escolhida na janela do app, ou a aba (`home.luau:1649-1657`).
- **Detalhe `detalhe.luau`**:
  - alt+← volta.
  - alt+↑/↓ anda pelo item anterior ou próximo na mesma lista. Em tarefas usa a visão salva em `ultima_visao`.
  - ctrl+N nova nota.
  - O Esc fecha o painel. Quando o painel é fechado sem ter sido por ele, roda `voltar-lista.py`, que devolve para a lista. `detalhe.luau:193-205`.
- **Aviso com barra de tempo e Desfazer**: lateral 5 s, janela 4,5 s, detalhe 4 s. [NOVO] `home.luau:315`; `workspace.luau:42`; `detalhe.luau:~20`.

### Lateral na prática (Luau)

- **Abas** Notas, Tarefas, Arquivo, Jira. Abre "em" `abrir_em` (última aba, Notas ou Tarefas).
- **Contexto de abertura** [NOVO]:
  - `panel-open` aceita `config`, `jira:horas`, `jira:tickets`, `tarefas:<visão>`.
  - Também `abrir_aba` no estado.
  - `home.luau:1495-1530`.
- **Filtros de notas**: cor, só fixadas, por dia, nomes de cor, importar, ordem. `home.luau:822-936`.
- **Rodapé de atalhos** muda por aba (`mostrar_atalhos`). `home.luau:1421`.
- **Esconder tecla**: não captura Home/End.

### App GTK (`notas.py`)

- **Janela grande**: padrão 1180×760, guarda tamanho e maximizada. `notas.py:120`.
- **Divisórias salvas** em `~/.local/state/…/notas-app/janela.json`, com padrões: notas 330, notas0 200, tarefas 210, tarefas2 430, arquivo 330, jira 210, jira2 430. [NOVO] `notas.py:76,~170`.
- **Janela estreita**: abaixo de 760sp as abas vão para a barra de baixo. [NOVO] `notas.py:201`.
- **Lateral**:
  - Janela com mínimo 320 e padrão 460×900.
  - Presa por gtk4-layer-shell: camada TOP, ancorada em direita, topo e base, margens de 8, teclado ON_DEMAND, namespace "notas-lateral".
  - A alça de 8 px na borda esquerda arrasta a largura, de 320 a 1600. Grava `lateral_largura` no fim.
  - [NOVO] Esc da lateral: volta do item para a lista; na lista, esconde.
  - [NOVO] Fechar só esconde. Grava largura e aba.
  - `notas.py:117-133,206-243,358-390`.
- **Cabeçalho da lateral** [NOVO] (`notas.py:299-340`):
  - Título e sub por aba. Em Tarefas o sub diz "N tarefa(s) para hoje" ou "Nada pendente para hoje".
  - Botão de ação: Nova nota, Nova tarefa ou Atualizar (Jira).
  - Botões: janela grande e esconder.
  - O cabeçalho recolhe com um item aberto.
  - O badge da aba Tarefas mostra "hoje" e o do Arquivo mostra a contagem (`notas.py:547-549`).
- **Vigia da pasta** (`Gio.FileMonitor`) recarrega com atraso de 400 ms. Tique de 30 s. `notas.py:603-635`.
- **Ao fechar**: salva a nota, renomeia e salva o detalhe da tarefa.
- **Atalhos do app** (`notas.py:409-478`). [NOVO]:
  - `Ctrl+N/F/S/P/O/E/R/W`.
  - `Ctrl+B/I`, `Ctrl+Shift+X`, `Ctrl+Shift+C`, `Ctrl+K`, `Ctrl+1/2/3` (títulos).
  - `Ctrl+?` (ajuda), `Alt+1…4` (abas), `F9` (pastas).
  - `Ctrl+,` (Configurações, só na janela grande).
  - O README plugin diz Ctrl+1/2/3 = abas. No app esse atalho é título H1–H3; as abas são Alt+1–4.
- **Toasts**: `Adw.Toast` com timeout padrão 4 s. [NOVO] `notas.py:528`.
- **Arquivo `janela.json`** é compartilhado por janela e lateral (`gravar_estado`). [NOVO] `notas.py:94-103`.

## 9. Cartão da mesa (`mesa.luau`)

- **Instância**: tamanho fixo 552×320 (config sugerida 572×340), e `mostrar` (ambos/notas/tarefas, padrão "ambos"). `quantidade` padrão 3, de 1 a 8. `mesa.luau:15-17`; `plugin.toml`.
- **Layout**:
  - [NOVO] Tarefas só: mostra `n×2` itens, e notas só: `n×2`.
  - Ambos: `n` de cada, com "+ N no painel" se há mais tarefas.
  - Seção "HOJE" com contagem e atrasadas. `mesa.luau:98-140`.
- **Conteúdo e cliques**: texto vazio "Nada para hoje 🎉" e "Nenhuma nota. Super+N para criar.". Clicar no título abre a lateral; no item abre na lateral (`nav.lateralItem`). Concluir dali tem checkbox. `mesa.luau:58-96`.
- **Atualização**: relê a cada 30 s e por "rev". [NOVO] `mesa.luau:143,161-162`.
- **Instância via `id`**: [NOVO] a configuração `id` da instância (padrão "") é necessária para o fundo de vidro. `plugin.toml`; `vidro.luau:36-47`.

## 10. Ícone na barra (`notes.luau`)

- **Cliques**: esquerdo abre a lateral (ou o ticket do cronômetro, se rodando), direito abre a janela do app, a roda troca o modo. `notes.luau:82-96`.
- **Modos** em `barra_modo`: [NOVO] roda do mouse, um passo por gesto, cicla `tarefas → lembrete → horas`. `notes.luau:12,98-111`.
  - `tarefas`: mostra o número de pendentes para hoje (vazio se 0), com a dica "N tarefa(s) para hoje (M atrasada(s))".
  - `lembrete`: próximo lembrete de hoje com ícone `bell`.
  - `horas` (só com Jira configurado): `total/meta` do dia.
  - O cronômetro, se rodando, tem prioridade e mostra `CHAVE tempo`.
- **Ícone**: configurável (`glyph`, padrão "notes"). Atualiza a cada 30 s.
- **Sem equivalente no app**.

## 11. Lançadores (Noctalia)

- **`td`** (`launcher_tarefas.luau`). [NOVO] detalhes:
  - Sem texto: "Abrir Tarefas" e tarefas da visão "hoje".
  - Com texto: item "Adicionar: <título>" com subtítulo (prazo, prioridade, cor ou a dica) e tarefas "todas" filtradas por `fuzzyScore`.
  - Ao ativar notifica "Tarefa adicionada" e abre a tarefa na lateral.
- **`nt`** (`launcher.luau`):
  - Sem texto: "Abrir Notas", "Abrir janela grande" e "Nova nota da área de transferência" (se houver texto).
  - Com texto: "Nova nota: <texto>" mais até 8 resultados por `fuzzyScore` (título + subtítulo), desempate por `mtime`.
  - [NOVO] O limite de 8 e o glyph `pinned` para fixadas.
- **Manifest**: prefixos `nt`/`td`, `include_in_global_search=false`. `plugin.toml`.

## 12. Busca do GNOME (`busca_gnome.py`)

- **Provedor `org.gnome.Shell.SearchProvider2`** em `/dev/pedro/Notas/SearchProvider`, registrado no `do_dbus_register` (`notas.py:663`). Métodos GetInitialResultSet, GetSubsearchResultSet, GetResultMetas, ActivateResult, LaunchSearch. `busca_gnome.py:21-37,62-95`.
- **Resultados**:
  - [NOVO] Até 6 notas, ordenadas primeiro por casamento no título e depois por mais recente.
  - [NOVO] Até 4 tarefas pendentes. Casam em título + descrição, sem acento e todos os termos.
- **Prefixos `td …` e `nt …`** viram "Nova tarefa: …" e "Nova nota: …". O primeiro resultado é a criação. `busca_gnome.py:37,103-120`.
- **Ativar**:
  - Nova tarefa: cria com `interpretar`, recarrega as janelas, abre na lateral e avisa "Tarefa criada: …".
  - Nova nota: cria e abre.
  - Nota ou tarefa: abre na lateral.
  - `busca_gnome.py:147-165`.
- **`LaunchSearch`**: abre a janela grande na aba Notas, com o texto na busca.
- **Instalação**: o `.ini` é copiado para `/usr/share/gnome-shell/search-providers/` com `sudo` (`instalar.sh:263`). Só instala se não houver Noctalia.

## 13. Dock / contador (GNOME)

- [NOVO] Emite o sinal `com.canonical.Unity.LauncherEntry.Update` em `/dev/pedro/Notas/contador`, com `count` = `contar("hoje")` e `count-visible` = `n > 0`. Reemite a cada 15 ciclos (5 min). `avisos.py:209-222`.
- `DESKTOP = application://dev.pedro.Notas.desktop`. Dock Ubuntu / Dash to Dock.

## 14. D-Bus, linha de comando e instalação

### D-Bus

- **Nome**: `dev.pedro.Notas`. O app fica residente com `hold()`. `notas.py:706`.
- **Ações** (`notas.py:710-716`): `lateral`, `lateral-aba "s"`, `lateral-tarefas`, `lateral-item "s"` (`nota:`, `tarefa:`, `jira:`), `janela`, `janela-aba "s"`, `concluir-tarefa "s"`.
  - [NOVO] `janela-aba` e `concluir-tarefa` não estão no README.
- **`lateral-aba`**: pede outra aba com a lateral aberta e só troca de aba, sem esconder. [NOVO] `notas.py:767-790`.
- **SIGTERM** salva as pendências antes de sair. [NOVO] `notas.py:708`.
- **Serviço de ativação**: `dev.pedro.Notas.service` com `--gapplication-service`. `plugin/instalar.sh`.
- **Atalhos gerados** (`instalar.sh:150-220`):
  - KWin: Meta+N, Meta+Shift+N e Meta+Shift+T, com `.desktop` + `kglobalshortcutsrc`.
  - GNOME: `custom-keybindings` com Super+N, Super+Shift+N e Super+Shift+T. Libera o `focus-active-notification` do Super+N.
  - Hyprland: bloco `# >>> notas-rapidas >>>`.

### Linha de comando (`notas.py:804-834`)

- `--lateral [--aba X]`, `--nova`, `--abrir NOME`, `--tarefa ID`, `--jira CHAVE`, `--aba X` (notas/tarefas/arquivo/jira). `--gapplication-service` vem do D-Bus.
- [NOVO] `--lateral` e `--aba` são lidos antes de criar a janela grande. Sem argumento, ou com o app já rodando, abre a janela grande.

### Instalação

- **`instalar.sh`**:
  - Pacotes: `python3-gi`, `gir1.2-gtk-4.0`, `gir1.2-adw-1`, `gir1.2-gtk4layershell-1.0`, `libglib2.0-bin`, `libsecret-tools`, `zenity`, `python3-pil`. `instalar.sh:31`.
  - [NOVO] Avisa se a libadwaita for < 1.8 (`:55-57`).
  - Backup da versão antiga em `backup-notas-rapidas-DATA`.
  - Liga o plugin no `config.toml` via `tomllib`, com backup.
  - Cria o `config.json` inicial com `notes_dir = $XDG_DOCUMENTS_DIR/Notas`.
  - Sem Noctalia: autostart `dev.pedro.Notas-segundo-plano.desktop` (`:249`). Também scripts do Nautilus (`:274`).
  - Dolphin: botão direito "Importar para as Notas".
- **`plugin/instalar.sh`**: copia o ícone, cria o `.desktop` e o serviço D-Bus.
- **CI** (`.github/workflows/testes.yml`): `pytest` no Python 3.12 e `bash -n` nos scripts. [NOVO]

## 15. Jira

### Configuração

- **Chaves em `config.json`**: `jira_url`, `jira_email`, `jira_auth` (padrão "auto"), `jira_max` (30), `jira_quadro`, `jira_horas_padrao` (8), `jira_cronometro` (false, só Luau), `jira_arredondar` ("5"), `jira_filtros` (nome→JQL). `config.luau:25-34`.
- **Normalização**:
  - URL sem `http(s)` ganha `https://`, e a barra final é removida.
  - É Cloud se contém `atlassian.net`: API v3 e Basic. Senão API v2 e Bearer. `app/jira_api.py:136-153`; `jira.luau:66-85`.
  - "Basic" exige e-mail.
- **Quadro**: aceita `…/boards/N`, `rapidView=N` ou só o número. `jira_api.py:149-151`; `jira.luau:122`.
- **Telas**:
  - Luau: `config.luau:82-102`, grupo "Jira".
  - App (`configuracoes.py`): Conta (URL, e-mail, chave, autenticação), Sprint e horas, Lista (tickets por filtro; separar por dia). [NOVO] O app não tem o cronômetro, nem o arredondamento, nem `jira_filtros`.
  - `jira_filtros` só existe editando o JSON. [NOVO]
- **Chave (token)**:
  - Chaveiro do sistema via `secret-tool`, serviço `noctalia-jira`, rótulo "Jira (Noctalia)".
  - Nunca vai para arquivo.
  - O Luau grava com `printf %s "$1" | secret-tool store …` (`ajustes.luau:60`). O app grava passando por stdin (`configuracoes.py:29-35`).
  - [NOVO] O app faz o `lookup` com timeout de 5 s. A chave é guardada em cache e esquecida num 401. `jira_api.py:160-170,~195`.
  - [NOVO] O app só mostra "Salva" ou "Nenhuma salva ainda".
- **Testar conexão** (Luau): faz GET em `/myself` e mostra "✓ Conectado como <nome>" ou "✗ erro". [NOVO] `ajustes.luau:75-92,187`.
- **Mudar config no app** (`jira_mudou`): relê tudo, esquece a sprint e a chave em cache, e recarrega os tickets. [NOVO] `notas.py:750-765`.

### Filtros e JQL (`jira.luau:17-26`; `jira_api.py:27-34`)

| id | Texto | JQL |
|---|---|---|
| sprint | Minha sprint | `sprint in openSprints() AND (assignee = currentUser() OR reporter = currentUser() OR watcher = currentUser()) ORDER BY priority DESC, updated DESC` |
| minhas | Atribuídas | `assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC` |
| andamento | Em andamento | `assignee = currentUser() AND statusCategory = "In Progress" ORDER BY updated DESC` |
| apontei | Apontei | `worklogAuthor = currentUser() AND worklogDate >= startOfWeek() ORDER BY updated DESC` |
| reportadas | Reportadas | `reporter = currentUser() AND statusCategory != Done ORDER BY updated DESC` |
| recentes | Recentes | `issuekey in issueHistory() ORDER BY lastViewed DESC` |

- **Extras**: `jira_filtros` vira `x:<nome>`, em ordem alfabética (`jira.luau:93-110`). [NOVO]
- **Quadro configurado**: "Minha sprint" troca o JQL por `sprint = <id> AND issuetype not in subTaskIssueTypes() ORDER BY Rank ASC`. O limite sobe para 100. [NOVO] `jira.luau:447-462`; `jira_api.py:244-253`.
- **Sprint do quadro** (`sprint_atual`):
  - Escolhe a sprint ativa de maior `startDate`. Cache de 600 s. [NOVO] `jira_api.py:223-242`; `jira.luau:131-157`.
  - [NOVO] O app tem fallback: se não há sprint ativa, pega a próxima `future` (mais cedo por `startDate`), e mostra "· ainda não iniciada". O Luau não tem esse fallback.
  - [NOVO] Sem sprint nenhuma: "Nenhuma sprint. O quadro não tem sprint ativa nem planejada." (`pagina_jira.py:306-308`). Com sprint ativa mostra o nome e "· até d mês".
- **Filtro inicial** [NOVO]: no app é `sprint` (`pagina_jira.py:67`); no Luau `minhas` (`home.luau:46`; `workspace.luau:36`).
- **Campos pedidos** em toda busca: `summary,status,priority,issuetype,assignee,updated,timespent,timeoriginalestimate,timeestimate,project,parent`. [NOVO] `jira.luau:28`.
- **Endpoints de busca**: `GET /rest/api/3/search/jql` (Cloud) ou `GET /rest/api/2/search` (Server), com `jql`, `fields`, `maxResults`.

### Lista e ticket

- **Cache e rolagem**:
  - Lista reaproveitada por 60 s no Luau (`home.luau:533`) e 120 s no app (`pagina_jira.py:231`).
  - Rolar até o fim carrega mais: +30 por vez, até 100, e só se a lista veio cheia. [NOVO] `home.luau:1408-1415`.
- **Busca**: filtra por chave e resumo. Enter com chave tipo `ARCH-123` abre o ticket (`^%u[%u%d]*%-%d+$` no Luau; `"-" in texto` e sufixo numérico no app). `pagina_jira.py:277-280`; `home.luau:607`.
- **Separar por dia (app)**: pela `updated` do ticket, preferência `jira_por_dia`. [NOVO] `pagina_jira.py:198-202`.
- **Cartão do ticket**: chave, status em maiúsculas pela categoria (new/indeterminate/done), resumo (1 ou 2 linhas), prioridade e tempo `gasto/estimado`. `pagina_jira.py:318-346`; `jira_ui.luau:~120-200`.
  - [NOVO] Só no Luau: ícone do tipo (bug `#f0606a`, epic `#b18cff`, história `#4fcf8f`, subtarefa `#5aa6ff`, melhoria `#4fcf8f`, padrão `#5aa6ff`), cor da prioridade (`jira_ui.luau:25-60`), e relógio vermelho do cronômetro.
- **Detalhe** (`GET /rest/api/{v}/issue/{key}?fields=…,description` + `GET …/worklog?maxResults=200`). `jira_api.py:258-269`; `jira.luau:464-495`.
  - Mostra tempo gasto, estimado e restante. O Luau usa o `timeestimate` do Jira. O app calcula `abs(estimado−gasto)` e rotula "restante" ou "a mais". [NOVO] `pagina_jira.py:466-469`.
  - Barra de progresso fica vermelha acima do estimado.
  - Últimos apontamentos: 5 no Luau, 6 no app. Cada um mostra duração, data, autor e comentário.
  - Descrição: o texto ADF é achatado. Luau limita a 14 linhas. [NOVO] `jira_api.py:92-110`; `jira.luau:394-420`.
  - Chave vira link para o Jira. Botões "Abrir no Jira" e "Copiar link". `url_ticket` = `<url>/browse/<chave>`.
- **Menu do ticket**:
  - App: Abrir no Jira, Copiar link, Copiar a chave (`pagina_jira.py:354-376`).
  - Luau (`menus.luau:81-99`): Abrir e apontar horas, Abrir no navegador, copiar chave/link, "Apontar hoje" 30 min/1 h/2 h, e Iniciar/Parar cronômetro se ligado.
- **Erros mapeados** [NOVO] (`jira_api.py:198-206`; `jira.luau:202-227`):
  - 401 "Chave ou e-mail recusados (401). Gere uma chave nova?".
  - 403 "Sem permissão (403)".
  - 404 "Não encontrado (404) — confira a URL e a chave do ticket".
  - 429 "Jira pediu para esperar um pouco (429)".
  - Sem conexão: "Sem conexão com o Jira (VPN ligada? URL certa?)".
  - Senão a primeira `errorMessages` ou erro de `errors`.
  - O app usa timeout HTTP de 30 s, em thread.
  - No app, sem URL: "Jira não configurado"; sem chave: "Falta salvar a chave…".

### O que ESCREVE no Jira (só isto)

- **Único endpoint de escrita**: `POST /rest/api/{3|2}/issue/{chave}/worklog`. `jira_api.py:279-297`; `jira.luau:523-545`. [NOVO]
  - Corpo: `{"timeSpentSeconds": N, "started": "AAAA-MM-DDTHH:MM:SS.000±hhmm"}`.
  - `comment` opcional. No v3 é um documento ADF com parágrafo, no v2 é texto simples.
- **Início do apontamento**: hoje começa em `agora − duração`; outro dia às 09:00 locais. [NOVO]
- **Vários dias**: um worklog por dia, um de cada vez. O resultado é `(quantos deram certo, primeiro erro)`. Mensagem "Apontado Xh × N dias em CHAVE" e "N falharam: …". [NOVO] `jira_ui.luau:~320-350`.
- **Menu rápido** (30 min/1 h/2 h, só Luau): `jira.apontar(id, seg, nil, "")`, com `dia=nil` (hoje) e sem comentário. Depois marca `jira_planilha_sujo`.
- **Registro local**: o plugin guarda cada apontamento em `apontamentos.json` (últimos 60 dias). [NOVO] `jira.luau:739-760`.
  - O total do dia ("você hoje (aqui)", barra, cabeçalho da lateral) soma só o que foi apontado por aqui.
- **Nenhuma outra escrita** em todo o código: não há PUT/PATCH/DELETE, nem transição, atribuição ou edição de campos. [NOVO]
- **Leituras** (GET): `/myself`, `/rest/agile/1.0/board/{n}/sprint?state=active|future`, `search`, `issue`, `worklog`.

### Apontar horas

- **Duração**: chips 15 m / 30 m / 1 h / 2 h / 4 h / 8 h, ou campo "ou digite o tempo: 1h30, 45m". `pagina_jira.py:19,497-520`; `jira_ui.luau:~410`.
- **Parser** (`ler_duracao`): `1h30`, `1h 30m`, `1.5h`, `1,5h`, `90m`, `90` (minutos), `1:30`, `2d` (= 16 h). Zero, texto vazio ou inválido dão `None`. [NOVO] `jira_api.py:38-56`; `tests/test_texto.py`.
- **Formatos** [NOVO] (`jira_api.py:58-76`; `jira.luau:347-380`):
  - `formatar_duracao`: `None`→"—", `0`→"0m", 30 s→"1m", "1h", "1h 30m".
  - `horas_curtas`: "1h30", "30m" (vazio se ≤0).
  - `relogio`: "0:42:07" (Luau).
- **Dias** (app): 5 botões (seg–sex) da semana mostrada, hoje destacado, dias futuros desativados. Setas ‹ › só voltam, até `semana ≤ 0`. [NOVO] `pagina_jira.py:518-545,567-569`.
  - Luau: chips para os dias com meta>0, para os já escolhidos e para hoje. Setas de semana. `jira_ui.luau:~420-470`.
  - O padrão é hoje.
  - Botão "Apontar Xh × N dias (total)". Estados "Escolha o tempo" e "Escolha o(s) dia(s)".
- **Atalhos**: Ctrl+Enter aponta, Ctrl+R recarrega. O Luau também aponta com Enter nos campos. `jira_ui.luau:~210-230,~365`.
- **Depois de apontar**: recarrega o ticket, marca a planilha como suja, limpa duração e comentário no Luau.

### Cronômetro (só Luau; `jira_cronometro`)

- **Iniciar** grava `cronometro.json` `{key, resumo, inicio}`. Só um por vez: iniciar outro descarta o anterior. `jira.luau:698-737`.
- **Parar** arredonda ao passo `jira_arredondar`: 1, 5, 15 ou 30 min. Mínimo de um passo; o passo de 1 min usa mínimo de 60 s. Abre o ticket com a duração já preenchida. [NOVO] `jira.luau:717-733`.
- **Onde aparece**: faixa no topo da lista (`home.luau:638-660`), cartão do ticket, ícone da barra e botão no detalhe.
- **O app GTK não tem cronômetro.** [NOVO]

### Planilha de horas

- **Semana**: segunda a domingo, navegável (‹ ›), botão "Hoje". "esta semana", "semana passada", "há N semanas". `jira_api.py:322-326,656-678`.
- **Consulta**: `worklogAuthor = currentUser() AND worklogDate >= "inicio" AND worklogDate <= "fim" ORDER BY key ASC`, até 100 tickets. Depois um `GET …/worklog?maxResults=1000` por ticket (no Cloud com `startedAfter`/`startedBefore` em ms). Só conta worklogs do próprio usuário. `jira_api.py:328-356`; `jira.luau:612-668`. [NOVO]
- **Meta por dia (jornada)**: `jira_horas_padrao` de seg a sex (padrão 8). Cada dia pode ser ajustado em `jornada.json`, de 0 a 24, com passo 0,5 no app. Dias sem meta e sem horas ficam ocultos. `jira_api.py:302-321`; `jira.luau:574-598`. [NOVO]
  - A chave do arquivo usa wday do Luau (1=domingo).
  - No app, o ajuste só vale na janela grande; na lateral a meta é só texto.
- **Totais e cores**:
  - Luau: total do dia verde `#4fcf8f` se ≥ meta, amarelo `#f4cf52` se tem horas abaixo da meta, vermelho se é dia passado com meta e sem horas.
  - App: verde se ≥ meta, vermelho se dia passado sem meta batida.
  - Resumo: "Xh de Yh · faltam Z" ou "· meta batida ✓" com barra.
  - Linhas do app ordenadas por total na lateral.
  - [NOVO] `jira_ui.luau:~880-890`; `pagina_jira.py:~781-830`.
- **Clicar** numa célula abre o ticket com aquele dia marcado (`jira_dias_pre`), e na linha do ticket abre sem dia. Luau.
- **Cache** (Luau): 120 s por semana, invalidado por `jira_planilha_sujo`. No app, `sujo` é marcado depois de apontar. [NOVO]
- **Lateral do app**: Tickets/Horas viram `Adw.ToggleGroup`; a planilha vira cartão + faixa de barras por dia + lista de tickets. [NOVO] `pagina_jira.py:96-105,681-745`.
- **Transição** Tickets↔Horas: `SLIDE_LEFT_RIGHT` de 220 ms.

## 16. Efeito de vidro e tema

- **Vidro do cartão da mesa** (`vidro.luau`, `vidro.py`). [NOVO], tudo:
  - Chama `python3 vidro.py` com Pillow. Pega o pedaço do wallpaper atrás do cartão, desfoca (GaussianBlur raio 14 px × escala) e aplica saturação 1,25 e escurecimento de 42% (mistura com preto).
  - Brilho de topo: gradiente branco de alpha 12 até a metade da altura.
  - Borda desligada (`BORDER_TOP`/`BORDER_BOTTOM` = 0). Raio 20. Cantos desenhados 4× maiores e reduzidos para evitar halo. `vidro.py:24-30,88-130`.
  - Só suporta `wallpaper.fill_mode` "crop" ou "fill"; os outros dão erro.
  - Margem de 10 px. O cartão é desenhado por cima da imagem (`gap = -altura`).
  - Provisório enquanto gera (ou sem wallpaper): caixa preta com 45% de opacidade. `vidro.luau:136`.
  - O nome do PNG é o hash dos argumentos mais `VERSAO=3`, então muda com o wallpaper, a posição ou o tamanho. Mantém 48 PNGs. `vidro.luau:19-27,~100-125`; `vidro.py:128-132,151`.
  - Timeout de 30 s. Cache de estado de 2 s. Escala por monitor.
  - Exige `id` na instância e `background = false` no Noctalia.
- **Tema do Luau**: fixo para fundo escuro nas cores das notas e tarefas. O resto segue os papéis do tema do Noctalia. [NOVO] `tema.luau`.
  - Densidades `confortavel` (padCartao 13, H 14, gap 6) e `compacta` (9, 12, 4).
  - Estilo da cor das notas: `ambos`, `barra` ou `fundo` (README já cita as três opções).
- **Tema do app**: [NOVO]
  - Força `PREFER_DARK`.
  - Usa ícones simbólicos do Adwaita.
  - Desliga o bip de erro do GTK.
  - Descarta `GTK_THEME` do ambiente.
  - CSS próprio "mais reto": raios de 3–8 px no lugar das pílulas do Adwaita. `comum.py:30-110`; `notas.py:719-729`.
  - Bolinhas de cor e `row.fundo-<cor>` com alpha 10/16/24%.
  - Em GNOME o app usa janela comum; sem GTK Layer Shell a lateral também é janela comum.

## 17. Animações

- **Luau (`anim.luau`)** [NOVO]:
  - Valores animados com easing cúbico out `1−(1−p)³`.
  - Velocidade: rápida ×0,6, normal ×1, suave ×1,6. `animacoes=false` zera as durações.
  - Entrada em cascata dos itens: opacidade em 260 ms, defasada 28 ms por item, só nos primeiros 14 (24 ms na janela grande). `home.luau:287-310`; `workspace.luau:200-250`.
  - Realce de seleção em 220 ms (160 ms na janela).
  - Checkbox em 220 ms.
  - Concluir em 420 + 260 ms; mesa em 500 ms.
  - Aviso com entrada e barra de tempo.
  - Esqueleto pulsante ao carregar o Jira (`jira_ui.luau:~190`).
  - O tique de quadros só liga quando algo se move.
- **Python** [NOVO]:
  - `ViewStack` com `enable_transitions`, 180 ms.
  - `Stack` CROSSFADE de 150 ms lista/vazio.
  - Planilha 150 ms e Tickets↔Horas 220 ms.
  - Revealer do cabeçalho da lateral 180 ms, SLIDE_DOWN.
  - Não lê `animacoes` nem `velocidade_animacao`.

## 18. Traduções

- **`plugin/translations/en.json` e `pt-BR.json`**: só rótulos das configurações em `settings.<chave>.{label,description,opções}` e `title`. O `plugin.toml` referencia as chaves do widget (`settings.mesa_mostrar.label`, `settings.mesa_quantidade.label`, `settings.mesa_id.label`, `settings.glyph.label`). [NOVO] a listagem exata.
- **Idiomas**: inglês e português do Brasil. Só aparecem na tela de configuração do Noctalia.
- **Chaves ausentes no JSON**: [NOVO] `jira_quadro` e `jira_token`.
- **Chaves traduzidas que não aparecem na tela de configurações do plugin** (`config.luau`): `extension`. [NOVO]
- **Todo o resto está em português fixo no código**: textos do Luau e do app, nomes dos dias e meses (`datas.luau:7-14`; `comum.py:16-21`), prioridades, mensagens de erro do Jira. O app não usa nenhum arquivo de tradução. (O README já avisa em "Próximos passos".)
- **Palavras reconhecidas pela linguagem natural** são só em português (mais `#red`… em inglês).

## 19. Configurações gerais

- **Local**: `~/.local/state/noctalia/plugins/data/pedro/notas-rapidas/config.json`. O Luau relê a cada 5 s ou quando `config_rev` muda. O app grava no mesmo JSON. [NOVO] o intervalo de 5 s (`config.luau`).
- **Padrões** (`config.luau:12-37`). [NOVO] os valores:

  | Chave | Padrão |
  |---|---|
  | `notes_dir` | `$XDG_DOCUMENTS_DIR/Notes` |
  | `extension` | md |
  | `abrir_em` | ultima |
  | `densidade` | confortavel |
  | `linhas_previa` | 2 (0–4) |
  | `estilo_cor` | ambos |
  | `animacoes` | true |
  | `velocidade_animacao` | normal |
  | `mostrar_atalhos` | true |
  | `ordem_notas` | recentes |
  | `abrir_em_previa` | false |
  | `concluidas_em_hoje` | true |
  | `som_concluir` | false |
  | `lembretes` | true |
  | `lembrete_antecedencia` | 0 (0–240) |
  | `resumo_matinal` | true |
  | `apagar_vazias` | true |
  | `confirmar_exclusao` | true |
  | `limpar_arquivo_dias` | 0 (0–365) |

  - O instalador cria `config.json` com `notes_dir = $XDG_DOCUMENTS_DIR/Notas`.
  - As cores têm nomes editáveis, guardados no `.notas.json` (`rotulos`).
- **Grupos da tela do Luau** (`config.luau:42-102`): Aparência, Notas, "Tarefas e lembretes", Jira.
  - `velocidade_animacao` só aparece com `animacoes`; `lembrete_antecedencia` e `resumo_matinal` só com `lembretes`; `jira_arredondar` só com `jira_cronometro`.
  - A chave `jira_token` é um campo especial que vai para o chaveiro.
- **App** (`configuracoes.py`):
  - Páginas Notas (pasta, ordem, separar por dia, "dia de cada nota", abrir formatado, apagar vazias, limpar arquivo), Cores (nomes e "Como a cor aparece"), Tarefas (lembretes, antecedência de 0 a 240 em passos de 5, resumo), Jira.
  - [NOVO] Trocar a pasta recria as janelas (`recriar_janelas`).
  - [NOVO] Ausentes no app: `abrir_em`, `densidade`, `linhas_previa`, `animacoes`, `velocidade_animacao`, `mostrar_atalhos`, `concluidas_em_hoje`, `som_concluir`, `confirmar_exclusao`, `jira_cronometro`, `jira_arredondar`.
  - Os botões de salvar do app só gravam no Enter ou no ✓.
- **Preferências compartilhadas no `.notas.json`**: `notas_modo`, `notas_dia_por`, `jira_por_dia` (só app), ordem etc.

## 20. Testes (`tests/`)

- **`conftest.py`**: substitui `gi` por um módulo falso, e fornece a fixture `armazem`. Roda em qualquer sistema. `tests/conftest.py:21-57`.
- **`test_quickadd.py`**: exemplo do README, datas, horas ("25h" não é hora), vários lembretes, repetições, "toda segunda 7h", `p1-p4` e `!2`, cor inglesa e desconhecida, `#trabalho`, semana começando no domingo (com `hoje` fixo em segunda 2026-11-30).
- **`test_tarefas.py`**: repete diário, úteis, semanal e mensal, `horarios`, `adicionar`, título padrão, repetida sem data, concluir repetida (sexta→segunda), concluir e desfazer, apagar com e sem descrição, arquivo corrompido.
- **`test_texto.py`**: durações do Jira, `formatar_duracao`, `horas_curtas`, tabelas, conversão de texto em tarefa.
- **`test_armazem.py`**: notas (sem markdown, limpar título, criar nome livre, cor e fixada, renomear).
- O Luau e a interface não têm testes (o README já diz).

## 21. Diferenças a ter em mente entre as duas implementações

[NOVO] (nenhum README as lista)

| Tema | App GTK (Python) | Plugin (Luau) |
|---|---|---|
| Filtro inicial do Jira | `sprint` | `minhas` |
| Sprint sem ativa | cai na próxima planejada | lista vazia |
| Cronômetro Jira | não existe | existe (`jira_cronometro`) |
| Apontar 30m/1h/2h pelo menu | não | sim |
| Tipo/prioridade coloridos no cartão do ticket | não | sim |
| Últimos apontamentos | 6 | 5 |
| Cache da lista Jira | 120 s | 60 s |
| `concluidas_em_hoje` | ignorado | respeitado |
| Animações e densidade | fixas | configuráveis |
| Atalhos de aba | Alt+1…4 | Ctrl+1…4 (Ctrl+1…5 na janela) |
| Menu de tarefa | sem Abrir/Concluir | com Abrir/Concluir |
| Campo "Outra data" | calendário | linguagem natural |
| Tamanho dos painéis | redimensionável | fixo |
| Chips ao digitar | emoji (📅 ⚑ ● 🔔 ↻) | ícones do tema |

Não verifiquei por execução nenhum dos comportamentos acima; tudo vem da leitura do código.