#import "../guide_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  04_map.typ — 写作区结构与论文信息配置
// ═══════════════════════════════════════════════════════════════════════════

#[#slide(4, "04 · 写作区与论文信息", "第 3 步 · 写作区结构", "写作区目录结构与论文信息配置", "日常写作仅需编辑 01_写作区/ 内的文件；封面、题名页、页眉与书脊信息统一在 00_论文信息.typ 中维护。", {
  grid(columns: (1.04fr, 0.96fr), column-gutter: 6mm, align: (left + top, left + top),
    // 左：目录表
    card(title: [`01_写作区/` 目录说明], {
      gtable(
        columns: (37mm, 1.02fr, 0.98fr),
        head: ([路径], [包含内容], [使用方式]),
        align: (left, left, left),
        size: 8.2pt,
        rows: (
          ([`01_前置/00_论文信息.typ`], [题名、作者、学号、导师、学院、日期、答辩信息与排版选项], [填写一次，封面、题名页、页眉与书脊自动引用]),
          ([`01_前置/`], [独创性声明、前言、中文摘要、英文摘要、缩略语表], [按现有文件直接编辑；声明正文保持原文]),
          ([`02_正文/`], [按章拆分的正文 `.typ` 文件], [替换示例文本或按需增删章节文件]),
          ([`03_后置/`], [参考文献、附录 A/B、作者简历、后记、致谢], [文献列表自动生成；后记由配置开关控制]),
          ([`图片/`], [按章归类的插图目录（`第1章/`、`第2章/`…）], [存放图片，正文以相对路径引入并用 `@fig-xxx` 引用]),
          ([`references.bib`], [BibTeX 格式文献数据库], [建议由文献管理软件导出覆盖，避免手工排版]),
        ),
      )
      v(2.6mm)
      tip([增删章节需同步修改两处：在对应子目录增删 `.typ` 文件，并在 `main.typ` 中增删对应的 `#include` 语句。修改文件名不会改变章节顺序，也不会自动收录新文件；`00_论文信息.typ` 仅保存数据，不写入 `#include`。], kind: "blue")
    }),
    // 右：论文信息
    card(title: [论文信息配置（`00_论文信息.typ`）], {
      code(```typst
#let thesis-info = (
  thesis: (
    title_zh: "……",  author_zh: "……",
    supervisor_zh: "……",  college_zh: "……",
  ),
  options: (
    csl_standard: "2025",  margin_preset: "official_doc",
    toc_depth: 3,  include_preface: true,
    include_postscript: false,  print_mode: false,
    binding_gutter_mm: 5,  spine: true,  spine_thickness_mm: none,
  ),
)
```)
      v(2.6mm)
      set par(leading: 0.66em, spacing: 0.62em)
      grid(columns: (auto, 1fr), column-gutter: 5pt, row-gutter: 2.2mm, align: (left + top, left + top),
        pill([语法], size: 7.2pt), [采用 Typst 字典语法：键名后接冒号，字符串使用双引号，条目以逗号分隔；保留 `thesis` 与 `options` 两个子字典。],
        pill([联动], size: 7.2pt), [保存并重新编译后，封面、中英文题名页、页眉与书脊同步更新。],
        pill([选项], size: 7.2pt), [`options` 包含九个键：`csl_standard`（2025/2015）、`margin_preset`（三档页边距）、`toc_depth`、`include_preface`、`include_postscript`、`print_mode`、`binding_gutter_mm`、`spine`、`spine_thickness_mm`。],
        pill([必留], size: 7.2pt), [`main.typ` 直接读取 `include_preface` 与 `include_postscript`，`90_参考文献.typ` 直接读取 `csl_standard`，这三个键必须保留。],
        pill([题名], size: 7.2pt), [题名页根据行数在 16 pt 至 9 pt 之间自动缩号；缩至 9 pt 仍超出范围时，编译器会报错并提示精简题名。],
      )
    }),
  )
})] <p4>
