// ═══════════════════════════════════════════════════════════════════════════
//  main.typ — 《浙大医学博士论文写作快速上手指南》主文档（8 页横版）
//  构建（在仓库根目录执行，离线、零外部包）：
//    typst compile --root . docs/guide/main.typ 快速上手指南.pdf
// ═══════════════════════════════════════════════════════════════════════════

#import "guide_theme.typ": *

#set document(
  title: "浙大医学博士论文写作快速上手指南",
  author: "浙江大学医学院博士学位论文模板",
  keywords: ("Typst", "学位论文", "快速上手", "浙江大学医学院"),
)

#include "pages/01_cover.typ"
#include "pages/02_install.typ"
#include "pages/03_preview.typ"
#include "pages/04_map.typ"
#include "pages/05_syntax.typ"
#include "pages/06_tables_bib.typ"
#include "pages/07_publish.typ"
#include "pages/08_history_check.typ"
