---
id: spec-postil-feature-paridade-app-antigo
title: Paridade com o app antigo (Tarefas, Jira com escrita e cronômetro, Notas restantes)
status: implementing
created: 2026-12-19
updated: 2026-12-19
---
# Paridade com o app antigo

## Problema e Objetivo
O autor quer no Postil as features do app antigo (GTK/Noctalia, só como referência de comportamento; sem compatibilidade de dados). Faltam: aba **Tarefas** inteira, **apontar horas** e **cronômetro** no Jira (hoje só leitura) e o restante de **Notas**. Deu certo quando o autor, no final, abre o Postil e usa Notas, Tarefas e Jira como usava o antigo. A UI/UX será redesenhada depois; esta spec cobre comportamento, não polimento visual.

## Escopo e Não-Objetivos
**Entra:**
1. **Contrato `postil:ext@3.0.0`** (sdk 3, texto em `crates/postil-sdk/wit/ext.wit`, já escrito) e host: `http-post` com lista de caminhos permitidos, `notify`, `card.refresh-secs`, `card.notice` (toast com ação), `item.checkbox` com evento `item-toggled`, `items-spec.color-style`, `autofocus` reaplicável.
2. **Tarefas** (extensão nova): modelo, visões, prazo, hora, repetição, evento, prioridade, cor, lembretes, linguagem natural, detalhe, desfazer.
3. **Jira**: apontar horas (vários dias, comentário), apontar rápido 30m/1h/2h, cronômetro, testar conexão.
4. **Notas**: filtro por cor, nomes de cor e estilo da cor, soltar nota em nota cria pasta, desfazer em toast, reabrir a última, contagem de palavras, limpeza do arquivo, apagar vazias, abrir formatado, atalhos de busca e atualização.
5. **Editor (Core)**: Ctrl+Shift+X/C, Ctrl+1/2/3, Tab/Shift+Tab em listas, duplo clique na leitura volta a editar, menu da imagem (Abrir, Copiar, Excluir) e "Colar imagem".

**Referência de comportamento do app antigo** (cópia do inventário feito lendo o código): `referencia-notas.md` e `referencia-tarefas-jira.md`, nesta pasta. Onde esta spec diz "como no antigo", vale o que está nesses arquivos (inclui a tabela completa da linguagem natural, as regras de data e os JQL).

**Fora:** exportar e importar (Markdown, texto, PDF), painel lateral, janela grande, ícone na barra, lançadores, busca do GNOME, dock, D-Bus, linha de comando, instalador, vidro, animações, traduções, tela de Configurações (virá no redesenho; por ora só `config.toml`), converter nota em tarefa, cartão da mesa, GitLab.

