#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""build_release.py — 从干净提交打包 6 项顶层 ``release/`` 分发包（纯 Typst 收束版）。

分发包顶层恰好六项：

    00_模板文件/      纯 Typst 模板核心（*.typ、csl、assets、README、Agent-Docx-Export-SOP.md）
    01_写作区/        干净提交里的样例论文源（.typ、references.bib、图片）
    02_输出成品/      在 staging 包内现场编译的 博士论文.pdf、书脊.pdf
    浙大论文助手.exe  Rust GUI 发行版（须与 gui/target/release 及仓库根副本同哈希）
    快速上手指南.pdf  8 页横版纯 Typst 快速上手指南
    模板使用手册.pdf  16 页 A4 纯 Typst 模板使用手册（与指南、exe 同在发行包根目录）

打包原则（安全）：
  * 源码来自 git 提交（默认 ``HEAD``）的 tree，不读工作区草稿；未提交的改动不会混进发行包。
  * 00_模板文件 / 01_写作区 逐路径白名单：只收允许的扩展名，出现禁用目录/后缀/未知类型即中止，
    不静默丢弃或改名。
  * 发行包先写到同盘 staging 目录：拷贝归档源码 → 现场用 typst compile/query 编译主论文与
    自动测宽书脊 → 拷入 exe → 计算全部 payload 的 SHA-256 写入
    ``00_模板文件/.release_manifest.json`` → 自检 manifest 与磁盘文件集完全一致 → 再整体换入。
  * 目标护栏：拒绝仓库根/祖先/盘符根/用户主目录/任何源目录及其子目录；覆盖已存在的非空目录
    必须是本工具产出的托管包（含合法 manifest），且必须显式 ``--force``；旧包在换入前保留为
    备份，任何失败都恢复旧包，不结束任何进程。
  * 只使用标准库（不依赖 PyYAML / PyMuPDF）；实际编译用系统 Typst CLI。

用法（仓库根目录）：
    python tools/build_release.py --out release --force
    python tools/build_release.py --out %TEMP%\\zju_release_smoke --force   # 冒烟

退出码：0 成功；1 输入/校验/编译失败（旧输出保持原样）；2 参数/目标护栏拒绝。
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
import time
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

TEMPLATE_ROOT = "00_模板文件"
WRITING_ROOT = "01_写作区"
OUTPUT_ROOT = "02_输出成品"
EXE_NAME = "浙大论文助手.exe"
GUIDE_NAME = "快速上手指南.pdf"
MANUAL_NAME = "模板使用手册.pdf"
MANUAL_REL = MANUAL_NAME
OLD_MANUAL_REL = f"{TEMPLATE_ROOT}/模板使用手册.pdf"
MAIN_REL = f"{WRITING_ROOT}/main.typ"
MAIN_PDF_REL = f"{OUTPUT_ROOT}/博士论文.pdf"
SPINE_REL = f"{TEMPLATE_ROOT}/spine.typ"
SPINE_PDF_REL = f"{OUTPUT_ROOT}/书脊.pdf"
MANIFEST_NAME = ".release_manifest.json"
MANIFEST_REL = f"{TEMPLATE_ROOT}/{MANIFEST_NAME}"
# 独立的可选 DOCX 审阅导出流程手册：正文必然出现 Pandoc/python-docx/Word 等工具名，
# 不参与 PDF 排版管线，因此豁免面向 PDF 交付物的旧技术栈禁词扫描。
SOP_REL = f"{TEMPLATE_ROOT}/Agent-Docx-Export-SOP.md"
SCHEMA = "zju-release-manifest/1"
TOP_LEVEL = (TEMPLATE_ROOT, WRITING_ROOT, OUTPUT_ROOT, EXE_NAME, GUIDE_NAME, MANUAL_NAME)

GUI_RELEASE_EXE = ROOT / "gui" / "target" / "release" / "zju-thesis-assistant.exe"
ROOT_EXE = ROOT / EXE_NAME

