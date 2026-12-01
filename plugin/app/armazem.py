"""Armazenamento das notas, igual ao do plugin (store.luau).

Cada nota é um arquivo .md na pasta das notas; cores, fixadas, nomes das cores,
ordem e as "notas antigas" ficam no .notas.json ao lado, e os arquivos das
notas antigas em .arquivo/. O plugin e este app gravam os mesmos arquivos:
o .notas.json é relido antes de cada mudança, para um não desfazer o outro.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import random
import re
import time
import unicodedata

ESTADO = Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state")
CONFIG = ESTADO / "noctalia/plugins/data/pedro/notas-rapidas/config.json"
META = ".notas.json"
PASTA_ARQUIVO = ".arquivo"
PADRAO_DATA = re.compile(r"^\d{4}-\d{2}-\d{2} \d{2}\.\d{2}\.\d{2}")

CORES = [
    ("vermelho", "Vermelho", "#f0606a"),
    ("laranja", "Laranja", "#f59e4b"),
    ("amarelo", "Amarelo", "#f4cf52"),
    ("verde", "Verde", "#4fcf8f"),
    ("azul", "Azul", "#5aa6ff"),
    ("roxo", "Roxo", "#b18cff"),
    ("rosa", "Rosa", "#f479b8"),
    ("cinza", "Cinza", "#a0a7b4"),
]
NOME_COR = {c[0]: c[1] for c in CORES}
ORDENS = [("recentes", "Recentes"), ("nome", "Nome"), ("criacao", "Criação"), ("manual", "Manual (arrastar)")]


def ler_config() -> dict:
    try:
        dados = json.loads(CONFIG.read_text(encoding="utf-8"))
        return dados if isinstance(dados, dict) else {}
    except (OSError, ValueError):
        return {}


def gravar_config(**valores) -> dict:
    """Junta ao config.json do plugin (o mesmo que a tela de configurações dele usa)."""
    dados = ler_config()
    for chave, valor in valores.items():
        if valor is None:
            dados.pop(chave, None)
        else:
            dados[chave] = valor
    CONFIG.parent.mkdir(parents=True, exist_ok=True)
    temporario = CONFIG.with_name(CONFIG.name + ".tmp")
    temporario.write_text(json.dumps(dados, ensure_ascii=False, indent=1), encoding="utf-8")
    os.replace(temporario, CONFIG)
    return dados


def pasta_documentos() -> Path:
    """A mesma regra do dirs.luau: XDG_DOCUMENTS_DIR do user-dirs.dirs."""
    casa = Path.home()
    conf = Path(os.environ.get("XDG_CONFIG_HOME") or casa / ".config") / "user-dirs.dirs"
    try:
        for linha in conf.read_text(encoding="utf-8").splitlines():
            m = re.match(r'^\s*XDG_DOCUMENTS_DIR\s*=\s*"([^"]*)"', linha)
            if m:
                valor = m.group(1).replace("$HOME", str(casa)).rstrip("/")
                if valor and valor != str(casa):
                    return Path(valor)
                break
    except OSError:
        pass
    return casa / "Documents"


def sem_markdown(linha: str) -> str:
    if linha.strip().startswith("|"):
        # linha de tabela: só as células, separadas por ·
        linha = " · ".join(c.strip() for c in re.split(r"(?<!\\)\|", linha.strip().strip("|")) if c.strip())
    s = re.sub(r"!\[([^\]]*)\]\([^)]*\)", lambda m: m.group(1) or "🖼 imagem", linha)
    s = re.sub(r"^\s*#+\s*", "", s)
    s = re.sub(r"^\s*[-*+]\s+\[[ xX]\]\s*", "", s)
    s = re.sub(r"^\s*[-*+]\s+", "", s)
    s = re.sub(r"^\s*\d+[.)]\s+", "", s)
    s = re.sub(r"^\s*>\s*", "", s)
    s = s.replace("**", "").replace("__", "").replace("`", "").replace("~~", "")
    s = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", s)
    return s.strip()


def normalizar(texto: str) -> str:
    """Minúsculas e sem acentos, para a busca."""
    t = unicodedata.normalize("NFD", texto.lower())
    return "".join(c for c in t if unicodedata.category(c) != "Mn")


def limpar_titulo(titulo: str) -> str:
    t = re.sub(r"[/\\\x00-\x1f]", " ", titulo or "").replace(" ", " ").strip()
    t = re.sub(r"^\.+", "", t).strip()
    return t[:80].strip()


class Armazem:
    def __init__(self) -> None:
        cfg = ler_config()
        bruto = cfg.get("notes_dir") or "$XDG_DOCUMENTS_DIR/Notes"
        bruto = bruto.replace("$XDG_DOCUMENTS_DIR", str(pasta_documentos()))
        self.dir = Path(os.path.expandvars(os.path.expanduser(bruto)))
        ext = str(cfg.get("extension") or "md").strip().lstrip(".") or "md"
        self.sufixo = "." + ext
        self.apagar_vazias = cfg.get("apagar_vazias", True) is not False
        self.ordem_padrao = cfg.get("ordem_notas") or "recentes"
        self.dir.mkdir(parents=True, exist_ok=True)
        (self.dir / PASTA_ARQUIVO).mkdir(exist_ok=True)
        self.meta: dict = {}
        self._resumos: dict[str, tuple] = {}
        self.carregar()

    # ── metadados ───────────────────────────────────────────────

    def carregar(self) -> None:
        try:
            m = json.loads((self.dir / META).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            m = {}
        if not isinstance(m, dict):
            m = {}
        # O codificador de JSON do Noctalia grava tabela vazia como []
        for chave, tipo in (("notas", dict), ("rotulos", dict), ("prefs", dict), ("arquivo", list), ("pastas", list)):
            if not isinstance(m.get(chave), tipo):
                m[chave] = tipo()
        m["pastas"] = [p for p in m["pastas"] if isinstance(p, dict) and isinstance(p.get("id"), str) and isinstance(p.get("nome"), str)]
        if not isinstance(m.get("manual"), list):
            m["manual"] = []  # ordem manual das notas (arrastar), por nome de arquivo
        self.meta = m

    def salvar_meta(self) -> None:
        destino = self.dir / META
        temporario = destino.with_name(META + ".tmp")
        temporario.write_text(json.dumps(self.meta, ensure_ascii=False), encoding="utf-8")
        os.replace(temporario, destino)

    def info(self, arquivo: str) -> dict:
        valor = self.meta["notas"].get(arquivo)
        return valor if isinstance(valor, dict) else {}

    def _mexer(self, arquivo: str, mudar) -> None:
        self.carregar()
        info = self.info(arquivo)
        mudar(info)
        self.meta["notas"][arquivo] = info
        self.salvar_meta()

    def definir_rotulo(self, cor: str, nome: str) -> None:
        self.carregar()
        nome = nome.strip()[:30]
        if nome:
            self.meta["rotulos"][cor] = nome
        else:
            self.meta["rotulos"].pop(cor, None)
        self.salvar_meta()

    def rotulo(self, cor: str | None) -> str:
        if not cor:
            return "Sem cor"
        nome = str(self.meta["rotulos"].get(cor) or "").strip()
        return nome or NOME_COR.get(cor, cor)

    def ordem(self) -> str:
        return self.meta.get("ordem") or self.ordem_padrao

    # Preferências de visualização junto dos dados (.notas.json "prefs"), como no
    # plugin: notas_modo ("cartoes" | "dia"), notas_dia_por ("criacao" | "edicao"), jira_por_dia
    def preferencia(self, chave: str, padrao=None):
        valor = self.meta["prefs"].get(chave)
        return padrao if valor is None else valor

    def definir_preferencia(self, chave: str, valor) -> None:
        self.carregar()
        self.meta["prefs"][chave] = valor
        self.salvar_meta()

    def notas_por_dia(self) -> bool:
        return self.preferencia("notas_modo", "cartoes") == "dia"

    # ── pastas ──────────────────────────────────────────────────
    # Organização das notas ({id, nome} em .notas.json "pastas"; a nota guarda o
    # id em "pasta"). Os arquivos continuam todos na pasta das notas, então o
    # cartão da área de trabalho, o lançador e a importação seguem vendo tudo.

    def pastas(self) -> list[dict]:
        """Na ordem em que a pessoa deixou (arrastando); as novas entram no fim."""
        return list(self.meta["pastas"])

    def reordenar_pasta(self, id_: str, alvo: str, depois: bool) -> None:
        self.carregar()
        pastas = self.meta["pastas"]
        mover = self.pasta(id_)
        if not mover or id_ == alvo or not self.pasta(alvo):
            return
        pastas.remove(mover)
        i = next(i for i, p in enumerate(pastas) if p["id"] == alvo)
        pastas.insert(i + 1 if depois else i, mover)
        self.salvar_meta()

    def pasta(self, id_: str | None) -> dict | None:
        return next((p for p in self.meta["pastas"] if p["id"] == id_), None) if id_ else None

    def nome_pasta(self, id_: str | None) -> str:
        p = self.pasta(id_)
        return p["nome"] if p else "Sem pasta"

    def criar_pasta(self, nome: str) -> str:
        self.carregar()
        id_ = f"p{int(time.time()):x}{random.randint(0, 0xFFFF):04x}"
        self.meta["pastas"].append({"id": id_, "nome": nome.strip()[:60] or "Nova pasta"})
        self.salvar_meta()
        return id_

    def renomear_pasta(self, id_: str, nome: str) -> None:
        self.carregar()
        p = self.pasta(id_)
        if p and nome.strip():
            p["nome"] = nome.strip()[:60]
            self.salvar_meta()

    def notas_da_pasta(self, id_: str) -> list[str]:
        return [a for a, info in self.meta["notas"].items() if isinstance(info, dict) and info.get("pasta") == id_]

    def apagar_pasta(self, id_: str) -> None:
        """Some a pasta; as notas dela ficam em "Sem pasta"."""
        self.carregar()
        self.meta["pastas"] = [p for p in self.meta["pastas"] if p["id"] != id_]
        for info in self.meta["notas"].values():
            if isinstance(info, dict) and info.get("pasta") == id_:
                info.pop("pasta", None)
        self.salvar_meta()

    def mover(self, arquivo: str, id_: str | None) -> None:
        def mudar(info):
            if id_ and self.pasta(id_):
                info["pasta"] = id_
            else:
                info.pop("pasta", None)
        self._mexer(arquivo, mudar)

    def definir_ordem(self, ordem: str) -> None:
        self.carregar()
        self.meta["ordem"] = ordem
        self.salvar_meta()

    # ── notas ───────────────────────────────────────────────────

    def caminho(self, arquivo: str) -> Path:
        return self.dir / arquivo

    def nome_base(self, arquivo: str) -> str:
        return arquivo[: -len(self.sufixo)] if arquivo.endswith(self.sufixo) else arquivo

    def nome_padrao(self, arquivo: str) -> bool:
        return PADRAO_DATA.match(self.nome_base(arquivo)) is not None

    def ler(self, arquivo: str) -> str:
        try:
            return self.caminho(arquivo).read_text(encoding="utf-8")
        except OSError:
            return ""

    def salvar(self, arquivo: str, texto: str) -> None:
        destino = self.caminho(arquivo)
        temporario = destino.with_name("." + destino.name + ".tmp")
        temporario.write_text(texto, encoding="utf-8")
        os.replace(temporario, destino)

    def resumo(self, arquivo: str, texto: str) -> tuple[str, str]:
        linhas = []
        em_codigo = False
        for linha in texto.splitlines():
            if linha.strip().startswith("```"):
                em_codigo = not em_codigo
            elif not re.fullmatch(r"\s*[-|: ]+\s*", linha):
                limpa = linha.strip() if em_codigo else sem_markdown(linha)
                if limpa:
                    linhas.append(limpa)
        if self.nome_padrao(arquivo):
            titulo = linhas.pop(0) if linhas else "Nova nota"
        else:
            titulo = self.nome_base(arquivo)
        sub = "  ·  ".join(linhas)
        return titulo, (sub[:240] + "…") if len(sub) > 240 else sub

    def listar(self) -> list[dict]:
        self.carregar()
        itens = []
        for p in self.dir.iterdir():
            nome = p.name
            if nome.startswith(".") or not nome.endswith(self.sufixo) or len(nome) <= len(self.sufixo):
                continue
            try:
                st = p.stat()
            except OSError:
                continue
            chave = (st.st_mtime_ns, st.st_size)
            cache = self._resumos.get(nome)
            if cache and cache[0] == chave:
                titulo, sub, vazio, palavras = cache[1]
            else:
                texto = self.ler(nome)
                titulo, sub = self.resumo(nome, texto)
                vazio, palavras = not texto.strip(), len(texto.split())
                self._resumos[nome] = (chave, (titulo, sub, vazio, palavras))
            info = self.info(nome)
            itens.append({
                "arquivo": nome, "titulo": titulo, "subtitulo": sub, "vazio": vazio, "palavras": palavras,
                "mtime": int(st.st_mtime), "criada": info.get("criada") or int(st.st_mtime),
                "cor": info.get("cor"), "fixada": info.get("fixada") is True,
                "pasta": info.get("pasta") if self.pasta(info.get("pasta")) else None,
            })
        ordem = self.ordem()
        manual = {a: i for i, a in enumerate(self.meta["manual"])}

        def chave(n):
            if ordem == "manual":
                # As que ainda não foram arrastadas ficam em cima, das mais novas
                return (not n["fixada"], manual.get(n["arquivo"], -1), -n["mtime"], n["arquivo"])
            if ordem == "nome":
                return (not n["fixada"], n["titulo"].lower(), n["arquivo"])
            if ordem == "criacao":
                return (not n["fixada"], -n["criada"], n["arquivo"])
            return (not n["fixada"], -n["mtime"], n["arquivo"])

        return sorted(itens, key=chave)

    def _nome_livre(self, base: str, pasta: str | None = None) -> str:
        prefixo = (self.dir / pasta) if pasta else self.dir
        nome = base + self.sufixo
        n = 2
        while (prefixo / nome).exists():
            nome = f"{base} ({n}){self.sufixo}"
            n += 1
        return nome

    def criar(self, titulo: str = "", conteudo: str = "", cor: str | None = None, pasta: str | None = None) -> str:
        self.carregar()
        base = limpar_titulo(titulo) or time.strftime("%Y-%m-%d %H.%M.%S")
        nome = self._nome_livre(base)
        self.salvar(nome, conteudo)
        info = {"criada": int(time.time())}
        if cor:
            info["cor"] = cor
        if pasta and self.pasta(pasta):
            info["pasta"] = pasta
        self.meta["notas"][nome] = info
        self.salvar_meta()
        return nome

    def renomear(self, arquivo: str, titulo: str) -> str:
        base = limpar_titulo(titulo)
        if not base or base == self.nome_base(arquivo):
            return arquivo
        self.carregar()
        novo = self._nome_livre(base)
        os.rename(self.caminho(arquivo), self.caminho(novo))
        info = self.meta["notas"].pop(arquivo, None)
        if info is not None:
            self.meta["notas"][novo] = info
        self.meta["manual"] = [novo if a == arquivo else a for a in self.meta["manual"]]
        self.salvar_meta()
        self._resumos.pop(arquivo, None)
        return novo

    def reordenar(self, arquivo: str, alvo: str, depois: bool) -> None:
        """Arrastou `arquivo` para antes/depois de `alvo`: a lista passa a ser manual,
        partindo da ordem que estava na tela."""
        if arquivo == alvo:
            return
        ordem = [n["arquivo"] for n in self.listar()]
        if arquivo not in ordem or alvo not in ordem:
            return
        ordem.remove(arquivo)
        i = ordem.index(alvo)
        ordem.insert(i + 1 if depois else i, arquivo)
        self.carregar()
        self.meta["manual"] = ordem
        self.meta["ordem"] = "manual"
        self.salvar_meta()

    def definir_cor(self, arquivo: str, cor: str | None) -> None:
        def mudar(info):
            if cor:
                info["cor"] = cor
            else:
                info.pop("cor", None)
        self._mexer(arquivo, mudar)

    def alternar_fixada(self, arquivo: str) -> bool:
        resultado = {}

        def mudar(info):
            if info.get("fixada"):
                info.pop("fixada", None)
                resultado["fixada"] = False
            else:
                info["fixada"] = True
                resultado["fixada"] = True
        self._mexer(arquivo, mudar)
        return resultado["fixada"]

    def apagar(self, arquivo: str):
        """Sem texto: some. Com texto: vai para as notas antigas (.arquivo/).
        Devolve ("apagada" | "arquivada", função que desfaz)."""
        self.carregar()
        texto = self.ler(arquivo)
        info = self.meta["notas"].get(arquivo)
        if not texto.strip() and self.apagar_vazias:
            self.caminho(arquivo).unlink(missing_ok=True)
            self.meta["notas"].pop(arquivo, None)
            self.salvar_meta()

            def desfazer():
                self.carregar()
                self.salvar(arquivo, texto)
                if info is not None:
                    self.meta["notas"][arquivo] = info
                self.salvar_meta()
            return "apagada", desfazer
        titulo, sub = self.resumo(arquivo, texto)
        destino = self._nome_livre(self.nome_base(arquivo), PASTA_ARQUIVO)
        os.rename(self.caminho(arquivo), self.dir / PASTA_ARQUIVO / destino)
        item = {
            "id": f"{int(time.time()):x}{random.randint(0, 0xFFFF):04x}",
            "tipo": "nota", "arquivo": destino, "original": arquivo,
            "titulo": titulo, "subtitulo": sub, "em": int(time.time()),
        }
        if isinstance(info, dict):
            item["info"] = info
            if info.get("cor"):
                item["cor"] = info["cor"]
        self.meta["arquivo"].append(item)
        self.meta["notas"].pop(arquivo, None)
        self.salvar_meta()
        self._resumos.pop(arquivo, None)

        def desfazer():
            self.carregar()
            atual = next((x for x in self.meta["arquivo"] if x.get("id") == item["id"]), None)
            if atual is None:
                return
            volta = self._nome_livre(self.nome_base(arquivo))
            os.rename(self.dir / PASTA_ARQUIVO / destino, self.caminho(volta))
            self.meta["arquivo"].remove(atual)
            if isinstance(info, dict):
                self.meta["notas"][volta] = info
            self.salvar_meta()
        return "arquivada", desfazer
