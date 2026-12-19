#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""verify_release.py — 加固版 6 项 ``release/`` 发行包验收。

用法（仓库根目录，推荐显式带 PyMuPDF）：
    uv run --with pymupdf python tools/verify_release.py
    uv run --with pymupdf python tools/verify_release.py <发行包目录>
    uv run --with pymupdf python tools/verify_release.py --negative-tests

检查项（输出契约：每条 `[NN] PASS|WARN|FAIL 名称 证据`，末行 `合计 N 项：PASS a · WARN b · FAIL c`；
仅当 0 WARN / 0 FAIL 时退出码 0）：

  M1 托管清单：`00_模板文件/.release_manifest.json` 可解析、schema/工具/源码提交合法、payload 路径
     安全有界、顶层恰好六项（00_模板文件/、01_写作区/、02_输出成品/、浙大论文助手.exe、快速上手指南.pdf、模板使用手册.pdf）。
  M2 逐文件 SHA-256：manifest 中每个 payload 文件存在、大小一致、SHA-256 一致。
  M3 磁盘文件集零多余：磁盘上（含隐藏文件）除 manifest 自身外的全部文件与 manifest 键集合完全相等；
     多一个未登记文件 → FAIL，少一个 → FAIL。
  SAFE 禁用项/禁词扫描：零 `.venv`/`__pycache__`/`.build`/`.quarto*`/node_modules/target 等目录；零
     `.py`/`.qmd`/`.docx`/`.tmp` 等非白名单文件；模板/写作区/README 文本零 quarto/qmd/pandoc/python/
     docx/@preview//--watch/Word 残留；手册/指南 PDF 文本零工具残留与禁词/AI 腔红线；手册 10–18 页、
     指南严格 8 页横版且内部 GOTO 链接全部有效。
  EXE 三处 SHA-256 一致：`release/浙大论文助手.exe` == 仓库根 `浙大论文助手.exe` ==
     `gui/target/release/zju-thesis-assistant.exe`。
  SMOKE 真实发行 exe `--smoke-test`：exit 0 且 `[smoke-test] PASS`。
  TEMP 独立临时副本：复制到 `%TEMP%`；用副本内自带的 verify_pdf_core.py 验交付预编 PDF；独立
     `typst compile` 重建主论文（3 次计时，中位 < 1.0 s、exit 0、stderr 空）+ 空缓存离线编译；
     `typst query` 取页数 → 重建自动测宽书脊并核宽；再次 verify_pdf_core 全 PASS；副本 exe `--smoke-test`。
  I2 真实 `release/` 零写：真实目录所有文件（含 manifest）的 SHA-256/size/mtime 在整个验收前后一致。
  NEG（仅 `--negative-tests`）：在独立 `%TEMP%` 副本上做两类负向实验并断言对应检查 FAIL：
    ① 篡改 `02_输出成品/博士论文.pdf` 1 字节 → M2 FAIL；
    ② 植入未登记文件 `01_写作区/leak.tmp` → M3 FAIL。

本脚本只写 `%TEMP%` 下的临时副本与可选 `--json` 输出；对传入的发行包只读。不结束任何进程。
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

TEMPLATE_ROOT = "00_模板文件"
WRITING_ROOT = "01_写作区"
OUTPUT_ROOT = "02_输出成品"
EXE_NAME = "浙大论文助手.exe"
GUIDE_NAME = "快速上手指南.pdf"
MANUAL_NAME = "模板使用手册.pdf"
MANUAL_REL = MANUAL_NAME
MAIN_REL = f"{WRITING_ROOT}/main.typ"
MAIN_PDF_REL = f"{OUTPUT_ROOT}/博士论文.pdf"
SPINE_REL = f"{TEMPLATE_ROOT}/spine.typ"
SPINE_PDF_REL = f"{OUTPUT_ROOT}/书脊.pdf"
MANIFEST_NAME = ".release_manifest.json"
MANIFEST_REL = f"{TEMPLATE_ROOT}/{MANIFEST_NAME}"
# 独立可选 DOCX 审阅导出 SOP：豁免面向 PDF 交付物的旧技术栈禁词扫描
# （manifest 中该文件的路径键同样从扫描文本中剔除）。
SOP_REL = f"{TEMPLATE_ROOT}/Agent-Docx-Export-SOP.md"
SCHEMA = "zju-release-manifest/1"
TOP_LEVEL = (TEMPLATE_ROOT, WRITING_ROOT, OUTPUT_ROOT, EXE_NAME, GUIDE_NAME, MANUAL_NAME)
GUI_EXE = ROOT / "gui" / "target" / "release" / "zju-thesis-assistant.exe"
ROOT_EXE = ROOT / EXE_NAME

TEMPLATE_EXTS = {".typ", ".csl", ".svg", ".png", ".jpg", ".jpeg", ".gif", ".md", ".pdf", ".json", ".txt"}
WRITING_EXTS = {".typ", ".bib", ".png", ".jpg", ".jpeg", ".svg", ".gif"}
OUTPUT_ALLOWED = {MAIN_PDF_REL, SPINE_PDF_REL}
FORBIDDEN_SEGMENTS = {
    ".venv", "venv", "__pycache__", ".build", "node_modules", ".git", ".quarto",
    ".quarto_ipynb", ".pytest_cache", ".tinymist", ".cache", "target", "typst-cache", ".uv",
    ".thesis_core",
}
FORBIDDEN_SUFFIXES = {
    ".tmp", ".pyc", ".pyo", ".qmd", ".docx", ".doc", ".log", ".aux", ".swp", ".swo",
    ".py", ".sh", ".ps1", ".bat", ".cmd", ".lua", ".pdb", ".res",
}

