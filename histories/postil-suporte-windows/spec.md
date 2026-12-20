---
id: spec-postil-suporte-windows
title: Suporte a Windows (build, janela, notificações, links, pacote .zip)
status: draft
created: 2026-12-20
updated: 2026-12-20
---
# Suporte a Windows

## Problema e Objetivo
O Postil só compila e roda em Linux: o Core chama `xdg-open` e `notify-send`, usa `std::os::unix` e `/dev/urandom`, e vários testes usam links simbólicos e permissões Unix. O autor quer baixar um `.zip` para Windows e rodar. Deu certo quando o workflow de release publica `postil-<versão>-windows-x86_64.zip` e o autor, numa máquina Windows, abre o app, ativa extensões, guarda um token e recebe uma notificação. A validação visual é do autor; os agentes não têm Windows.

## Escopo e Não-Objetivos
**Entra:** compilar, rodar clippy e testar o workspace em `x86_64-pc-windows-msvc`; trocar o que é só de Unix; janela sem decoração; notificações; abrir links e imagens; fontes; pacote `.zip`; jobs de CI e de release no `windows-latest`; scripts em PowerShell; `.gitattributes`.
**Fora:** macOS, Windows em ARM, instalador `.msi` ou `.exe` assinado, ícone do aplicativo e atalho no menu Iniciar, atualização automática, o comando `postil secret set` no Windows (os tokens se guardam em Configurações), **qualquer mudança de comportamento no Linux**.

