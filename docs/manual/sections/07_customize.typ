#import "../doc_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  07_customize.typ — 第 6 章　模板结构与版式定制
// ═══════════════════════════════════════════════════════════════════════════

= 模板结构与版式定制

日常写作只需修改 `01_写作区/` 中的文件。若学院对字号、间距或页眉样式有特殊要求，可按「先调 `options` → 再改 `tokens.typ` 常量 → 最后改 `book.typ` 规则」的顺序在 `00_模板文件/` 中定制，修改前建议先备份 `00_模板文件/` 或保存一次版本快照。

== 核心模块与依赖关系

`00_模板文件/` 按职责分层，`lib.typ` 为唯一对外导出入口，`book.typ` 为唯一定义顶层 `set` / `show` 规则的整书装配模块：

#doc_table(
  columns: (14.5em, 1fr, 16em),
  head: ([模块], [职责], [直接依赖]),
  col-align: (left, left, left),
  size: 8.4pt,
  breakable: true,
  rows: (
    ([`tokens.typ`], [字号、字体、行距、页边距、线宽与目录几何常量。], [无]),
    ([`state.typ`], [运行期状态：页码区间、目录深度、双面开关与长表起始页。], [无]),
    ([`bold.typ`], [中文描边加粗与汉字检测。], [无]),
    ([`pageparts.typ`], [分页、页码标签及封面与题名页零件。], [`tokens`、`state`]),
    ([`cover.typ` / `titlepage.typ`], [中文封面与中英文题名页排版及题名自动缩号。], [`tokens`、`bold`、`pageparts`]),
    ([`bibliography.typ`], [纯 Typst 渲染层参考文献双语规范化。], [无]),
    ([`components.typ`], [`zju-table`、`zju-long-table`、`zju-figure`、`zju-bibliography` 等写作组件。], [`tokens`、`bold`、`state`、`bibliography`]),
    ([`lists.typ`], [目录、图目录与表目录生成。], [`tokens`、`bold`、`state`、`pageparts`]),
    ([`runtime.typ`], [页眉、页脚与交叉引用渲染。], [`tokens`、`state`、`pageparts`]),
    ([`book.typ`], [整书装配 `zju-thesis`：页面、标题、图表、引用、分页与总页数。], [以上全部]),
    ([`spine.typ`], [独立书脊入口，读取 `thesis-info` 并按页数测宽。], [`thesis-info`]),
    ([`lib.typ`], [汇总导入并导出全部公开写作组件。], [以上模块]),
  ),
  caption: [表 6-1　模板核心模块与依赖关系],
)

== `tokens.typ` 常用设计参数

#block(sticky: true)[
  字号、行距、表格与目录几何参数均以常量形式集中保存在 `00_模板文件/tokens.typ`：
]

#doc_table(
  columns: (18em, 1fr, 15em),
  head: ([常量（`ZJU`）], [默认值], [作用范围]),
  col-align: (left, left, left),
  size: 8.4pt,
  breakable: true,
  rows: (
    ([`body-size`], [`12pt`], [正文、摘要、致谢等主体文字]),
    ([`body-font`], [Times New Roman + 仿宋], [正文、摘要及各级标题]),
    ([`h1-size` / `h2-size` / `h3-size`], [`15pt` / `14pt` / `12pt`], [章、节、条三级标题字号]),
    ([`front-title-size`], [`18pt`], [前置与后置一级无编号大标题]),
    ([`caption-size`], [`10.5pt`], [图题与表题]),
    ([`leading`], [`1.28em`], [正文行距]),
    ([`indent`], [`2em`], [正文首行缩进]),
    ([`header-size` / `header-rule`], [`9pt` / `0.6pt`], [页眉字号与横线粗细]),
  ),
  note: [标题沿用正文仿宋并由 `bold.typ` 描边加重；三档页边距预设定义在 `ZJU-MARGINS` 中。],
  caption: [表 6-2　正文与页面基础参数（`ZJU`）],
)

#doc_table(
  columns: (26em, 0.9fr, 1.1fr),
  head: ([常量], [默认值], [作用范围]),
  col-align: (left, left, left),
  size: 8.4pt,
  breakable: true,
  rows: (
    ([`ZJU-TBL.rule-outer` / `rule-inner`], [`1.25pt` / `0.75pt`], [三线表顶底线与栏目线粗细]),
    ([`ZJU-TBL.inset-x` / `inset-y`], [`5pt` / `3.5pt`], [单元格水平与垂直内边距]),
    ([`ZJU-TBL.size` / `caption-size`], [`10.5pt` / `10.5pt`], [表体与表题字号]),
    ([`ZJU-TBL.caption-above`], [`12pt`], [表题与表格间距]),
    ([`ZJU-LIST.toc1-size` / `toc2-size` / `toc3-size`], [`14pt` / `12pt` / `12pt`], [目录一、二、三级条目字号]),
    ([`ZJU-LIST.float-size` / `title-size`], [`12pt` / `18pt`], [图表目录条目字号与三目录大标题字号]),
    ([`ZJU-LIST.indent-2` / `indent-3`], [`19.2pt` / `38.4pt`], [目录二级与三级缩进]),
    ([`ZJU-LIST.entry-baseline` / `chapter-before`], [`23pt` / `7pt`], [目录条目行距与章条目前留白]),
    ([`ZJU-COVER-META.label-w` / `colon-w` / `value-w`], [`4.5cm` / `0.5cm` / `6.17cm`], [封面信息栏标签、冒号与内容列宽]),
  ),
  note: [封面信息栏的 `label-w`、`colon-w` 与 `value-w` 共同决定下划线总宽，调整时需同步修改三项。],
  caption: [表 6-3　表格、目录与封面参数],
)

== 定制示例与注意事项

例如需要将章标题字号从 15 pt 调整为 14 pt，由于 `book.typ` 直接引用 `ZJU.h1-size`，只需修改 `tokens.typ` 中的一行即可对全书生效：

#code_block(lang: "typst", ```typst
#let ZJU = (
  // 其余键保持不变
  h1-size: 14pt,  // 原值为 15pt
)
```)

定制版式时需注意三点：

- 优先通过 `00_论文信息.typ` 中的 `options` 解决需求（如页边距预设、双面打印、目录深度、书脊厚度），尽量减少对 `00_模板文件/` 的修改。
- 字号、行距与页边距调整会影响分页与目录页码，修改后请整本重新编译并通览目录与章首页。
- 调整标题样式时直接修改 `book.typ` 中的既有 `show` 规则，避免在章节文件中额外叠加覆盖规则。
