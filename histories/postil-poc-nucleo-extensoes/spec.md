---
id: spec-postil-poc-nucleo-extensoes
title: Postil POC: núcleo agnóstico, SDK e três extensões WASM
status: implementing
created: 2026-12-05
updated: 2026-12-05
---
# Postil POC: núcleo agnóstico, SDK e três extensões WASM

## Problema e Objetivo
O autor quer um hub pessoal de desktop onde notas, Jira e GitLab vivem em cards de um painel, sem funcionalidade de domínio embutida no app. Não existe código. É uma **POC**: valida que o contrato do SDK sustenta extensões reais, não polimento visual.

Deu certo quando:
- O Core carrega extensões `.wasm` sem conhecer nenhuma pelo nome.
- Notas, Jira e GitLab rodam por esse único caminho.
- O autor edita uma nota que sobrevive ao reinício e vê suas issues e MRs reais.

## Escopo e Não-Objetivos
**Entra:** app desktop Linux (Wayland) em Rust + GPUI. Core (grid, host WASM, storage, segredos), SDK (WIT + helper guest) e extensões Notas (lê e escreve), Jira Cloud e GitLab (somente leitura).

**Fora:** loja, instalação remota, SDK público documentado, presets, onboarding, Jira Server/DC, qualquer escrita em Jira/GitLab, RSS, calendário, mídia, abas, temas, Windows/macOS, IME, duas instâncias do app, UI de aprovação de permissões e UI de configuração.

## Decisões
1. **GPUI puro**, sem gpui-component nem kit de UI (pedido do autor). Custo aceito: input de texto e lista são escritos à mão.
2. **Extensão = componente WASM (wasmtime + WIT).** Sandbox, permissões no manifesto, contrato tipado. Descartados: `.so` (sem ABI estável), processo JSON-RPC (sem sandbox), crates compiladas junto (impede terceiros).
3. **Extensão devolve dados, não desenha.** Ciclo Elm: o Core renderiza o `card` em GPUI e devolve eventos. O SDK não expõe tipos do GPUI. Descartado: comandos imperativos de desenho.
4. **Contrato WIT** (pacote `postil:ext@1.0.0`; os campos finais são fixados no passo 2):
   ```
   variant component { text(string), markdown(markdown-doc), metric(metric), items(list<item>), form(form-spec) }
   record item { title: string, subtitle: option<string>, badge: option<string>, url: option<string>, action: option<string> }
   record markdown-doc { source: string, editable: bool }
   record card { title: string, body: list<component>, buttons: list<button> }
   variant event { init(list<field>), refresh, action(string), text-changed(string), submitted(list<field>) }
   export update: func(e: event) -> result<card, string>
   ```
   O estado vive no guest (opaco para o host). `update` devolve o card inteiro. `init` recebe a config. `refresh` é o evento periódico. Descartado: `view` e `on_event` separados, que dobram as chamadas.