## Decisões
1. **`http-post(url, headers, body)` é a única escrita.** Regra `[[http]]` ganha `write_paths = ["/rest/api/*/issue/*/worklog"]` (vale por regra, inclusive com `host_config`; https obrigatório): `*` casa exatamente um segmento não vazio, o resto é literal e sensível a maiúsculas; barra final, `//`, query e fragmento não casam. Sem `write_paths` o POST é negado. Corpo ≤ 1 MiB (inclusive); `content-type` (nome sem distinção de caixa, aceita `; charset=...`) tem de ser `application/json`; a autenticação é injetada só pelo host (o guest não pode enviar `Authorization`). Redirect (3xx) é erro e nunca é seguido; timeout de 10 s e resposta ≤ 5 MiB como no GET. Descartado: método HTTP livre (perde a garantia de que o Jira não é alterado por engano). **Reverte** a decisão "Jira somente leitura" a pedido do autor; só o `POST .../worklog` é permitido, nenhum PUT, PATCH ou DELETE.
2. **`notify(title, body)`**, capacidade `notify`: o host executa `notify-send --app-name=Postil -- título corpo` sem shell; título ≤ 200 e corpo ≤ 1000 caracteres, controles removidos. Se `notify-send` falhar, a chamada devolve erro ao guest, que o ignora. Descartado: crate de D-Bus (dependência pesada).
3. **`card.refresh-secs: option<u32>`** sobrepõe o `refresh_secs` do manifesto na próxima espera e vale até um card seguinte dizer outra coisa (card sem o campo volta ao manifesto). O host aceita 1 ou mais (0 vira 1); o mínimo de 30 s do manifesto continua valendo só para `refresh_secs`. Serve ao cronômetro (1 s enquanto roda) e aos lembretes (30 s).
4. **`card.notice`**: cada card que traz um `notice` mostra um toast por 5 s, e um novo substitui o anterior (sem fila). Cards seguintes sem `notice` não o escondem. O botão envia `action(id)`; depois dos 5 s ou de recarregar a extensão, o botão some e o desfazer expirou. Serve a "Desfazer" em Notas e Tarefas e ao resultado do apontamento.
5. **`item.checkbox`**: clicar na caixa envia só `item-toggled(id)` (não `item-clicked`); a caixa não inicia arrasto. `checkbox.color` pinta a caixa (prioridade em Tarefas); `item.color` segue pintando a faixa e o fundo da linha.
6. **`items-spec.color-style`**: `bar` (faixa), `both` (faixa e fundo), `fill` (fundo). Em Notas vem de `color_style` no `config.toml`; valor inválido vira `bar`.
7. **Autofocus** vale quando o campo aparece e quando passa de `false` para `true`. Para Ctrl+F, a extensão devolve `autofocus: true` só no card que responde a `focus-search` e `false` nos seguintes. Soltar uma linha no meio de outra envia `dropped{position: onto, target: id da linha}` (mudança em relação a 2.0.0, onde `onto` só mirava botões).
8. **Tarefas guardam em `storage`** (`tasks.json`, formato próprio, escrita atômica). Todo cálculo de data recebe `Local{now, offset}`, para testar com data fixa; o `offset` vem do `init` e não muda enquanto o app roda (sem horário de verão no Brasil; aceito). **Lembretes só disparam com o Postil aberto**, porque a extensão só roda enquanto o app roda. Regras: só tarefa pendente e com hora (campo `hora` ou `lembretes`); disparo quando `agora ≥ horário − reminder_lead_minutes` e `agora − horário < 6 h`; chave de dedupe `id@AAAA-MM-DD HH:MM` com o horário do lembrete (sem a antecedência), em `reminders.json`, podada após 2 dias; ao abrir, os lembretes atrasados dentro da janela disparam uma vez; se `notify` falhar a chave não é gravada (tenta de novo no próximo ciclo). `morning_summary`: uma vez por dia local, a partir das 08:00, só notifica se houver tarefas para hoje, mas marca o dia mesmo assim.
9. **Cronômetro**: estado em `timer.json` (`key`, `summary`, `start` em segundos Unix); conta tempo de relógio, inclusive com o app fechado; relógio que anda para trás dá 0. Um por vez: iniciar com outro rodando é recusado com aviso. Parar apaga `timer.json`, arredonda para cima ao passo `round_minutes` (1, 5, 15 ou 30; padrão 5; zero vira um passo) e abre o formulário de apontar já preenchido; cancelar o formulário descarta o tempo. `timer.json` ilegível é ignorado e apagado. Apontar nunca acontece sem clique no botão "Apontar".
10. **Apontamento**: a duração vale **por dia**; o usuário marca dias de segunda a sexta da semana exibida (hoje e passados; futuros desabilitados). Um `POST` por dia, em sequência. `started` = `agora − duração` se for hoje (nunca no futuro), senão 09:00 no `offset` do `init`, formato `AAAA-MM-DDTHH:MM:SS.000±hhmm`. Comentário opcional (documento ADF na API v3). Duração aceita `1h30`, `1h 30m`, `1.5h`, `1,5h`, `90m`, `90`, `1:30`, `2d` (= 16 h). O formulário é limpo antes de enviar, então um segundo clique não duplica; os dias que falharam continuam marcados e os que deram certo saem da seleção, para repetir só os que faltam. O `notice` diz "Apontado Xh × N dias em CHAVE" ou "N falharam: …", com a mensagem tirada de `errorMessages` do Jira e cortada em 200 caracteres (nunca o corpo bruto).
11. **Tarefas** seguem o comportamento do código antigo, descrito em `referencia-tarefas-jira.md` (o código original fica em `/tmp/pold/Postil-main/plugin/` durante a construção, para tirar dúvidas): prioridades P1–P4 (4 = sem prioridade), 8 cores, repetição `diario|uteis|semanal|mensal`, `evento`, data efetiva (repetida atrasada volta para hoje), concluir repetida pula para a próxima data, visões Hoje, Agenda, Em breve, Todas, Concluídas, linguagem natural em português (todas as palavras do código antigo). Config: `reminder_lead_minutes` (0), `morning_summary` (true), `completed_in_today` (true).
12. **Divisão de arquivos entre frentes**: contrato, host e migração mecânica dos literais de `Card`, `Item` e `ItemsSpec` em todos os crates, GitLab incluído, feitos antes de tudo pelo agente principal (o autor desta spec); depois quatro frentes em paralelo: UI e editor (`crates/postil-app/**`), Notas (`extensions/notes/**`), Tarefas (`extensions/tasks/**`, `scripts/build-extensions.sh`), Jira (`extensions/jira/**`). Nenhuma edita `ext.wit`, `postil-sdk` ou `postil-host`; pedem mudança.
13. **Verificação**: o autor valida o visual; ninguém abre o app nem tira print. Os agentes rodam só testes e clippy do próprio crate; o gate completo roda uma vez no fim.

