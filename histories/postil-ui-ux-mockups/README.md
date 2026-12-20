# Postil — mockups de UI/UX

Exploração visual, sem código. Catorze telas em SVG (1440×900), tema escuro sólido, desenhadas só com o que o GPUI faz sem esforço: retângulos arredondados, bordas de 1px, preenchimentos sólidos, texto e ícones de linha.

| Arquivo | Tela |
|---|---|
| `01-hub-dark.svg` | Hub: canvas com Notas, Tarefas, Jira, Horas da semana e GitLab, tooltip da pesquisa e toast |
| `03-notas.svg` | Notas expandido: lista (fixadas, pastas, cores, dias) + editor com Markdown ao vivo e menu de contexto |
| `04-tarefas.svg` | Tarefas expandido: quick-add com prévia, grupos, painel de detalhe e toast "Desfazer" |
| `05-jira.svg` | Jira expandido: filtros, lista, detalhe da issue, timer e formulário "Apontar horas" |
| `06-timesheet.svg` | Jira · Horas: semana com barras por dia contra a meta, total por issue e apontamentos do dia |
| `07-command-palette.svg` | Paleta de comandos (Ctrl+Shift+P ou `/`) sobre o hub |
| `08-onboarding.svg` | Primeira execução com presets e painel de extensões, sobre papel de parede; sem logo e sem perfil |
| `09-hub-vazio.svg` | Produto recém-aberto: canvas vazio com o guia de início |
| `10-configuracoes-extensoes.svg` | Configurações › Extensões: uma linha por extensão com status e interruptor |
| `11-notas-com-painel-lateral.svg` | Notas com o painel lateral esquerdo da extensão (árvore de pastas, contagens, pontos de status) |
| `12-configuracoes-extensao-jira.svg` | Configurações › Jira: Conta, Horas e Filtros |
| `13-configuracoes-geral.svg` | Configurações › Geral: Interface, Canvas e Notificações |
| `14-organizar.svg` | Hub com "Organizar canvas" ligado: guias da grade, um card sendo arrastado e outro redimensionado, pílula "Concluir" |
| `14b-organizar-vazio-slot.svg` | Mesmo modo, com o card de Horas removido: o espaço liberado é só grade, com uma célula sob o cursor |

O `02` (variante glass) foi removido; a numeração ficou com o buraco de propósito.

Fontes: `Inter` e `JetBrains Mono`. Nenhuma das duas está instalada nesta máquina, então os SVGs caem em `Adwaita Sans` (derivada da Inter) e `Adwaita Mono`; o app deveria embutir as fontes.

## Decisões registradas

- **Tema escuro sólido.** Sem glass, sem translucidez nos cards, sem papel de parede no hub. O papel de parede existe só na tela de primeira execução (`08`).
- **Sem rail.** Não existe barra lateral fixa de ícones. Por padrão o Postil é a linha de topo + canvas de cards.
- **Linha de topo como no Tern.** Não é uma faixa: mesmo fundo do canvas, sem borda. O canto esquerdo fica vazio; a única coisa que aparece ali é o botão de mostrar/ocultar painel, e só quando a extensão ativa tem painel lateral. O meio é área de arrastar e mostra o caminho (`Hub › Notas`) só com um card expandido. À direita, ícones finos e compactos: pesquisar, configurações, sino (bolinha de não lidas) e os controles da janela.
- **Sem perfil de usuário por enquanto.** Nenhum avatar, nome ou logo no canto superior esquerdo, em nenhuma tela. Perfil fica para o futuro.
- **Onboarding sem logo nem perfil.** O `08` não mostra marca no canto nem nada de usuário, e perdeu a faixa "Aparência" (não há mais variante para escolher).
- **Sem workspaces, sem "+ Card", sem busca central.** `/` ou Ctrl+Shift+P abre a paleta; a dica aparece no tooltip (`01`).
- **Cards só entram por Configurações › Extensões.** Ativar a extensão coloca o card no canvas; o hub nasce vazio (`09`).
- **Painel lateral só por extensão.** Recolhível, com cabeçalho, árvore/lista, contagens e pontos de status (`11`).
- **Configurações é um diálogo no estilo do Tern.** Modal centralizado sobre o app escurecido, navegação à esquerda e página à direita (`10`, `12`, `13`).
- **Acento laranja `#F59A52`**, só para ação e foco.