TOOL_TERMS = re.compile(
    r"quarto|qmd|pandoc|python-docx|docx|python|@preview/|--watch|\buv\s+run\b|\bword\b",
    re.IGNORECASE,
)
DOC_AI_TERMS = re.compile(
    r"凤头|猪肚|豹尾|书脊三角|令牌|会炸|盯着|误删比排版更贵|验收区间|不是[^\n。；]{0,40}而是",
    re.IGNORECASE,
)
TEXT_SUFFIXES = {".typ", ".bib", ".md", ".csl", ".json", ".txt", ".svg"}


def _utf8(stream) -> None:
    try:
        stream.reconfigure(encoding="utf-8", errors="replace")
    except (AttributeError, ValueError):
        pass


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def posix(path: str) -> str:
    return path.replace("\\", "/")


def short(h: str) -> str:
    return h[:12] + "…"


def list_payload(root: Path) -> list[str]:
    out = []
    for p in sorted(root.rglob("*")):
        if p.is_file():
            rel = posix(p.relative_to(root).as_posix())
            if rel != MANIFEST_REL:
                out.append(rel)
    return sorted(out)


def fingerprint(root: Path) -> dict[str, tuple]:
    out: dict[str, tuple] = {}
    for p in sorted(root.rglob("*")):
        rel = posix(p.relative_to(root).as_posix())
        st = p.stat()
        if p.is_file():
            out[rel] = ("f", sha256_file(p), st.st_size, st.st_mtime_ns)
        elif p.is_dir():
            out[rel] = ("d",)
    return out


@dataclass
class Check:
    name: str
    ok: bool
    detail: str
    warn: bool = False


@dataclass
class Report:
    checks: list[Check] = field(default_factory=list)
    width: int = 0

    def add(self, name: str, ok: bool, detail: str = "", *, warn_only: bool = False) -> None:
        self.checks.append(Check(name, bool(ok), detail, warn_only))
        self.width = max(self.width, len(name))

    @property
    def n_fail(self) -> int:
        return sum(c.ok is False and not c.warn for c in self.checks)

    @property
    def n_warn(self) -> int:
        return sum(c.ok is False and c.warn for c in self.checks)

    def dump(self) -> int:
        for i, c in enumerate(self.checks, 1):
            status = "PASS" if c.ok else ("WARN" if c.warn else "FAIL")
            print(f"[{i:02d}] {status:4} {c.name:<{self.width}} {c.detail}".rstrip())
        print("-" * 78)
        n_pass = sum(1 for c in self.checks if c.ok)
        print(
            f"合计 {len(self.checks)} 项：PASS {n_pass} · WARN {self.n_warn} · FAIL {self.n_fail}"
        )
        return 0 if self.n_fail == 0 and self.n_warn == 0 else 1


