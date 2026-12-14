# Postil — plugin e app (pedro/notas-rapidas 2.0)

Notas coloridas, tarefas no estilo Todoist, lembretes e um arquivo de "notas
antigas" — numa lateral presa à direita da tela, numa janela grande e num cartão da área de trabalho.

## Onde abrir

| Atalho / lugar | O quê |
|---|---|
| **Super+N** | lateral do app (Notas · Tarefas · Arquivo · Jira), presa à direita; arraste a borda esquerda para mudar a largura. De novo (ou Esc na lista, ou ✕) esconde |
| **Super+Shift+N** | janela grande: navegação + lista + editor lado a lado |
| **Super+Shift+T** | lateral direto nas Tarefas |
| ícone na barra | abre a lateral; mostra quantas tarefas há para hoje |
| cartão na mesa | tarefas de hoje (dá para concluir dali) e notas recentes; clicar abre o item na lateral |
| lançadores `nt` / `td` | buscar e criar notas / tarefas; o resultado abre na lateral |
| lançador `nt …` / `td …` | buscar/criar nota · adicionar tarefa de qualquer lugar |

## Painel lateral

O campo do topo já vem com o foco: digitar busca (Notas, Arquivo) ou escreve
uma tarefa nova (Tarefas). ↑↓ andam na lista, Enter abre/cria/adiciona.

| Tecla | Notas | Tarefas | Arquivo |
|---|---|---|---|
| Enter | abrir (ou criar "título") | abrir (ou adicionar) | restaurar |
| Del | apagar → Arquivo se tiver texto | apagar → Arquivo se tiver descrição | apagar para sempre |
| Ctrl+Enter | | concluir | |
| Ctrl+N / Ctrl+P | nova nota / fixar | nova tarefa | |
| Ctrl+1/2/3 · Ctrl+O | abas · abrir na janela grande | | |

