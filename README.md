# Postil

> *postil*: nota escrita na margem de um texto.

Notas coloridas em Markdown, tarefas no estilo Todoist (com prazos, lembretes e
repetição), um arquivo de "notas antigas" e uma aba do Jira. Tudo numa lateral
presa à direita da tela (**Super+N**) e numa janela grande (**Super+Shift+N**).

É um app GTK4/libadwaita (`plugin/app/`) e também um plugin do
[Noctalia](https://noctalia.dev) (`pedro/notas-rapidas`). O plugin adiciona o
ícone na barra, o cartão na área de trabalho e os lançadores `nt` / `td`.

## Para qual sistema

**Ubuntu 25.10 ou 26.04** (precisa da libadwaita 1.8+; no 24.04 o app não abre), em:

- **GNOME** (o Ubuntu padrão): tudo funciona. A lateral vira uma janela estreita
  comum (o GNOME não deixa presa à borda). No lugar do que só existe no Noctalia:
  - **lembretes** e o resumo das 8h vêm do próprio app, que inicia junto com a sessão;
    a notificação tem o botão **Concluir**;
  - **busca do GNOME** (tecla Super): acha notas e tarefas; `td Ligar pro João amanhã 15h p1`
    cria uma tarefa e `nt Ideias` cria uma nota (como os lançadores `nt`/`td`);
  - o **ícone no dock** mostra quantas tarefas há para hoje (fixe o app no dock);
  - **Arquivos (Nautilus)**: botão direito → Scripts → *Importar para as Notas*.
  - O cartão na área de trabalho não existe no GNOME.
- **KDE (KWin)** ou **Hyprland**, com o **Noctalia 5.3**: a lateral fica presa à direita
  e o plugin adiciona o ícone na barra, o cartão na área de trabalho e os lançadores.

## Instalar

```bash
git clone https://github.com/Pepepop0/Postil.git
cd Postil
bash instalar.sh
```

Rode como você mesmo, **sem sudo**: a senha só é pedida para instalar os
pacotes que estiverem faltando. Para pular essa parte, use
`bash instalar.sh --sem-apt`.

No GNOME a senha também é pedida uma vez para instalar a busca (um arquivo em
`/usr/share/gnome-shell/search-providers/`), e o Super+N do GNOME ("focar a
notificação") passa a abrir o Postil.

Depois, **saia e entre de novo na sessão** para os atalhos e o plugin valerem.

### O que o instalador faz

1. Instala os pacotes: `python3-gi`, `gir1.2-gtk-4.0`, `gir1.2-adw-1`,
   `gir1.2-gtk4layershell-1.0`, `libglib2.0-bin`, `libsecret-tools`, `zenity`
   e `python3-pil`.
2. Copia o plugin para `~/.local/share/noctalia/plugins/notas-rapidas`. Se já
   houver uma versão lá, ela é guardada em
   `~/.local/share/noctalia/backup-notas-rapidas-DATA`.
3. Registra o app: atalho "Postil" no menu de apps, ícone e serviço D-Bus
   `dev.pedro.Notas`, para o app ficar pronto em segundo plano.
4. Cria a pasta `~/Documentos/Notas` e as configurações iniciais (se ainda não
   existirem).
5. Liga o plugin no `~/.config/noctalia/config.toml`, em `[plugins] enabled`.
   Antes, guarda uma cópia do arquivo como `config.toml.antes-notas-DATA`.
6. Cria os atalhos de teclado:
   - **KWin**: arquivos `net.local.noctalia-*.desktop` + `~/.config/kglobalshortcutsrc`.
   - **Hyprland**: um bloco no fim do `~/.config/hypr/hyprland.conf`, com
     backup. Se o Super+N já fizer outra coisa nesse arquivo, apague a linha antiga.
7. Adiciona, no Dolphin, o botão direito → "Importar para as Notas" em arquivos .md/.txt.

Pode rodar de novo sem problemas: nada é duplicado e as suas notas e
configurações são mantidas.

## Atalhos

| Tecla | O quê |
|---|---|
| **Super+N** | Mostra/esconde a lateral (Notas · Tarefas · Arquivo · Jira). Arraste a borda esquerda para mudar a largura |
| **Super+Shift+N** | Janela grande (pastas, lista e editor lado a lado) |
| **Super+Shift+T** | Lateral direto nas Tarefas |
| Ctrl+E | Alterna entre editar e ver a nota formatada |
| Ctrl+, | Configurações (na janela grande) |

Tarefas em linguagem natural: `Ligar pro João amanhã 15h p1 #vermelho`.

No editor de notas:

- **Imagens:** Ctrl+V com uma imagem (print, imagem copiada do navegador ou arquivo
  copiado no gerenciador) salva em `~/Documentos/Notas/anexos/` e mostra no texto.
  Clique na imagem para abrir; botão direito → Abrir, Copiar ou Excluir.
- **Tabelas:** botão ⊞ na barra. Tab / Shift+Tab andam entre as células e
  realinham as colunas; Enter cria uma linha (Enter numa linha vazia sai da tabela).
- **Texto → tarefa:** botão direito sobre uma seleção, um item ou uma lista →
  "Converter … em tarefa". Subitens viram a descrição; o aviso tem *Desfazer*.

## Ícone na barra e cartão na área de trabalho (opcional)

O instalador só liga o plugin; ele não mexe no layout da sua barra. Para usar o
ícone e o cartão, adicione ao `~/.config/noctalia/config.toml`:

```toml
# Ícone na barra: coloque "notas" na lista da barra (ex.: em end = [ ... ])
[widget.notas]
type = "pedro/notas-rapidas:notes"

# Cartão na área de trabalho (tarefas de hoje + notas recentes)
[desktop_widgets.widget.notas]
type = "pedro/notas-rapidas:mesa"
box_width = 572.0
box_height = 340.0

[desktop_widgets.widget.notas.settings]
id = "notas"
```

Também dá para adicionar pelas configurações do Noctalia. No modo de edição da
mesa, dá para mover e redimensionar o cartão.

## Onde ficam as coisas

| O quê | Onde |
|---|---|
| Notas (cada uma é um `.md`) | `~/Documentos/Notas/` |
| Cores, pastas e fixadas | `~/Documentos/Notas/.notas.json` |
| Tarefas | `~/Documentos/Notas/.tarefas.json` |
| Notas arquivadas | `~/Documentos/Notas/.arquivo/` |
| Imagens coladas | `~/Documentos/Notas/anexos/` |
| Configurações | `~/.local/state/noctalia/plugins/data/pedro/notas-rapidas/config.json` |
| Chave do Jira | Chaveiro do sistema (nunca em arquivo) |
| Código do app | `~/.local/share/noctalia/plugins/notas-rapidas/app/` |

Para levar as suas notas para outra máquina, basta copiar a pasta
`~/Documentos/Notas` inteira, incluindo os arquivos ocultos.

## Jira (opcional)

Configurações (engrenagem) → Jira: endereço do site, e-mail e a chave (API
token). A chave fica guardada no chaveiro do sistema.

## Código

| Arquivo | O que faz |
|---|---|
| `app/notas.py` | Início do app: lateral, janela grande, atalhos e estilo |
| `app/pagina_notas.py` · `pagina_tarefas.py` · `pagina_arquivo.py` · `pagina_jira.py` | Cada aba |
| `app/editor.py` | Editor e leitura formatada do Markdown |
| `app/imagens.py` · `tabelas.py` · `converter.py` | Imagens coladas, tabelas e texto → tarefa |
| `app/avisos.py` · `busca_gnome.py` | Sem Noctalia (GNOME): lembretes, contador no dock e busca da tecla Super |
| `app/armazem.py` · `tarefas.py` · `arquivo.py` | Leitura e gravação dos dados |
| `app/jira_api.py` | Comunicação com o Jira |
| `app/configuracoes.py` | Tela de configurações |
| `*.luau` | Plugin do Noctalia (barra, cartão da mesa, lançadores, lembretes) |

Os caminhos acima são relativos a `plugin/`. O [`plugin/README.md`](plugin/README.md) tem os detalhes de cada função.

## Desinstalar

```bash
bash desinstalar.sh
```

Remove o app, o plugin, a busca do GNOME e **só** os três atalhos do Postil
(os seus outros atalhos personalizados ficam). No Hyprland tira o bloco
`notas-rapidas` do `hyprland.conf` (com backup). Falta só tirar
`"pedro/notas-rapidas"` do `[plugins] enabled` no `config.toml` do Noctalia.
As suas notas em `~/Documentos/Notas` e as configurações não são apagadas.

## Estrutura do repositório

| Caminho | O quê |
|---|---|
| `instalar.sh` · `desinstalar.sh` | Instalação e remoção completas |
| `plugin/` | O que é copiado para `~/.local/share/noctalia/plugins/notas-rapidas`: plugin do Noctalia (`*.luau`, `plugin.toml`) e o app GTK (`app/`) |
| `tests/` | Testes da lógica pura do app em Python (sem GTK) |

### Duas implementações, os mesmos arquivos

O plugin (Luau, `store.luau`) e o app (Python, `armazem.py` · `tarefas.py`)
leem e gravam **os mesmos arquivos** na pasta das notas. Isso é proposital: no
Noctalia o plugin cuida da barra, do cartão e dos lembretes; sem o Noctalia
(GNOME) o app faz tudo sozinho. Para um não desfazer o outro:

- o `.notas.json` e o `.tarefas.json` são relidos antes de cada mudança;
- toda gravação é atômica (arquivo `.tmp` + `rename`);
- os lembretes usam o mesmo arquivo de estado, e o app não avisa enquanto o
  Noctalia está rodando, então nenhum aviso sai duas vezes.

Ainda dá para perder uma mudança se os dois gravarem no mesmo instante. Ao
mexer no formato dos dados, altere **as duas** implementações.

## Testes

```bash
pip install pytest
pytest
```

Cobrem a linguagem natural das tarefas, repetição, armazenamento das notas,
durações do Jira, tabelas e texto → tarefa. O `gi` é trocado por um módulo
falso (`tests/conftest.py`), então rodam em qualquer sistema, inclusive no CI.
O plugin em Luau e a interface não têm testes automáticos.

## Próximos passos

- **Tradução:** há `plugin/translations/` (en, pt-BR), mas a maior parte dos
  textos da interface ainda está direto no código, em português.
- Testes para o plugin em Luau (`quickadd.luau`, `datas.luau`).

## Licença

[MIT](LICENSE)