# ---------------------------------------------------------------------------
# 静态审计：M1 / M2 / M3 / SAFE / EXE
# ---------------------------------------------------------------------------
def static_checks(rep: Report, pkg: Path) -> dict | None:
    manifest: dict | None = None
    mpath = pkg / MANIFEST_REL
    if not mpath.is_file():
        rep.add("M1 manifest 存在且可解析", False, f"缺少 {MANIFEST_REL}")
    else:
        try:
            data = json.loads(mpath.read_text(encoding="utf-8"))
        except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
            rep.add("M1 manifest 存在且可解析", False, f"JSON 解析失败：{exc}")
            data = None
        if isinstance(data, dict):
            manifest = data
            schema_ok = (
                data.get("schema") == SCHEMA
                and data.get("tool") == "build_release.py"
                and isinstance(data.get("source_commit"), str)
                and re.fullmatch(r"[0-9a-f]{40}", data["source_commit"]) is not None
                and isinstance(data.get("files"), dict)
            )
            rep.add(
                "M1 manifest 存在且可解析",
                schema_ok,
                f"schema={data.get('schema')!r} · source_commit={str(data.get('source_commit'))[:12]}… · "
                f"built_at={data.get('built_at')}",
            )
        elif data is not None:
            rep.add("M1 manifest 存在且可解析", False, "JSON 顶层不是对象")

    files = manifest.get("files") if isinstance(manifest, dict) else None
    if manifest is None or not isinstance(files, dict) or not files:
        rep.add("M1 manifest 字段完整（files/compile/file_count）", False, "files 缺失或为空")
        return manifest

    listed = sorted(files.keys())
    malformed: list[str] = []
    unsafe: list[str] = []
    for rel, meta in files.items():
        if not isinstance(rel, str) or not rel or rel.startswith("/") or ".." in Path(rel).parts:
            unsafe.append(repr(rel))
            continue
        if rel == MANIFEST_REL:
            unsafe.append(f"{rel}（manifest 不应登记自身）")
            continue
        if not (
            isinstance(meta, dict)
            and isinstance(meta.get("sha256"), str)
            and re.fullmatch(r"[0-9a-f]{64}", meta["sha256"]) is not None
            and isinstance(meta.get("size"), int)
            and meta["size"] >= 0
        ):
            malformed.append(rel)
            continue
        if not (rel in (EXE_NAME, GUIDE_NAME, MANUAL_REL) or rel.startswith(
            (TEMPLATE_ROOT + "/", WRITING_ROOT + "/", OUTPUT_ROOT + "/")
        )):
            unsafe.append(rel)
    comp = manifest.get("compile")
    compile_ok = (
        isinstance(comp, dict)
        and isinstance(comp.get("pages"), int)
        and comp["pages"] > 0
        and isinstance(comp.get("spine_width_mm"), (int, float))
    )
    meta_ok = (
        manifest.get("file_count") == len(files)
        and manifest.get("top_level") == list(TOP_LEVEL)
        and compile_ok
        and not malformed
        and not unsafe
    )
    detail = (
        f"{len(files)} 条路径合法；file_count={manifest.get('file_count')}；compile.pages={comp.get('pages') if isinstance(comp, dict) else None}"
    )
    if malformed or unsafe or not meta_ok:
        bad = (malformed + unsafe)[:5]
        detail = f"malformed={malformed[:4]} unsafe={unsafe[:4]} compile_ok={compile_ok} file_count={manifest.get('file_count')}"
    rep.add("M1 manifest 字段完整（files/compile/file_count）", meta_ok, detail)

    # ── 顶层六项 ──────────────────────────────────────────────────────────
    try:
        tops = sorted(p.name for p in pkg.iterdir())
    except OSError as exc:
        rep.add("M1 顶层恰好六项", False, f"无法列目录：{exc}")
        tops = []
    expect_tops = sorted(TOP_LEVEL)
    types_ok = (
        (pkg / TEMPLATE_ROOT).is_dir()
        and (pkg / WRITING_ROOT).is_dir()
        and (pkg / OUTPUT_ROOT).is_dir()
        and (pkg / EXE_NAME).is_file()
        and (pkg / GUIDE_NAME).is_file()
        and (pkg / MANUAL_REL).is_file()
    )
    rep.add(
        "M1 顶层恰好六项（3 目录 + 3 文件，零多余）",
        tops == expect_tops and types_ok,
        "、".join(tops) if tops == expect_tops and types_ok else f"实际 {tops}；类型齐全={types_ok}",
    )

    # ── M2 文件存在 / 大小 / SHA-256 ─────────────────────────────────────
    missing = [rel for rel in listed if not (pkg / rel).is_file()]
    rep.add(
        "M2 manifest 所列文件全部存在",
        not missing,
        f"{len(listed)}/{len(listed)} 存在" if not missing else f"缺失 {missing[:5]}",
    )
    bad_size: list[str] = []
    bad_hash: list[str] = []
    for rel in listed:
        p = pkg / rel
        if not p.is_file():
            continue
        meta = files[rel]
        if not isinstance(meta, dict) or not isinstance(meta.get("size"), int):
            continue
        actual_size = p.stat().st_size
        if actual_size != meta["size"]:
            bad_size.append(f"{rel} 期望 {meta['size']} / 实际 {actual_size}")
            continue
        actual = sha256_file(p)
        if actual != meta.get("sha256"):
            bad_hash.append(
                f"{rel}: manifest {short(str(meta.get('sha256')))} / 磁盘 {short(actual)}"
            )
    rep.add(
        "M2 逐文件大小与 manifest 一致",
        not bad_size,
        f"{len(listed)}/{len(listed)} 大小匹配" if not bad_size else "；".join(bad_size[:4]),
    )
    rep.add(
        "M2 逐文件 SHA-256 与 manifest 一致",
        not bad_hash,
        f"{len(listed)}/{len(listed)} 文件哈希匹配" if not bad_hash else "；".join(bad_hash[:4]),
    )

    # ── M3 磁盘文件集 == manifest 键集合 ─────────────────────────────────
    disk = list_payload(pkg)
    extra = sorted(set(disk) - set(listed))
    lost = sorted(set(listed) - set(disk))
    rep.add(
        "M3 磁盘文件集零多余文件（未登记即 FAIL）",
        not extra,
        f"{len(disk)} 个 payload 文件，未登记 0 个" if not extra else f"未登记 {len(extra)} 个：{extra[:5]}",
    )
    rep.add(
        "M3 磁盘文件集无缺失文件",
        not lost,
        "0 个缺失" if not lost else f"缺失 {lost[:5]}",
    )

    # ── SAFE 目录 / 后缀 / 白名单 ────────────────────────────────────────
    bad_dirs: list[str] = []
    for p in pkg.rglob("*"):
        if p.is_dir():
            if p.name in FORBIDDEN_SEGMENTS or p.name.startswith(".quarto"):
                bad_dirs.append(posix(p.relative_to(pkg).as_posix()))
    rep.add(
        "SAFE 零 .venv/__pycache__/.build/.quarto*/node_modules/target 等禁用目录",
        not bad_dirs,
        "0 个禁用目录" if not bad_dirs else str(bad_dirs[:5]),
    )
    bad_type: list[str] = []
    for rel in disk:
        name = rel.rsplit("/", 1)[-1]
        sfx = Path(name).suffix.lower()
        parts = rel.split("/")
        if any(seg in FORBIDDEN_SEGMENTS or seg.startswith(".quarto") for seg in parts[:-1]):
            bad_type.append(f"{rel}（禁用目录）")
            continue
        if sfx in FORBIDDEN_SUFFIXES or name.startswith(".quarto"):
            bad_type.append(rel)
            continue
        if rel in OUTPUT_ALLOWED:
            continue
        if rel in (EXE_NAME, GUIDE_NAME, MANUAL_REL):
            continue
        if parts[0] == TEMPLATE_ROOT and (sfx in TEMPLATE_EXTS or name == ".gitkeep"):
            continue
        if parts[0] == WRITING_ROOT and (sfx in WRITING_EXTS or name == ".gitkeep"):
            continue
        bad_type.append(rel)
    rep.add(
        "SAFE 零 Quarto/Python/脚本/docx 文件；全部在类型白名单内",
        not bad_type,
        "文件类型全部合法" if not bad_type else "越界：" + "；".join(bad_type[:6]),
    )

    # 必需结构文件
    required = [
        f"{TEMPLATE_ROOT}/README.md", MANUAL_REL, f"{TEMPLATE_ROOT}/lib.typ",
        f"{TEMPLATE_ROOT}/components.typ", f"{TEMPLATE_ROOT}/book.typ", SPINE_REL,
        f"{TEMPLATE_ROOT}/tokens.typ",
        f"{WRITING_ROOT}/main.typ", f"{WRITING_ROOT}/01_前置/00_论文信息.typ",
        f"{WRITING_ROOT}/03_后置/90_参考文献.typ", f"{WRITING_ROOT}/references.bib",
        MAIN_PDF_REL, SPINE_PDF_REL, EXE_NAME, GUIDE_NAME, MANUAL_REL,
    ]
    req_missing = [r for r in sorted(set(required)) if r not in disk]
    out_actual = sorted(r for r in disk if r.startswith(OUTPUT_ROOT + "/"))
    rep.add(
        "结构 必需交付文件齐全；02_输出成品 仅 博士论文.pdf + 书脊.pdf",
        not req_missing and out_actual == sorted(OUTPUT_ALLOWED),
        "全部就位" if not req_missing and out_actual == sorted(OUTPUT_ALLOWED)
        else f"缺失 {req_missing[:5]}；输出目录={out_actual}",
    )

    # ── SAFE 文本禁词 ────────────────────────────────────────────────────
    text_hits: list[str] = []
    scan_list = disk + [MANIFEST_REL]
    scanned = 0
    for rel in scan_list:
        p = pkg / rel
        if rel == SOP_REL:
            continue
        if not p.is_file() or Path(rel).suffix.lower() not in TEXT_SUFFIXES:
            continue
        try:
            text = p.read_text(encoding="utf-8", errors="replace")
        except OSError as exc:
            text_hits.append(f"{rel}: 不可读 {exc}")
            continue
        scanned += 1
        if rel == MANIFEST_REL:
            text = text.replace(SOP_REL, "")
        for no, line in enumerate(text.splitlines(), 1):
            m = TOOL_TERMS.search(line)
            if m:
                text_hits.append(f"{rel}:{no} 命中 {m.group(0)!r}")
    rep.add(
        "SAFE 模板/写作区/README 文本零 quarto/qmd/pandoc/python/docx/@preview/--watch/Word",
        not text_hits,
        f"扫描 {scanned} 个文本文件（豁免 {SOP_REL}），0 命中"
        if not text_hits else "；".join(text_hits[:6]),
    )

    audit_docs(rep, pkg)
    audit_exe(rep, pkg)
    return manifest


