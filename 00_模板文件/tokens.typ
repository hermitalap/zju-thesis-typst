// ============================================================================
// tokens.typ — 全局设计令牌（唯一数值入口）
// ----------------------------------------------------------------------------
// 字号、字体、行距、页边距、三线表线宽、目录几何等数值只在这里维护。
// 本文件不依赖其它模板模块。
// ============================================================================

// ── 正文 / 页眉 / 页脚 / 标题字号与版心 ─────────────────────────────────────
#let ZJU = (
  body-size: 12pt,
  body-font: ("Times New Roman", "FangSong"),
  heading-font: ("Times New Roman", "SimSun"),
  header-font: ("Times New Roman", "SimSun"),
  h1-size: 15pt,
  h2-size: 14pt,
  h3-size: 12pt,
  front-title-size: 18pt,
  // 版权使用授权书板块整体下沉量（与上方虚线分隔线的净距）
  auth-offset: 20pt,
  caption-size: 10.5pt,
  header-size: 9pt,
  leading: 1.28em,
  indent: 2em,
  header-rule: 0.6pt,
  // 资源目录相对本目录（00_模板文件/）解析
  asset-dir: "assets",
)

// ── 页边距预设（cm）：official_doc 为学校官方文档版式 ───────────────────────
#let ZJU-MARGINS = (
  official_doc: (top: 2.8, bottom: 2.2, left: 2.4, right: 2.2, header: 2.0, footer: 1.75),
  student_template: (top: 3.0, bottom: 2.5, left: 2.6, right: 2.6, header: 2.0, footer: 1.75),
  zjuthesis: (top: 2.0, bottom: 2.0, left: 2.5, right: 2.5, header: 2.0, footer: 1.75),
)

// ── 三线表（顶线 / 栏目线 / 底线；表头垂直居中补偿）────────────────────────
#let ZJU-TBL = (
  rule-outer: 1.25pt,
  rule-inner: 0.75pt,
  inset-x: 5pt,
  inset-y: 3.5pt,
  // 表头单元格上下等量 inset 时文字重心偏下；用 block 负上内缩 + 等量下内缩
  // 把表头文字整体上移 header-shift，行高与栏目线位置不变。
  header-shift: 1.32pt,
  size: 10.5pt,
  caption-size: 10.5pt,
  caption-above: 12pt,
  caption-gap: 4pt,
)

// ── 封面下部信息栏网格 ──────────────────────────────────────────────────────
#let ZJU-COVER-META = (
  label-w: 4.5cm,
  colon-w: 0.5cm,
  value-w: 6.17cm,
  inset: 0.2cm,
  size: 14pt,
  row-gap: 0.3cm,
  above: 0.4cm,
  below: 2cm,
)

// ── 目录 / 图目录 / 表目录条目版式 ──────────────────────────────────────────
#let ZJU-LIST = (
  toc1-size: 14pt,
  toc2-size: 12pt,
  toc3-size: 12pt,
  float-size: 12pt,
  title-size: 18pt,
  title-gap: 1em,
  indent-2: 19.2pt,
  indent-3: 38.4pt,
  entry-baseline: 23pt,
  chapter-before: 7pt,
)
