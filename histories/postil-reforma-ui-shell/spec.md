---
id: spec-postil-reforma-ui-shell
title: Reforma da UI do Postil (shell, Configurações, extensões ativáveis, painel lateral)
status: implementing
created: 2026-12-19
updated: 2026-12-19
---
# Reforma da UI do Postil

## Problema e Objetivo
O Postil hoje abre direto com todas as extensões da pasta e uma UI provisória. O autor aprovou mockups (`histories/postil-ui-ux-mockups/`: SVGs `01`, `03`–`13` e `README.md` com tokens e regras de layout) e quer o app com essa cara e esse fluxo: nasce como **canvas em branco**, as extensões se **ativam em Configurações** e só então o card aparece para o autor organizar. Deu certo quando o autor abre o Postil vazio, ativa Notas, Tarefas e Jira em Configurações, arruma os cards, usa a paleta (Ctrl+Shift+P), e o resultado se parece com os mockups. A validação visual é do autor.

## Escopo e Não-Objetivos
**Entra (5 fases; o autor valida cada uma):**
1. **Shell:** módulo de tokens, janela com decoração própria, linha de topo, componentes base do Core (interruptor, segmentado, dropdown, campo de texto de uma linha, tooltip, modal, scrollbar).
2. **Configurações:** diálogo (`10`, `12`, `13`), estado ativo das extensões, schema de configuração no SDK, gravação em `config.toml` e no cofre, presets.
3. **Canvas vazio, organizar e paleta:** `09`, modo Organizar, paleta Ctrl+Shift+P e `/` (`07`).
4. **Painel lateral de extensão** (`11`): árvore; Notas usa para pastas.
5. **Acabamento:** card expandido em dois painéis (`03`–`06`), barras do timesheet, densidade.

**Fora:** perfil de usuário, notificações (só o ícone, inerte), glass e papel de parede no hub, abas de workspace, "+ Card", busca central, loja de extensões, ícone de extensão de terceiros, embutir fontes de terceiros (fonte do sistema por ora; ícones: conjunto mínimo de linha desenhado à mão e embutido), realce colorido no input de Tarefas, Windows e macOS, o onboarding `08` como tela separada (vira os presets da Decisão 8).

## Decisões
1. **GPUI 0.3.0 puro**, já atualizado (`gpui_platform` com `wayland` e `x11`; patch do `xattr` removido). Sem `gpui-component`.
2. **Decoração do cliente** (`WindowDecorations::Client`): linha de topo própria; mover por `start_window_move`; duplo clique na área de arrastar alterna maximizar; botões chamam `minimize_window`, `zoom_window`, `remove_window` (maximizar já maximizada restaura); bordas de 6 px com cursor chamam `start_window_resize`; tamanho mínimo 960×600; sem sombra (flat). Alvo Linux, Wayland e X11. Descartado: decoração do servidor (o autor quer o visual do Tern).
3. **Controles à mão** sobre `div`, `deferred(anchored())`, `ScrollHandle` e `EntityInputHandler` (base `examples/input.rs`). Modal: `deferred` + `occlude` + backdrop; Esc e clique fora fecham; foco restaurado.
4. **Contrato `postil:ext@4.0.0`, `sdk = 4`, corte limpo.** Extensão `sdk 3` instalada não carrega: aparece em Configurações como "incompatível (sdk 3)". Forma (a fonte final é `ext.wit`, escrito na fase 0 antes de qualquer frente):
   - novo export `settings: func() -> settings-spec` com `settings-spec{status: option<status>, sections: list<section>}`, `section{label, fields: list<setting>}`, `setting{key, label, description, kind, default: option<string>}`, `kind: variant{text{placeholder: string}, secret, toggle, select{options}, segmented{options}, multiselect{options}, action{id, label}}`, `option{value, label}`, `status{state: ready|needs-config|error, message}`. O host chama `settings` após `init` e após cada `settings-changed`. Tipo desconhecido não existe (enum fechado). Multiselect guarda valores separados por vírgula.
   - eventos novos: `settings-changed(list<field>)` (config completa, sem segredos), `settings-action(string)` (resposta na `card.notice`, mostrada na linha da ação), `resized(size-class: compact|expanded)`, `node-clicked(string)`, `node-toggled(string)`.
   - `card.side-panel: option<side-panel{title, nodes}>`, `node{id, label, depth (0 = raiz), count: option<u32>, dot: option<palette id>, selected, expanded}` (um selecionado; o Core nunca muda `expanded`, só avisa).
   - componente `bars(bars-spec{bars, goal: option<f32>})`, `bar{label, value: f32, caption: option<string>, color: option<palette id>, highlight}`; altura proporcional a `max(goal, maior valor)`.
   - manifesto: `description` e `version` obrigatórios, `icon` = nome do conjunto embutido (padrão `puzzle`).