# ── 白名单（逐路径/逐后缀；任何越界项都中止，不静默过滤）─────────────────────
TEMPLATE_EXTS = {
    ".typ", ".csl", ".svg", ".png", ".jpg", ".jpeg", ".gif", ".md",
    ".pdf", ".json", ".txt",
}
TEMPLATE_ALLOWED_NAMES = {".gitkeep"}
WRITING_EXTS = {".typ", ".bib", ".png", ".jpg", ".jpeg", ".svg", ".gif"}
WRITING_ALLOWED_NAMES = {".gitkeep"}

# 发行包内绝不允许出现的目录段 / 后缀（在选定源码与最终 payload 各扫一遍）。
FORBIDDEN_SEGMENTS = {
    ".venv", "venv", "__pycache__", ".build", "node_modules", ".git",
    ".quarto", ".quarto_ipynb", ".pytest_cache", ".tinymist", ".cache",
    "target", "typst-cache", ".uv",
}
FORBIDDEN_SUFFIXES = {
    ".tmp", ".pyc", ".pyo", ".qmd", ".docx", ".doc", ".log", ".aux",
    ".swp", ".swo", ".res", ".pdb",
}

# 文本 payload 的禁用内容（大小写不敏感；只查交付物里的旧技术栈残留）。
# 注：手册/指南的 AI 腔红线由 docs/qa_scan_docs.py 与 verify_release 的 PDF 扫描负责；
# 模板源码注释里的「设计令牌」等正常术语不在此列。
BANNED_CONTENT = re.compile(
    r"quarto|qmd|pandoc|python-docx|docx|python|@preview/|--watch|"
    r"\buv\s+run\b|\bword\b",
    re.IGNORECASE,
)
TEXT_SUFFIXES = {".typ", ".bib", ".md", ".csl", ".json", ".txt", ".svg"}


class BuildError(Exception):
    """输入/校验/编译类失败（退出码 1）。"""


class GuardError(Exception):
    """目标护栏拒绝（退出码 2）。"""


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def posix(path: str) -> str:
    return path.replace("\\", "/")


def git(args: list[str], *, binary: bool = False) -> subprocess.CompletedProcess:
    proc = subprocess.run(
        ["git", "-C", str(ROOT), *args],
        capture_output=True,
        text=not binary,
        encoding=None if binary else "utf-8",
        errors=None if binary else "replace",
    )
    if proc.returncode != 0:
        err = proc.stderr.decode("utf-8", "replace") if binary else (proc.stderr or "")
        raise BuildError(f"git {' '.join(args[:3])} 失败：{err.strip()[:400]}")
    return proc


def resolve_commit(ref: str) -> str:
    proc = git(["rev-parse", "--verify", f"{ref}^{{commit}}"])
    commit = proc.stdout.strip()
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise BuildError(f"无法把 {ref!r} 解析为提交（得到 {commit!r}）")
    return commit


def commit_tree(commit: str) -> list[str]:
    proc = git(["ls-tree", "-r", "-z", "--name-only", commit])
    names = [n for n in proc.stdout.split("\0") if n]
    for n in names:
        if n.startswith("/") or ".." in Path(n).parts or "\\" in n:
            raise BuildError(f"提交 tree 中出现非预期路径：{n!r}")
    return names


def read_blob(commit: str, rel: str) -> bytes:
    proc = git(["show", f"{commit}:{rel}"], binary=True)
    if proc.stderr:
        raise BuildError(f"读取 {rel} 时 git 报错：{proc.stderr.decode('utf-8', 'replace')[:300]}")
    return proc.stdout


