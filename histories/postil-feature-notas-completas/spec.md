---
id: spec-postil-feature-notas-completas
title: Notas completas no Postil (editor, várias notas, pastas, tabelas, imagens)
status: implementing
created: 2026-12-05
updated: 2026-12-05
---
# Notas completas no Postil

## Problema e Objetivo
A extensão Notas guarda uma única nota em texto simples, e o editor do Core só digita, apaga, move com as setas e cola. O autor usa um app antigo, de outro projeto, com notas completas, e quer o equivalente no Postil, só no visual e na usabilidade, sem compatibilidade de dados. Deu certo quando o autor, no final de tudo, usa o card Notas no dia a dia: várias notas, editor confortável, pastas, tabelas e imagens, sem perder texto.

## Escopo e Não-Objetivos
**Entra (4 fases, sem aprovação intermediária; verificação por print ao integrar):**
1. **Editor (Core):** cursor por clique, seleção (mouse e Shift+setas), copiar/recortar/colar, desfazer/refazer, rolagem acompanhando o cursor, estilo ao vivo do Markdown, barra de ferramentas e Ctrl+B/I/K, Enter continuando listas, Ctrl+Enter alterna checkbox, Ctrl+E. Corrige os bugs já vistos: texto cortado com acento no render e negrito/título sem peso.
2. **Várias notas:** capacidade `files`, lista com busca, criar/renomear/apagar, título grande, cor, fixadas, ordenação, lista ⇄ nota dentro do card.
3. **Organização:** pastas, arrastar para reordenar e mover, arquivo com restaurar, separar por dia.
4. **Mídia:** tabelas (Tab, Enter) e imagens coladas com Ctrl+V.

**Fora:** converter em tarefa, lançador `nt`, busca do GNOME, importar pelo gerenciador de arquivos, cartão na área de trabalho, compatibilidade com o app antigo, IME, sincronização, outros formatos, mudanças em Jira/GitLab além do necessário para o novo contrato.