5. **Configuração:** campos não secretos vão para o `config.toml` do diretório da extensão, regravados com `toml_edit` (comentários e ordem preservados; chaves desconhecidas intactas); valor só é gravado ao confirmar (Enter ou perda de foco; toggle, select e segmented na hora); depois o host envia `settings-changed` **sem recarregar** a extensão. Segredos ficam no cofre (serviço `postil`, conta `<extensão>/<key>`, o `KeyringSecrets` atual), nunca em arquivo; a UI mostra "••••••••", "Substituir" e "Limpar"; sem cofre disponível o campo fica desabilitado com aviso. Desativar não apaga segredos.
6. **Estado:** `extensions.toml` (config do app) com `active = [ids]`; o layout continua em `layout.toml`. Primeira execução: se `extensions.toml` não existe e há `layout.toml`, `active` vira os ids que já têm card; senão vazio. Ativar carrega a extensão e cria o card no primeiro espaço livre (tamanho padrão 4×7 células; o manifesto não tem campo de tamanho); sem espaço, na primeira linha abaixo do último card (o canvas rola na vertical). Desativar descarta a instância e esconde o card, guardando a entrada no layout (`hidden = true`); ao reativar volta à posição se estiver livre, senão ao primeiro espaço livre. Id ativo sem pasta, inválido ou duplicado: ignorado e listado como "ausente" em Configurações. Falha ao carregar na ativação: continua ativa, card de erro e status `error`. Arquivo ilegível vira `.bak` e recomeça (vazio, com aviso).
7. **Preferências do app** (`app.toml`): densidade (`confortavel` 36/44 px, `compacta` 32/40 px), notificações. Organizar **não** persiste (sempre desligado ao abrir).
8. **Organizar:** interruptor em Geral e comando na paleta; ligado, cards ganham contorno tracejado de 1 px no acento, alça de redimensionar no canto inferior direito e arrastam pelo cabeçalho; qualquer card expandido volta ao tamanho do grid; Esc sai do modo. Desligado não há alças nem arrasto. O mockup `14-organizar.svg` será desenhado antes da fase 3. **Presets** (botões em Configurações › Extensões): "Perfil Dev" ativa Notas, Tarefas, Jira e GitLab; "Uso pessoal" ativa Notas e Tarefas.
9. **Paleta** (Ctrl+Shift+P em qualquer lugar, inclusive no editor (Ctrl+K continua sendo link); `/` só quando nenhum campo de texto tem foco; ícone de pesquisar também abre): lista fixa de ações (Abrir Configurações, Ligar/Desligar Organizar, Ativar/Desativar cada extensão) mais um item "Ir para <card>" por card ativo (expande e foca); filtro por trecho, sem caixa e sem acento; Enter executa; Esc fecha; com modal aberto a paleta não abre. O sino é inerte, sem bolinha, tooltip "Notificações (em breve)".
10. **Painel lateral:** só com o card expandido e o `side-panel` presente; começa aberto, recolher é guardado por extensão em `app.toml`; clicar no rótulo envia `node-clicked`, na seta `node-toggled`; lista longa rola. Se a extensão deixa de enviar o painel, ele some e o botão também.
11. **`resized`:** `expanded` = card ocupando a área do canvas; qualquer tamanho de grid é `compact`. O host envia logo depois de `init` e a cada transição. Em `compact` o detalhe substitui a lista; em `expanded` a extensão devolve a lista em `body` e o detalhe em `card.detail` e o Core os coloca em duas colunas (campo `card.detail` (WIT não permite componente recursivo)).
12. **Tema:** escuro sólido, acento `#F59A52`, tokens do README dos mockups (meios-pontos arredondados) num único módulo `theme`. Ícones SVG de linha embutidos (`AssetSource` + `svg()`).
13. **Verificação:** o autor valida o visual; os agentes só rodam testes (GPUI `TestAppContext`, módulos `mod widgets`, `mod dialog`... como os testes atuais) e não abrem o app.