def audit_docs(rep: Report, pkg: Path) -> None:
    """手册 10–18 页、指南 8 页横版、禁词零命中、GOTO 链接全部有效。"""
    import pymupdf

    doc_stats: dict[str, str] = {}
    ban_hits: list[str] = []
    goto_bad: list[str] = []
    goto_total = 0
    per_doc_goto: dict[str, int] = {}
    for label, rel in (("手册", MANUAL_REL), ("指南", GUIDE_NAME)):
        p = pkg / rel
        if not p.is_file() or p.stat().st_size == 0:
            continue
        try:
            doc = pymupdf.open(p)
        except Exception as exc:  # noqa: BLE001 - 坏产物必须暴露成 FAIL
            rep.add(f"PDF {label} 可解析", False, f"{exc}")
            continue
        pages = doc.page_count
        doc_stats[label] = f"{pages} 页"
        if label == "手册":
            sizes = {(round(doc[i].rect.width, 1), round(doc[i].rect.height, 1)) for i in range(pages)}
            rep.add(
                "DOC 模板使用手册 10–18 页（舒展版式 A4）",
                10 <= pages <= 18 and len(sizes) == 1,
                f"{pages} 页；页面 {sorted(sizes)}",
            )
        else:
            sizes = {(round(doc[i].rect.width, 1), round(doc[i].rect.height, 1)) for i in range(pages)}
            landscape = all(w > h for w, h in sizes) and len(sizes) == 1
            rep.add(
                "DOC 快速上手指南严格 8 页横版",
                pages == 8 and landscape,
                f"{pages} 页；页面 {sorted(sizes)}；landscape={landscape}",
            )
        for i in range(pages):
            page = doc[i]
            try:
                text = page.get_text()
            except Exception as exc:  # noqa: BLE001
                ban_hits.append(f"{label} p{i + 1}: 文本不可读 {exc}")
                continue
            for no, line in enumerate(text.splitlines(), 1):
                m = TOOL_TERMS.search(line) or DOC_AI_TERMS.search(line)
                if m:
                    ban_hits.append(f"{label} p{i + 1}:{no} 命中 {m.group(0)!r}")
            try:
                links = page.get_links()
            except Exception as exc:  # noqa: BLE001
                goto_bad.append(f"{label} p{i + 1}: 链接不可读 {exc}")
                continue
            for lk in links:
                kind = lk.get("kind")
                if kind == pymupdf.LINK_GOTO:
                    goto_total += 1
                    per_doc_goto[label] = per_doc_goto.get(label, 0) + 1
                    to = lk.get("page", -1)
                    if not isinstance(to, int) or not (0 <= to < pages):
                        goto_bad.append(f"{label} p{i + 1}: GOTO→{to}")
        doc.close()
    rep.add(
        "DOC 手册/指南 PDF 文本零工具残留与禁词/AI 腔红线",
        not ban_hits and len(doc_stats) == 2,
        ("；".join(f"{k} {v}" for k, v in doc_stats.items())) if not ban_hits
        else "；".join(ban_hits[:6]),
    )
    rep.add(
        "DOC 手册/指南内部 GOTO 链接 100% 有效（手册目录至少 1 条）",
        not goto_bad and len(doc_stats) == 2 and per_doc_goto.get("手册", 0) > 0,
        f"GOTO 共 {goto_total} 条全部指向有效页（手册 {per_doc_goto.get('手册', 0)} / 指南 {per_doc_goto.get('指南', 0)}）"
        if not goto_bad and len(doc_stats) == 2 and per_doc_goto.get("手册", 0) > 0
        else ("；".join(goto_bad[:5]) or f"手册 GOTO 数 {per_doc_goto.get('手册', 0)}（应为 > 0）"),
    )