5. **Manifesto** `manifest.toml`: `id`, `title`, `sdk = 1`, `refresh_secs` (opcional, mínimo 30), `capabilities = ["http","storage","open_url"]`, e por host `[[http]] host = "x.atlassian.net"` (ou `host_config = "base_url"`, que lê o host da config do usuário), `auth = "basic" | "bearer" | "header:PRIVATE-TOKEN", secret = "token"`. Em `basic`, o valor do segredo é a string `email:api-token`. A config do usuário (URL, e-mail, JQL) fica em `config.toml`, ao lado do manifesto, passada em `init`.
6. **Segredos** no Secret Service (crate `keyring`), gravados por `postil secret set <ext> <nome>` lendo stdin. A capacidade `secrets` não tem `get`: o host monta o cabeçalho de `auth` ao enviar a requisição, e o guest nunca vê o valor. Descartado: token em arquivo.
7. **HTTP:** só `https`, só hosts exatos do manifesto, sem seguir redirect, timeout 10 s, resposta máx. 5 MiB. 401/403/429 voltam como erro ao guest, que mostra `Texto` de erro. `open_url` só aceita `http` e `https`. O guest só pode enviar os cabeçalhos `accept`, `accept-language`, `content-type`, `if-none-match` e `user-agent` (lista de permissão: `Host`, framing e credenciais ficam com o host).
8. **Execução:** cada extensão tem uma thread de trabalho com fila, então `refresh` e eventos são serializados. Limite de 5 s de tempo de guest por chamada, via *epoch interruption* com callback que descarta o tempo gasto dentro de funções do host (HTTP lento não vira trap); memória do guest limitada a 512 MiB. O resultado volta à UI por canal. Trap ou timeout vira card de erro com ação "Recarregar", que reinstancia o componente. Cache do último resultado só em memória.
9. **Layout:** grid de 12 colunas, `x, y, w, h` em células, tamanho padrão 4×3, mínimo 2×2. Card novo vai à primeira posição livre. Colisão no arrasto: rejeita e volta à posição anterior. Arquivo `~/.config/postil/layout.toml`. TOML corrompido: renomeia para `.bak` e gera o padrão. Entrada de extensão removida é ignorada. Módulo isolado, pois é o que mais muda. Descartado: canvas livre.
10. **Notas:** uma nota por instalação, arquivo `note.md` no `storage`. Botão alterna leitura/edição. Salva com debounce de 500 ms e ao perder o foco. Escrita atômica (temp + rename). Editor simples: digitar, backspace, setas, colar. Leitura via `pulldown-cmark`: HTML cru é exibido como texto e links clicados pelo usuário abrem pela UI do app (`cx.open_url`, só `http`/`https`), sem passar pela capacidade `open_url`, que vale só para chamadas iniciadas pelo guest. `storage` aceita nomes `[a-z0-9._-]` sem `/`.
11. **Consultas.** Jira: `GET /rest/api/3/search/jql` com `assignee = currentUser() AND resolution = Unresolved ORDER BY updated DESC` (substituível em `config.toml`), 20 itens, sem paginação, `url` = `<base>/browse/<key>`. GitLab: `/merge_requests?scope=assigned_to_me&state=opened&per_page=20` e `/issues?scope=assigned_to_me&state=opened&per_page=20`, duas listas no mesmo card. Para as MRs de revisão o GitLab exige antes `GET /user` (username), então são 4 GETs por refresh; o erro de cada um é prefixado com o nome da requisição.
12. **Estrutura (workspace Cargo):** `crates/postil-sdk`, `crates/postil-host` (host WASM sem GPUI: manifesto, runtime, worker, política HTTP, storage, segredos; separado para as extensões testarem contra o host real sem a UI), `crates/postil-app` (módulos `grid/`, `render/`, `app/`), `extensions/{notes,jira,gitlab}`. `default-members = ["crates/*"]`. As extensões compilam com `scripts/build-extensions.sh` (`--target wasm32-wasip2`), que instala em `${POSTIL_HOME:-~/.local/share/postil}/extensions/<id>/` (com `POSTIL_HOME`, config em `$POSTIL_HOME/config/` e dados em `$POSTIL_HOME/data/`). A lógica de mapeamento é pura e testável no alvo nativo; a cola guest (`export!`) também compila no alvo nativo, e por isso não há `cfg(target_family)`.
13. **Versões:** `gpui = 0.2.2` e `wasmtime = 51.0.1`. Se o passo 1 falhar (GPUI não abre janela), parar e relatar antes de qualquer outro passo.
14. **Manifesto ruim:** manifesto ausente, `.wasm` corrompido, `id` diferente da pasta, `id` duplicado ou `sdk` incompatível: a extensão é pulada com um card de erro. As demais carregam. Pasta de extensões inexistente: é criada.

