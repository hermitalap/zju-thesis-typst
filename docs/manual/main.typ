// ═══════════════════════════════════════════════════════════════════════════
//  main.typ — 《浙江大学医学院博士学位论文模板使用手册》主文档
//  构建（在仓库根目录执行，离线、零外部包）：
//    typst compile --root . docs/manual/main.typ 模板使用手册.pdf
// ═══════════════════════════════════════════════════════════════════════════

#import "doc_theme.typ": *

#show: manual_doc

#include "sections/00_cover.typ"
#include "sections/01_toc.typ"

#include "sections/02_overview.typ"
#include "sections/03_meta.typ"
#include "sections/04_syntax.typ"
#include "sections/05_bibliography.typ"
#include "sections/06_workflow.typ"
#include "sections/07_customize.typ"
#include "sections/08_faq.typ"