## Fatos Verificados
- `notify-send` e `gdbus` existem em `/usr/bin`.
- `crates/postil-host/src/worker.rs` usa `recv_timeout(refresh_secs)`; `MIN_REFRESH_SECS = 30` em `manifest.rs`; `SDK_VERSION = 2`.
- `crates/postil-app/src/render/rowdrag.rs` já envia `onto` para o meio da linha.
- O app antigo escreve no Jira só com `POST /rest/api/{3|2}/issue/{chave}/worklog`; não há PUT, PATCH ou DELETE.
- O WIT `@3.0.0` já está em `crates/postil-sdk/wit/ext.wit`; o host (`http-post`, `notify`, `refresh-secs`) está editado mas ainda não compilado.

## Critérios de Aceite
- **CA-01** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `scripts/build-extensions.sh` e `cargo test --workspace` (nessa ordem) saem com 0, e `! grep -rniwE 'jira|gitlab|notes|tasks' crates/postil-app crates/postil-host` sai com 0.
- **CA-02 (host)** `http::post_denied_without_write_paths`, `http::post_allows_only_matching_path` (cobre `policy::write_paths_match_whole_segments_only`), `http::post_rejects_non_json_and_oversize_body`, `http::post_with_charset_content_type_is_accepted`, `http::post_redirect_is_error`, `http::post_works_with_host_config_rule`, `manifest::rejects_sdk_2`, `manifest::accepts_sdk_3_with_notify_and_write_paths`, `manifest::rejects_bad_write_paths`, `notify::passes_text_verbatim_and_caps_length`, `notify::denied_without_capability`, `worker::card_refresh_secs_overrides_manifest`, `worker::card_without_refresh_secs_returns_to_manifest`.
- **CA-03 (UI, `render::`)** `checkbox_click_sends_item_toggled_not_clicked`, `notice_shows_and_action_sends_action`, `notice_is_replaced_by_newer`, `color_style_changes_row_tint`, `autofocus_flip_focuses_input`, `drop_in_row_middle_sends_onto_with_row_id`, `editor::shortcut_strike_code_and_headings`, `editor::tab_and_shift_tab_indent_list_items`, `markdown_view::double_click_sends_toggle`, `images::menu_delete_removes_line_keeps_file`, `images::open_path_stays_inside_files_root`.
- **CA-04 (Tarefas, `tasks::`)** `quickadd_matches_old_examples` (inclui "Academia toda segunda 7h", "Ligar pro João amanhã 15h p1 #vermelho", `25h` não é hora, "às 9", "dia 15", "dd/mm", "em 3 dias", "fim de semana", "próxima semana", e a tabela inteira de `referencia-tarefas-jira.md` §6), `effective_date_pulls_overdue_repeat_to_today`, `repeat_next_occurrence_daily_weekdays_weekly_monthly`, `monthly_day_31_skips_short_months`, `completing_repeat_moves_to_next_date`, `views_today_agenda_soon_all_done`, `past_event_without_repeat_leaves_pending`, `reminder_fires_once_inside_window`, `overdue_reminders_fire_once_on_start`, `reminder_key_ignores_lead`, `completed_or_dateless_tasks_have_no_reminder`, `failed_notify_is_retried`, `reminder_respects_lead_minutes`, `morning_summary_once_per_day_after_8`, `undo_complete_restores_state`, `ordering_by_date_time_priority_created`, `checkbox_toggle_completes`.
- **CA-05 (Jira, `jira::`)** `duration_parser_accepts_all_forms`, `worklog_posts_one_per_day_with_started`, `started_today_is_never_in_the_future`, `worklog_adf_comment_v3_plain_v2`, `quick_log_posts_once`, `second_click_does_not_duplicate`, `retry_posts_only_failed_days`, `timer_stop_rounds_up_to_step`, `timer_stop_zero_is_one_step`, `second_start_is_refused`, `timer_state_survives_restart`, `corrupt_timer_file_is_ignored`, `timer_card_refreshes_every_second_only_while_running`, `partial_failure_reports_count`, `notice_never_contains_response_body`, `only_worklog_post_exists` (teste exaustivo: a única requisição de escrita possível é `POST .../worklog`), `test_connection_reads_myself`. Nenhum teste chama a rede.
- **CA-06 (Notas, `notes::`)** `filters_by_color`, `color_names_and_style_from_config`, `drop_onto_note_creates_folder_with_both`, `drop_folder_name_gets_suffix_on_conflict`, `delete_and_move_offer_undo`, `reopens_last_note`, `word_count_line`, `archive_cleanup_removes_old_items_once_a_day` (`archive_cleanup_days = 0` nunca limpa), `empty_note_delete_policy`, `open_formatted_option`, `ctrl_f_focuses_search_once`.
- **CA-07 (manual, autor; fora do alcance dos agentes)** checklist: Notas (filtrar por cor, soltar nota em nota, desfazer, atalhos novos do editor, menu da imagem); Tarefas (capturar "amanhã 15h p1", concluir pela caixa, repetida pula a data, lembrete chega por notificação); Jira (apontar 1h em um dia, apontar vários dias, cronômetro iniciar e parar, testar conexão). O `POST` real no Jira só o autor testa, com a key dele.