## Fatos Verificados
- `Cargo.toml` tem `gpui = "=0.3.0"` e `gpui_platform = { version = "=0.3.0", features = ["wayland","x11"] }`; no checkout, fmt, clippy e `cargo test -p postil-app` (88 testes) passaram antes do pouso. A suíte completa pós-pouso: ver Estado atual.
- GPUI 0.3.0 não traz text input, switch, select, segmented, scrollbar nem menu; traz `deferred`, `anchored`, `tooltip`, `svg`, `add_fonts`, `uniform_list`, `on_drag_move`.
- O layout vive em `config/layout.toml` (`crates/postil-app/src/paths.rs`); o `config.toml` de extensão fica no diretório da extensão (`runtime.rs`).
- O backend Linux 0.3.0 não foi lido: mover, redimensionar e decoração no Hyprland dependem do teste manual (CA-07).

## Critérios de Aceite
- **CA-01** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `scripts/build-extensions.sh` e `cargo test --workspace` saem com 0, e `! grep -rniE 'jira|gitlab|notes|tasks' crates/postil-app/src crates/postil-host/src` sai com 0.
- **CA-02 (Core)** `widgets::switch_toggles_on_click_and_space`, `widgets::segmented_selects_one`, `widgets::dropdown_opens_and_selects_with_keyboard`, `widgets::text_field_edits_selects_and_submits`, `widgets::tooltip_shows_after_500ms`, `dialog::esc_and_outside_click_close`, `dialog::restores_previous_focus`, `topbar::buttons_call_window_actions`, `topbar::drag_area_starts_move_and_double_click_toggles_maximize`, `topbar::edges_start_resize`, `topbar::search_icon_opens_palette`, `topbar::has_no_avatar_or_workspace_tabs` (a barra só contém os itens da Decisão 2), `theme::colors_match_mockup_tokens`, `density::switches_row_heights`.
- **CA-03 (host e estado)** `state::first_run_has_no_active_extension`, `state::migrates_existing_layout_to_active_list`, `state::enable_adds_card_at_first_free_slot`, `state::enable_without_space_goes_below_last_card`, `state::disable_hides_card_and_keeps_slot`, `state::reenable_falls_back_when_slot_taken`, `state::missing_or_duplicate_id_is_listed_not_loaded`, `state::corrupt_file_becomes_bak_and_empty`, `state::persists_across_restart`, `presets::activate_listed_extensions`, `settings::text_commit_writes_config_and_sends_changed_without_reload`, `settings::comments_and_unknown_keys_survive_write`, `settings::secret_goes_to_keyring_not_toml`, `settings::without_keyring_field_is_disabled`, `settings::action_sends_event_and_shows_notice`, `manifest::rejects_sdk_3_and_lists_incompatible`, `manifest::accepts_sdk_4_with_metadata`.
- **CA-04 (canvas)** `organize::handles_only_in_organize_mode`, `organize::esc_exits_and_expanded_card_collapses`, `organize::drag_snaps_to_grid_and_saves`, `organize::is_off_after_restart`, `palette::filters_actions_and_cards_ignoring_case_and_accents`, `palette::enter_runs_selected`, `palette::ctrl_shift_p_opens_anywhere_slash_only_without_text_focus`, `palette::does_not_open_over_a_modal`, `empty_hub::shows_start_guide_and_opens_settings`.
- **CA-05 (painel e acabamento)** `sidebar::panel_shows_only_when_card_expanded`, `sidebar::tree_click_sends_node_clicked_and_toggle_sends_node_toggled`, `sidebar::indent_count_and_dot_follow_node_data`, `sidebar::collapse_is_remembered`, `bars::heights_scale_to_max_or_goal`, `expanded::columns_when_expanded_single_when_compact`, `extensions::receive_resized_after_init_and_on_change`.
- **CA-06 (extensões)** Notas, Tarefas, Jira, GitLab e fixture migram para `sdk = 4`; `notes::settings_schema_lists_dir_color_and_cleanup_options`, `jira::settings_schema_has_secret_test_connection_and_round_minutes`, `tasks::settings_schema_has_reminder_options`, `gitlab::settings_schema_has_url_and_token`; todos os testes das extensões seguem verdes (a troca `sdk = 3` para `4` nos manifestos de teste conta como atualização).
- **CA-07 (manual, autor)** com os SVGs abertos ao lado, tolerância de 2 px e cores pelo módulo `theme`: `09` vazio; ativar Jira em `10` e ver o card entrar; `12` configurar token e testar conexão; `13` ligar Organizar (e `14`); `07` paleta; `11` painel das Notas; `03`–`06` card expandido; `01` hub montado; janela arrasta, redimensiona pelas bordas, maximiza e fecha pela linha de topo no Hyprland.