## Decisões
1. **Notas ficam numa pasta visível**, um `.md` por nota, configurada em `notes_dir` no `config.toml` (sem caminho fixo no código; o exemplo usa `~/Documentos/PostilNotas`). Metadados (cor, fixada, pasta, ordem, criação) em `.postil-notes.json` na mesma pasta, formato próprio. Descartado: sandbox do Postil (ninguém mais lê) e compatibilidade com o app antigo (o autor dispensou).
2. **Capacidade `files`**: funções `files-list/read/write/delete/rename/mkdir` no WIT, com caminhos relativos a uma raiz que o manifesto aponta (`[files] root_config = "notes_dir"`). O host rejeita caminho absoluto, `..`, NUL, barra invertida e escape por link simbólico (canonicaliza o ancestral existente e confere o prefixo). Escrita atômica (temp + rename), limite de 20 MiB por arquivo. Sem a capacidade declarada, erro. Descartado: dar caminho livre à extensão.
3. **Contrato `postil:ext@2.0.0`, `sdk = 2`, congelado em `crates/postil-sdk/wit/ext.wit`** (fonte da verdade, com a semântica nos comentários; manifestos `sdk = 1` são rejeitados com `unsupported sdk 1 (host speaks 2)`). Corte limpo: fixture, Jira e GitLab migram. Só o dono do contrato (autor desta spec) edita `ext.wit` e `postil-sdk`; as frentes pedem mudança, não editam. Descartado: a extensão desenhar ou ler teclado direto.
4. **Divisão Core × extensão:** o Core faz editor, seleção, desfazer, estilo ao vivo, barra de ferramentas, tabelas, arrastar, menu de contexto, atalhos e desenho de imagens. A extensão decide lista, filtros, ordem, pastas, arquivo, nomes de arquivo e metadados. A barra de ferramentas e o desfazer atuam localmente, sem ida e volta.
5. **Imagens:** ao colar, o Core gera `anexos/img-<timestamp>.png`, insere `![](anexos/...)` no cursor e envia `asset-pasted`; a extensão grava. O Core lê imagens pelo mesmo `files` confinado (`Extension::file_reader`, só leitura). Descartado: o Core escrever em disco.
6. **Pastas são virtuais** (só nos metadados), como no original; os `.md` ficam todos na raiz. Apagar nota não vazia move para `.arquivo/`; vazia apaga. Nome do arquivo vem do título, com sufixo numérico se já existe.
7. **Edição externa:** `refresh_secs = 30` relê a pasta; arquivo novo aparece, removido some, alterado recarrega se a nota não está aberta com alterações pendentes. Descartado: observador de arquivos (dependência e complexidade sem ganho na POC).
8. **Estilo ao vivo:** marcadores (`#`, `**`, `` ` ``) esmaecidos e só visíveis na linha do cursor; títulos, negrito, itálico, código, citação, listas, checkbox e links estilizados no próprio editor. O peso da fonte deve ser real: investigar a família usada pelo GPUI e escolher uma que tenha negrito.
9. **Semântica fechada (detalhes além do WIT):**
   - `files-list` é não recursivo, inclui entradas com ponto (`.arquivo`, `anexos` aparecem; arquivos temporários `.postil-tmp` são ocultos). `files-read` devolve `none` se ausente e erro se > 20 MiB. `files-rename` nunca sobrescreve. `files-delete` remove arquivo ou pasta vazia. `files-mkdir` é recursivo e idempotente. `~/` na raiz é expandido pelo host; raiz relativa é erro; a pasta é criada se faltar. Erros são `string`.
   - Notas são só os `*.md` da raiz sem ponto inicial. Reservados: `.postil-notes.json`, `.arquivo/`, `anexos/`.
   - Nome de arquivo: título com `/ \ : * ? " < > |` e controles trocados por `-`, espaços e pontos nas pontas removidos, máx. 100 caracteres, vazio vira `Sem título`, nunca começa com ponto; conflito ganha ` (2)`, ` (3)`…; o mesmo vale em `.arquivo/` e ao restaurar.
   - Metadados: `.md` é gravado primeiro; se a gravação do JSON falhar, a nota está salva e o erro vira texto no card. JSON ilegível é renomeado para `.postil-notes.json.bak`, recomeça com padrões e o card avisa. Metadado de arquivo ausente é descartado na próxima gravação; arquivo sem metadado ganha padrão.
   - Ordenação: `recentes` (modificação, desc), `nome`, `criação`, `manual`; fixadas sempre no topo; escolha salva nos metadados. Dia: criação para `criação`, modificação nos demais, no fuso de `host.utc_offset_secs` (injetado pelo host no `init`).
   - Concorrência: o `update` da extensão é serializado. O Core nunca troca o texto de um editor com edição ainda não enviada; se não há edição pendente e o `source` mudou, substitui (cursor limitado ao novo tamanho, desfazer zerado). A extensão **não recarrega do disco a nota aberta**; o `refresh` só atualiza a lista. Edição externa da nota aberta vale só após reabrir (último a escrever vence, sem detecção por mtime).
   - Nota "vazia" = só espaços em branco; apagar vazia remove de vez, apagar com texto vai para `.arquivo/`. Imagens órfãs ficam (fora da POC limpar).
   - Imagem colada guarda o formato nativo da área de transferência (sem recodificar): `anexos/img-<unix-ms>-<n>.<ext>`.
   - Paleta (ids exatos): `vermelho, laranja, amarelo, verde, azul, roxo, rosa, cinza`.
   - Desempenho: alvo de 500 notas; a lista é montada de cache em memória, e o `refresh` só relê o que mudou (por mtime e tamanho).
10. **Equipe de execução:** o contrato, o host e a migração das extensões antigas vêm primeiro, feitos pelo autor desta spec. Depois, três frentes em paralelo com donos de arquivo: editor (`render/editor`, `render/markdown*`), UI da lista (resto de `postil-app`) e extensão Notas.

## Fatos Verificados
- `noctalia msg screenshot-window --save-to-file --no-annotate --no-copy-to-clipboard --directory /tmp/shots --filename-pattern x` captura a janela focada; confirmar antes que a janela focada é a `postil`. Print atual: card Nota renderiza, mas "Quarto nível" aparece como "Quarto níve", a linha seguinte some e negrito e títulos saem sem peso.
- Do app antigo, só o visual foi lido (README e CSS); nenhuma feature dele é fonte de dados para o Postil.
- Host `files` e contrato `@2.0.0`: `cargo test -p postil-host` passa (27 testes, incluindo `files::*`), clippy limpo. Isso cobre CA-05 e parte de CA-13 (`write_is_atomic`).
- Nenhum teste das frentes de editor, UI e extensão foi executado ainda.

## Critérios de Aceite
- **CA-01** `cargo build`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check` e `cargo test --workspace` saem com 0, e `scripts/build-extensions.sh` também.
- **CA-02** `grep -rniwE 'jira|gitlab|notes' crates/postil-app crates/postil-host` não retorna nada (testes e comentários desses crates também não citam as extensões; `files` e `notes_dir` não casam com `-w`).
- **CA-03 (fase 1, `editor::`)** `mouse_click_places_caret`, `mouse_drag_and_shift_arrows_select`, `copy_cut_paste_roundtrip`, `undo_redo_groups_typing`, `scrolls_to_keep_caret_visible`, `live_style_spans_hide_markers_off_caret_line`, `shortcuts_format_selection`, `enter_continues_lists_and_ctrl_enter_toggles_checkbox`, `ctrl_e_sends_toggle_action`.
- **CA-04** `render::markdown_keeps_multibyte_headings_and_trailing_blocks` (o caso "Quarto nível" + parágrafo seguinte).
- **CA-05 (fase 2, host)** `files::rejects_escape_via_dotdot_absolute_and_symlink`, `files::write_is_atomic`, `files::roundtrip_list_read_rename_delete`, `files::denied_without_capability`, `files::missing_root_config_is_error`.
- **CA-06 (fase 2, `notes::`)** `creates_renames_and_deletes_notes`, `search_ignores_case_and_accents_and_reads_bodies`, `pins_colors_and_sorts`, `list_detail_navigation`, `edits_persist_across_restart`, `external_files_appear_on_refresh`, `title_collision_gets_suffix`.
- **CA-07 (UI, `render::`)** `input_emits_changed_and_submitted`, `card_shortcuts_emit_actions`, `item_click_and_context_menu_emit_events`, `items_drag_emits_dropped_event`.
- **CA-08 (fase 3, `notes::`)** `folders_create_rename_delete`, `dropped_moves_between_folders_and_reorders`, `delete_archives_nonempty_and_restore_works`, `empty_archive_and_delete_forever`, `groups_by_day`.
- **CA-09 (fase 4)** `render::table_format_aligns_columns`, `render::tab_moves_between_cells_and_enter_adds_row`, `render::pasted_image_inserts_reference_and_emits_asset`, `notes::asset_pasted_is_stored_under_attachments`, `render::image_loads_through_file_reader`.
- **CA-10** Jira, GitLab e fixture seguem verdes com `sdk = 2` (testes existentes, atualizados).
- **CA-11 (visual, por print; o implementador julga e cita o arquivo)** fase 1: texto em negrito e título visivelmente mais pesados que o corpo, cursor em barra, seleção destacada, marcadores esmaecidos fora da linha do cursor. Fase 2: lista com barra e tinta coloridas, fixadas no topo, busca e título grande. Fase 3: chips de pasta e separadores de dia. Fase 4: tabela alinhada e imagem renderizada. Teste automático de apoio: `render::bold_weight_changes_glyph_widths`.
- **CA-13 (dados)** `notes::failed_metadata_write_keeps_note`, `notes::corrupt_metadata_is_backed_up`, `notes::lists_500_notes_within_budget` (500 notas geradas, montagem da lista em < 1 s), `files::write_is_atomic` e a regra de não recarregar a nota aberta (`notes::refresh_does_not_reload_open_note`).
- **CA-12 (manual, autor)** uso real após tudo pronto; fora do alcance do implementador.

## Riscos
- **Editor à mão em GPUI** é o maior custo. Mitiga: lógica pura (buffer, seleção, desfazer, tabelas) testada sem GPUI; a fase 1 vai antes de tudo.
- **Perda de dados:** escrita atômica, apagar vai para o arquivo, título duplicado não sobrescreve, nota aberta com alterações pendentes não é recarregada pelo `refresh`.
- **Segurança de `files`:** escape de pasta por `..` ou link simbólico; mitiga: confinamento no host e CA-05. Imagem ou nota enorme: limite de 20 MiB.
- **Desempenho:** muitas notas. Mitiga: cache em memória e `refresh` de 30 s; alvo de 500 notas sem travar a lista (medir com 500 arquivos gerados).
- **Arrastar no GPUI 0.2.2** pode não ter API pronta. Mitiga: construir sobre eventos de mouse como no arrasto de cards já existente.
- **Verificação por print** depende da janela focada ser o Postil; sempre checar antes de capturar, para não capturar outro app.

## Ordem de Construção
- [x] 0. Contrato `@2.0.0` congelado, capacidade `files` no host (CA-05), `Extension::file_reader`, fixture migrada. Falta migrar Jira e GitLab (CA-10), feito pela frente de extensões.
- [ ] 1. Três frentes em paralelo, contrato congelado: **editor** (fases 1 e 4 do editor: CA-03, CA-04, tabelas e imagens do editor de CA-09), **UI** (`input`, `items` ricos com arrastar e menu, `buttons`, atalhos, ligação dos eventos, leitura de imagem: CA-07 e o restante de CA-09), **extensão Notas** (fases 2 e 3 e gravação de anexos: CA-06, CA-08, CA-13) mais migração de Jira e GitLab (CA-10).
- [ ] 2. Integração, prints de cada fase (CA-11), CA-01 e CA-02, revisão independente.

## Questões em Aberto
Nenhuma. O autor delegou os detalhes de design à recomendação e pediu para testar só no fim.

## Estado atual (2026-12-08)
- Implementado e commitado: contrato `@2.0.0`, `files` no host, Jira/GitLab migrados, extensão Notas completa, editor real, kit de UI. Após as correções da revisão independente: `cargo fmt --check`, `cargo build`, `cargo clippy --workspace --all-targets -- -D warnings` e `scripts/build-extensions.sh` saem com 0; `cargo test --workspace`: 133 passam, 0 falham; CA-02 vazio.
- Revisão independente (aceite e código) feita. Corrigidos: perda de texto ao sair da nota ou trocar de nota até 500 ms após digitar (envio pendente antes de qualquer ação), foco perdido ao trocar lista por detalhe, título renomeando a cada tecla, nome de nota novo sobrescrevendo arquivo externo, editor recriado quando aparece aviso, temp file seguindo symlink plantado, enumeração de fontes a cada frame.
- Por print (vistos): lista com cor, fixadas e chips; negrito real; editor com estilo ao vivo e barra de ferramentas; card de erro. **Não vistos:** modo leitura, tabela, imagem, pastas, separação por dia e o resize sem travar (CA-11 parcial, CA-12 manual do autor).
- Conhecido e deixado de fora (baixo): editor e imagens sem virtualização/leitura de imagem na thread de UI, `.md` não UTF-8 vira U+FFFD ao salvar, checkbox em lista numerada, vários limites do code-standards (parâmetros/flags/linhas em alguns módulos do editor).
- Ferramenta de print: `noctalia msg screenshot-window ... --directory <dir>` (só captura a janela focada; rouba o foco do usuário).

## Ao Concluir
Sobrevivem em `docs/`: o WIT `@2.0.0` e as decisões 1, 2, 3 e 5. A pasta `histories/postil-feature-notas-completas/` e os prints em `/tmp/shots` são apagados.