def path_problem(rel: str, *, template: bool) -> str | None:
    """白名单检查；返回问题说明，None 表示允许。"""
    parts = rel.split("/")
    for seg in parts[:-1]:
        if seg in FORBIDDEN_SEGMENTS or seg.startswith(".quarto"):
            return f"禁用目录段 {seg!r}"
    name = parts[-1]
    if name.startswith(".quarto"):
        return f"禁用 .quarto 前缀 {name!r}"
    sfx = Path(name).suffix.lower()
    if sfx in FORBIDDEN_SUFFIXES:
        return f"禁用后缀 {sfx!r}"
    if name in (TEMPLATE_ALLOWED_NAMES if template else WRITING_ALLOWED_NAMES):
        return None
    allowed_exts = TEMPLATE_EXTS if template else WRITING_EXTS
    if sfx not in allowed_exts:
        return f"扩展名 {sfx or '(无)'} 不在白名单 {sorted(allowed_exts)}"
    return None


def select_sources(commit: str) -> list[str]:
    """按白名单从提交 tree 选出 payload 源路径；任何越界项中止。"""
    tree = commit_tree(commit)
    selected: list[str] = []
    problems: list[str] = []
    for rel in tree:
        if rel == OLD_MANUAL_REL:
            problems.append(f"{rel}：模板使用手册.pdf 已移至仓库根目录，不应再放在 00_模板文件/ 下")
            continue
        if rel.startswith(TEMPLATE_ROOT + "/"):
            prob = path_problem(rel, template=True)
            if prob:
                problems.append(f"{rel}：{prob}")
            else:
                selected.append(rel)
        elif rel.startswith(WRITING_ROOT + "/"):
            prob = path_problem(rel, template=False)
            if prob:
                problems.append(f"{rel}：{prob}")
            else:
                selected.append(rel)
    if problems:
        raise BuildError("提交 tree 含白名单外文件，拒绝打包：\n  " + "\n  ".join(problems))

    have = set(selected)
    required = [
        "00_模板文件/lib.typ",
        "00_模板文件/components.typ",
        "00_模板文件/book.typ",
        "00_模板文件/spine.typ",
        "00_模板文件/tokens.typ",
        "00_模板文件/csl/gb-t-7714-2025-numeric.csl",
        "00_模板文件/csl/gb-t-7714-2015-numeric.csl",
        "00_模板文件/README.md",
        "01_写作区/main.typ",
        "01_写作区/01_前置/00_论文信息.typ",
        "01_写作区/03_后置/90_参考文献.typ",
        "01_写作区/references.bib",
    ]
    missing = [r for r in required if r not in have]
    if missing:
        raise BuildError(
            "干净提交缺少必需交付输入（先提交/生成并入库）：\n  " + "\n  ".join(missing)
        )
    return sorted(selected)


def scan_text_files(root: Path, files: list[str]) -> list[str]:
    hits: list[str] = []
    for rel in files:
        if rel == SOP_REL:
            continue
        if Path(rel).suffix.lower() not in TEXT_SUFFIXES:
            continue
        try:
            text = (root / rel).read_text(encoding="utf-8", errors="replace")
        except OSError as exc:
            hits.append(f"{rel}：不可读 {exc}")
            continue
        for no, line in enumerate(text.splitlines(), 1):
            m = BANNED_CONTENT.search(line)
            if m:
                hits.append(f"{rel}:{no} 命中 {m.group(0)!r}")
    return hits


def list_payload(root: Path) -> list[str]:
    """磁盘上的 payload 文件（排除 root 的托管清单）。"""
    out: list[str] = []
    for p in sorted(root.rglob("*")):
        if not p.is_file():
            continue
        rel = posix(p.relative_to(root).as_posix())
        if rel == MANIFEST_REL:
            continue
        out.append(rel)
    return sorted(out)