def audit_exe(rep: Report, pkg: Path) -> None:
    candidates = [
        ("release exe", pkg / EXE_NAME),
        ("仓库根 exe", ROOT_EXE),
        ("gui target exe", GUI_EXE),
    ]
    hashes: dict[str, str | None] = {}
    for name, path in candidates:
        if path.is_file() and path.stat().st_size > 0:
            hashes[name] = sha256_file(path)
        else:
            hashes[name] = None
    present = [h for h in hashes.values() if h]
    same = len(present) == 3 and len(set(present)) == 1
    if same:
        h = present[0]
        detail = f"3/3 同哈希 {short(h)}（{h}；{candidates[0][1].stat().st_size} 字节）"
    else:
        detail = "；".join(f"{k}={short(v) if v else '缺失'}" for k, v in hashes.items())
    rep.add("EXE 三处 SHA-256 一致（release/仓库根/gui target）", same, detail)


# ---------------------------------------------------------------------------
# 输出解析 / 子进程
# ---------------------------------------------------------------------------
SUMMARY_RE = re.compile(r"合计\s+(\d+)\s*项：PASS\s+(\d+)\s*·\s*WARN\s+(\d+)\s*·\s*FAIL\s+(\d+)")


def parse_core_output(stdout: str) -> tuple[int, int, int, int] | None:
    lines = [ln for ln in stdout.splitlines() if ln.strip()]
    for ln in reversed(lines[-3:]):
        m = SUMMARY_RE.search(ln)
        if m:
            return tuple(int(x) for x in m.groups())  # type: ignore[return-value]
    return None


def run_verify_core(copy: Path, uv: str | None) -> tuple[int, str, str]:
    script = copy / "tools" / "verify_pdf_core.py"
    if uv:
        cmd = [uv, "run", "--with", "pymupdf", "python", str(script), MAIN_PDF_REL]
    else:
        cmd = [sys.executable, str(script), MAIN_PDF_REL]
    env = dict(os.environ)
    env["PYTHONIOENCODING"] = "utf-8"
    proc = subprocess.run(
        cmd, cwd=str(copy), capture_output=True, text=True, encoding="utf-8",
        errors="replace", timeout=300, env=env,
    )
    return proc.returncode, proc.stdout, proc.stderr


def run_exe_smoke(pkg: Path) -> tuple[int, str, str]:
    exe = pkg / EXE_NAME
    env = dict(os.environ)
    env["PYTHONIOENCODING"] = "utf-8"
    try:
        proc = subprocess.run(
            [str(exe), "--smoke-test"], cwd=str(pkg), capture_output=True, text=True,
            encoding="utf-8", errors="replace", timeout=120, env=env,
        )
        return proc.returncode, proc.stdout, proc.stderr
    except (OSError, subprocess.SubprocessError) as exc:
        return -1, "", str(exc)


def pick_line(stdout: str, needles: tuple[str, ...]) -> str:
    for ln in stdout.splitlines():
        if any(n in ln for n in needles):
            return ln.strip()
    return ""


def smoke_ok(rc: int, stdout: str, stderr: str) -> bool:
    if rc != 0:
        return False
    if "[smoke-test] PASS" not in stdout:
        return False
    if "[smoke-test] FAIL" in stdout or "FAIL:" in stderr:
        return False
    return True