## Decisões
1. **Alvo `x86_64-pc-windows-msvc`**, toolchain pinada pelo `rust-toolchain.toml`; `targets` passa a ter só `wasm32-wasip2` (o alvo do host é implícito). Descartado: `gnu`.
2. **`gpui_platform`:** o crate escolhe o backend por `cfg(target_os)` e só puxa o backend Linux em Linux; `wayland` e `x11` apenas o encaminham. Se o `Cargo.toml` atual já compila no Windows, não se muda nada; se não compilar, as features passam a ser declaradas por alvo no `Cargo.toml` do app.
3. **Janela no Windows:** `start_window_move` e `start_window_resize` são no-op no backend Windows; ele resolve mover, bordas, maximizar e fechar por hit-test (`WM_NCHITTEST`), e `WM_CLOSE` já chama `on_window_should_close` (o `flush` dos editores continua valendo). Por isso, em Windows: a área de arrastar e os botões minimizar, maximizar e fechar da linha de topo são marcados com `.window_control_area(Drag|Min|Max|Close)` (método do `div`, em `topbar.rs`, não do trait `WindowActions`); **os handlers próprios de arrastar, de duplo clique para maximizar e de clique dos botões saem** (senão a ação roda duas vezes); **as zonas de borda de 6 px (`edge_zones`) não são desenhadas** (a borda é do sistema). Linux inalterado.
4. **Notificações:** Linux segue com `notify-send`. Windows: o `Notifier` do app envia por canal à thread de UI, que chama `cx.show_system_notification`; o app chama `cx.set_app_identity("postil", "Postil")` na partida (sem isso o GPUI descarta o toast; com isso ele registra o AppUserModelID em `HKCU` sozinho). A chamada do GPUI não devolve erro, então só a falha do canal (receptor fechado) vira erro para a extensão. `Ports::production` passa a receber o `Notifier`.
5. **Abrir links e imagens:** crate `open` com a feature `shellexecute-on-windows`, usando `open::that_detached` (a UI não pode bloquear), no lugar de `xdg-open` em `XdgOpener` e em `render/images/open.rs`. No Linux o `open` usa `xdg-open` sem shell. Descartado: `cmd /c start`.
6. **Cópias privadas de imagem:** `tempfile` passa a dependência normal do app; pasta por sessão com `tempfile::TempDir` e arquivos criados com `tempfile::Builder` (`rand_bytes(16)`, `keep`), sem `DirBuilderExt`, `OpenOptionsExt` nem `/dev/urandom`. No Windows a pasta herda a ACL do temp do usuário (sem modo 0700 ou 0600).
7. **Nomes de arquivo (`postil-host/src/files.rs`):** uma função pura `windows_unsafe(component)` marca letra de unidade, `\`, `:` (inclui fluxo alternativo), nomes reservados com ou sem extensão e sem diferenciar caixa (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`, `CONIN$`, `CONOUT$`) e ponto ou espaço no fim. Ela é testada em qualquer sistema, mas **só é aplicada quando `cfg!(windows)`**, para não mudar o Linux. A comparação de prefixo continua canonicalizando os dois lados.
8. **Fontes:** `SANS_FAMILIES` ganha `Segoe UI` no início em Windows; `CODE_FONT` vira lista resolvida como a sans (`Cascadia Mono`, `Consolas`, `Courier New` no Windows; `Noto Sans Mono` no Linux). O teste de fonte real em `tests/ui.rs` só exige a família resolvida quando alguma da lista está instalada.
9. **Executável sem console:** `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`. O comando `postil secret` só existe com `cfg(unix)` (o diálogo de Configurações já guarda segredos).
10. **Testes só de Unix:** os que usam `symlink` ou `PermissionsExt` (`postil-host/tests/files.rs`, `postil-app/tests/render/images.rs`) ficam em `#[cfg(unix)]`; a parte de modo 0700 e 0600 do teste de cópia privada também; o restante roda nos dois sistemas.
11. **Scripts e pacote:** `scripts/build-extensions.ps1` e `scripts/package-release.ps1` fazem o mesmo que os de bash (troca atômica da pasta da extensão, preservando `config.toml`). O pacote Windows é `postil-<versão>-windows-x86_64.zip` (a versão é a tag com o `v`, como no Linux) com `postil.exe`, `extensions/<id>/...`, `LICENSE-MIT`, `LICENSE-APACHE`, `install.ps1` e `.sha256`. O `install.ps1` copia tudo para `%APPDATA%\postil` (`bin` e `extensions`, o mesmo lugar onde o app procura, via `dirs`), sem sobrescrever `config.toml` existente.
12. **CI e release:** `ci.yml` ganha o job `windows` com fmt, clippy `--all-targets`, `scripts/build-extensions.ps1` (`POSTIL_HOME` em `$env:RUNNER_TEMP`), o passo de grep (com `shell: bash`) e `cargo test --workspace`; não obrigatório até a primeira execução verde. `release.yml` ganha o job que gera o `.zip` e confere o conteúdo; os dois pacotes saem na mesma Release.
13. **Final de linha:** `.gitattributes` com `* text=auto eol=lf` para que `include_str!` e fixtures não ganhem CRLF no checkout do Windows.
14. **Verificação:** nenhum agente roda o app no Windows; a CI compila e testa sem janela; o autor valida o visual e o uso real.

## Fatos Verificados
- O workspace usa `gpui_platform` com `wayland` e `x11` para todos os alvos; `gpui_platform_windows` e `gpui_renderer_d3d11` existem na 0.3.0.
- Só Unix: `std::os::unix` e `/dev/urandom` em `render/images/open.rs`; `xdg-open` em `open.rs` e `XdgOpener`; `notify-send` em `NotifySend`; testes com `symlink` e `PermissionsExt` (ver Decisão 10).
- `dirs` 7 no Windows: dados e configuração em `%APPDATA%` (Roaming). `keyring 4.2` liga `windows-native-keyring-store` por padrão.
- O backend Windows implementa `HTMIN/HTMAX/HTCLOSE` e o duplo clique em `HTCAPTION`; `show_system_notification` não devolve resultado e exige `set_app_identity`.
- Nada foi compilado para Windows até agora.

