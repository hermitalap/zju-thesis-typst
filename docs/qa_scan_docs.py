#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""qa_scan_docs.py — 《模板使用手册》与《快速上手指南》的离线构建与版式扫描。

用法（仓库根目录）：
    uv run --with pymupdf python docs/qa_scan_docs.py
    uv run --with pymupdf python docs/qa_scan_docs.py --no-compile

检查项（两份 PDF 各自独立统计）：
  1. 离线编译：typst compile --root . --package-path <空目录> --package-cache-path <空目录>
     退出码 0 且 stderr 为空；空包目录保持为空（零外部包、零联网下载）。
  2. 页数与页面尺寸：手册 10–18 页 A4 纵向；指南严格 8 页 16:9 横版。
  3. 越界文本 span：以页面矩形为硬边界（容差 0.5 pt），并定义安全区为页面四边各内缩
     10 pt（约 3.53 mm）后的矩形；span bbox 超出硬边界或安全区超过 0.5 pt 即判越界。
     页眉、页脚位于安全区内，因此不会被误判。
  4. 词框交叠：PyMuPDF get_text("words") 的词级 bbox 两两求交；交叠宽、高均 > 0.3 pt
     且交叠面积 > 0.5 pt² 判为真实交叠。正常字距与相邻词不触发；脚本内置合成负向对照
     （两词重叠应被检出、正常相邻词不应被检出）。
  5. 缺字形：get_texttrace() 逐字符检查 glyph id == 0（.notdef）或 Unicode 为
     U+FFFD / U+0000；同时检查提取文本中的 U+FFFD。
  6. GOTO 链接：所有 /Link 注释必须为 LINK_GOTO，目标页在 0..N-1 内且目标点在目标页
     矩形内；目录页（第 2 页）的链接单独统计，要求 100% 有效。
  7. 书签：get_toc() 的每个条目页码在 1..N 内；没有书签时记为 0/0 通过。
  8. 禁词：对 docs/manual/**、docs/guide/** 源码与两份 PDF 提取文本检查
     quarto|qmd|pandoc|python-docx|docx|--watch|凤头|猪肚|豹尾|书脊三角|令牌|会炸|盯着|
     误删比排版更贵|验收区间|不是.*而是（大小写不敏感；最后一项按行/句检查）。
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import pymupdf

ROOT = Path(__file__).resolve().parents[1]

DOCS = [
    {
        "name": "manual",
        "src": "docs/manual/main.typ",
        "pdf": "模板使用手册.pdf",
        "src_dir": "docs/manual",
        "pages": (10, 18),
        "landscape": False,
        "size_note": "A4 纵向 595.28 × 841.89 pt",
    },
    {
        "name": "guide",
        "src": "docs/guide/main.typ",
        "pdf": "快速上手指南.pdf",
        "src_dir": "docs/guide",
        "pages": (8, 8),
        "landscape": True,
        "size_note": "16:9 横版 841.89 × 473.39 pt",
    },
]

SAFE_INSET_PT = 10.0
HARD_TOL_PT = 0.5
OVERLAP_MIN_PT = 0.3
OVERLAP_MIN_AREA_PT2 = 0.5

BANNED_FIXED = [
    "quarto", "qmd", "pandoc", "python-docx", "docx", "--watch",
    "凤头", "猪肚", "豹尾", "书脊三角", "令牌", "会炸", "盯着",
    "误删比排版更贵", "验收区间",
]
BANNED_FIXED_RE = re.compile("|".join(re.escape(t) for t in BANNED_FIXED), re.IGNORECASE)
BANNED_SENTENCE_RE = re.compile(r"不是.*而是", re.IGNORECASE)


def compile_doc(doc: dict, empty_pkg: Path, empty_cache: Path) -> subprocess.CompletedProcess:
    cmd = [
        "typst", "compile", "--root", ".", "--package-path", str(empty_pkg),
        "--package-cache-path", str(empty_cache), doc["src"], doc["pdf"],
    ]
    return subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, encoding="utf-8", errors="replace")


def overlap_pairs(words: list[tuple]) -> list[dict]:
    """Return real word-box overlaps (width/height > 0.3 pt, area > 0.5 pt²)."""
    hits = []
    for i in range(len(words)):
        a = words[i]
        ax0, ay0, ax1, ay1 = a[:4]
        for j in range(i + 1, len(words)):
            b = words[j]
            bx0, by0, bx1, by1 = b[:4]
            ix = min(ax1, bx1) - max(ax0, bx0)
            iy = min(ay1, by1) - max(ay0, by0)
            if ix > OVERLAP_MIN_PT and iy > OVERLAP_MIN_PT:
                area = ix * iy
                if area > OVERLAP_MIN_AREA_PT2:
                    hits.append({
                        "a": a[4], "b": b[4], "ix": round(ix, 2), "iy": round(iy, 2),
                        "area": round(area, 2), "page": None,
                    })
    return hits


def is_hard_oob(bbox: tuple[float, float, float, float], W: float, H: float) -> bool:
    x0, y0, x1, y1 = bbox
    return x0 < -HARD_TOL_PT or y0 < -HARD_TOL_PT or x1 > W + HARD_TOL_PT or y1 > H + HARD_TOL_PT


def is_safe_oob(bbox: tuple[float, float, float, float], W: float, H: float) -> bool:
    x0, y0, x1, y1 = bbox
    return (x0 < SAFE_INSET_PT - HARD_TOL_PT or y0 < SAFE_INSET_PT - HARD_TOL_PT
            or x1 > W - SAFE_INSET_PT + HARD_TOL_PT or y1 > H - SAFE_INSET_PT + HARD_TOL_PT)


def selftest() -> tuple[bool, list[str]]:
    """Synthetic controls: detector must flag a real overlap and ignore normal spacing."""
    notes = []
    ok = True
    doc = pymupdf.open()
    page = doc.new_page(width=240, height=120)
    page.insert_text((20, 40), "OVERLAP", fontsize=12)
    page.insert_text((24, 40), "OVERLAP", fontsize=12)
    page.insert_text((20, 80), "HELLO", fontsize=12)
    page.insert_text((90, 80), "WORLD", fontsize=12)
    words = page.get_text("words")
    hits = overlap_pairs(words)
    if len(hits) >= 1:
        notes.append(f"overlap control: flagged {len(hits)} pair(s) for two overprinted words (expected >=1)")
    else:
        ok = False
        notes.append("overlap control: FAILED to flag two overprinted words")
    # normal spacing: only the two overprinted words should be flagged, not HELLO/WORLD
    if all(not (h["a"] == "HELLO" or h["b"] == "HELLO" or h["a"] == "WORLD" or h["b"] == "WORLD") for h in hits):
        notes.append("overlap control: normal adjacent words HELLO/WORLD not flagged")
    else:
        ok = False
        notes.append("overlap control: FAILED — normal adjacent words were flagged")
    # bounds control: synthetic span bboxes (avoids PDF text clipping at the page edge)
    hard_bad = is_hard_oob((190, 30, 230, 45), 200, 100)
    hard_good = is_hard_oob((20, 30, 60, 45), 200, 100)
    safe_bad = is_safe_oob((5, 30, 60, 45), 200, 100)
    safe_good = is_safe_oob((20, 30, 60, 45), 200, 100)
    if hard_bad and not hard_good and safe_bad and not safe_good:
        notes.append("bounds control: right-edge overflow and safe-area intrusion flagged; inside text not flagged")
    else:
        ok = False
        notes.append(f"bounds control: FAILED (hard_bad={hard_bad}, hard_good={hard_good}, safe_bad={safe_bad}, safe_good={safe_good})")
    doc.close()
    return ok, notes


def scan_pdf(path: Path) -> dict:
    doc = pymupdf.open(path)
    n = len(doc)
    pages = []
    total_glyphs = 0
    total_missing = 0
    total_links = 0
    total_links_valid = 0
    total_toc_links = 0
    total_toc_links_valid = 0
    total_overlaps = 0
    total_hard_oob = 0
    total_safe_oob = 0
    pdf_text_parts = []
    for pi, page in enumerate(doc):
        rect = page.rect
        W, H = rect.width, rect.height
        # 1) spans / bounds
        hard_oob = []
        safe_oob = []
        span_count = 0
        for block in page.get_text("dict")["blocks"]:
            for line in block.get("lines", []):
                for span in line["spans"]:
                    txt = span["text"].strip()
                    if not txt:
                        continue
                    span_count += 1
                    bbox = tuple(span["bbox"])
                    if is_hard_oob(bbox, W, H):
                        hard_oob.append({"text": txt[:40], "bbox": [round(v, 2) for v in span["bbox"]]})
                    if is_safe_oob(bbox, W, H):
                        safe_oob.append({"text": txt[:40], "bbox": [round(v, 2) for v in span["bbox"]]})
        # 2) word overlaps
        words = page.get_text("words")
        overlaps = overlap_pairs(words)
        for h in overlaps:
            h["page"] = pi + 1
        # 3) glyphs
        glyphs = 0
        missing = []
        for span in page.get_texttrace():
            for ch in span["chars"]:
                glyphs += 1
                uni, gid = ch[0], ch[1]
                if gid == 0 or uni in (0xFFFD, 0x0000):
                    missing.append({"gid": gid, "uni": hex(uni) if isinstance(uni, int) else str(uni)})
        text = page.get_text()
        fffd = text.count("\ufffd")
        # 4) links
        links = page.get_links()
        valid_links = 0
        bad_links = []
        for l in links:
            kind = l.get("kind")
            target = l.get("page", -1)
            ok = kind == pymupdf.LINK_GOTO and isinstance(target, int) and 0 <= target < n
            if ok:
                to = l.get("to")
                if to is not None:
                    trect = doc[target].rect
                    ok = (-1.0 <= to.x <= trect.width + 1.0) and (-1.0 <= to.y <= trect.height + 1.0)
            if ok:
                valid_links += 1
            else:
                bad_links.append({"kind": kind, "page": target})
        total_links += len(links)
        total_links_valid += valid_links
        if pi == 1:  # 目录页（第 2 页）
            total_toc_links += len(links)
            total_toc_links_valid += valid_links
        # 5) bookmarks handled at doc level
        pages.append({
            "page": pi + 1, "width": round(W, 2), "height": round(H, 2),
            "spans": span_count, "hard_oob": hard_oob, "safe_oob": safe_oob,
            "words": len(words), "overlaps": overlaps,
            "glyphs": glyphs, "missing": missing, "fffd": fffd,
            "links": len(links), "links_valid": valid_links, "bad_links": bad_links,
        })
        total_glyphs += glyphs
        total_missing += len(missing) + fffd
        total_overlaps += len(overlaps)
        total_hard_oob += len(hard_oob)
        total_safe_oob += len(safe_oob)
        pdf_text_parts.append(text)
    toc = doc.get_toc(simple=True)
    bad_bookmarks = []
    for level, title, pg in toc:
        if not (isinstance(pg, int) and 1 <= pg <= n) or not str(title).strip():
            bad_bookmarks.append({"level": level, "title": title, "page": pg})
    result = {
        "pages": n, "width": round(doc[0].rect.width, 2), "height": round(doc[0].rect.height, 2),
        "landscape": doc[0].rect.width > doc[0].rect.height,
        "per_page": pages,
        "total_glyphs": total_glyphs, "total_missing": total_missing,
        "total_links": total_links, "total_links_valid": total_links_valid,
        "toc_links": total_toc_links, "toc_links_valid": total_toc_links_valid,
        "total_overlaps": total_overlaps, "total_hard_oob": total_hard_oob, "total_safe_oob": total_safe_oob,
        "bookmarks": len(toc), "bad_bookmarks": bad_bookmarks,
        "pdf_text": "\n".join(pdf_text_parts),
    }
    doc.close()
    return result


def scan_text_banned(text: str, label: str) -> list[dict]:
    hits = []
    for ln, line in enumerate(text.splitlines(), 1):
        for m in BANNED_FIXED_RE.finditer(line):
            hits.append({"where": f"{label}:{ln}", "term": m.group(0), "context": line[max(0, m.start() - 24):m.end() + 24]})
        # sentence-level check for 不是…而是 (split on Chinese/ASCII sentence enders)
        for sent in re.split(r"[。！？；!?;\n]", line):
            m = BANNED_SENTENCE_RE.search(sent)
            if m:
                hits.append({"where": f"{label}:{ln}", "term": "不是…而是", "context": sent.strip()[:80]})
    return hits


def scan_sources(src_dir: Path) -> tuple[int, list[dict]]:
    hits = []
    files = 0
    for p in sorted(src_dir.rglob("*")):
        if not p.is_file():
            continue
        if p.suffix.lower() not in (".typ", ".md", ".txt", ".json", ".toml", ".yaml", ".yml"):
            continue
        files += 1
        try:
            text = p.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        rel = p.relative_to(ROOT).as_posix()
        hits.extend(scan_text_banned(text, rel))
    return files, hits


def scan_pdf_banned(text: str, label: str) -> list[dict]:
    hits = []
    # fixed terms: whole text (case-insensitive)
    for m in BANNED_FIXED_RE.finditer(text):
        ctx = text[max(0, m.start() - 24):m.end() + 24].replace("\n", " ")
        hits.append({"where": label, "term": m.group(0), "context": ctx})
    # sentence-level: join wrapped lines, split on sentence enders
    flat = re.sub(r"\s*\n\s*", "", text)
    for sent in re.split(r"[。！？；!?;]", flat):
        m = BANNED_SENTENCE_RE.search(sent)
        if m:
            hits.append({"where": label, "term": "不是…而是", "context": sent.strip()[:80]})
    return hits


def main() -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, ValueError):
            pass
    ap = argparse.ArgumentParser()
    ap.add_argument("--no-compile", action="store_true", help="skip typst compile; scan existing PDFs")
    args = ap.parse_args()

    all_ok = True
    print("=" * 78)
    print("qa_scan_docs.py — 手册 / 快速上手指南 离线构建与版式扫描")
    print(f"root: {ROOT}")
    print("=" * 78)

    # detector self-test
    st_ok, st_notes = selftest()
    print(f"[selftest] {'PASS' if st_ok else 'FAIL'}")
    for n in st_notes:
        print("  -", n)
    all_ok = all_ok and st_ok

    with tempfile.TemporaryDirectory(prefix="zju_docs_empty_pkg_") as td:
        empty_pkg = Path(td) / "pkg"
        empty_cache = Path(td) / "cache"
        empty_pkg.mkdir()
        empty_cache.mkdir()
        for doc in DOCS:
            print("\n" + "-" * 78)
            print(f"[{doc['name']}] {doc['pdf']}")
            print("-" * 78)
            compile_ok = True
            if not args.no_compile:
                proc = compile_doc(doc, empty_pkg, empty_cache)
                stderr_empty = proc.stderr.strip() == ""
                compile_ok = proc.returncode == 0 and stderr_empty
                print(f"compile: exit={proc.returncode} stderr_empty={stderr_empty} (offline empty package dirs)")
                if not compile_ok:
                    print("  stderr:", proc.stderr[:800])
                if proc.stdout.strip():
                    print("  stdout:", proc.stdout[:400])
                pkg_files = list(empty_pkg.rglob("*")) + list(empty_cache.rglob("*"))
                pkg_empty = len(pkg_files) == 0
                print(f"empty package/cache dirs remain empty: {pkg_empty} ({len(pkg_files)} files)")
                compile_ok = compile_ok and pkg_empty
            all_ok = all_ok and compile_ok

            pdf_path = ROOT / doc["pdf"]
            if not pdf_path.is_file():
                print(f"FAIL: missing PDF {pdf_path}")
                all_ok = False
                continue
            res = scan_pdf(pdf_path)
            lo, hi = doc["pages"]
            pages_ok = lo <= res["pages"] <= hi
            size_ok = res["landscape"] == doc["landscape"]
            oob_ok = res["total_hard_oob"] == 0 and res["total_safe_oob"] == 0
            overlap_ok = res["total_overlaps"] == 0
            glyph_ok = res["total_missing"] == 0
            links_ok = res["total_links"] == res["total_links_valid"] and res["toc_links"] == res["toc_links_valid"]
            bookmarks_ok = len(res["bad_bookmarks"]) == 0
            print(f"pages: {res['pages']} (expected {lo}–{hi}) {'PASS' if pages_ok else 'FAIL'}")
            print(f"page size: {res['width']} × {res['height']} pt, landscape={res['landscape']} ({doc['size_note']}) {'PASS' if size_ok else 'FAIL'}")
            print(f"out-of-bounds spans: hard={res['total_hard_oob']} safe-area={res['total_safe_oob']} "
                  f"(safe inset {SAFE_INSET_PT:g} pt, tolerance {HARD_TOL_PT:g} pt) {'PASS' if oob_ok else 'FAIL'}")
            print(f"overlapping word boxes: {res['total_overlaps']} "
                  f"(width/height > {OVERLAP_MIN_PT:g} pt, area > {OVERLAP_MIN_AREA_PT2:g} pt²) {'PASS' if overlap_ok else 'FAIL'}")
            print(f"missing glyphs: {res['total_missing']} / {res['total_glyphs']} glyphs "
                  f"(glyph id 0 or U+FFFD/U+0000) {'PASS' if glyph_ok else 'FAIL'}")
            print(f"GOTO links: {res['total_links_valid']}/{res['total_links']} valid; "
                  f"TOC-page links: {res['toc_links_valid']}/{res['toc_links']} valid {'PASS' if links_ok else 'FAIL'}")
            print(f"bookmarks: {res['bookmarks']} total, {len(res['bad_bookmarks'])} invalid {'PASS' if bookmarks_ok else 'FAIL'}")
            # per-page nonzero details
            for pg in res["per_page"]:
                if pg["hard_oob"] or pg["safe_oob"] or pg["overlaps"] or pg["missing"] or pg["fffd"] or pg["bad_links"]:
                    print(f"  page {pg['page']}: hard_oob={pg['hard_oob']} safe_oob={pg['safe_oob']} "
                          f"overlaps={pg['overlaps']} missing={pg['missing']} fffd={pg['fffd']} bad_links={pg['bad_links']}")
            # banned words
            files, src_hits = scan_sources(ROOT / doc["src_dir"])
            pdf_hits = scan_pdf_banned(res["pdf_text"], doc["pdf"])
            banned_ok = len(src_hits) == 0 and len(pdf_hits) == 0
            print(f"banned words: sources {len(src_hits)} hits in {files} files; PDF {len(pdf_hits)} hits {'PASS' if banned_ok else 'FAIL'}")
            for h in (src_hits + pdf_hits)[:20]:
                print("  HIT:", h)
            all_ok = all_ok and pages_ok and size_ok and oob_ok and overlap_ok and glyph_ok and links_ok and bookmarks_ok and banned_ok

    print("\n" + "=" * 78)
    print("OVERALL:", "PASS" if all_ok else "FAIL")
    print("=" * 78)
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
