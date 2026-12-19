#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""check_native.py — 纯 Typst 原生能力回归（开发/QA 脚本，不参与论文编译）。

用法（仓库根目录）：
    uv run --with pymupdf python tools/check_native.py

检查：
  1. 默认单面 PDF：三行合并表头 rowspan 垂直居中；长表续页题注与重复表头。
  2. 在 %TEMP% 一次性副本中把 print_mode 改为 true 重新编译：自动补出的空白页
     必须全部位于偶数物理页，且无文本、无绘制、无图片、无链接；各章仍奇数页起。
"""
from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MAIN_PDF = ROOT / "02_输出成品" / "博士论文.pdf"


def norm(text: str) -> str:
    return re.sub(r"[ \t\u3000\u00a0]+", " ", text).strip()


def spans(page):
    """按视觉行合并 span（如「P 值」可能被拆成两个 span），返回 text + bbox。"""
    out = []
    for b in page.get_text("dict")["blocks"]:
        for line in b.get("lines", []):
            text = "".join(sp["text"] for sp in line.get("spans", []))
            if text.strip():
                out.append({"text": text, "bbox": line["bbox"]})
    return out


def check_rowspan(doc) -> bool:
    for pno in range(doc.page_count):
        page = doc[pno]
        text = norm(page.get_text())
        if "两组对象前后某项指标水平变化" not in text or "前测" not in text:
            continue
        ss = spans(page)
        def find(label):
            return [s for s in ss if norm(s["text"]) == label]
        top = find("观察指标")
        bottom = find("前测") + find("后测")
        group = find("组别")
        pval = find("P 值")
        if not (top and bottom and group and pval):
            continue
        band_top = min(s["bbox"][1] for s in top)
        band_bottom = max(s["bbox"][3] for s in bottom)
        center = (band_top + band_bottom) / 2
        g_center = (group[0]["bbox"][1] + group[0]["bbox"][3]) / 2
        p_center = (pval[0]["bbox"][1] + pval[0]["bbox"][3]) / 2
        ok = abs(g_center - center) <= 1.0 and abs(p_center - center) <= 1.0
        print(f"[rowspan] p{pno + 1} 表头带 {band_top:.2f}–{band_bottom:.2f} 中心 {center:.2f}；"
              f"组别中心 {g_center:.2f}（Δ{g_center - center:+.2f}pt）；"
              f"P 值中心 {p_center:.2f}（Δ{p_center - center:+.2f}pt）→ {'PASS' if ok else 'FAIL'}")
        return ok
    print("[rowspan] FAIL 未找到三行合并表头")
    return False


def check_longtable(doc) -> bool:
    cont = []
    first = None
    for pno in range(doc.page_count):
        text = norm(doc[pno].get_text())
        if "56 条演示记录汇总" in text and "S01" in text and first is None:
            first = pno
        if "（续）" in text:
            cont.append(pno)
    ok = bool(cont) and first is not None and "（续）" not in norm(doc[first].get_text())
    if cont:
        labels = ["编号", "类别", "数量", "均值", "占比（%）", "状态"]
        missing = [x for x in labels if x not in norm(doc[cont[0]].get_text())]
        ok = ok and not missing
        print(f"[longtable] 首页 p{first + 1 if first is not None else '?'} 无（续）；"
              f"续页 {[p + 1 for p in cont]}；续页缺表头 {missing} → {'PASS' if ok else 'FAIL'}")
    else:
        print("[longtable] FAIL 未找到续页题注")
    return ok


def check_print_mode() -> bool:
    tmp = Path(tempfile.mkdtemp(prefix="zju_print_mode_"))
    try:
        shutil.copytree(ROOT / "00_模板文件", tmp / "00_模板文件")
        shutil.copytree(ROOT / "01_写作区", tmp / "01_写作区")
        info = tmp / "01_写作区" / "01_前置" / "00_论文信息.typ"
        s = info.read_text(encoding="utf-8")
        if "print_mode: false" not in s:
            print("[print_mode] FAIL 元信息中未找到 print_mode: false")
            return False
        info.write_text(s.replace("print_mode: false", "print_mode: true", 1), encoding="utf-8", newline="\n")
        out = tmp / "print_mode.pdf"
        proc = subprocess.run(
            ["typst", "compile", "--root", ".", "01_写作区/main.typ", str(out)],
            cwd=str(tmp), capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        if proc.returncode != 0 or proc.stderr.strip():
            print(f"[print_mode] FAIL 编译 exit={proc.returncode} stderr={proc.stderr[:300]!r}")
            return False
        import pymupdf

        doc = pymupdf.open(out)
        blanks = [i + 1 for i, p in enumerate(doc) if not p.get_text().strip()]
        odd_blanks = [b for b in blanks if b % 2 != 0]
        dirty = [b for b in blanks
                 if doc[b - 1].get_drawings() or doc[b - 1].get_images() or doc[b - 1].get_links()]
        titles = ["浙江大学研究生学位论文独创性声明", "前 言", "摘 要", "ABSTRACT", "缩略语表",
                  "1 绪论与排版规范示例", "2 三种表格模板示例", "3 讨论与展望", "参考文献",
                  "附录 A\u3000补充材料示例", "附录 B\u3000补充材料示例", "作者简历", "致 谢"]
        starts = []
        for i, p in enumerate(doc):
            lines = [ln.strip() for ln in p.get_text().splitlines()]
            if any(t in lines for t in titles):
                starts.append(i + 1)
        even_starts = [s for s in starts if s % 2 == 0]
        ok = bool(blanks) and not odd_blanks and not dirty and bool(starts) and not even_starts
        print(f"[print_mode] 总页数 {doc.page_count}；空白页 {blanks}；奇数空白页 {odd_blanks}；"
              f"空白页残留绘制/图片/链接 {dirty}；章起始页 {starts}；偶数起始页 {even_starts} → {'PASS' if ok else 'FAIL'}")
        return ok
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main() -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, ValueError):
            pass
    import pymupdf

    doc = pymupdf.open(MAIN_PDF)
    results = [check_rowspan(doc), check_longtable(doc), check_print_mode()]
    print(f"合计 {len(results)} 项：PASS {sum(results)} · FAIL {len(results) - sum(results)}")
    return 0 if all(results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