## Fatos Verificados
- Com `~/.cargo/bin` no PATH: `cargo 1.100.1`, `rustc 1.100.1`. O PATH padrão do shell não inclui cargo.
- `rustup target list --installed`: só `x86_64-unknown-linux-gnu`; falta `wasm32-wasip2`.
- crates.io: `gpui` 0.2.2 (2026-10-30), `wasmtime` 51.0.1 (estável), `keyring` 4.2.0, `pulldown-cmark` 0.13.6.
- `XDG_SESSION_TYPE=wayland`; `org.freedesktop.secrets` ativo (gnome-keyring), `secret-tool` presente.
- Passo 1: `gpui` 0.2.2 compila e abre janela no Hyprland (`hyprctl clients`: `class=postil`, `mapped=true`). Precisou de patch em `vendor/xattr` (`libc::ENOATTR` não existe no Linux).
- `scripts/build-extensions.sh` com `POSTIL_HOME` temporário sai com 0 e instala `notes`, `jira` e `gitlab`; `Host::scan` carrega as três.
- Docs oficiais baixadas e conferidas por `grep`: Jira Cloud tem `GET /rest/api/3/search/jql` (`maxResults`, `isLast`, `fields`); GitLab documenta `scope=assigned_to_me`, `reviewer_username` e `GET /user`.
- Após a última edição: `cargo build`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` saem com 0 (56 testes passam após a revisão); `grep -rniwE 'jira|gitlab|notes' crates/postil-app` não retorna nada.
- GUI com as três extensões reais instaladas: a janela abre e o log não tem panic.
- **Não verificado:** captura de tela (sem `grim`; o portal não devolveu arquivo), então conteúdo dos cards, arrasto com mouse real e edição de nota na UI não foram vistos. Nenhuma chamada a Jira ou GitLab reais (CA-15 aberto, exige tokens do autor).

## Critérios de Aceite
- **CA-01** `cargo build` e `scripts/build-extensions.sh` terminam com código 0.
- **CA-02** `cargo test --workspace` passa.
- **CA-03** `cargo clippy --workspace --all-targets -- -D warnings` limpo.
- **CA-04** `grep -rniwE 'jira|gitlab|notes' crates/postil-app` não retorna nada.
- **CA-05** Teste `host::loads_valid_and_skips_invalid_extensions`: manifesto ausente, id diferente da pasta, `sdk` incompatível e `.wasm` corrompido geram erro (id duplicado é impossível: o id é o nome da pasta), e a extensão válida carrega.
- **CA-06** `host::rejects_http_to_undeclared_host` e `host::rejects_non_https_and_redirects`.
- **CA-07** `host::injects_secret_without_exposing_it`: o transporte HTTP (porta `Transport`, fake no teste) recebe `Authorization` com o token, e `transport::*` exercita o adaptador real (`ureq`) contra servidor local: não segue redirect, envia cabeçalhos, rejeita corpo > 5 MiB; o `Debug` de qualquer tipo visível ao guest não o contém e o WIT não tem função que o devolva.
- **CA-08** `host::extension_trap_and_timeout_become_error_card`: `panic` e loop infinito (5 s) viram card de erro; as outras extensões seguem; "Recarregar" reinstancia.
- **CA-09** `host::open_url_accepts_only_http_https` e `storage::rejects_path_traversal`.
- **CA-10** `notes::edit_persists_across_restart` e `storage::write_is_atomic`.
- **CA-11** `grid::places_cards_without_overlap`, `grid::drag_snaps_and_rejects_collision`, `grid::layout_roundtrip`, `grid::corrupt_toml_falls_back_to_default`.
- **CA-12** `jira::maps_search_response_to_list` e `gitlab::maps_merge_requests_and_issues`, com fixtures; `*::maps_401_to_error_text`.
- **CA-13** `render::note_editor_handles_typing_backspace_arrows_paste` (GPUI `TestAppContext`).
- **CA-14** `secrets::unavailable_keyring_becomes_error_card`.
- **CA-15** *Manual:* com tokens reais e as três extensões instaladas, `postil` abre uma janela com três cards. Jira e GitLab listam itens iguais aos da web. Uma nota editada persiste após fechar e reabrir. Anexar a captura e a saída ao relatório final.

## Riscos
- **GPUI instável e pouco documentado:** versão pinada e passo 1 como portão (decisão 13).
- **Input de texto à mão:** maior custo de UI. Parte do exemplo `input` do repositório do Zed; só o conjunto da decisão 10.
- **Rust guest no component model:** depende de `wit-bindgen` e `wasm32-wasip2`. O passo 2 prova guest↔host antes do resto.
- **HTTP é a superfície de ataque:** decisão 7 e CA-06/07.
- **Token em log:** nunca registrar requisição com cabeçalhos; CA-07.
- **Extensão travada congela a UI:** decisão 8 e CA-08. Risco residual conhecido: um guest que chama `wasi:clocks`/`poll` para dormir bloqueia a thread do worker dentro do host, onde o epoch não interrompe; afeta só aquela extensão. Fora da POC.
- **Rede ou keyring fora do ar:** card de erro mostra o último resultado, se houver; CA-14.
- **Perda de nota por queda no meio da escrita:** escrita atômica, CA-10.

## Ordem de Construção
- [x] 1. Workspace, `rustup target add wasm32-wasip2` e janela GPUI com um texto. Portão da decisão 13.
- [x] 2. WIT mínimo e extensão "hello" devolvendo `Texto`; host carrega e renderiza.
- [x] 3. Contrato completo, manifesto, varredura, thread de trabalho, epoch e card de erro (CA-04, 05, 08).
- [x] 4. Grid, arrasto e persistência TOML (CA-11).
- [x] 5. `storage` e `open_url`; extensão Notas com editor e leitura Markdown (CA-09, 10, 13).
- [x] 6. `http` e `secrets`, CLI `postil secret set` (CA-06, 07, 14).
- [x] 7. Extensões GitLab e Jira (CA-12).
- [ ] 8. Rodada manual e CA-01 a CA-03, CA-15. (CA-01 a CA-03 feitos; falta CA-15, que precisa de tokens reais.)

## Questões em Aberto
Nenhuma. O autor delegou os detalhes de design à recomendação por ser POC. O layout (decisão 9) pode mudar sem afetar o contrato.

## Ao Concluir
Sobrevivem em `docs/`: o WIT do SDK e as decisões 2, 3, 6 e 7 (arquitetura e segurança). A pinagem de versões fica no `Cargo.toml`. Apagados: esta pasta `histories/postil-poc-nucleo-extensoes/` e fixtures com dados reais.
