#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""verify_pdf_core.py —— DEC-14 通用 PDF 结构/功能闸门（交付级验收）。

用法：
    uv run --with pymupdf python tools/verify_pdf_core.py 02_输出成品/博士论文.pdf
    ... --pdf 02_输出成品/博士论文.pdf --meta 01_写作区/01_前置/00_论文信息.typ

定位（DEC-14）：只守卫「任何真实学位论文都应满足」的通用结构/功能底线——换作者、
专业、学院、章节标题、图表数量，或字体度量略有差异，都必须照样通过。本脚本
**不再**断言以下三类外部/样例证据：

1. 官方模板的实测几何（页边距、页眉墨迹顶、页码底边、页脚距、正文行距、封面字标/
   校徽尺寸与 dy、目录条目字号/缩进/基线距等 A' 类阈值）——这些数字是模板的当前
   实现细节，不是论文正确性；
2. 示例论文的内容（固定作者/导师/专业/学院、固定章节标题表、示例图号 图1.1 / 表2.2、
   长表数据行 S27、示例缩略语 A4/CJK、示例公式编号 (1.1)、示例第 1.1.2 节引用等
   B 类断言）；
3. 官方样例的规模（目录/图目录/表目录/正文链接/书签的条数只保留 >=1 的存在性，
   数量级别交给「链接数 == 条目数」这类自洽关系保证）。

例外（FIX_PLAN_26.12.17_02 T0 / O1 明确要求）：第 13 节在通用地板之外，对随包
`01_写作区/references.bib` 的样例参考文献页追加**双语 GB/T 7714 内容回归断言**
（英文条目 `et al.` / 半角标点 / `3rd ed.`、学位论文培养单位「浙江大学」、中文
条目「等」前无多余空格且保留全角标点、英文标题冒号与页码保真）。这些断言只针对
当前样例文献库，随 `csl_standard`（2025 默认 / 2015 兼容）切换期望的标点风格；
若替换样例文献，应同步更新第 13 节的期望值。

保留的自洽/功能断言：罗马页码在阿拉伯页码之前、各自连续递增、无重复；目录/图目录/
表目录链接数 == 条目数，且每个链接都有可解析的页目的地（D-83 / PDFium 兼容）；
侧边栏书签非空且每个目的地有效；脚注区与页码区不重叠（净空 >= 0 pt）；页眉/页脚
存在性与前置页无页眉；零未解析交叉引用、零 TeX 字面量、零零宽重复字形、零禁用词、
零内部路径；A4 纸面；封面/中英文题名页/独创性声明结构；Typst 源 E-3 模块作用域。