## Tokens

### Cores

| Token | Valor | Uso |
|---|---|---|
| `bg.app` | `#0A0A0C` | fundo da janela, do canvas e da linha de topo |
| `bg.card` | `#121215` | cards, painéis, diálogo de Configurações |
| `bg.nav` | `#0E0E11` | coluna de navegação do diálogo |
| `bg.input` | branco 3% | inputs, toolbar do editor, blocos de linhas das Configurações |
| `bg.field` | preto 28% | campo de texto e trilho do segmentado dentro de um bloco |
| `bg.popover` | `#1B1B20` | menus, toasts, tooltip, paleta de comandos |
| `backdrop` | `rgba(4,4,6,0.62)` | escurecimento atrás do diálogo e da paleta |
| `state.hover` | branco 4% | linha sob o cursor |
| `state.selected` | branco 7% | linha selecionada, ícone ativo do topo, dropdown |
| `state.active` | branco 10% | chip ativo, botão sólido, item de navegação e segmento ativos |
| `border` | branco 8% | contorno de cards, inputs, chips, blocos |
| `border.strong` | branco 14% | chips ativos, popovers, diálogo |
| `divider` | branco 5% | linhas internas |
| `text.1` | `#EDEDF0` | títulos e conteúdo |
| `text.2` | `#A9A9B2` | rótulos, texto secundário, ícones do topo |
| `text.3` | `#7C7C87` | metadados, descrições, placeholders |
| `text.4` | `#55555F` | contadores, marcadores de Markdown, dicas |
| `accent` | `#F59A52` | botão primário, cursor, foco, timer, "Desfazer", links, interruptor ligado |
| `accent.on` | `#1B1008` | texto sobre o acento |
| `accent.soft` | acento 10–16% (borda 30–45%) | banner do timer, itens realçados |
| `ok` / `warn` / `err` / `info` | `#5BC98C` / `#E9C046` / `#F0616D` / `#5B9DF5` | estados (pronta/conectado, falta configurar, erro) |

### Cores de dados

| Grupo | Valores |
|---|---|
| Notas (8) | vermelho `#F0616D` · laranja `#F08A4B` · amarelo `#E9C046` · verde `#5BC98C` · azul `#5B9DF5` · roxo `#A48BF7` · rosa `#EE7FB8` · cinza `#8C8C98` |
| Prioridade | P1 `#F0616D` · P2 `#F2A03D` · P3 `#5B9DF5` · P4 `#7C7C87` |
| Prazo | atrasada `#F0616D` · hoje `#5BC98C` · amanhã `#F2A03D` · semana `#A48BF7` |
| Status Jira | a fazer: neutro (branco 7%, `text.2`) · em andamento `#5B9DF5` · concluído `#5BC98C` |

Badges e chips coloridos usam a cor a 14–16% no fundo e a cor cheia no texto.

### Raios, espaçamento, tipografia, ícones

| Grupo | Valores |
|---|---|
| Raios | 5 badges e teclas · 7 chips, botões de ícone, controles das Configurações · 8 inputs, botões, linhas · 10 menus, toasts, blocos de linhas · 12 cards · 14 paleta e diálogo |
| Espaçamento | 2 · 4 · 6 · 8 · 12 · 16 · 20 · 24 · 32 |
| Ícones | linha, estilo lucide · 16 padrão (traço ~1,3px) · 14 no topo e 13 na navegação (traço ~1px) · 14 em botões · 12 em metadados |
| Interruptor | 30×18, raio total; ligado = acento, desligado = branco 10% |

| Estilo | Tamanho / peso | Uso |
|---|---|---|
| display | 34 / 600 | boas-vindas |
| título grande | 26 / 600 | título da nota, métrica principal |
| título | 19–22 / 600 | título de issue, de tarefa e de página, valor de métrica |
| subtítulo | 17–19 / 600 | cabeçalhos de Markdown, título de painel |
| corpo | 13 / 400 (500 em títulos de linha, 600 em título de card) | padrão |
| editor | 14 / 400, entrelinha 25 | texto da nota |
| pequeno | 12 / 400 (500 em chip ativo) | subtítulos, chips, botões, controles, caminho no topo |
| legenda | 11 / 400 · 11 / 600 maiúsculas +0,06em | metadados · rótulos de seção dos cards |
| mono | 11–13 | chaves (POST-142), timer, versões, horários, valores de campo |