# ---------------------------------------------------------------------------
# 临时副本：独立重建 + 独立 verify_pdf_core + 副本 smoke
# ---------------------------------------------------------------------------
def temp_checks(rep: Report, pkg: Path, manifest: dict | None, tmp: Path, typst: str, uv: str | None) -> None:
    import pymupdf

    copy = tmp / "pkg"
    shutil.copytree(pkg, copy, copy_function=shutil.copy2)

    # 交付预编 PDF 的独立核验（不信任构建日志，直接读包内 PDF 与包内校验器）。
    pre_rep = Report()
    static_checks_for_copy(pre_rep, copy)
    rep.add(
        "TEMP 临时副本完整且独立复核 M2/M3 全 PASS",
        pre_rep.n_fail == 0 and pre_rep.n_warn == 0,
        f"副本 {copy}；M2/M3 {sum(1 for c in pre_rep.checks if c.ok)} 项 PASS"
        if pre_rep.n_fail == 0 else f"副本静态复核 FAIL {pre_rep.n_fail} 项",
    )

    try:
        shipped = pymupdf.open(copy / MAIN_PDF_REL)
        shipped_pages = shipped.page_count
        bookmarks = len(shipped.get_toc())
        links = sum(len(shipped[i].get_links()) for i in range(shipped_pages))
        shipped.close()
    except Exception as exc:  # noqa: BLE001
        shipped_pages, bookmarks, links = -1, 0, 0
        rep.add("TEMP 交付预编 博士论文.pdf 可解析", False, f"{exc}")
    want_pages = manifest.get("compile", {}).get("pages") if isinstance(manifest, dict) else None
    rep.add(
        "TEMP 交付预编 博士论文.pdf 页数与 manifest.compile.pages 一致",
        shipped_pages > 0 and shipped_pages == want_pages,
        f"{shipped_pages} 页 / {bookmarks} 书签 / {links} 链接；manifest {want_pages} 页",
    )

    tools_dir = copy / "tools"
    tools_dir.mkdir(exist_ok=False)
    shutil.copyfile(ROOT / "tools" / "verify_pdf_core.py", tools_dir / "verify_pdf_core.py")

    # 1) 先验交付预编 PDF（临时副本用副本自带 verify_pdf_core.py，ROOT=副本根）。
    rc, out, err = run_verify_core(copy, uv)
    parsed = parse_core_output(out)
    ok = rc == 0 and parsed is not None and parsed[2] == 0 and parsed[3] == 0 and parsed[0] == parsed[1]
    detail = (
        f"exit {rc}；{parsed[0]} 项 PASS / {parsed[2]} WARN / {parsed[3]} FAIL（交付预编 PDF，副本自带校验器）"
        if parsed else f"exit {rc}；未能解析校验摘要：{(out or err).strip().splitlines()[-1][:180:] if (out or err).strip() else '无输出'}"
    )
    rep.add("TEMP verify_pdf_core（交付预编 PDF）全 PASS", ok, detail)

    if not typst:
        rep.add("TEMP 独立 typst compile（主论文 ×3 计时）", False, "找不到 typst CLI")
        return
    # 2) 独立 typst compile 三次计时（直接命令行，exit 0、stderr 空）。
    times: list[float] = []
    compile_errs: list[str] = []
    for _ in range(3):
        t0 = time.perf_counter()
        proc = subprocess.run(
            [typst, "compile", "--root", ".", MAIN_REL, MAIN_PDF_REL],
            cwd=str(copy), capture_output=True, timeout=120,
        )
        times.append(time.perf_counter() - t0)
        if proc.returncode != 0:
            compile_errs.append(f"exit {proc.returncode}: {proc.stderr.decode('utf-8', 'replace')[:200]}")
        elif proc.stderr.strip():
            compile_errs.append(f"stderr: {proc.stderr.decode('utf-8', 'replace')[:200]}")
    med = sorted(times)[len(times) // 2] if times else float("inf")
    rep.add(
        "TEMP 独立 typst compile 主论文 ×3：exit 0、0 警告、中位 < 1.0 s",
        not compile_errs and med < 1.0,
        " / ".join(f"{t:.3f} s" for t in times) + f"；中位 {med:.3f} s；stderr 空"
        if not compile_errs else "；".join(compile_errs[:2]),
    )
    try:
        doc = pymupdf.open(copy / MAIN_PDF_REL)
        rebuilt_pages = doc.page_count
        doc.close()
    except Exception as exc:  # noqa: BLE001
        rebuilt_pages = -1
        rep.add("TEMP 重建主 PDF 可解析", False, f"{exc}")

    # 3) 空缓存离线编译（不联网、不读 @preview）。
    empty_pkg = tmp / "offline-package-path"
    empty_cache = tmp / "offline-package-cache"
    empty_pkg.mkdir()
    empty_cache.mkdir()
    proc = subprocess.run(
        [
            typst, "compile", "--root", ".",
            "--package-path", str(empty_pkg), "--package-cache-path", str(empty_cache),
            MAIN_REL, MAIN_PDF_REL,
        ],
        cwd=str(copy), capture_output=True, timeout=120,
    )
    leftover = list(empty_pkg.iterdir()) + list(empty_cache.iterdir())
    rep.add(
        "TEMP 空 package-path/cache 离线编译：exit 0、0 下载",
        proc.returncode == 0 and not proc.stderr.strip() and not leftover,
        "exit 0、stderr 空、包缓存目录保持为空（0 下载）"
        if proc.returncode == 0 and not proc.stderr.strip() and not leftover
        else f"exit {proc.returncode} stderr={proc.stderr.decode('utf-8', 'replace')[:160]!r} 缓存残留={len(leftover)}",
    )

    # 4) typst query 取总页数 N。
    qproc = subprocess.run(
        [typst, "query", "--root", ".", MAIN_REL, "<zju-pages>", "--one", "--field", "value"],
        cwd=str(copy), capture_output=True, timeout=120,
    )
    qtext = qproc.stdout.decode("utf-8", "replace").strip()
    try:
        n_pages = int(qtext)
    except ValueError:
        n_pages = -1
    rep.add(
        "TEMP typst query zju-pages 返回整数 N 且与重建 PDF 页数一致",
        qproc.returncode == 0 and n_pages > 0 and rebuilt_pages == n_pages,
        f"query→{qtext!r}（exit {qproc.returncode}）；重建 PDF {rebuilt_pages} 页",
    )

    # 5) 书脊重建（自动测宽）+ 宽度实测。
    t0 = time.perf_counter()
    sproc = subprocess.run(
        [typst, "compile", "--root", ".", "--input", f"pages={n_pages}", SPINE_REL, SPINE_PDF_REL],
        cwd=str(copy), capture_output=True, timeout=120,
    )
    spine_s = time.perf_counter() - t0
    expected_mm = max(8.0, -(-max(n_pages, 1) // 2) * 0.1 + 2.0)
    actual_mm = float("nan")
    spine_pages = -1
    if sproc.returncode == 0 and (copy / SPINE_PDF_REL).is_file():
        try:
            sdoc = pymupdf.open(copy / SPINE_PDF_REL)
            spine_pages = sdoc.page_count
            actual_mm = sdoc[0].rect.width * 25.4 / 72.0
            sdoc.close()
        except Exception:  # noqa: BLE001
            pass
    rep.add(
        "TEMP 自动测宽书脊重建：exit 0、1 页、宽度符合 max(8, ceil(N/2)×0.1+2) mm",
        sproc.returncode == 0 and not sproc.stderr.strip() and spine_pages == 1
        and abs(actual_mm - expected_mm) <= 0.15,
        f"query N={n_pages} → 期望 {expected_mm:.2f} mm / 实测 {actual_mm:.2f} mm / {spine_pages} 页 / {spine_s:.3f} s"
        + ("" if not sproc.stderr.strip() else f"；stderr={sproc.stderr.decode('utf-8', 'replace')[:120]}"),
    )

    # 6) 重建后的 PDF 再跑一次独立 verify_pdf_core（含新鲜度、书脊宽度）。
    rc2, out2, err2 = run_verify_core(copy, uv)
    parsed2 = parse_core_output(out2)
    ok2 = rc2 == 0 and parsed2 is not None and parsed2[2] == 0 and parsed2[3] == 0 and parsed2[0] == parsed2[1]
    detail2 = (
        f"exit {rc2}；{parsed2[0]} 项 PASS / {parsed2[2]} WARN / {parsed2[3]} FAIL（副本独立重建后的 PDF）"
        if parsed2 else f"exit {rc2}；未能解析校验摘要：{(out2 or err2).strip().splitlines()[-1][:180:] if (out2 or err2).strip() else '无输出'}"
    )
    rep.add("TEMP verify_pdf_core（独立重建后的 PDF）全 PASS", ok2, detail2)

    # 7) 副本 exe --smoke-test（检验 release 单拓扑：exe 位于发行包根）。
    rc3, out3, err3 = run_exe_smoke(copy)
    line = pick_line(out3, ("就绪", "项目根", "PASS"))
    rep.add(
        "TEMP 发行副本 exe --smoke-test PASS（单拓扑识别副本根目录）",
        smoke_ok(rc3, out3, err3),
        f"exit {rc3}；{line[:150]}" if rc3 == 0 else f"exit {rc3}；stderr={err3.strip()[-200:]}",
    )


def static_checks_for_copy(rep: Report, copy: Path) -> None:
    """轻量静态复核：M1 manifest、M2 全部哈希、M3 文件集（供副本完整性确认）。"""
    mpath = copy / MANIFEST_REL
    if not mpath.is_file():
        rep.add("副本 manifest 存在", False, "缺少 manifest")
        return
    try:
        manifest = json.loads(mpath.read_text(encoding="utf-8"))
        files = manifest["files"]
        assert isinstance(files, dict)
    except Exception as exc:  # noqa: BLE001
        rep.add("副本 manifest 可解析", False, str(exc))
        return
    listed = sorted(files.keys())
    missing = [r for r in listed if not (copy / r).is_file()]
    bad = [r for r in listed if (copy / r).is_file() and sha256_file(copy / r) != files[r].get("sha256")]
    disk = list_payload(copy)
    extra = sorted(set(disk) - set(listed))
    lost = sorted(set(listed) - set(disk))
    rep.add("副本 M2 全部哈希一致", not missing and not bad, f"{len(listed)} 文件")
    rep.add("副本 M3 文件集一致", not extra and not lost and not missing, f"{len(disk)} 文件")


# ---------------------------------------------------------------------------
# 负向实验（仅 %TEMP% 副本）
# ---------------------------------------------------------------------------
def negative_checks(rep: Report, pkg: Path, tmp_root: Path, keep: bool) -> None:
    # NEG-1：篡改 博士论文.pdf 恰好 1 字节 → M2 FAIL。
    d1 = Path(tempfile.mkdtemp(prefix="zju-neg-tamper-", dir=str(tmp_root)))
    p1 = d1 / "pkg"
    shutil.copytree(pkg, p1, copy_function=shutil.copy2)
    target = p1 / MAIN_PDF_REL
    before = target.read_bytes()
    before_hash = sha256_bytes(before)
    mut = bytearray(before)
    pos = len(mut) // 2
    mut[pos] ^= 0x01
    target.write_bytes(bytes(mut))
    after_hash = sha256_file(target)
    diff_bytes = sum(1 for a, b in zip(before, mut) if a != b) + abs(len(mut) - len(before))
    r1 = Report()
    static_checks_for_copy(r1, p1)
    m2_fail = any(c.name.startswith("副本 M2") and not c.ok for c in r1.checks)
    m3_pass = all(c.ok for c in r1.checks if c.name.startswith("副本 M3"))
    ok1 = m2_fail and m3_pass and before_hash != after_hash and diff_bytes == 1 and len(mut) == len(before)
    overall1 = "FAIL（符合预期）" if (m2_fail or not m3_pass) else "PASS（漏检!）"
    rep.add(
        "NEG-1 篡改 博士论文.pdf 恰好 1 字节 → M2 FAIL（预期）",
        ok1,
        f"size {len(before)}→{len(mut)}（不变）；翻转 {diff_bytes} 字节；哈希 {short(before_hash)}→{short(after_hash)}；"
        f"M2={'FAIL' if m2_fail else 'PASS(未检出!)'}；M3={'PASS' if m3_pass else 'FAIL'}；整体 {overall1}",
    )
    if not keep:
        shutil.rmtree(d1, ignore_errors=True)

    # NEG-2：植入未登记文件 01_写作区/leak.tmp → M3 FAIL。
    d2 = Path(tempfile.mkdtemp(prefix="zju-neg-leak-", dir=str(tmp_root)))
    p2 = d2 / "pkg"
    shutil.copytree(pkg, p2, copy_function=shutil.copy2)
    leak = p2 / WRITING_ROOT / "leak.tmp"
    leak.write_bytes(b"unregistered leak fixture\n")
    r2 = Report()
    static_checks_for_copy(r2, p2)
    m2_pass2 = all(c.ok for c in r2.checks if c.name.startswith("副本 M2"))
    m3_check = next((c for c in r2.checks if c.name.startswith("副本 M3")), None)
    m3_fail2 = m3_check is not None and not m3_check.ok
    ok2 = m2_pass2 and m3_fail2 and leak.is_file()
    overall2 = "FAIL（符合预期）" if ((not m2_pass2) or m3_fail2) else "PASS（漏检!）"
    rep.add(
        "NEG-2 植入未登记文件 01_写作区/leak.tmp → M3 FAIL（预期）",
        ok2,
        f"植入 1 文件；M2={'PASS' if m2_pass2 else 'FAIL'}；M3={'FAIL' if m3_fail2 else 'PASS(漏检!)'}；整体 {overall2}",
    )
    if not keep:
        shutil.rmtree(d2, ignore_errors=True)


# ---------------------------------------------------------------------------
# 主流程
# ---------------------------------------------------------------------------
def main(argv: list[str] | None = None) -> int:
    _utf8(sys.stdout)
    _utf8(sys.stderr)

    # 无 PyMuPDF 时自动经 uv 重入（方便直接 `python tools/verify_release.py`）。
    try:
        import pymupdf  # noqa: F401
    except ImportError:
        if os.environ.get("ZJU_VERIFY_REEXEC") != "1":
            uv = shutil.which("uv")
            if uv:
                env = dict(os.environ)
                env["ZJU_VERIFY_REEXEC"] = "1"
                os.execvpe(uv, [uv, "run", "--with", "pymupdf", "python", str(Path(__file__).resolve()), *sys.argv[1:]], env)
        print("需要 PyMuPDF：请用 `uv run --with pymupdf python tools/verify_release.py` 运行。", file=sys.stderr)
        return 2

    ap = argparse.ArgumentParser(description="加固版 ZJU_thesis_typst release/ 六项发行包验收")
    ap.add_argument("release_dir", nargs="?", default=str(ROOT / "release"), help="待验收发行包（默认 <仓库根>/release）")
    ap.add_argument("--negative-tests", "--negative", dest="negative", action="store_true",
                    help="额外在 %%TEMP%% 独立副本上执行篡改 PDF 与植入 leak.tmp 两个负向实验")
    ap.add_argument("--keep-temp", action="store_true", help="保留临时副本便于排查（默认清理）")
    ap.add_argument("--json", type=Path, default=None, help="把结构化结果另写到指定文件（不得位于被检发行包内）")
    args = ap.parse_args(argv)

    pkg = Path(args.release_dir)
    pkg = pkg.resolve() if pkg.is_absolute() else (Path.cwd() / pkg).resolve()
    rep = Report()
    if not pkg.is_dir():
        rep.add("发行包目录存在", False, str(pkg))
        return rep.dump()

    fp_before = fingerprint(pkg)
    n_files_before = sum(1 for v in fp_before.values() if v[0] == "f")
    print(f"# verify_release.py · 待检发行包 {pkg}")

    manifest = static_checks(rep, pkg)

    # 真实发行 exe smoke（只读入口；I2 前后指纹会验证它没有写真实目录）。
    rc, out, err = run_exe_smoke(pkg)
    line = pick_line(out, ("就绪", "项目根", "PASS"))
    rep.add(
        "SMOKE 真实 release/ 浙大论文助手.exe --smoke-test PASS",
        smoke_ok(rc, out, err),
        f"exit {rc}；{line[:160]}" if rc == 0 else f"exit {rc}；stderr={err.strip()[-240:]}",
    )

    typst = shutil.which("typst") or shutil.which("typst.exe")
    uv = shutil.which("uv")
    tmp_root = Path(tempfile.mkdtemp(prefix="zju-release-verify-"))
    try:
        if typst:
            ver = subprocess.run([typst, "--version"], capture_output=True, timeout=20)
            vtxt = ver.stdout.decode("utf-8", "replace").strip()
            exp = manifest.get("typst_version") if isinstance(manifest, dict) else None
            rep.add(
                "TYPST 本机版本与 manifest.typst_version 一致",
                ver.returncode == 0 and bool(exp) and vtxt == exp,
                f"本机 {vtxt!r} / manifest {exp!r}",
            )
        else:
            rep.add("TYPST 本机 CLI 可用", False, "找不到 typst")
        temp_checks(rep, pkg, manifest, tmp_root, typst or "", uv)
        if args.negative:
            negative_checks(rep, pkg, tmp_root, args.keep_temp)
    finally:
        if args.keep_temp:
            print(f"# 临时目录保留于 {tmp_root}")
        else:
            shutil.rmtree(tmp_root, ignore_errors=True)

    # I2：真实/被检发行包目录全程零写。
    fp_after = fingerprint(pkg)
    changed: list[str] = []
    for rel in sorted(set(fp_before) | set(fp_after)):
        if fp_before.get(rel) != fp_after.get(rel):
            changed.append(rel)
    label = "真实 release/" if pkg == (ROOT / "release").resolve() else "被检发行包目录"
    rep.add(
        f"I2 {label}零写（文件 SHA-256/size/mtime 与目录项前后一致）",
        not changed and fp_before == fp_after,
        f"{n_files_before} 文件前后指纹一致；审计/真实 exe smoke 未改任何字节或时间戳"
        if not changed else f"发生变化：{changed[:8]}",
    )

    if args.json is not None:
        out_path = Path(args.json)
        try:
            inside = pkg in out_path.resolve().parents or out_path.resolve() == pkg
        except OSError:
            inside = False
        if inside:
            print("[verify] --json 路径不得位于被检发行包内", file=sys.stderr)
            return 2
        payload = {
            "package": str(pkg),
            "checks": [
                {"name": c.name, "status": "PASS" if c.ok else ("WARN" if c.warn else "FAIL"), "detail": c.detail}
                for c in rep.checks
            ],
            "summary": {"total": len(rep.checks), "pass": sum(1 for c in rep.checks if c.ok),
                        "warn": rep.n_warn, "fail": rep.n_fail},
        }
        out_path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return rep.dump()


if __name__ == "__main__":
    sys.exit(main())