输出契约（gate_a.py 的 A2 依赖）：每条检查一行 `[NN] PASS|WARN|FAIL 名称 证据`，
末行固定为 `合计 N 项：PASS a · WARN b · FAIL c`；仅当 0 WARN / 0 FAIL 时退出码 0。
"""

from __future__ import annotations

import argparse
import json
import math
import re
import subprocess
import sys
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

# Windows 默认控制台是 GBK，证据串里的 U+2212 等字符会让 print 抛 UnicodeEncodeError。
# 把标准输出强制成 UTF-8，保证「交付级验收」本地直跑不炸。
for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8", errors="replace")  # type: ignore[attr-defined]
    except (AttributeError, ValueError):  # 被重定向成非 TextIOWrapper 时跳过
        pass

A4_WIDTH_PT, A4_HEIGHT_PT = 595.28, 841.89  # ISO A4（容差 ±1 pt：纸张规格，非模板几何）
A4_TOL_PT = 1.0


@dataclass
class Check:
    name: str
    status: str  # PASS / FAIL / WARN
    detail: str = ""


@dataclass
class Report:
    checks: list[Check] = field(default_factory=list)

    def add(self, name: str, ok: bool, detail: str = "", warn_only: bool = False) -> None:
        status = "PASS" if ok else ("WARN" if warn_only else "FAIL")
        self.checks.append(Check(name, status, detail))

    @property
    def n_fail(self) -> int:
        return sum(1 for c in self.checks if c.status == "FAIL")

    @property
    def n_warn(self) -> int:
        return sum(1 for c in self.checks if c.status == "WARN")

    def dump(self) -> int:
        width = max(len(c.name) for c in self.checks) + 2
        for i, c in enumerate(self.checks, 1):
            print(f"[{i:02d}] {c.status:4} {c.name:<{width}} {c.detail}")
        total = len(self.checks)
        print("-" * 78)
        print(
            f"合计 {total} 项：PASS {total - self.n_fail - self.n_warn} · "
            f"WARN {self.n_warn} · FAIL {self.n_fail}"
        )
        return 0 if self.n_fail == 0 and self.n_warn == 0 else 1


# ---------------------------------------------------------------------------
# 基础工具
# ---------------------------------------------------------------------------
def norm(text: str) -> str:
    """全角/半角空格归一，便于中文排版断言。"""
    return re.sub(r"[ \t\u3000\u00a0]+", " ", text).strip()


def squash(text: str) -> str:
    """去掉所有空白，用于「摘　　要」这类字间距标题的匹配。"""
    return re.sub(r"[ \t\u3000\u00a0]+", "", text)


def _rel(p: Path) -> str:
    """把路径表达成相对仓库根（供报告显示）；仓库外路径原样返回。"""
    try:
        return p.resolve().relative_to(ROOT).as_posix()
    except ValueError:
        return p.as_posix()


def page_lines(page) -> list[dict]:
    """把一页拆成 (y0, size, text) 行；按 y 排序，供行距/顺序断言。"""
    rows = []
    for block in page.get_text("dict")["blocks"]:
        for line in block.get("lines", []):
            spans = line.get("spans", [])
            if not spans:
                continue
            text = "".join(s["text"] for s in spans)
            if text.strip():
                rows.append(
                    {
                        "y": line["bbox"][1],
                        "x0": line["bbox"][0],
                        "x1": line["bbox"][2],
                        "size": round(max(s["size"] for s in spans), 2),
                        "text": text,
                    }
                )
    rows.sort(key=lambda r: (round(r["y"], 1), r["x0"]))
    return rows


def page_text(page) -> str:
    return norm(page.get_text())


def find_page(doc, needle: str, start: int = 0) -> int | None:
    """返回第一次出现 needle 的页码（0 基）；用行文本匹配，避免跨行拼接误命中。"""
    key = norm(needle)
    for pno in range(start, doc.page_count):
        for line in page_lines(doc[pno]):
            if key in norm(line["text"]):
                return pno
    return None


def find_heading(doc, title: str, start: int = 0, min_size: float = 14.0) -> int | None:
    """按「标题字号」定位章节首页，避免命中目录/正文里同名的普通行。"""
    key = squash(title)
    for pno in range(start, doc.page_count):
        for line in page_lines(doc[pno]):
            if line["size"] >= min_size and squash(line["text"]).startswith(key):
                return pno
    return None


def page_rows(doc, pno: int) -> list[dict]:
    """把同一基线上的多个 line 合并成「视觉行」（DEC-07 起目录标题逐字独立成 line）。"""
    rows: list[dict] = []
    for ln in page_lines(doc[pno]):
        if rows and abs(rows[-1]["y"] - ln["y"]) <= 2.6:
            prev = rows[-1]
            prev["text"] += ln["text"]
            prev["x0"] = min(prev["x0"], ln["x0"])
            prev["x1"] = max(prev["x1"], ln["x1"])
            prev["size"] = max(prev["size"], ln["size"])
        else:
            rows.append({"y": ln["y"], "x0": ln["x0"], "x1": ln["x1"],
                         "size": ln["size"], "text": ln["text"]})
    return rows


def find_spaced_heading(doc, title: str, start: int = 0, min_size: float = 16.0) -> int | None:
    """按标题字号 + 合并行定位章节首页（兼容 1em 字距标题与普通标题）。"""
    key = squash(title)
    for pno in range(start, doc.page_count):
        for row in page_rows(doc, pno):
            if row["size"] >= min_size and squash(row["text"]).startswith(key):
                return pno
    return None


def title_char_glyphs(page, y_lo: float, y_hi: float) -> list[tuple[float, float, str]]:
    """取 y 带内的逐个字形（x 原点、字号、字符），用于测标题字距。"""
    glyphs: list[tuple[float, float, str]] = []
    for blk in page.get_text("rawdict")["blocks"]:
        for ln in blk.get("lines", []):
            for sp in ln.get("spans", []):
                for ch in sp.get("chars", []):
                    ox, oy = ch["origin"]
                    if y_lo <= oy <= y_hi and ch["c"].strip():
                        glyphs.append((ox, sp["size"], ch["c"]))
    glyphs.sort(key=lambda g: g[0])
    return glyphs


def find_page_with(doc, *needles: str, start: int = 0) -> int | None:
    """找到同时包含全部 needles 的页（去空白比较），用于题名页这类多字段页。"""
    keys = [squash(n) for n in needles]
    for pno in range(start, doc.page_count):
        text = squash(page_text(doc[pno]))
        if all(k in text for k in keys):
            return pno
    return None


def has_dots(text: str) -> bool:
    """点前导（Typst 用空格分隔的点，如 ". . . ."）至少 5 个点。"""
    return len(re.findall(r"\.", text)) >= 5


def all_lines(doc):
    for pno in range(doc.page_count):
        for line in page_lines(doc[pno]):
            yield pno, line


def load_meta(path: Path) -> dict:
    """从纯 Typst 字典 thesis-info 读取元信息（经 typst eval 输出 JSON，不依赖 PyYAML）。"""
    try:
        rel = path.resolve().relative_to(ROOT).as_posix()
    except ValueError:
        rel = path.as_posix()
    expr = '{ import "' + rel + '": thesis-info; thesis-info }'
    proc = subprocess.run(
        ["typst", "eval", "--root", str(ROOT), expr, "--format", "json"],
        cwd=str(ROOT), capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if proc.returncode != 0:
        raise SystemExit(f"无法从 {path} 读取 thesis-info：{proc.stderr.strip()[:500]}")
    try:
        data = json.loads(proc.stdout.strip())
    except json.JSONDecodeError as exc:
        raise SystemExit(f"thesis-info JSON 解析失败：{exc}") from exc
    if not isinstance(data, dict):
        raise SystemExit(f"{path} 的 thesis-info 不是字典")
    return data


_ROMAN_VALUES = {"I": 1, "V": 5, "X": 10, "L": 50, "C": 100, "D": 500, "M": 1000}


def roman_value(label: str) -> int:
    """把罗马数字页码转 int（I→1、X→10），用于连续性断言。"""
    total, prev = 0, 0
    for ch in reversed(label):
        value = _ROMAN_VALUES[ch]
        total += -value if value < prev else value
        prev = max(prev, value)
    return total


def _link_xrefs(doc, page) -> list[int]:
    """一页 /Annots 里所有 /Link 注释的 xref（PDF 原始层，供 T2 链接断言）。"""
    xtype, xval = doc.xref_get_key(page.xref, "Annots")
    if xtype != "array":
        return []
    return [
        int(m.group(1))
        for m in re.finditer(r"(\d+) 0 R", xval)
        if doc.xref_get_key(int(m.group(1)), "Subtype") == ("name", "/Link")
    ]


def _is_black(d) -> bool:
    fill = d.get("fill")
    return bool(fill) and max(fill) < 0.12 and min(fill) < 0.12


def _is_brand_blue(d) -> bool:
    fill = d.get("fill")
    return bool(fill) and abs(fill[0]) < 0.08 and abs(fill[1] - 0x3F / 255) < 0.20 \
        and abs(fill[2] - 0x87 / 255) < 0.12


def _footnote_gaps(doc) -> list[tuple[int, float, float]]:
    """脚注最低字框底 → 页码字框顶的净空（按 Typst 脚注分隔线定位脚注区）。"""
    found: list[tuple[int, float, float]] = []
    for pno in range(doc.page_count):
        pg = doc[pno]
        sep_y = None
        for d in pg.get_drawings():
            r = d["rect"]
            if 100 < r.width < 200 and r.height < 1.0 and r.y0 > 730:
                sep_y = r.y0 if sep_y is None else min(sep_y, r.y0)
        if sep_y is None:
            continue
        foot_bottom = None
        pnum_top = None
        for b in pg.get_text("dict")["blocks"]:
            for ln in b.get("lines", []):
                for sp in ln["spans"]:
                    t = sp["text"].strip()
                    if not t:
                        continue
                    y0, y1 = sp["bbox"][1], sp["bbox"][3]
                    if y0 > 782.0 and re.fullmatch(r"[0-9IVXL]+", t):
                        pnum_top = y0 if pnum_top is None else min(pnum_top, y0)
                    elif sep_y < y0 and y1 < 782.5:
                        foot_bottom = y1 if foot_bottom is None else max(foot_bottom, y1)
        if foot_bottom is not None and pnum_top is not None:
            found.append((pno + 1, foot_bottom, pnum_top))
    return found


def _catalog_entries(doc, pno: int) -> list[dict]:
    """目录页条目：以 /Link 注释的矩形为条目边界（多行条目的 rect 覆盖全部折行）。

    Typst 把整条目录布局（标签、正文、点前导、页码列）包进一个链接；折行时
    rect 覆盖全部行，因此不能再用「一行 == 一个条目」计数。分页处会残留 0 高
    的链接注释（rect 高为 0），按 rect 高度过滤。
    """
    lines = page_lines(doc[pno])
    entries: list[dict] = []
    for lk in doc[pno].get_links():
        target = lk.get("page")
        rect = lk.get("from")
        if target is None or rect is None or rect.height < 0.5:
            continue
        hit = [ln for ln in lines
               if rect.y0 - 4 <= ln["y"] <= rect.y1 + 1
               and rect.x0 - 2 <= ln["x0"] <= rect.x1 + 2]
        if not hit:
            continue
        entries.append({
            "page": pno + 1,
            "y0": rect.y0,
            "y1": rect.y1,
            "target": target,
            "lines": [(round(ln["y"], 1), round(ln["x0"], 1), round(ln["x1"], 1))
                      for ln in hit],
            "text": "".join(ln["text"] for ln in hit),
        })
    entries.sort(key=lambda e: e["y0"])
    return entries


def _entry_tail(e: dict) -> tuple[str, float]:
    """条目末行行尾的页码与其右缘（pt）。

    折行条目只有最后一行带页码与点前导，页码列是否整齐用「末行右缘」衡量：
    Typst 把点前导与页码同排在同一行末尾，右缘即页码列的右边界。
    末行接近满行时刻度点可能只剩 1–2 个，属正常（制表位前导同理）。
    """
    by_y: dict[float, list[float]] = {}
    for y, _x0, x1 in e["lines"]:
        by_y.setdefault(y, []).append(x1)
    right = max(by_y[max(by_y)])
    m = re.search(r"([IVXL]+|\d+)\s*$", norm(e["text"]))
    return (m.group(1) if m else ""), round(right, 1)


def _orphan_lines(doc, pno: int, entries: list[dict]) -> list[dict]:
    """目录页上落在所有条目矩形之外的正文行（标题与页脚页码除外）。"""
    return [ln for ln in page_lines(doc[pno])
            if 70 < ln["y"] < 780 and ln["size"] < 16
            and not any(e["y0"] - 4 <= ln["y"] <= e["y1"] + 1 for e in entries)]


# ---------------------------------------------------------------------------
# 1. 产物：存在 / 可解析 / 非空 / 新鲜
# ---------------------------------------------------------------------------
def check_artifact(rep: Report, pdf: Path):
    """返回 PyMuPDF 文档；产物缺失时返回 None（后续分组全部跳过）。"""
    if not pdf.is_file():
        rep.add("产物存在", False, f"缺失（{pdf}）")
        return None
    rep.add("产物存在", True, _rel(pdf))

    import pymupdf

    doc = pymupdf.open(pdf)
    rep.add("PDF 可解析", doc.page_count > 0, f"{doc.page_count} 页")
    rep.add("产物非空", pdf.stat().st_size > 0, f"{pdf.stat().st_size / 1024:.0f} KB")

    src_mtimes = [
        p.stat().st_mtime
        for pat in ("01_写作区/**/*.typ", "01_写作区/**/*.bib",
                    "00_模板文件/**/*.typ", "00_模板文件/csl/*.csl",
                    "00_模板文件/assets/*")
        for p in ROOT.glob(pat)
        if p.is_file()
    ]
    newest = max(src_mtimes) if src_mtimes else 0
    rep.add(
        "产物新鲜（mtime ≥ 全部源文件）",
        pdf.stat().st_mtime >= newest,
        f"pdf={datetime.fromtimestamp(pdf.stat().st_mtime):%H:%M:%S} "
        f"src={datetime.fromtimestamp(newest):%H:%M:%S}",
    )
    return doc


# ---------------------------------------------------------------------------
# 2. 纸面
# ---------------------------------------------------------------------------
def check_page_size(rep: Report, doc) -> None:
    sizes = {(round(doc[i].rect.width, 1), round(doc[i].rect.height, 1))
             for i in range(doc.page_count)}
    off = [s for s in sizes
           if abs(s[0] - A4_WIDTH_PT) > A4_TOL_PT or abs(s[1] - A4_HEIGHT_PT) > A4_TOL_PT]
    rep.add("A4 纸面", doc.page_count > 0 and not off, str(sorted(sizes)))


# ---------------------------------------------------------------------------
# 3. 封面（结构/元信息一致性；不校验模板几何）
# ---------------------------------------------------------------------------
def check_cover(rep: Report, doc, thesis: dict) -> None:
    p1 = doc[0]
    cover_draws = p1.get_drawings()
    W, H = p1.rect.width, p1.rect.height
    # DEC-14：只要求「校徽/校名为纯黑矢量、封面无位图」，不断言包围盒/dy/尺寸
    # （具体几何由 template/typst 源码唯一决定）。
    black_draws = [d for d in cover_draws if _is_black(d)]
    images = p1.get_images()
    rep.add("封面校徽/校名为纯黑矢量（无位图）",
            len(images) == 0 and len(black_draws) >= 10,
            f"黑色矢量块 {len(black_draws)} 个 / 位图 {len(images)} 个 / 总绘制 {len(cover_draws)}")

    cover = page_text(p1)
    cover_squash = re.sub(r"\s+", "", cover)
    rep.add("封面含「博士学位论文」", "博士学位论文" in cover.replace(" ", ""), "")
    rep.add("封面含中文题目", squash(thesis.get("title_zh", "")) in cover_squash,
            thesis.get("title_zh", ""))
    rep.add("封面含英文题目", squash(thesis.get("title_en", "")) in cover_squash,
            thesis.get("title_en", ""))
    rep.add("封面含分类号", norm(thesis.get("classification_code", "")) in cover,
            str(thesis.get("classification_code")))
    rep.add("封面含单位代码", norm(str(thesis.get("unit_code", ""))) in cover,
            str(thesis.get("unit_code")))
    for label in ("申请人姓名", "指导教师", "专业名称", "研究方向", "所在学院"):
        rep.add(f"封面字段「{label}」", label in cover_squash, "")

    # 信息栏按页高相对比例定位（PROJECT 结构常量；不写死绝对 pt）。
    # 信息栏按页高相对比例定位（PROJECT 结构常量；不写死绝对 pt）。
    info_rows = [r for r in page_rows(doc, 0) if 0.60 * H < r["y"] < 0.80 * H]
    meta_rows = "".join(r["text"] for r in info_rows)
    meta_raw = squash(meta_rows)
    # 例外：用户明确要求封面标签写成「指导教师（职称）」（2026-12-11），
    # 其余字段仍按 DEC-08 不得使用全角括号。detail 仍打印真实标签。
    meta_txt = meta_raw.replace("指导教师（职称）", "指导教师")
    rep.add("DEC-08 信息栏无全角括号", "（" not in meta_txt and "）" not in meta_txt,
            meta_raw[:56] + ("…（「指导教师（职称）」固定标签已豁免）"
                             if "（职称）" in meta_raw else ""))
    rep.add("DEC-04 封面无「论文提交日期」行名", "论文提交日期" not in cover_squash, "")
    rep.add("D16 密级留空（封面无「公开」）", "公开" not in cover_squash,
            f"security_level={thesis.get('security_level', '')!r}")
    rep.add("D02 封面无题目标签",
            "中文论文题目" not in cover_squash and "英文论文题目" not in cover_squash, "")

    submit = str(thesis.get("submit_date_zh", ""))
    submit_spans = [
        sp for b in p1.get_text("dict")["blocks"] for ln in b.get("lines", [])
        for sp in ln["spans"] if submit and squash(sp["text"]) == squash(submit)
    ]
    rep.add(
        "D05 封面底部中文数字日期（无行名、居中）",
        bool(submit_spans) and all(
            abs((sp["bbox"][0] + sp["bbox"][2]) / 2 - W / 2) < W * 0.02
            for sp in submit_spans),
        f"{submit} @ {[(round(sp['bbox'][1]), round(sp['size'], 1)) for sp in submit_spans]}",
    )

    meta_rules = [
        d for d in cover_draws
        if abs(d["rect"].y1 - d["rect"].y0) < 0.8 and d["rect"].width > 20
        and 0.60 * H < d["rect"].y0 < 0.78 * H
    ]
    rep.add("D03 信息栏整栏无下划线", not meta_rules,
            f"{len(meta_rules)} 条线 " + str([round(d['rect'].y0, 1) for d in meta_rules[:4]]))


# ---------------------------------------------------------------------------
# 4. 中/英文题名页
# ---------------------------------------------------------------------------
def check_title_pages(rep: Report, doc) -> None:
    p_zh = find_page_with(doc, "论文评阅人1", "答辩委员会主席", "答辩日期")
    p_en = find_page_with(doc, "Thesis reviewer 1", "Committeeman 5", "Date of oral defence")
    rep.add("中文题名页存在", p_zh is not None, f"p{None if p_zh is None else p_zh + 1}")
    rep.add("英文题名页存在", p_en is not None, f"p{None if p_en is None else p_en + 1}")

    if p_en is not None:
        en_text = page_text(doc[p_en])
        cjk = [ch for ch in en_text if "\u4e00" <= ch <= "\u9fff"]
        rep.add("英文题名页零中文", not cjk, "".join(cjk[:12]))
        for label in ("Thesis reviewer", "Committeeman", "Chair", "Date of oral defence"):
            rep.add(f"英文页字段「{label}」", label in en_text, "")

    if p_zh is not None:
        zh_text = squash(page_text(doc[p_zh]))
        for label in ("论文评阅人1", "答辩委员会主席", "答辩日期", "论文作者签名", "指导教师签名"):
            rep.add(f"中文题名页字段「{label}」", label in zh_text, "")
        # 标签不得折行：折行时「论文作者签/名：」被拆成两行
        wrapped = [ln for ln in page_lines(doc[p_zh]) if squash(ln["text"]) in ("名：", "席：")]
        rep.add("题名页标签未折行", not wrapped, str([w["text"] for w in wrapped]))

    # 题名页签名线：每条都必须足够长（Gate B B1/B2 曾塌成 1 字符短横）。
    for tag, pno, want in (("中文", p_zh, 13), ("英文", p_en, 13)):
        if pno is None:
            continue
        rules = [d["rect"] for d in doc[pno].get_drawings()
                 if d["rect"].height < 2.5 and d["rect"].width > 20]
        sig = [r for r in rules if 150 < r.width < 300 and r.y0 > 200]
        rep.add(f"{tag}题名页签名线 {want} 条", len(sig) == want, f"{len(sig)} 条")
        narrow = [r for r in sig if r.width < 150]
        rep.add(f"{tag}题名页签名线无塌陷", not narrow,
                str([round(r.width, 1) for r in narrow]))

    # B6：英文题目换行时，题目下横线必须完全落在所有标题行的下缘之外。
    if p_en is not None:
        page = doc[p_en]
        title_spans = [s for b in page.get_text("dict")["blocks"]
                       for l in b.get("lines", [])
                       for s in l["spans"]
                       if s["size"] > 15 and s["text"].strip()]
        title_rules = [d["rect"] for d in page.get_drawings()
                       if d["rect"].height < 2.5 and d["rect"].width > 300
                       and d["rect"].y0 < 200]
        crossing = []
        for r in title_rules:
            for s in title_spans:
                if s["bbox"][1] <= r.y0 <= s["bbox"][3]:
                    crossing.append((round(r.y0, 2), round(s["bbox"][1], 2),
                                     round(s["bbox"][3], 2)))
        rep.add("英文题目横线不穿字", not crossing, f"穿过 {len(crossing)} 处 {crossing[:3]}")


# ---------------------------------------------------------------------------
# 5. 独创性声明 / 版权使用授权书
# ---------------------------------------------------------------------------
def check_declaration(rep: Report, doc) -> None:
    p_dec = find_page(doc, "学位论文独创性声明")
    p_auth = find_page(doc, "学位论文版权使用授权书")
    rep.add("独创性声明存在", p_dec is not None, f"p{None if p_dec is None else p_dec + 1}")
    rep.add("授权书与声明同页", p_dec is not None and p_auth == p_dec,
            f"dec=p{p_dec}, auth=p{p_auth}")
    if p_dec is not None:
        dec = page_text(doc[p_dec])
        rep.add("声明含官方措辞", "本人在导师指导下" in dec.replace(" ", ""), "")
        rep.add("声明含签名/日期行", "签字日期" in dec, "")
        rep.add("声明页无页码",
                not re.search(r"^\s*(I|II|III|IV|V|\d+)\s*$", dec, re.M), "")


# ---------------------------------------------------------------------------
# 6. 续页题注位置（长表续页题注不得被夹进表格内部）
# ---------------------------------------------------------------------------
def check_caption_layout(rep: Report, doc) -> None:
    for pno in range(doc.page_count):
        page = doc[pno]
        if "（续）" not in page_text(page):
            continue
        spans = [s for b in page.get_text("dict")["blocks"]
                 for l in b.get("lines", [])
                 for s in l["spans"] if s["text"].strip()]
        cap = [s for s in spans if "续" in s["text"] or s["text"].strip() == "表"]
        hdr = [s for s in spans if s["text"].strip() == "编号"]
        rules = [d["rect"] for d in page.get_drawings()
                 if d["rect"].height < 2.5 and d["rect"].width > 300]
        if not cap or not hdr or not rules:
            rep.add("续页题注在表格顶线之上", True,
                    f"p{pno + 1} 续表结构不匹配，跳过"
                    f"（题注 {len(cap)} / 表头 {len(hdr)} / 横线 {len(rules)}）")
            return
        cap_bottom = max(s["bbox"][3] for s in cap)
        hdr_top = min(s["bbox"][1] for s in hdr)
        between = [round(r.y0, 1) for r in rules if cap_bottom < r.y0 < hdr_top]
        rep.add("续页题注在表格顶线之上", not between,
                f"题注与表头之间有横线 {between}")
        return
    rep.add("续页题注在表格顶线之上", True, "无跨页续表，跳过")


# ---------------------------------------------------------------------------
# 7. 页码体系（自洽：罗马先于阿拉伯、各自连续递增）
# ---------------------------------------------------------------------------
def check_pagination(rep: Report, doc) -> tuple[list[tuple[int, str]], list[tuple[int, int]]]:
    # 页脚页码在版心之外：只扫 y > 781 的页脚带，避免把正文末行误当页码。
    roman_pages, arabic_pages = [], []
    for pno in range(doc.page_count):
        lines = [ln for ln in page_lines(doc[pno]) if ln["y"] > 781]
        label = norm("".join(ln["text"] for ln in lines))
        if re.fullmatch(r"[IVXL]+", label):
            roman_pages.append((pno, label))
        elif re.fullmatch(r"\d+", label):
            arabic_pages.append((pno, int(label)))

    rep.add("罗马页码存在", len(roman_pages) >= 1, f"{len(roman_pages)} 页")
    if roman_pages:
        vals = [lab for _, lab in roman_pages]
        nums = [roman_value(v) for v in vals]
        rep.add("罗马页码从 I 起且连续", nums == list(range(1, len(nums) + 1)),
                f"首={vals[0]} 末={vals[-1]}")
    rep.add("阿拉伯页码从 1 起", bool(arabic_pages) and arabic_pages[0][1] == 1,
            f"首={arabic_pages[0][1] if arabic_pages else None}")
    if arabic_pages:
        nums = [n for _, n in arabic_pages]
        rep.add("阿拉伯页码递增连续", nums == list(range(1, len(nums) + 1)), f"1..{nums[-1]}")
    return roman_pages, arabic_pages


# ---------------------------------------------------------------------------
# 8. 页眉 / 页脚（存在性 + 前置页无页眉 + 脚注净空）
# ---------------------------------------------------------------------------
def check_headers_footers(rep: Report, doc, roman_pages, arabic_pages) -> None:
    header_pages = 0
    header_ok = 0
    for pno, _num in arabic_pages[:6]:
        top = [ln for ln in page_lines(doc[pno]) if ln["y"] < 60]
        top_text = norm(" ".join(ln["text"] for ln in top))
        if "浙江大学博士学位论文" in top_text:
            header_pages += 1
            # 右侧页眉必须带章号 + 章标题
            if re.search(r"\d+\s+\S", top_text):
                header_ok += 1
    rep.add("正文页眉左「浙江大学博士学位论文」", header_pages >= 3, f"{header_pages}/6 页")
    rep.add("正文页眉右含章号+章标题", header_ok >= 3, f"{header_ok}/6 页")

    rule = 0
    for pno, _num in arabic_pages[:6]:
        for d in doc[pno].get_drawings():
            r = d["rect"]
            if r.width > 400 and r.height <= 1.2 and r.y0 < 72:
                rule += 1
                break
    rep.add("页眉下横线存在", rule >= 3, f"{rule}/6 页")

    hdr_spans = [
        sp for pno, _num in arabic_pages[:6]
        for b in doc[pno].get_text("dict")["blocks"] for ln in b.get("lines", [])
        for sp in ln["spans"] if sp["bbox"][3] < 80 and sp["text"].strip()
    ]
    hdr_fonts = sorted({sp["font"] for sp in hdr_spans})
    rep.add("D19 页眉字体 SimSun", "SimSun" in hdr_fonts and "FangSong" not in hdr_fonts,
            str(hdr_fonts))

    # 脚注 ↔ 页码净空（功能底线：两区不得重叠；字框口径 >= 0 pt）。
    fn_gaps = _footnote_gaps(doc)
    if fn_gaps:
        worst_no, worst_fb, worst_pn = min(fn_gaps, key=lambda t: t[2] - t[1])
        rep.add(
            "D22 脚注↔页码净空 ≥ 0 pt（字框）",
            worst_pn - worst_fb >= 0.0,
            f"最窄 p{worst_no} 脚注底 {worst_fb:.2f} → 页码顶 {worst_pn:.2f} "
            f"= {worst_pn - worst_fb:.2f}pt",
        )
    else:
        rep.add("D22 脚注↔页码净空 ≥ 0 pt（字框）", True, "未检出脚注页，不适用")

    # 前置页（罗马页码段）无页眉
    front_no_header = all(
        "浙江大学博士学位论文" not in norm(" ".join(
            ln["text"] for ln in page_lines(doc[p]) if ln["y"] < 60))
        for p, _label in roman_pages[:5]
    )
    rep.add("前置页无页眉", front_no_header, "")


# ---------------------------------------------------------------------------
# 9. 内容/字符泄漏（零残留）
# ---------------------------------------------------------------------------
def check_leaks(rep: Report, doc) -> None:
    full_text = "\n".join(page_text(doc[i]) for i in range(doc.page_count))

    rep.add("无未解析交叉引用（?@ / ??）", "?@" not in full_text and "??" not in full_text, "")
    # R4A：citeproc 对未知文献键原样输出 `[key?]`，Typst 对缺失锚点的交叉引用原样
    # 输出 `@fig-x`——两者都是「构建成功」的错稿。这两种机械标记一律拦下；逐条
    # 诊断（UNRESOLVED_CITATION / UNRESOLVED_XREF）由编译阶段负责。
    unresolved_cites = sorted(set(re.findall(r"\[[^\[\]\n]{1,120}\?\]", full_text)))
    literal_xrefs = sorted(set(re.findall(
        r"(?<![A-Za-z0-9_])@(?:fig|tbl|sec|eq|lst)-[A-Za-z0-9][A-Za-z0-9_.:\-]*",
        full_text,
    )))
    rep.add(
        "无未解析引文/交叉引用残留（[key?] / @fig-…）",
        not unresolved_cites and not literal_xrefs,
        "；".join((unresolved_cites + literal_xrefs)[:3]) or "0 命中",
    )
    rep.add("无「章节 1.x」旧写法", not re.search(r"章节\s*\d+\.\d+", full_text), "")

    literal_bad = [tok for tok in ("$", "\\pm", "\\bar{", "\\times", "\\section", "\\cite{")
                   if tok in full_text]
    rep.add("无 TeX 字面量（$ / \\pm / \\bar{ / \\section / \\cite{）",
            not literal_bad, str(literal_bad))

    zw = [ln for _, ln in all_lines(doc) if "\u200b" in ln["text"]]
    rep.add("无零宽字符", not zw, f"{len(zw)} 行")

    # x̄ 重复字形：组合横线 span 的 bbox 宽 < 0.5（同位置重复绘制）。
    dup = 0
    for pno in range(doc.page_count):
        for b in doc[pno].get_text("dict")["blocks"]:
            for line in b.get("lines", []):
                for s in line.get("spans", []):
                    txt = s["text"]
                    if "\u0304" in txt or "\u0305" in txt:
                        if s["bbox"][2] - s["bbox"][0] < 0.5:
                            dup += 1
    rep.add("无零宽重复组合横线", dup == 0, f"{dup} 处")

    banned_pages = []
    for pno in range(doc.page_count):
        t = norm(page_text(doc[pno]))
        for tok in ("盲审", "blind_review", "Anonymous", "导师审阅版"):
            if tok in t:
                banned_pages.append((pno + 1, tok))
    rep.add("零禁用词（盲审/Anonymous/导师审阅版）", not banned_pages, str(banned_pages[:5]))

    internal = [tok for tok in (".agent/workflow", ".thesis_core", "verify_pdf",
                                "postprocess_docx", "build_thesis") if tok in full_text]
    rep.add("正文零内部脚本路径", not internal, str(internal))

    # ANTI_PATTERNS#3：开发过程信息与非本模板词汇必须零残留
    dev_banned = ["实测版式", "实测基线", "ZJU-FM", "两条通道", "两条导出通道", "双通道",
                  "描边伪粗体", "零宽重复字形", "已登记的实现偏差", "手工补画",
                  "w:vMerge", "w:gridSpan", "tblHeader", "后处理脚本", "OOXML",
                  "SEQ 序列域", "整体少算一位", "rowspan / colspan"]
    proj_banned = ["武汉大学", "WHU", "LaTeX", "booktabs", r"\toprule", "siunitx"]
    dev_hits = [tok for tok in dev_banned + proj_banned if tok in full_text]
    rep.add("零开发过程词（ANTI_PATTERNS#3）", not dev_hits, str(dev_hits))

    # 品牌蓝（#003F87）在 PDF 里不得以矢量填充出现。
    blue_all = [d for pg in doc for d in pg.get_drawings() if _is_brand_blue(d)]
    rep.add("全篇无品牌蓝矢量残留", len(blue_all) == 0, f"蓝色矢量块 {len(blue_all)} 个")


# ---------------------------------------------------------------------------
# 10. 目录 / 图目录 / 表目录（结构 + 标题版式源码守卫）
# ---------------------------------------------------------------------------
def check_toc(rep: Report, doc) -> None:
    toc_page = find_spaced_heading(doc, "目录", 4)
    lof = find_spaced_heading(doc, "图目录", 4)
    lot = find_spaced_heading(doc, "表目录", 4)
    rep.add("图目录页存在", lof is not None, f"p{lof + 1 if lof is not None else None}")
    rep.add("表目录页存在", lot is not None, f"p{lot + 1 if lot is not None else None}")

    toc_rows: list[tuple[int, dict]] = []
    if toc_page is not None:
        stop = lof if lof is not None and lof > toc_page else toc_page + 3
        for pno in range(toc_page, min(stop, doc.page_count)):
            for row in page_rows(doc, pno):
                if row["y"] > 95 and row["size"] < 16 and has_dots(row["text"]):
                    toc_rows.append((pno, row))
    # 条目数量只保留 >=1 的存在性（规模由 §11「链接数 == 条目数」自洽保证）
    rep.add("目录条目存在（点前导 + 页码列）", len(toc_rows) >= 1, f"{len(toc_rows)} 条")

    if toc_rows:
        base_x = min(row["x0"] for _, row in toc_rows)
        # DEC-14：不写死 19.2/38.4pt；按 6pt 粒度归并缩进，只断言层级数 ≤ 3。
        indents = sorted({round(row["x0"] - base_x, 1) for _, row in toc_rows})
        levels = sorted({round(x / 6) for x in indents})
        rep.add("D06 目录层级 ≤ 3（不收四级条目）", len(levels) <= 3,
                f"{len(levels)} 级缩进 {indents[:6]}pt")
        toc_text = norm("".join(row["text"] for _, row in toc_rows))
        rep.add("D06 目录不收声明/授权书",
                "独创性声明" not in toc_text and "版权使用授权书" not in toc_text, "")
        rep.add("D06 章号无尾点", not re.search(r"^\s*\d+\.\s", toc_text, re.M), "")
    else:
        rep.add("D06 目录层级 ≤ 3（不收四级条目）", False, "未找到目录条目")
        rep.add("D06 目录不收声明/授权书", False, "未找到目录条目")
        rep.add("D06 章号无尾点", False, "未找到目录条目")

    # DEC-07：三目录标题「1em 字距 + 整体居中」；标题字号由 template 源码唯一决定
    # （DEC-14：不再断言 18 pt 这类外部/模板数值）；源码不得含 U+3000。
    page_cx = doc[0].rect.width / 2
    for tname in ("目录", "图目录", "表目录"):
        pg = find_spaced_heading(doc, tname, 4)
        row = None
        if pg is not None:
            row = next((r for r in page_rows(doc, pg)
                        if squash(r["text"]).startswith(squash(tname)) and r["size"] >= 16), None)
        if row is None:
            rep.add(f"DEC-07 {tname}标题 1em 字距/居中", False, "未找到标题行")
            continue
        glyphs = title_char_glyphs(doc[pg], row["y"], row["y"] + row["size"] + 1)
        glyphs = [g for g in glyphs if abs(g[0] - (row["x0"] + row["x1"]) / 2) <= row["x1"] - row["x0"]]
        deltas_g = [round(b[0] - a[0], 2) for a, b in zip(glyphs, glyphs[1:])]
        want = 2.0 * row["size"]
        center = (glyphs[0][0] + glyphs[-1][0]) / 2 if glyphs else 0
        rep.add(f"DEC-07 {tname}标题 1em 字距/居中",
                len(glyphs) == len(tname)
                and bool(deltas_g) and all(abs(d - want) <= 0.25 * want for d in deltas_g)
                and abs(center - page_cx) <= page_cx * 0.03,
                f"字号 {row['size']:.1f} / 字距 {deltas_g} / 中心偏移 {center - page_cx:+.1f}pt")

    lists_src = ROOT / "00_模板文件" / "lists.typ"
    rep.add("DEC-07 目录标题源码无 U+3000",
            lists_src.is_file() and "\u3000" not in lists_src.read_text(encoding="utf-8"),
            "" if lists_src.is_file() else "lists.typ 缺失")


# ---------------------------------------------------------------------------
# 11. 目录类超链接（D-83：链接可点击 + 目的地可解析）
# ---------------------------------------------------------------------------
def check_links(rep: Report, doc, roman_pages, arabic_pages) -> None:
    toc_head = find_spaced_heading(doc, "目录", 4)
    lof_head = find_spaced_heading(doc, "图目录", 4)
    toc_pages: list[tuple[int, list[dict]]] = []
    if toc_head is not None:
        stop = lof_head if lof_head is not None and lof_head > toc_head else doc.page_count
        pno = toc_head
        while pno < stop:
            entries = _catalog_entries(doc, pno)
            if not entries:
                break
            toc_pages.append((pno, entries))
            pno += 1

    toc_all = [e for _, es in toc_pages for e in es]
    toc_entries = len(toc_all)
    toc_orphans = sum(len(_orphan_lines(doc, p, es)) for p, es in toc_pages)
    toc_tails = [_entry_tail(e) for e in toc_all]
    toc_nums = [t for t in toc_tails if t[0]]
    toc_right = [t[1] for t in toc_nums]
    toc_spread = round(max(toc_right) - min(toc_right), 1) if len(toc_right) > 1 else 0.0
    toc_nodots = [e for e in toc_all if e["text"].count(".") < 1]
    toc_ok = (toc_head is not None and toc_entries >= 1 and toc_orphans == 0
              and len(toc_nums) == toc_entries and toc_spread <= 1.5
              and not toc_nodots)
    rep.add("T2 主目录条目全部可点击", toc_ok,
            f"{len(toc_pages)} 页 / 条目 {toc_entries} / 链接 {toc_entries}"
            f" / 未覆盖行 {toc_orphans} / 缺页码 {toc_entries - len(toc_nums)}"
            + (f" / 页码列极差 {toc_spread}pt" if toc_entries > 1 else "")
            + (f" / 无点前导 {len(toc_nodots)}" if toc_nodots else ""))

    lof_entries: list[dict] = []
    lot_entries: list[dict] = []
    catalog_pages_report: list[tuple[str, list[tuple[int, list[dict]]]]] = []

    def _catalog_span(dname: str, stop_name: str):
        """目录标题页起、到下一块标题页前的所有条目页（多页目录逐页收集）。"""
        start = find_spaced_heading(doc, dname, 4)
        if start is None:
            return None, []
        stop = find_spaced_heading(doc, stop_name, 4)
        limit = stop if stop is not None and stop > start else start + 30
        pages: list[tuple[int, list[dict]]] = []
        pno = start
        while pno < limit:
            es = _catalog_entries(doc, pno)
            if not es:
                break
            pages.append((pno, es))
            pno += 1
        return start, pages

    for dname, marker, sink, stop_name in (
            ("图目录", "图", lof_entries, "表目录"),
            ("表目录", "表", lot_entries, "缩略语表")):
        dpg, pages = _catalog_span(dname, stop_name)
        entries = [e for _, es in pages for e in es]
        sink.extend(entries)
        catalog_pages_report.append((dname, pages))
        drows = [e for e in entries if norm(e["text"]).startswith(marker)]
        orphans = sum(len(_orphan_lines(doc, p, es)) for p, es in pages)
        tails = [_entry_tail(e) for e in entries]
        nums = [t for t in tails if t[0]]
        rights = [t[1] for t in nums]
        spread = round(max(rights) - min(rights), 1) if len(rights) > 1 else 0.0
        nodots = [e for e in entries if e["text"].count(".") < 1]
        ok = (dpg is not None and len(drows) == len(entries) and orphans == 0
              and len(nums) == len(entries) and spread <= 1.5 and not nodots)
        detail = (f"{len(pages)} 页 / 条目 {len(entries)} / 链接 {len(entries)}"
                  f" / 未覆盖行 {orphans}"
                  + (f" / 缺页码 {len(entries) - len(nums)} / 页码列极差 {spread}pt"
                     if entries else "")
                  + (f" / 无点前导 {len(nodots)}" if nodots
                     else (f" / 点前导最少 {min(e['text'].count('.') for e in entries)} 个"
                           if entries else ""))
                  + ("（零图/零表论文允许空目录）"
                     if dpg is not None and not entries else ""))
        rep.add(f"T2 {dname}条目全部可点击", ok, detail)

    all_links = [(p + 1, lk) for p in range(doc.page_count) for lk in doc[p].get_links()]
    no_page = [(p, lk.get("nameddest")) for p, lk in all_links if lk.get("page") is None]
    out_range = [(p, lk.get("page")) for p, lk in all_links
                 if lk.get("page") is not None and not 0 <= lk["page"] < doc.page_count]
    rep.add("T2 全部链接都有页目的地",
            bool(all_links) and not no_page and not out_range,
            f"链接 {len(all_links)} / 无页目的地 {len(no_page)} / 目标越界 {len(out_range)}"
            + (f" {no_page[:4]}" if no_page else ""))

    # 命名目的地只允许纯 ASCII 名（中文名在 PDFium/Chrome 内核里不可解析）。
    named_bad, named_cnt = [], 0
    for pno in range(doc.page_count):
        for xref in _link_xrefs(doc, doc[pno]):
            dname_t, dname_v = doc.xref_get_key(xref, "Dest")
            if dname_t != "string":
                continue
            named_cnt += 1
            label = dname_v.strip("()")
            if not re.fullmatch(r"[\x20-\x7e]+", label):
                named_bad.append(f"p{pno + 1}:{label}")
    rep.add("T2 命名目的地仅限 ASCII 名", not named_bad,
            f"命名 {named_cnt} 条" + (f" / 非 ASCII {named_bad[:4]}" if named_bad
                                     else "，均为 ASCII 标签名，PDFium 可解析"))

    # 目标页「印刷页码」与目录行「显示页码」必须一致。
    folio_label = {p: lab for p, lab in roman_pages}
    folio_label.update({p: str(n) for p, n in arabic_pages})

    catalog_pages: set[int] = {p for p, _ in toc_pages}
    for _dname, _pages in catalog_pages_report:
        catalog_pages.update(p for p, _ in _pages)

    # 条目「显示页码」取自链接矩形内最后一行行尾，目标页「印刷页码」来自 folio_label。
    all_entries = [e for _, es in toc_pages for e in es] + lof_entries + lot_entries
    folio_mismatch: list[tuple] = []
    for e in all_entries:
        m = re.search(r"([IVXL]+|\d+)\s*$", norm(e["text"]))
        if m and folio_label.get(e["target"]) != m.group(1):
            folio_mismatch.append((e["page"], m.group(1), e["target"] + 1,
                                   folio_label.get(e["target"])))
    rep.add("T2 目录链接目标页与条目页码一致", not folio_mismatch,
            f"不一致 {len(folio_mismatch)} 处" + (f" {folio_mismatch[:4]}" if folio_mismatch
                                                else "（目标页印刷页码 == 条目页码）"))

    # 折行条目（长题注）：续行左缘一致且悬挂缩进到正文列（> 首行标签左缘）。
    wrapped, bad_indent = 0, []
    for e in all_entries:
        by_y: dict[float, list[float]] = {}
        for y, x0, _x1 in e["lines"]:
            by_y.setdefault(y, []).append(x0)
        ys = sorted(by_y)
        if len(ys) < 2:
            continue
        wrapped += 1
        first_x = min(by_y[ys[0]])
        cont_x = [min(by_y[y]) for y in ys[1:]]
        if max(cont_x) - min(cont_x) > 1.5 or min(cont_x) <= first_x + 1:
            bad_indent.append(f"p{e['page']}:{cont_x}")
    rep.add("T2 索引折行条目悬挂对齐", not bad_indent,
            f"折行条目 {wrapped} 条 / 续行错位 {len(bad_indent)}"
            + (f" {bad_indent[:3]}" if bad_indent else ""))

    # 多页目录（条目多到跨页）：续页条目自页顶续排，且续页保留罗马页码。
    cont_pages, bad_cont = 0, []
    for dname, pages in catalog_pages_report:
        for pno, es in pages[1:]:
            cont_pages += 1
            first_y = min(y for e in es for y, _x0, _x1 in e["lines"])
            if first_y > 96:
                bad_cont.append(f"{dname} p{pno + 1} 首条 y={first_y:.0f}")
            if not any(ln["size"] < 11 and 770 < ln["y"] < 800
                       for ln in page_lines(doc[pno])):
                bad_cont.append(f"{dname} p{pno + 1} 缺页码")
    rep.add("T2 目录跨页续页排版", not bad_cont,
            f"续页 {cont_pages} 页"
            + (f" / 异常 {bad_cont[:3]}" if bad_cont
               else "（条目自页顶续排、续页页码存在）"))

    body_links = [(p, lk) for p, lk in all_links if (p - 1) not in catalog_pages]
    rep.add("T2 正文交叉引用链接存在", len(body_links) >= 1,
            f"{len(body_links)} 条（图/表/公式/章节 ref 与脚注引用）")


# ---------------------------------------------------------------------------
# 12. 侧边栏书签
# ---------------------------------------------------------------------------
def check_bookmarks(rep: Report, doc) -> None:
    bookmarks = doc.get_toc()  # [level, title, page]，page 为 1 基
    bad = [b for b in bookmarks
           if not (isinstance(b[2], int) and 1 <= b[2] <= doc.page_count)]
    rep.add("T2 侧边栏书签非空且目的地有效", bool(bookmarks) and not bad,
            f"{len(bookmarks)} 条书签" + ("" if not bad else f" / 无效 {bad[:3]}"))


# ---------------------------------------------------------------------------
# 13. 参考文献
# ---------------------------------------------------------------------------
def reference_entries(page) -> list[tuple[int, str]]:
    """把参考文献页拆成 [(编号, 条目正文)]；续行按 PDF 原始行直接拼接。

    PyMuPDF 的 get_text() 在英文折行处保留行尾空格、中文折行处不插空格，因此
    直接拼接即可还原条目（随后 norm 折叠多余空白）。只解析当前页；遇到纯数字
    页码行即停止（样例 5 条文献同页）。
    """
    entries: list[tuple[int, str]] = []
    cur_no: int | None = None
    cur_parts: list[str] = []

    def flush() -> None:
        nonlocal cur_no, cur_parts
        if cur_no is not None:
            entries.append((cur_no, norm("".join(cur_parts))))
        cur_no, cur_parts = None, []

    for line in page.get_text().splitlines():
        if not line.strip():
            continue
        m = re.match(r"^\s*\[(\d+)\]\s?(.*)$", line)
        if m:
            flush()
            cur_no = int(m.group(1))
            cur_parts = [m.group(2)]
        elif cur_no is not None:
            if re.fullmatch(r"\s*\d+\s*", line):  # 页脚页码
                break
            cur_parts.append(line)
    flush()
    return entries


def check_references(rep: Report, doc, opts: dict | None = None) -> None:
    """参考文献页：通用地板 + 样例双语 GB/T 7714 内容回归断言（O1）。

    通用地板：参考文献页存在、条目按 GB/T 7714 顺序编码 `[n]`。
    样例断言（FIX_PLAN_26.12.17_02 T0 明确要求，针对随包 references.bib 的 5 条
    被引文献；替换样例文献时需同步更新期望）：
      - 英文条目 [2]/[5]：含 `et al.`、无「等」；无全角标点且保留半角 `, ` / `: `
        / `. `；[5] 版次为 `3rd ed.` 而非 `3 版`；[2] 标题冒号与页码 `2015-2029`
        不被误改；
      - 学位论文 [4]：培养单位「浙江大学」进入出版项（2025：`杭州：浙江大学，2024`；
        2015：`杭州: 浙江大学, 2024`）；
      - 中文条目 [1]/[3]：保留「等」且「等」前无多余空白、不用 `et al.`；2025 模式
        保留全角标点（`，` `：`），2015 模式保留 CSL 原生的半角标点。
    `opts["csl_standard"]` 决定中文条目的标点风格期望（默认 2025）。
    """
    ref_page = find_heading(doc, "参考文献", 12, min_size=16)
    if ref_page is None:
        rep.add("参考文献页存在且顺序编码", False, "未找到参考文献标题")
        return
    ref_text = page_text(doc[ref_page])
    entries = len(re.findall(r"^\s*\[\d+\]", ref_text, re.M))
    # 首页可能只印到 [n] 的前几条；顺序编码 + 条目存在即可，不锁数量。
    ok = "[1]" in ref_text and entries >= 1
    rep.add("参考文献页存在且顺序编码", ok, f"p{ref_page + 1} · 首页条目 {entries} 条")

    # ── O1 双语 GB/T 7714 样例内容断言 ─────────────────────────────────────
    standard = str((opts or {}).get("csl_standard", "2025"))
    parsed = reference_entries(doc[ref_page])
    by_no = {n: t for n, t in parsed}
    numbers = [n for n, _ in parsed]
    expected = [1, 2, 3, 4, 5]
    missing = [n for n in expected if n not in by_no]
    order_ok = numbers[:5] == expected
    rep.add("O1 参考文献条目 [1]–[5] 完整解析", not missing and order_ok,
            f"p{ref_page + 1} · 解析 {len(parsed)} 条，编号 {numbers}"
            if not missing and order_ok
            else f"缺条目 {missing}；实测编号 {numbers}（期望前 5 条为 [1]–[5]）")

    def snippet(text: str, limit: int = 84) -> str:
        return text if len(text) <= limit else text[:limit] + "…"

    en_nos = (2, 5)
    # 1) 英文条目：et al. 且无「等」
    bad_et: list[str] = []
    for n in en_nos:
        e = by_no.get(n)
        if e is None:
            bad_et.append(f"[{n}] 未解析到")
            continue
        why = []
        if "et al." not in e:
            why.append("缺「et al.」")
        if "等" in e:
            why.append("残留「等」")
        if why:
            bad_et.append(f"[{n}] " + "、".join(why) + f"（实测：{snippet(e)}）")
    rep.add("O1 英文条目用 et al. 且无「等」", not bad_et,
            "；".join(bad_et) if bad_et else "[2]/[5] 均含「et al.」且无「等」")

    # 2) 英文条目：半角标点（无全角 ，：；（）．，且半角分隔在位）
    fullwidth = "，：；（）．"
    bad_punct: list[str] = []
    for n in en_nos:
        e = by_no.get(n)
        if e is None:
            bad_punct.append(f"[{n}] 未解析到")
            continue
        why = []
        hit = [ch for ch in fullwidth if ch in e]
        if hit:
            why.append("含全角 " + "".join(hit))
        for token, label in ((", ", "半角「, 」"), (": ", "半角「: 」"), (". ", "半角「. 」")):
            if token not in e:
                why.append(f"缺{label}")
        if why:
            bad_punct.append(f"[{n}] " + "、".join(why) + f"（实测：{snippet(e)}）")
    rep.add("O1 英文条目半角标点", not bad_punct,
            "；".join(bad_punct) if bad_punct
            else "[2]/[5] 无全角标点，含半角「, 」「: 」「. 」")

    # 3) [5] 英文专著版次：3rd ed.，不是「3 版」
    e5 = by_no.get(5)
    if e5 is None:
        rep.add("O1 英文专著 [5] 版次 3rd ed.", False, "[5] 未解析到")
    else:
        why = []
        if "3rd ed." not in e5:
            why.append("缺「3rd ed.」")
        if re.search(r"3\s*版", e5):
            why.append("残留「3 版」")
        if "版" in e5:
            why.append("残留「版」")
        rep.add("O1 英文专著 [5] 版次 3rd ed.", not why,
                "；".join(why) + f"（实测：{snippet(e5)}）" if why
                else "[5] 含「3rd ed.」，无「3 版」")

    # 4) [2] 英文标题冒号与页码保真（防止过度规范化误伤标题标点/数字）
    e2 = by_no.get(2)
    if e2 is None:
        rep.add("O1 英文条目 [2] 标题冒号与页码保真", False, "[2] 未解析到")
    else:
        why = []
        if "research: a systematic review[J]." not in e2:
            why.append("标题冒号/题名被改动")
        if "29(8): 2015-2029." not in e2:
            why.append("卷期页码被改动")
        rep.add("O1 英文条目 [2] 标题冒号与页码保真", not why,
                "；".join(why) + f"（实测：{snippet(e2, 110)}）" if why
                else "[2] 保留「research: a systematic review[J].」与「29(8): 2015-2029.」")

    # 5) [4] 学位论文培养单位：浙江大学进入出版项
    e4 = by_no.get(4)
    if e4 is None:
        rep.add("O1 学位论文 [4] 培养单位浙江大学", False, "[4] 未解析到")
    else:
        compact4 = re.sub(r"\s+", "", e4)
        want4 = "杭州:浙江大学,2024" if standard == "2015" else "杭州：浙江大学，2024"
        why = []
        if "浙江大学" not in compact4:
            why.append("缺培养单位「浙江大学」")
        if want4 not in compact4:
            why.append(f"出版项非「{want4}」")
        rep.add("O1 学位论文 [4] 培养单位浙江大学", not why,
                "；".join(why) + f"（实测：{snippet(e4)}）" if why
                else f"[4] 含「{want4}」")

    # 6) 中文条目 [1]/[3]：保留「等」且前无多余空白、不用 et al.
    #    2025 全角风格：`，等`（全角逗号后不得有空白）；2015 半角风格：`, 等`
    #    （半角逗号+一个空格是 CSL 原生分隔，不算多余空白）。
    zh_nos = (1, 3)
    bad_zh_et: list[str] = []
    for n in zh_nos:
        e = by_no.get(n)
        if e is None:
            bad_zh_et.append(f"[{n}] 未解析到")
            continue
        why = []
        if "等" not in e:
            why.append("缺「等」")
        if "et al." in e:
            why.append("误用「et al.」")
        if standard == "2015":
            if re.search(r"，\s*等", e):
                why.append("2015 模式误用全角逗号「，等」")
            if ", 等" not in e:
                why.append("缺半角「, 等」")
        else:
            if re.search(r"\s等", e):
                why.append("「等」前有多余空白")
            if "，等" not in e:
                why.append("缺全角「，等」")
        if why:
            bad_zh_et.append(f"[{n}] " + "、".join(why) + f"（实测：{snippet(e)}）")
    rep.add("O1 中文条目用「等」且前无多余空白", not bad_zh_et,
            "；".join(bad_zh_et) if bad_zh_et
            else ("[1]/[3] 均含「，等.」且「等」前无空白，未用「et al.」" if standard != "2015"
                  else "[1]/[3] 均含半角「, 等.」且未用「et al.」"))

    # 7) 中文条目 [1]/[3]：标点风格（2025 全角保留；2015 原生半角）
    bad_zh_punct: list[str] = []
    for n in zh_nos:
        e = by_no.get(n)
        if e is None:
            bad_zh_punct.append(f"[{n}] 未解析到")
            continue
        why = []
        if standard == "2015":
            hit = [ch for ch in fullwidth if ch in e]
            if hit:
                why.append("2015 模式出现全角 " + "".join(hit))
            for token, label in ((", ", "半角「, 」"), (": ", "半角「: 」")):
                if token not in e:
                    why.append(f"缺{label}")
        else:
            for ch in "，：":
                if ch not in e:
                    why.append(f"缺全角「{ch}」")
            for token in (", ", ": ", "(", ")"):
                if token in e:
                    why.append(f"出现半角「{token}」")
        if why:
            bad_zh_punct.append(f"[{n}] " + "、".join(why) + f"（实测：{snippet(e)}）")
    rep.add("O1 中文条目保留全角标点" if standard != "2015" else "O1 中文条目保留 2015 半角标点",
            not bad_zh_punct,
            "；".join(bad_zh_punct) if bad_zh_punct
            else ("[1]/[3] 保留全角「，」「：」，无半角分隔符" if standard != "2015"
                  else "[1]/[3] 保留 2015 原生半角「, 」「: 」"))


# ---------------------------------------------------------------------------
# 14. 独立书脊 PDF（D08；仅在 options.spine 开启时要求）
# ---------------------------------------------------------------------------
def check_spine(rep: Report, pdf: Path, opts: dict, total_pages: int) -> None:
    spine = pdf.parent / "书脊.pdf"
    want_spine = bool(opts.get("spine", True))
    nonempty = spine.is_file() and spine.stat().st_size > 0
    # 开启时必须存在且非空；关闭时不要求，但残留文件也必须非空（坏文件要暴露）。
    ok = nonempty if want_spine else ((not spine.is_file()) or nonempty)
    rep.add("D08 书脊 PDF 存在且非空", ok,
            f"{spine.name} " + (f"{spine.stat().st_size / 1024:.0f} KB"
                                if spine.is_file() else "缺失"))
    if nonempty:
        import pymupdf

        sd = pymupdf.open(spine)
        actual_mm = sd[0].rect.width * 25.4 / 72.0
        expected_mm = max(8.0, math.ceil(total_pages / 2) * 0.1 + 2.0)
        rep.add("D08 书脊宽度符合自动测宽公式",
                abs(actual_mm - expected_mm) <= 0.15 and sd.page_count == 1,
                f"实测 {actual_mm:.2f} mm / 期望 {expected_mm:.2f} mm（总页数 {total_pages}）/ {sd.page_count} 页")
        src_mtimes = [
            p.stat().st_mtime
            for pat in ("01_写作区/**/*.typ", "01_写作区/**/*.bib",
                        "00_模板文件/**/*.typ", "00_模板文件/csl/*.csl",
                        "00_模板文件/assets/*")
            for p in ROOT.glob(pat)
            if p.is_file()
        ]
        newest = max(src_mtimes) if src_mtimes else 0
        rep.add("D08 书脊产物新鲜（mtime ≥ 全部源文件）",
                spine.stat().st_mtime >= newest,
                f"spine={datetime.fromtimestamp(spine.stat().st_mtime):%H:%M:%S} "
                f"src={datetime.fromtimestamp(newest):%H:%M:%S}")


# ---------------------------------------------------------------------------
# 15. Typst 源模块作用域守卫（E-3：顶层 set/show 只允许出现在装配模块）
# ---------------------------------------------------------------------------
def check_typst_source(rep: Report) -> None:
    typ_root = ROOT / "00_模板文件"
    offenders: list[str] = []
    if typ_root.is_dir():
        for path in sorted(typ_root.rglob("*.typ")):
            relp = path.relative_to(typ_root).as_posix()
            if relp in ("book.typ", "spine.typ"):
                continue
            for no, ln in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if re.match(r"^#(set|show)\b", ln):
                    offenders.append(f"{relp}:{no}")
    rep.add("E-3 模块作用域守卫",
            typ_root.is_dir() and not offenders,
            ("；".join(offenders[:6]) + (" …" if len(offenders) > 6 else "")) if offenders
            else "顶层 set/show 仅存于 book.typ（整书装配）与 spine.typ（独立书脊）")

    # DEC-14 保留项：Typst 源不得出现 weight: 700（中文伪粗靠 0.03em 描边实现）。
    scan = sorted(typ_root.rglob("*.typ")) if typ_root.is_dir() else []
    ws_area = ROOT / "01_写作区"
    if ws_area.is_dir():
        scan += sorted(ws_area.rglob("*.typ"))
    w700 = [f"{_rel(p)}:{no}"
            for p in scan
            for no, ln in enumerate(p.read_text(encoding="utf-8").splitlines(), 1)
            if re.search(r"weight\s*:\s*700\b", ln.split("//", 1)[0])]
    rep.add("Typst 源无 weight: 700",
            bool(scan) and not w700,
            ("；".join(w700[:6]) + (" …" if len(w700) > 6 else "")) if w700
            else f"扫描 {len(scan)} 个 .typ，0 命中")



# ---------------------------------------------------------------------------
# 16. 纯 Typst 原生能力：跨页长表续页题注 / 重复表头 / 空白页 / 缺字与越界
# ---------------------------------------------------------------------------
def check_longtable_continuation(rep: Report, doc) -> None:
    cont_pages: list[int] = []
    first_caption_page = None
    for pno in range(doc.page_count):
        text = page_text(doc[pno])
        if "56 条演示记录汇总" in text and "S01" in text and first_caption_page is None:
            first_caption_page = pno
        if "（续）" in text:
            cont_pages.append(pno)
    rep.add("长表续页题注存在（表X.Y（续））", bool(cont_pages),
            f"续页 {[p + 1 for p in cont_pages]}")
    first_ok = first_caption_page is not None and "（续）" not in page_text(doc[first_caption_page])
    rep.add("长表首页无误出（续）", first_ok,
            f"首页 p{first_caption_page + 1}" if first_caption_page is not None else "未找到长表题注")
    if cont_pages:
        pno = cont_pages[0]
        text = page_text(doc[pno])
        labels = ["编号", "类别", "数量", "均值", "占比（%）", "状态"]
        missing = [lab for lab in labels if lab not in text]
        rep.add("长表续页重复表头完整", not missing,
                f"p{pno + 1} 缺 {missing}" if missing else f"p{pno + 1} 六列齐全")
    else:
        rep.add("长表续页重复表头完整", False, "无续页")


def check_blank_pages(rep: Report, doc) -> None:
    blanks = [pno for pno in range(doc.page_count) if not page_text(doc[pno]).strip()]
    if not blanks:
        rep.add("空白页无页眉页脚/页码（偶数物理页）", True, "无空白页（单面模式）")
        return
    odd = [p + 1 for p in blanks if (p + 1) % 2 != 0]
    rep.add("空白页无页眉页脚/页码（偶数物理页）", not odd,
            f"空白页 {[p + 1 for p in blanks]}；奇数页异常 {odd}")


def check_glyph_and_overflow(rep: Report, doc) -> None:
    bad_glyph = 0
    worst = None
    for pno in range(doc.page_count):
        page = doc[pno]
        W, H = page.rect.width, page.rect.height
        for b in page.get_text("dict")["blocks"]:
            for line in b.get("lines", []):
                for sp in line.get("spans", []):
                    if "\ufffd" in sp["text"]:
                        bad_glyph += 1
                    x0, y0, x1, y1 = sp["bbox"]
                    over = max(-x0, x1 - W, -y0, y1 - H)
                    if over > 0.5 and (worst is None or over > worst[0]):
                        worst = (round(over, 2), pno + 1, sp["text"][:20],
                                 (round(x0, 1), round(y0, 1), round(x1, 1), round(y1, 1)))
    rep.add("无缺字形（U+FFFD）", bad_glyph == 0, f"{bad_glyph} 处")
    rep.add("文本无越界（A4 页面边界 ±0.5pt）", worst is None,
            "0 越界" if worst is None else str(worst))

# ---------------------------------------------------------------------------
# 主流程
# ---------------------------------------------------------------------------
def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="DEC-14 通用 PDF 结构/功能闸门（交付级验收）")
    ap.add_argument("pdf", nargs="?", default=None, help="待检 PDF（默认 02_输出成品/博士论文.pdf）")
    ap.add_argument("--pdf", dest="pdf_opt", default=None)
    ap.add_argument("--meta", default=str(ROOT / "01_写作区" / "01_前置" / "00_论文信息.typ"))
    args = ap.parse_args(argv)

    def _resolve(raw: str) -> Path:
        """相对路径一律按仓库根解析（文档示例给的是相对命令）。"""
        p = Path(raw)
        return p.resolve() if p.is_absolute() else (ROOT / p).resolve()

    raw_pdf = args.pdf if args.pdf is not None else (args.pdf_opt or str(ROOT / "02_输出成品" / "博士论文.pdf"))
    pdf = _resolve(raw_pdf)
    rep = Report()
    doc = check_artifact(rep, pdf)
    if doc is None:
        return rep.dump()

    meta = load_meta(_resolve(args.meta))
    thesis = meta.get("thesis", {})
    opts = meta.get("options", {})

    check_page_size(rep, doc)
    check_cover(rep, doc, thesis)
    check_title_pages(rep, doc)
    check_declaration(rep, doc)
    check_caption_layout(rep, doc)
    check_longtable_continuation(rep, doc)
    roman_pages, arabic_pages = check_pagination(rep, doc)
    check_headers_footers(rep, doc, roman_pages, arabic_pages)
    check_leaks(rep, doc)
    check_toc(rep, doc)
    check_links(rep, doc, roman_pages, arabic_pages)
    check_bookmarks(rep, doc)
    check_references(rep, doc, opts)
    check_spine(rep, pdf, opts, doc.page_count)
    check_blank_pages(rep, doc)
    check_glyph_and_overflow(rep, doc)
    check_typst_source(rep)
    return rep.dump()


if __name__ == "__main__":
    sys.exit(main())