def validate_target(out: Path, *, force: bool) -> None:
    """目标目录护栏：聚合全部拒绝理由后抛出 GuardError。"""
    try:
        resolved = out.resolve(strict=False)
    except OSError as exc:
        raise GuardError(f"无法解析目标路径 {out}：{exc}") from exc
    repo = ROOT.resolve()
    home = Path.home().resolve()
    reasons: list[str] = []

    if resolved == repo:
        reasons.append("目标不能是仓库根")
    if resolved in repo.parents:
        reasons.append("目标不能是仓库的祖先目录")
    if resolved == Path(resolved.anchor):
        reasons.append("目标不能是盘符/文件系统根")
    if resolved == home:
        reasons.append("目标不能是用户主目录")
    protected = [
        ROOT / d
        for d in (
            "00_模板文件", "01_写作区", "02_输出成品", "docs", "gui", "tools",
            ".agent", ".git", ".vscode", ".thesis_core",
        )
    ]
    for p in protected:
        pp = p.resolve(strict=False)
        try:
            resolved.relative_to(pp)
            reasons.append(f"目标不能落在受保护路径 {pp.name}/ 内")
            break
        except ValueError:
            pass
        # 目标若是某个受保护目录的祖先（且不等于仓库根）也拒绝，避免 replace 波及。
        try:
            pp.relative_to(resolved)
            if resolved != repo:
                reasons.append(f"目标不能是受保护路径 {pp.name}/ 的祖先")
                break
        except ValueError:
            pass

    if resolved.exists():
        if not resolved.is_dir() or resolved.is_symlink():
            reasons.append("目标已存在且不是普通目录")
        else:
            children = list(resolved.iterdir())
            if children:
                manifest = resolved / MANIFEST_REL
                managed = False
                if manifest.is_file():
                    try:
                        data = json.loads(manifest.read_text(encoding="utf-8"))
                        managed = (
                            isinstance(data, dict)
                            and data.get("schema") == SCHEMA
                            and data.get("tool") == "build_release.py"
                            and isinstance(data.get("files"), dict)
                        )
                    except (OSError, json.JSONDecodeError):
                        managed = False
                if not managed:
                    reasons.append(
                        "目标是非空且无托管清单的目录（拒绝覆盖；--force 不豁免用户目录）"
                    )
                elif not force:
                    reasons.append("目标已是托管发行包；覆盖需显式 --force")
    if reasons:
        raise GuardError("；".join(reasons))


def run_cmd(cmd: list[str], cwd: Path, *, timeout: float = 180.0) -> subprocess.CompletedProcess:
    return subprocess.run(
        cmd,
        cwd=str(cwd),
        capture_output=True,
        timeout=timeout,
    )


def typst_exe() -> str:
    exe = shutil.which("typst") or shutil.which("typst.exe")
    if not exe:
        raise BuildError("找不到 typst CLI（请先安装 Typst 0.15.1 并确保在 PATH 中）")
    return exe