## Critérios de Aceite
- **CA-01** no Linux, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `scripts/build-extensions.sh` e `cargo test --workspace` seguem com 0; no job `windows`, os equivalentes saem com 0.
- **CA-02 (testes, nos dois sistemas salvo indicação)** `files::tests::windows_unsafe_names_are_flagged` (unitário em `files.rs`), `files::windows_rules_apply_only_on_windows` (no Linux um nome como `a:b` continua aceito; no Windows é recusado), `theme::font_stacks_list_the_windows_families`, `notifier::windows_channel_forwards_and_reports_a_closed_receiver`, `images::open_copy_is_private_unpredictable_and_image_only` (a parte de modo só em `cfg(unix)`), `topbar::windows_marks_control_areas_and_has_no_own_drag_handlers` (testa a função que escolhe a variante), `topbar::linux_keeps_its_drag_handlers_and_edge_zones`.
- **CA-03 (pacote)** o job de release, depois de montar cada pacote, lista o conteúdo (`tar -tzf` e `Expand-Archive`) e falha se faltar `postil` ou `postil.exe`, as quatro extensões com `.wasm`, `manifest.toml` e `config.toml`, as duas licenças e o instalador. `workflow_dispatch` anexa os dois como artefatos.
- **CA-04 (manual, autor, Windows 10 ou 11)** extrair o `.zip`, rodar `install.ps1`, abrir `postil.exe` sem console; arrastar, redimensionar pelas bordas, minimizar, maximizar (duplo clique na barra e pelo botão, uma vez só) e fechar; ícones e fonte visíveis; ativar extensões em Configurações; gravar um token (aparece no Gerenciador de Credenciais e não em arquivo); abrir um link e uma imagem; criar uma tarefa com lembrete para daqui a 1 minuto e receber a notificação.

## Riscos
- **Janela sem decoração** é o ponto mais incerto; o autor valida a linha de topo antes do resto.
- **Notificação:** sem `set_app_identity` o toast some; com ele o Windows pode ainda exigir atalho no menu Iniciar. A falha do toast não é observável; o risco fica documentado.
- **Primeira compilação no Windows** pode revelar erros de linkagem, por exemplo o `aws-lc-rs` do `rustls` do `ureq` (pode pedir NASM ou CMake; alternativa: trocar a feature para `ring`). A CI roda cedo.
- **Segredo grande:** o Windows limita o blob de credencial (cerca de 2.5 KB); tokens maiores falham com erro mostrado na linha do campo.
- **Sistema de arquivos do Windows** (renomear só a caixa, arquivo aberto, links de pasta) pode falhar em casos raros de `files`; o erro volta à extensão.
- **`notes_dir`** só aceita `~/` e caminhos absolutos; no Windows, `\` dentro de TOML entre aspas precisa de escape (documentar no `config.example.toml`).
- **Dois sistemas de scripts** podem divergir; o CA-03 confere o conteúdo dos dois pacotes.

## Ordem de Construção
- [ ] 1. `.gitattributes`, `rust-toolchain.toml`, `windows_subsystem`, `cfg(unix)` nos testes e no comando `secret`, job `windows` no `ci.yml` com `cargo clippy --all-targets`, para ver os primeiros erros reais.
- [ ] 2. Troca do que é Unix: `open`, `tempfile`, `windows_unsafe`, fontes (CA-02).
- [ ] 3. Linha de topo do Windows e `Notifier` do app (CA-02).
- [ ] 4. Scripts `.ps1`, pacote e `release.yml` (CA-03).
- [ ] 5. Revisão independente, CI verde nos dois sistemas, CA-04 com o autor.

## Questões em Aberto
Nenhuma que bloqueie. O formato do pacote (`.zip` com `install.ps1`, sem instalador) e a lista de Fora foram decididos pelo autor.

## Ao Concluir
Os requisitos de sistema (Windows 10 ou 11, 64 bits) e como rodar o pacote vão para o `README` do repositório. Esta pasta é apagada.