Tarefas em linguagem natural: `Ligar pro João amanhã 15h p1 #vermelho`
(hoje, amanhã, depois de amanhã, seg…dom, fim de semana, próxima semana,
em 3 dias, dia 15, 25/12, 15h/15h30/15:30, "às 9", p1–p4, #cor).

## Detalhe (nota ou tarefa)

Esc ou ← volta para a lista. Nota: título grande, cor, Ctrl+E formatado
(markdown), fixar, virar tarefa, apagar. Tarefa: prazo (atalhos ou "sexta",
"15/11"…), hora, prioridade, cor, descrição, Ctrl+Enter conclui, virar nota.
Alt+↑/↓ anda para o item anterior/próximo.

## Janela (app)

`app/notas.py` é um app GTK4/libadwaita: uma janela de verdade (arrastar as
bordas e as divisórias entre as colunas, maximizar, minimizar, encaixar), com as
mesmas abas da lateral e os mesmos dados:

- **Notas** (`pagina_notas.py`): lista com busca, cores e fixadas | editor com
  estilo ao vivo (`editor.py`) e modo de leitura com o Markdown renderizado
  (Ctrl+E; respeita "Abrir notas já formatadas"). Barra e atalhos agem direto
  na seleção; Enter continua listas, Ctrl+Enter marca tarefa.
- **Tarefas** (`pagina_tarefas.py`, `tarefas.py`): Hoje, Agenda, Em breve,
  Todas, Concluídas; captura rápida igual à do plugin; detalhes com prazo,
  lembretes, repetição, evento, prioridade, cor e descrição.
- **Arquivo** (`pagina_arquivo.py`, `arquivo.py`): prévia formatada, restaurar,
  apagar de vez, esvaziar.
- **Jira** (`pagina_jira.py`, `jira_api.py`): os mesmos filtros (Minha sprint
  pelo quadro), ticket com apontamento em vários dias e a planilha de horas.

Abre com Super+Shift+N, pelos botões de janela da lateral (já na aba/item
certo) e pelo botão direito no ícone da barra. Linha de comando: `--abrir
NOME.md`, `--nova`, `--tarefa ID`, `--jira CHAVE`, `--aba tarefas`, `--lateral`.
Precisa de python3-gi com GTK 4 e libadwaita.

### Pastas, separar por dia e Configurações

- **Pastas**: coluna "Pastas" na janela grande (chips na lateral). Criar no
  ícone de pasta nova ou no menu ⋮; renomear/excluir com o botão direito na
  pasta (ou ⋮ → "esta pasta"). Mover uma nota: arrastar até a pasta, o caminho
  em cima do título, ou o botão direito na nota. Nota nova nasce na pasta aberta.
  Excluir uma pasta deixa as notas em "Sem pasta" (ou manda junto para as
  notas antigas). As pastas ficam no `.notas.json` (`pastas` + `pasta` em cada
  nota): os arquivos .md continuam todos na mesma pasta do disco, então o
  cartão da mesa, o lançador e a importação seguem vendo tudo.
- **Arrastar**: nota na borda de cima/baixo de outra = muda a ordem (a lista
  passa para "Manual (arrastar)"); nota no meio de outra = cria uma pasta com
  as duas; nota numa pasta = move; pasta sobre pasta = muda a ordem das pastas.
  A coluna de pastas se esconde no ícone ao lado de "Nova nota" (F9); na
  lateral, o ícone de pasta ao lado da busca mostra/esconde os chips.
- **Separar por dia**: notas (⋮ → Exibição; pelo dia de criação ou da última
  edição — preferências `notas_modo`/`notas_dia_por`, as mesmas do plugin) e
  tickets do Jira (botão de calendário na lista; pela última atualização).
  Fixadas ficam num bloco no topo.
- **Configurações**: engrenagem da janela grande (Ctrl+,). Inclui a página
  Cores: nome de cada cor (ex.: vermelho = Trabalho) e como ela aparece na lista
  (só a faixa, faixa e fundo, só o fundo). Pasta das notas,
  ordem, separar por dia, abrir formatado, notas vazias, limpeza das notas
  antigas, lembretes e o Jira (endereço, e-mail, chave no chaveiro, quadro,
  horas). Grava no mesmo `config.json` do plugin, que relê a cada 5 s.

### Instalar em outra máquina

Copie a pasta para `~/.local/share/noctalia/plugins/notas-rapidas` e rode
`sh instalar.sh`: cria o atalho no menu de apps, o ícone e o serviço D-Bus, e
mostra os comandos para os atalhos de teclado.

### A lateral (Super+N)

O mesmo app, numa coluna estreita: cada aba mostra uma tela de cada vez (a
lista e, ao tocar, o item, com ← voltar; Esc volta e, na lista, esconde). Os
filtros do Jira viram uma lista suspensa e as visões das tarefas, botões.

- É uma **camada** (gtk4-layer-shell, como os painéis do Noctalia): fica presa
  à direita, entre a barra e a dock, por cima das janelas. A borda esquerda é a
  alça de largura (fica salva). Sem a biblioteca, vira uma janela estreita comum.
  Instalar: `sudo apt install gir1.2-gtk4layershell-1.0` (o app se reinicia
  sozinho com ela no `LD_PRELOAD`, que ela exige).
- O app fica **residente** (D-Bus `dev.pedro.Notas`): fechar só esconde, e o
  atalho mostra na hora. Para o D-Bus iniciar o app sozinho, copie
  `~/.local/share/dbus-1/services/dev.pedro.Notas.service`:

  ```ini
  [D-BUS Service]
  Name=dev.pedro.Notas
  Exec=/usr/bin/python3 /CAMINHO/notas-rapidas/app/notas.py --gapplication-service
  ```
- Atalhos (comandos para o seu ambiente): `gapplication action dev.pedro.Notas lateral`
  (mostra/esconde), `... lateral-tarefas`, `... janela` (janela grande),
  `... lateral-aba "'jira'"`, `... lateral-item "'nota:Arquivo.md'"` (também
  `tarefa:ID`, `jira:CHAVE`).

## Formatação (Markdown)

- Barra no editor (inspirada na do Obsidian): negrito, itálico, riscado, código,
  título, lista, lista numerada, lista de tarefas, citação e link. As de trecho
  envolvem a seleção (sem seleção, põem o par e deixam o cursor no meio); as de
  linha põem o marcador no começo da linha do cursor (de novo = tira).
- Atalhos: Ctrl+B negrito, Ctrl+I itálico, Ctrl+K link.
- Como funciona: o Noctalia não conta ao plugin onde está o cursor, então a
  formatação vai pelo teclado com o `ydotool` (formatar.luau). Sem o ydotool, a
  barra não aparece. Os botões devolvem o foco ao texto com Shift+Tab, por isso
  o texto precisa ser o último elemento clicável do painel.

## Exportar e importar

- Exportar: botão de exportar no topo da nota → Markdown, Texto (sem os
  símbolos) ou PDF (precisa do Chrome/Chromium). O painel fecha e abre a janela
  de salvar (zenity). Ver exportar.py e arquivos.luau.
- PDF no app: "PDF" exporta direto com as opções da última vez; o "…" ao lado
  (ou "Exportação avançada (PDF)…" no botão direito da nota) abre a janela
  app/exportar_pdf.py, com prévia ao vivo das primeiras páginas e as opções:
  tema (Claro, Escuro, Sépia, Clássico, Moderno, Nórdico), cor de destaque
  (automática = cor da nota), papel, orientação, margens, tamanho do texto e
  das imagens, capa, sumário, números de página, cabeçalho, legendas numeradas
  e quebra de página por seção. As escolhas ficam em "pdf" no config.json, e o
  PDF exportado pelo painel do Noctalia usa as mesmas. As imagens (anexos/…)
  vão embutidas no PDF.
  Pela linha de comando: `python3 exportar.py --help`.
- Importar: botão de importar na barra de filtros das notas, ou botão direito no
  "+" → "Importar arquivos". Cada .md/.txt vira uma nota com o nome do arquivo.
- No Dolphin: botão direito num .md/.txt → "Importar para as Notas"
  (importar.py, ligado por ~/.local/share/kio/servicemenus/importar-notas.desktop).

## Arquivo ("notas antigas")

Apagar uma nota com texto (ou tarefa com descrição) move para o Arquivo; só
some de vez apagando de lá (um por um ou "Esvaziar"). Itens vazios somem
direto, com "Desfazer" por alguns segundos.

## Tempo: lembretes, repetição, eventos

- Vários lembretes por tarefa: “Tomar remédio às 10h e 12h” (ou no detalhe →
  LEMBRETES). O serviço notifica em cada horário.
- Repetir: todo dia, dias úteis, toda semana, todo mês (“toda segunda 14h”,
  “diariamente”, “dias úteis”…). Concluir pula para a próxima data.
- Evento (botão de calendário no detalhe): sem caixinha de concluir; some das
  pendentes quando o dia passa (fica em Feitas → Eventos passados).
- Tarefas → Agenda: a linha do tempo de hoje, pelo próximo horário de cada uma.

## Notas por dia

Botão de calendário na barra das Notas: agrupa em “Hoje (quarta)”, “Ontem
(terça)”, “Segunda · 26 out”… (pela criação ou pela última edição).

## Planilha de horas (Jira → Horas)

Semana × tickets com as suas horas, meta por dia (⚙: horas por dia da semana,
padrão 8h seg–sex), totais coloridos e progresso da semana; ‹ › troca a
semana; clicar numa célula abre o ticket com aquele dia marcado. No ticket,
“Apontar horas” aceita vários dias de uma vez (um apontamento por dia).

## Mouse

- Botão direito em qualquer cartão (nota, tarefa, ticket, arquivo), na lateral
  e na janela grande, e no “+”: menu com tudo (cor, prazo, prioridade,
  converter, copiar, apontar 30m/1h/2h no Jira…). O Noctalia só abre menus a
  partir de botões, então cada cartão tem um botão invisível por cima
  (`kit.sobreposto`); por isso os cartões têm altura fixa.
- Ícone da barra: clique abre a lateral, direito abre a janela grande, a roda
  troca o que ele mostra (tarefas de hoje · próximo lembrete · horas hoje).
- Lista de tickets: rolar até o fim carrega mais.

## Configurações

Próprias do plugin (engrenagem), salvas em `pluginDataDir()/config.json`
(`~/.local/state/noctalia/plugins/data/pedro/notas-rapidas/`); nada vai para
o config.toml do Noctalia. A chave do Jira é colada lá e vai para o chaveiro.

## Nomes das cores

O botão de etiqueta (🏷) na barra de filtros (ou "CORES" na janela grande)
abre os nomes: vermelho = Trabalho, rosa = Pessoal… Os nomes aparecem nos filtros,
cartões e tarefas, e `#trabalho` na captura rápida aplica a cor.

## Jira (aba 4 · Ctrl+4)

Filtros rápidos (Minha sprint, Atribuídas, Em andamento, Apontei, Reportadas,
Recentes + os de `jira_filtros`), busca, e Enter com uma chave (ARCH-123)
abre o ticket. No ticket: tempo gasto/estimado, cronômetro (a barra mostra o
tempo rodando; parar arredonda e preenche o apontamento), **apontar horas**
(15m…8h ou "1h30", hoje/ontem, comentário; Enter ou Ctrl+Enter aponta),
últimos apontamentos e descrição. Ctrl+R atualiza.

Configuração: Configurações (engrenagem) → Jira: endereço, e-mail e a chave
(API token), que vai para o chaveiro do sistema, nunca para arquivo.
Cloud usa a API v3 com e-mail + chave; Server/DC usa a v2 com Bearer.

## Dados

Tudo na pasta de notas (configurável): cada nota é um `.md` comum (o nome do
arquivo é o título); `.notas.json` guarda cores, fixadas e o índice do
arquivo; `.tarefas.json` as tarefas; `.arquivo/` as notas arquivadas.

## Opções (tela de Configurações)

Aba inicial, densidade, linhas de prévia, estilo da cor, animações e
velocidade, atalhos no rodapé, pasta e ordem das notas, abrir formatado,
concluídas em Hoje, som ao concluir, lembretes (+ antecedência e resumo das
8h), apagar direto notas vazias, confirmar exclusão, limpeza do Arquivo e o
Jira. O cartão da mesa e o ícone da barra têm as suas no Noctalia (são por
instância de widget).

## Arquivos

`home.luau` lateral · `detalhe.luau` detalhe · `workspace.luau` janela grande ·
`mesa.luau` cartão · `servico.luau` lembretes · `launcher*.luau` lançadores ·
`notes.luau` barra · `store.luau` dados · `editor.luau` editores ·
`kit.luau` componentes · `jira.luau` API do Jira · `jira_ui.luau` telas do Jira e planilha · `config.luau` configurações próprias · `ajustes.luau` tela de configurações · `menus.luau` menus de contexto · `anim.luau` animações · `quickadd.luau` linguagem
natural · `datas.luau` · `tema.luau` · `nav.luau` · `voltar-lista.py` (Esc no
detalhe volta para a lista; o Noctalia não deixa plugin capturar o Esc).

Painéis novos ou mudanças em `[[panel]]` só valem reiniciando o Noctalia
(`pkill -x noctalia`; a sessão relança); os `.luau` recarregam sozinhos.