def compile_in_stage(stage: Path) -> dict:
    typst = typst_exe()
    t0 = time.perf_counter()
    # 使用空 package-path/cache，证明编译全程离线、零 @preview 下载。
    empty_pkg = stage / ".offline-package"
    empty_cache = stage / ".offline-cache"
    empty_pkg.mkdir(exist_ok=False)
    empty_cache.mkdir(exist_ok=False)
    try:
        proc = run_cmd(
            [
                typst, "compile", "--root", ".",
                "--package-path", str(empty_pkg), "--package-cache-path", str(empty_cache),
                MAIN_REL, MAIN_PDF_REL,
            ],
            stage,
        )
        main_s = time.perf_counter() - t0
        if proc.returncode != 0:
            raise BuildError("主论文编译失败：\n" + proc.stderr.decode("utf-8", "replace")[:800])
        if proc.stderr.strip():
            raise BuildError("主论文编译有警告：\n" + proc.stderr.decode("utf-8", "replace")[:800])
        main_pdf = stage / MAIN_PDF_REL
        if not main_pdf.is_file() or main_pdf.stat().st_size == 0:
            raise BuildError("主论文编译返回成功但未产出非空 PDF")

        qproc = run_cmd(
            [typst, "query", "--root", ".", MAIN_REL, "<zju-pages>", "--one", "--field", "value"],
            stage,
        )
        if qproc.returncode != 0:
            raise BuildError("读取 zju-pages 失败：\n" + qproc.stderr.decode("utf-8", "replace")[:800])
        try:
            pages = int(qproc.stdout.decode("utf-8", "replace").strip())
        except ValueError as exc:
            raise BuildError(f"zju-pages 不是整数：{qproc.stdout!r}") from exc
        if pages <= 0:
            raise BuildError(f"zju-pages 非正数：{pages}")

        t1 = time.perf_counter()
        proc = run_cmd(
            [
                typst, "compile", "--root", ".",
                "--package-path", str(empty_pkg), "--package-cache-path", str(empty_cache),
                "--input", f"pages={pages}", SPINE_REL, SPINE_PDF_REL,
            ],
            stage,
        )
        spine_s = time.perf_counter() - t1
        if proc.returncode != 0:
            raise BuildError("书脊编译失败：\n" + proc.stderr.decode("utf-8", "replace")[:800])
        if proc.stderr.strip():
            raise BuildError("书脊编译有警告：\n" + proc.stderr.decode("utf-8", "replace")[:800])
        spine_pdf = stage / SPINE_PDF_REL
        if not spine_pdf.is_file() or spine_pdf.stat().st_size == 0:
            raise BuildError("书脊编译返回成功但未产出非空 PDF")
        return {
            "pages": pages,
            "spine_width_mm": round(max(8.0, -(-pages // 2) * 0.1 + 2.0), 2),
            "main_compile_seconds": round(main_s, 3),
            "spine_compile_seconds": round(spine_s, 3),
        }
    finally:
        shutil.rmtree(empty_pkg, ignore_errors=True)
        shutil.rmtree(empty_cache, ignore_errors=True)


def build_manifest(stage: Path, commit: str, ref: str, compile_info: dict) -> dict:
    files: dict[str, dict] = {}
    for rel in list_payload(stage):
        path = stage / rel
        files[rel] = {"sha256": sha256_file(path), "size": path.stat().st_size}
    try:
        ver = subprocess.run([typst_exe(), "--version"], capture_output=True, timeout=20)
        typst_version = ver.stdout.decode("utf-8", "replace").strip()
    except (OSError, subprocess.SubprocessError):
        typst_version = "unknown"
    manifest = {
        "schema": SCHEMA,
        "tool": "build_release.py",
        "tool_version": "26.12.17_02",
        "source_ref": ref,
        "source_commit": commit,
        "built_at": datetime.now().astimezone().isoformat(timespec="seconds"),
        "typst_version": typst_version,
        "top_level": list(TOP_LEVEL),
        "file_count": len(files),
        "files": files,
        "compile": compile_info,
    }
    return manifest


def validate_stage(stage: Path, manifest: dict) -> None:
    """换入前的自检：manifest 与磁盘 payload 完全一致、六顶层、零禁用项。"""
    tops = sorted(p.name for p in stage.iterdir())
    if tops != sorted(TOP_LEVEL):
        raise BuildError(f"staging 顶层不是标准六项：{tops}")
    disk = list_payload(stage)
    listed = sorted(manifest["files"].keys())
    missing = sorted(set(listed) - set(disk))
    extra = sorted(set(disk) - set(listed))
    if missing or extra:
        raise BuildError(f"staging 自检失败：缺失 {missing[:5]} / 多余 {extra[:5]}")
    bad_hash = [
        rel for rel in disk
        if sha256_file(stage / rel) != manifest["files"][rel]["sha256"]
    ]
    if bad_hash:
        raise BuildError(f"staging 自检失败：哈希不符 {bad_hash[:5]}")
    for rel in disk:
        parts = Path(rel).parts
        for seg in parts[:-1]:
            if seg in FORBIDDEN_SEGMENTS or seg.startswith(".quarto"):
                raise BuildError(f"禁用目录出现于 payload：{rel}")
        if Path(parts[-1]).suffix.lower() in FORBIDDEN_SUFFIXES:
            raise BuildError(f"禁用后缀出现于 payload：{rel}")
    text_hits = scan_text_files(stage, disk)
    if text_hits:
        raise BuildError("payload 文本含禁用内容：\n  " + "\n  ".join(text_hits[:12]))


def swap_in(stage: Path, out: Path) -> Path | None:
    """把 staging 换入 out；旧包保留为 backup，失败回滚。返回 backup 路径（成功后可删）。"""
    backup: Path | None = None
    if out.exists():
        backup = out.parent / f".{out.name}.backup-{os.getpid()}-{int(time.time())}"
        if backup.exists():
            raise BuildError(f"备份路径已存在：{backup}")
        # 先改名旧包（同盘原子 rename）；若失败，旧包原样保留。
        try:
            out.rename(backup)
        except OSError as exc:
            raise BuildError(f"旧包无法改名备份（可能被占用），旧包保持原样：{exc}") from exc
    try:
        stage.rename(out)
    except OSError as exc:
        # 换入失败：恢复旧包。
        if backup is not None and backup.exists() and not out.exists():
            backup.rename(out)
        raise BuildError(f"新包换入失败，旧包已恢复（若存在）：{exc}") from exc
    return backup


def _same_tree(a: Path, b: Path) -> bool:
    if not a.is_dir() or not b.is_dir():
        return False
    fa = list_payload(a)
    fb = list_payload(b)
    if fa != fb:
        return False
    return all(sha256_file(a / r) == sha256_file(b / r) for r in fa)


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")  # type: ignore[attr-defined]
        except (AttributeError, ValueError):
            pass

    ap = argparse.ArgumentParser(description="从干净提交构建 ZJU_thesis_typst 6 项 release/ 发行包")
    ap.add_argument("--out", type=Path, default=ROOT / "release", help="输出目录（默认 <仓库根>/release）")
    ap.add_argument("--from-ref", default="HEAD", metavar="REF", help="源码提交引用（默认 HEAD）")
    ap.add_argument("--force", action="store_true", help="允许覆盖已有托管发行包（不豁免目标护栏）")
    ap.add_argument("--gui-exe", type=Path, default=GUI_RELEASE_EXE, help="GUI release exe 路径")
    ap.add_argument("--keep-staging", action="store_true", help="失败时保留 staging 目录便于排查")
    args = ap.parse_args(argv)

    raw_out = args.out if args.out.is_absolute() else (Path.cwd() / args.out)
    out = raw_out.resolve(strict=False)
    stage: Path | None = None
    backup: Path | None = None
    try:
        validate_target(out, force=args.force)
        commit = resolve_commit(args.from_ref)
        sources = select_sources(commit)

        # 外部二进制：gui/target/release 与仓库根副本必须同哈希（第三处是发行包内的拷贝）。
        gui_exe = args.gui_exe if args.gui_exe.is_absolute() else (ROOT / args.gui_exe)
        if not gui_exe.is_file() or gui_exe.stat().st_size == 0:
            raise BuildError(f"GUI 发行 exe 缺失：{gui_exe}")
        if not ROOT_EXE.is_file() or ROOT_EXE.stat().st_size == 0:
            raise BuildError(
                f"仓库根 {EXE_NAME} 缺失；请先从 {gui_exe} 复制到仓库根（与 GUI 目标构建保持同哈希）"
            )
        sha_gui = sha256_file(gui_exe)
        sha_root = sha256_file(ROOT_EXE)
        if sha_gui != sha_root:
            raise BuildError(
                f"仓库根 {EXE_NAME} 与 GUI 目标 exe 哈希不一致（请重新同步后再打包）：\n"
                f"  root={sha_root}\n  gui ={sha_gui}"
            )
        print(f"[build] 源码提交 {commit[:12]}（{args.from_ref}）；白名单源文件 {len(sources)} 个")

        stage = out.parent / f".{out.name}.staging-{os.getpid()}-{int(time.time())}"
        if stage.exists():
            raise BuildError(f"staging 路径已存在：{stage}")
        stage.mkdir(parents=True)

        # 1) 从干净提交读出白名单源码。
        for rel in sources:
            dst = stage / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_bytes(read_blob(commit, rel))

        # 1b) 外部构建产物：手册与指南 PDF（由 docs/ 的纯 Typst 源编译；校验 PDF 魔数后拷入）。
        for src, rel in ((ROOT / MANUAL_REL, MANUAL_REL), (ROOT / GUIDE_NAME, GUIDE_NAME)):
            if not src.is_file() or src.stat().st_size == 0:
                raise BuildError(f"外部交付输入缺失：{src}")
            head = src.read_bytes()[:5]
            if head != b"%PDF-":
                raise BuildError(f"外部交付输入不是 PDF（魔数 {head!r}）：{src}")
            dst = stage / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, dst)

        # 2) 在 staging 包内现场编译（offline，主论文 + 自动测宽书脊）。
        (stage / OUTPUT_ROOT).mkdir(parents=True, exist_ok=True)
        compile_info = compile_in_stage(stage)
        print(
            f"[build] staging 编译：主论文 {compile_info['pages']} 页 "
            f"({compile_info['main_compile_seconds']} s)，书脊宽 "
            f"{compile_info['spine_width_mm']} mm ({compile_info['spine_compile_seconds']} s)"
        )

        # 3) 拷入 GUI exe。
        shutil.copyfile(gui_exe, stage / EXE_NAME)
        if sha256_file(stage / EXE_NAME) != sha_gui:
            raise BuildError("exe 拷贝后哈希不符")

        # 4) manifest（排除自身）→ 再自检（换入前必须全绿）。
        manifest = build_manifest(stage, commit, args.from_ref, compile_info)
        (stage / MANIFEST_REL).write_text(
            json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n"
        )
        validate_stage(stage, manifest)
        tops = sorted(p.name for p in stage.iterdir())
        if len(tops) != len(TOP_LEVEL):
            raise BuildError(f"换入前 staging 顶层数量不是 {len(TOP_LEVEL)}：{tops}")

        # 5) 原子换入（旧包备份，失败恢复）。
        backup = swap_in(stage, out)
        stage = None  # 已被 rename 入 out
        if backup is not None:
            if _same_tree(out, backup):
                shutil.rmtree(backup, ignore_errors=True)
                backup = None
            else:
                print(f"[build] 旧包已备份于 {backup}（可人工核对后删除）")

        files = manifest["files"]
        print(f"[build] 发行包已生成：{out}")
        print(f"[build] 顶层六项：{'、'.join(tops)}")
        print(
            f"[build] payload {len(files)} 文件；manifest {MANIFEST_REL}；"
            f"exe SHA-256 {sha_gui}"
        )
        print(
            f"[build] 博士论文.pdf {manifest['compile']['pages']} 页 SHA-256 "
            f"{files[MAIN_PDF_REL]['sha256']}"
        )
        print(f"[build] 书脊.pdf SHA-256 {files[SPINE_PDF_REL]['sha256']}")
        print(f"[build] 模板使用手册.pdf SHA-256 {files[MANUAL_REL]['sha256']}")
        print(f"[build] 快速上手指南.pdf SHA-256 {files[GUIDE_NAME]['sha256']}")
        return 0
    except GuardError as exc:
        print(f"[build] 拒绝（目标护栏）：{exc}", file=sys.stderr)
        return 2
    except BuildError as exc:
        print(f"[build] 失败：{exc}", file=sys.stderr)
        return 1
    finally:
        if stage is not None and stage.exists():
            if args.keep_staging:
                print(f"[build] staging 保留于 {stage}", file=sys.stderr)
            else:
                shutil.rmtree(stage, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