## Riscos
- **Escrever no Jira por engano.** Mitiga: `write_paths` no host (CA-02), um único `POST`, só por clique em "Apontar", teste exaustivo (CA-05), e nenhum agente faz chamada de rede real de escrita.
- **Tarefas é um produto inteiro** com muitas regras de data. Mitiga: port do código antigo com testes de data fixa e `Local` injetado.
- **Lembretes com o app fechado não disparam.** Aceito na POC; vira requisito se o autor quiser serviço residente.
- **Cronômetro com refresh de 1 s** custa CPU. Mitiga: 1 s só enquanto roda; senão volta ao intervalo normal.
- **Quatro frentes no mesmo `target`** disputam o lock do cargo. Mitiga: cada uma roda só o próprio crate.

## Ordem de Construção
- [x] 0. Contrato `@3.0.0`, `sdk = 3`, host (`http-post`, `notify`, `refresh-secs`, `notice`), migração mecânica de fixture, Notas, Jira e GitLab (autor desta spec). CA-02.
- [x] 1. Quatro frentes em paralelo: UI e editor (CA-03), Tarefas (CA-04), Jira (CA-05), Notas (CA-06).
- [x] 2. Integração: CA-01, revisão independente, correções.

## Estado atual (2026-12-19)
- CA-01 a CA-06 verificados por comando (revisão independente rodou o gate; depois das correções o gate completo saiu limpo: fmt, clippy, `build-extensions.sh`, grep e `cargo test --workspace` com 324 testes, 0 falhas). Falta só o **CA-07** (validação visual e uso real, do autor).
- A revisão independente não achou nada crítico ou alto; a escrita no Jira ficou provada restrita a `POST .../worklog`. Corrigidos: `notify-send` com código de saída ignorado, menu da imagem com intervalo velho, cópia de imagem em `/tmp` previsível, Reload sem limpar o toast, seleção no Tab, soltar nota em nota inalcançável com os padrões, limpeza do arquivo usando mtime, retry de apontamento após erro de transporte, `base_url` com caminho.
- Deixado de fora (baixo): apagar nota vazia sem desfazer, `Store::save` clona a lista a cada tecla, testes acima de 300 linhas (jira `worklog.rs`, `common/mod.rs`, notes `parity.rs`), `color_style_changes_row_tint` só testa a função pura `row_look`.
- Conhecido: Jira Server com caminho em `base_url` não apontam horas (só Cloud). Parar o cronômetro no fim de semana deixa hoje selecionado sem chip.

## Questões em Aberto
Nenhuma. O autor delegou os detalhes de design à recomendação.

## Ao Concluir
Cria-se `docs/` com o WIT `@3.0.0` e as decisões 1, 3, 4 e 8 a 10. `/tmp/pold` é apagado; esta pasta mantém só `referencia-*.md` até o autor aprovar a validação visual, e depois é apagada.