## Riscos
- **Controles à mão** (campo de texto, dropdown, scrollbar) são o maior custo e fonte de bug (foco, IME, teclado). Mitiga: base no exemplo oficial, lógica pura testada sem janela, fase 1 antes de tudo.
- **Janela sem decoração no Hyprland:** mover, redimensionar e maximizar podem divergir do esperado. Mitiga: a fase 1 começa pela linha de topo e o autor valida antes de seguir.
- **Corte do contrato em `@4.0.0`** quebra cinco extensões de uma vez. Mitiga: migração mecânica na fase 0, build verde antes das frentes.
- **Estado persistido** (`extensions.toml`, `layout.toml`, `config.toml`, `app.toml`): escrita atômica, `.bak` e teste de arquivo ilegível.
- **Usuário existente perde o canvas:** mitigado pela migração do layout (Decisão 6).
- **Frentes no mesmo `target`** disputam o lock do cargo; cada uma roda só o próprio crate.

## Ordem de Construção
- [ ] 0. `ext.wit` `@4.0.0` e host (`settings`, `side-panel`, `bars`, `columns`, eventos, metadados, `sdk = 4`); migração mecânica das cinco extensões; `toml_edit`; módulo `theme` com os tokens e `14-organizar.svg` pelo `m1`. CA-03 (manifesto) e CA-06 (compila).
- [ ] 1. Fase 1: shell, tokens, componentes base, linha de topo. CA-02.
- [ ] 2. Fase 2: Configurações, estado das extensões, schemas e presets. CA-03, CA-06.
- [ ] 3. Fase 3: canvas vazio, Organizar, paleta. CA-04.
- [ ] 4. Fases 4 e 5: painel lateral, expandido, barras, densidade. CA-05.
- [ ] 5. Revisão independente, CA-01, CA-07 com o autor.

## Questões em Aberto
Nenhuma. O autor aceitou as recomendações dos mockups e adiou fontes e ícones de terceiros.

## Ao Concluir
`docs/` recebe o WIT `@4.0.0` e as decisões 4 a 6. Os SVGs e o `README.md` de `histories/postil-ui-ux-mockups/` passam para `docs/design/` como referência. Esta pasta é apagada.