Os mockups usam meios-pontos em alguns lugares (11,5 / 12,5 / 13,5); na implementação, arredondar para a escala acima.

## Regras de layout

- Linha de topo: 34px, sem fundo próprio e sem borda. Canto esquerdo vazio; com painel lateral, o botão do painel (24px) fica a 12px da borda. Ícones da direita de 14px a cada 26px (pesquisar, configurações, sino), folga de 40px e controles da janela a cada 24px. Ícone ativo ganha um fundo de 24px com raio 6.
- Canvas: começa a 46px do topo; 12 colunas de 106px, calha de 12px, margem de 18px; linhas de 65px com a mesma calha (11 linhas).
- Tamanhos usados: 4×7 (460×527) para Notas, Tarefas e Jira; 3×4 (342×296) para Horas; 5×4 (578×296) para GitLab. O que sobra do canvas fica vazio.
- Card: cabeçalho de 40px (ícone 16, título 13/600, subtítulo `text.3`, ações à direita), divisória de 1px, corpo com 12px de respiro (16px em conteúdo livre).
- Ordem dentro do card: banner (se houver) → input → chips → lista. A mesma ordem vale no card pequeno e no expandido.
- Linhas: 36px (uma linha), 44–48px (duas linhas no hub), 48–50px (duas linhas no expandido). Rótulo de seção com 20px acima e 8px abaixo.
- Controles: chips 24px com 6px entre eles; inputs 32px; botões 28px; botão de ação do formulário 40px; toast 40px no canto inferior direito.
- Card expandido: ocupa a área do canvas (1404×835), com lista de 380–540px à esquerda e detalhe no restante, separados por 1px.
- Painel lateral de extensão: 244px, mesmo fundo do app, borda direita de 1px; cabeçalho de 40px, linhas de 28px, recuo de 16px por nível, contagem à direita e ponto de 6px para status.

### Modo "Organizar canvas" (`14`, `14b`)

- Guias: uma faixa por coluna (106px) e uma por linha (65px), cada uma em branco 2,5%; onde se cruzam (a célula) somam ~5%. As calhas ficam em `bg.app`. Só aparecem com o modo ligado.
- Card em repouso: contorno tracejado de 1px em `accent` (traço 4, vão 3, raio 12) no lugar da borda; conteúdo a 50% de opacidade e sem interação; as ações do cabeçalho somem e dão lugar a um ícone de arrasto (16px, `text.2`) a 13px da borda direita. O cabeçalho inteiro (40px) é a área de arrastar.
- Alça de redimensionar: quadrado de 12×12 (10 de `accent` + 2px de borda em `bg.app`), raio 3, encostado a 1px do canto inferior direito, por dentro do card.
- Arrastando: o card segue o cursor com opacidade total, contorno sólido de 1px em `accent` e cabeçalho com `accent` a 10%; a origem volta a ser grade vazia. As células de destino ganham `accent` a 12% (raio 6) e um contorno sólido de 1px em `accent` com o tamanho do card (raio 12).
- Redimensionando: o card já assume o tamanho encaixado, com contorno sólido em `accent`; o tamanho anterior fica como contorno tracejado em `border.strong`. A dica de tamanho (`4 × 6`, colunas × linhas, mono 12/500) é um rótulo de 54×24, raio 7, em `bg.popover`, 10px abaixo da alça.
- Pílula: 344×40, raio total, `bg.popover` com borda `border.strong`, centralizada a 24px da base da janela. Conteúdo: ícone 14 em `accent`, "Organizar canvas" 12,5/500, divisória, tecla `Esc` + "para sair" em `text.3`, botão "Concluir" de 76×28 em `accent` com raio total, a 6px da borda.
- Espaço liberado: nenhum placeholder, contorno ou "+". É grade igual ao resto do canvas vazio; a célula sob o cursor ganha branco 5% e borda `border.strong` (raio 6).
- Linha de topo sem mudança (pesquisar, configurações, sino, janela); nenhum ícone ativo.

### Diálogo de Configurações

