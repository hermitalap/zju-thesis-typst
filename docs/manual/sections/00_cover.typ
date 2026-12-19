#import "../doc_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  00_cover.typ — 封面
// ═══════════════════════════════════════════════════════════════════════════

#page(header: none, footer: none, numbering: none)[
  #set par(first-line-indent: 0em, justify: false)

  #v(1.2cm)

  #grid(
    columns: (1fr, auto), align: (left + horizon, right + horizon),
    text(font: f_sans, size: 8pt, fill: c_accent, weight: "bold", tracking: 0.14em)[ZHEJIANG UNIVERSITY · SCHOOL OF MEDICINE],
    text(font: f_sans, size: 8pt, fill: c_faint, tracking: 0.08em)[TECHNICAL REFERENCE],
  )
  #v(8pt)
  #line(length: 100%, stroke: 0.6pt + c_rule)
  #v(2.8cm)

  #box(width: 2.2cm, height: 3pt, fill: c_accent, radius: 1pt)
  #v(14pt)

  #text(font: f_sans, size: 24pt, fill: c_ink, weight: "bold")[
    浙江大学医学院博士学位论文
  ]
  #v(4pt)
  #text(font: f_sans, size: 24pt, fill: c_ink, weight: "bold")[
    模板使用手册
  ]
  #v(14pt)
  #text(font: f_sans, size: 11pt, fill: c_muted, tracking: 0.08em)[
    目录结构 · 信息配置 · 写作语法 · 双语文献 · 编译定制 · 常见问题
  ]

  #v(2.6cm)

  #block(
    width: 100%, fill: c_surface, stroke: 0.6pt + c_rule, radius: 4pt,
    inset: (x: 16pt, y: 14pt),
    grid(
      columns: (6.5em, 1fr), column-gutter: 14pt, row-gutter: 9pt,
      align: (left + horizon, left + horizon),
      text(font: f_sans, size: 8.6pt, fill: c_faint, weight: "bold")[手册版本],
      text(size: 9.2pt, fill: c_ink)[3.1（2026 年 12 月）],
      text(font: f_sans, size: 8.6pt, fill: c_faint, weight: "bold")[适用环境],
      text(size: 9.2pt, fill: c_ink)[Typst 0.15.1 · VS Code + Tinymist 0.15.14 · Windows 10 / 11],
      text(font: f_sans, size: 8.6pt, fill: c_faint, weight: "bold")[运行方式],
      text(size: 9.2pt, fill: c_ink)[纯 Typst 单栈，零外部扩展包，全程离线编译],
      text(font: f_sans, size: 8.6pt, fill: c_faint, weight: "bold")[配套文档],
      text(size: 9.2pt, fill: c_ink)[《浙大医学博士论文写作快速上手指南》（8 页横版）],
    ),
  )

  #v(1fr)

  #line(length: 100%, stroke: 0.5pt + c_rule)
  #v(8pt)
  #grid(
    columns: (1fr, auto), align: (left + horizon, right + horizon),
    text(size: 8pt, fill: c_muted)[MIT License · 最终排版格式以浙江大学研究生院与医学院当年规定为准],
    text(font: f_mono, size: 7.8pt, fill: c_faint)[ZJU THESIS KIT],
  )
]
