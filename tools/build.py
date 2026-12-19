#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""build.py — 一键编译主论文 PDF 与自动测宽书脊 PDF（仅调用 Typst CLI）。

用法（仓库根目录）：
    python tools/build.py

本脚本只做三件事，不参与论文排版，也不是论文编译的运行时依赖：
  1. typst compile --root . 01_写作区/main.typ 02_输出成品/博士论文.pdf
  2. typst query --root . 01_写作区/main.typ "<zju-pages>" --one --field value
  3. typst compile --root . --input pages=<N> 00_模板文件/spine.typ 02_输出成品/书脊.pdf
"""

from __future__ import annotations

import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MAIN = "01_写作区/main.typ"
MAIN_PDF = "02_输出成品/博士论文.pdf"
SPINE = "00_模板文件/spine.typ"
SPINE_PDF = "02_输出成品/书脊.pdf"


def run(cmd: list[str], *, capture: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(
        cmd,
        cwd=str(ROOT),
        capture_output=capture,
        text=True,
        encoding="utf-8",
        errors="replace",
    )


def main() -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, ValueError):
            pass

    t0 = time.perf_counter()
    proc = run(["typst", "compile", "--root", ".", MAIN, MAIN_PDF])
    main_s = time.perf_counter() - t0
    if proc.returncode != 0:
        print(proc.stdout)
        print(proc.stderr, file=sys.stderr)
        return proc.returncode
    if proc.stderr.strip():
        print("主论文编译有警告：", file=sys.stderr)
        print(proc.stderr, file=sys.stderr)
        return 1
    print(f"[1/3] 主论文 PDF：{MAIN_PDF}（{main_s:.3f} s，0 警告）")

    proc = run(
        ["typst", "query", "--root", ".", MAIN, "<zju-pages>", "--one", "--field", "value"]
    )
    if proc.returncode != 0:
        print(proc.stdout)
        print(proc.stderr, file=sys.stderr)
        return proc.returncode
    pages = int(proc.stdout.strip())
    print(f"[2/3] 主论文实际总页数：{pages}")

    t1 = time.perf_counter()
    proc = run(
        ["typst", "compile", "--root", ".", "--input", f"pages={pages}", SPINE, SPINE_PDF]
    )
    spine_s = time.perf_counter() - t1
    if proc.returncode != 0:
        print(proc.stdout)
        print(proc.stderr, file=sys.stderr)
        return proc.returncode
    if proc.stderr.strip():
        print("书脊编译有警告：", file=sys.stderr)
        print(proc.stderr, file=sys.stderr)
        return 1
    width_mm = max(8.0, -(-pages // 2) * 0.1 + 2.0)
    print(f"[3/3] 书脊 PDF：{SPINE_PDF}（宽 {width_mm:g} mm，{spine_s:.3f} s，0 警告）")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