- Modal de 1000×720 centralizado, raio 14, borda `border.strong`, sobre o `backdrop`.
- Coluna de navegação de 216px: título com ícone, campo "Buscar configurações" (28px), grupos com rótulo pequeno em `text.3` (App, Extensões, Sistema), itens de 26px com ícone de 13px, item ativo em `state.active` com borda. Rodapé com a versão e o link `settings.toml`.
- O grupo "Extensões" da navegação lista as extensões instaladas; cada uma tem a sua página (`12`). "Configurar" em `10` leva para lá.
- Página: 56px de margem lateral, título 20/600, ícone de olho e fechar no canto. Cada seção tem um rótulo 12,5/600 e um bloco de superfície (`bg.input`, raio 10, borda de 1px).
- Linha do bloco: 48px (54px com ícone de extensão), divisória de 1px; à esquerda rótulo 12,5/500 e descrição 11,5 em `text.3`; à direita o controle, a 14px da borda.
- Controles (todos com 26px de altura e raio 7): dropdown (fundo `state.selected`, seta), segmentado (trilho `bg.field`, segmento ativo em `state.active`), interruptor, campo de texto (`bg.field`, valor em mono, ícone opcional), botão com borda, status (ponto + texto).

## O que foge do conjunto atual de componentes

- Painel lateral de extensão (`11`): pede um contrato novo no SDK (árvore com recuo, contagem, ponto de status, item selecionado).
- Diálogo de Configurações e tooltip (`10`, `12`, `13`, `01`): telas e controles do Core, não de cards.
- Realce colorido dos trechos reconhecidos dentro do input do quick-add (`04`). A linha de prévia logo abaixo já cobre a função.
- Barras verticais por dia no timesheet (`01`, `06`): um retângulo com altura proporcional sobre um trilho.
- Card expandido em dois painéis lado a lado (`03`–`06`, `11`).
- Submenu no menu de contexto ("Mover para pasta ›", `03`).

"Calendário" e "Pomodoro" em `10` são exemplos inventados para preencher a lista de disponíveis.

### Primitivos que o SDK precisaria para as páginas de configuração

A página de uma extensão (`12`) é desenhada pelo Core a partir de um schema declarativo que a extensão devolve; a extensão não desenha nada.

| Primitivo | Para quê |
|---|---|
| `section { label, fields[] }` | agrupar linhas em blocos ("Conta", "Horas", "Filtros") |
| campo `text { key, label, description, placeholder, validação }` | URL do site, e-mail, meta diária |
| campo `secret { key, label, description }` | token: o Core guarda no cofre do sistema, mostra mascarado e nunca grava no `settings.toml` |
| campo `toggle { key, default }` | cronômetro ligado/desligado |
| campo `select { key, options[] }` | filtro inicial |
| campo `segmented { key, options[] }` | arredondar cronômetro 1/5/15/30, intervalo de atualização |
| campo `multiselect { key, options[] }` | filtros visíveis ("8 de 10", botão "Escolher") |
| `action { id, label }` com retorno `{ ok, message }` | "Testar conexão" e a linha de resultado ("Conectado como Hay · 212 ms") |
| `status { state: ready \| needs_config \| error, message }` | ponto e texto na lista de extensões (`10`) e no título da página |
| leitura e aviso de mudança (`config.get`, evento `config_changed`) | a extensão reagir sem reiniciar |
| metadados no manifesto (nome, ícone, descrição, versão) | linha da extensão em `10` e item na navegação |

## Decisões para confirmar

1. **Página por extensão na navegação.** Cada extensão instalada ganha um item no grupo "Extensões" do diálogo. *Recomendo assim*; a alternativa é abrir a configuração dentro da linha em `10`.
2. **Organizar canvas.** Interruptor em Geral › Canvas (`13`); o modo ligado está em `14` e `14b`. *Recomendo também um comando na paleta.* A confirmar no modo: conteúdo dos cards a 50% e inerte; o card redimensiona ao vivo para o tamanho encaixado; o sino continua no topo.
3. **Primeira abertura.** `09` (hub vazio com guia) e `08` (presets) respondem ao mesmo momento. *Recomendo `09` como padrão.*
4. **Card expandido.** Dois painéis (lista + detalhe) ocupando o canvas, Esc para voltar e o caminho no topo. *Recomendo.*
5. **Densidade.** 36/44px e corpo de 13px como "Confortável"; "Compacta" seria 32/40px e 12px. *Recomendo Confortável como padrão.*
6. **Primitivos novos nos cards.** Barras verticais do timesheet e realce inline no quick-add. *Recomendo as barras agora e o realce depois.*
