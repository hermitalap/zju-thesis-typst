#import "../doc_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  05_bibliography.typ — 第 4 章　参考文献与双语著录
// ═══════════════════════════════════════════════════════════════════════════

= 参考文献与双语著录

模板基于 Typst 原生 `#bibliography` 与本地 GB/T 7714 CSL 样式生成文献列表，并由 `00_模板文件/bibliography.typ` 在纯 Typst 渲染层完成中英文双语规范化处理，全程离线运行。

== 文献库录入规范

全部参考文献条目录入 `01_写作区/references.bib`（BibTeX 格式），每条记录按 `@类型{键名, 字段 = {值}}` 书写：

#code_block(lang: "bibtex", ```bibtex
@article{zh1,
  author  = {陈立新 and 王海燕 and 刘晓峰 and 张敏 and 周建国},
  title   = {医学论文中统计学报告规范的现状与改进建议},
  journal = {中国科技期刊研究},
  year    = {2024},
  volume  = {35},
  number  = {3},
  pages   = {215--226},
  langid  = {chinese}
}
```)

录入与导出时需遵循以下规范：

- 多位作者之间用 `and` 分隔；作者超过三人时，模板自动截断为前三作者加「等」或 `et al.`，请勿在 bib 条目中手写「等」或 `et al.`。
- 期刊论文使用 `@article`（填写 `journal`、`year`、`volume`、`number`、`pages`，页码范围用双连字符 `--`）；专著使用 `@book`（填写 `publisher`、`address`、`edition`，版次填纯数字如 `2` 或 `3`）。
- 学位论文使用 `@phdthesis`，`school` 与 `publisher` 均需填写培养单位（如 `浙江大学`），`address` 填写所在地。
- 建议从 Zotero、EndNote 等文献管理软件直接导出 BibTeX 覆盖 `01_写作区/references.bib`；中文条目保持汉字作者与刊名。

== 正文引用与文末列表

正文中通过 `@键名` 引用文献，模板自动将引用排为上标方括号编号并按首次出现顺序递增：单篇 `@zh1` 渲染为 [1]，连续两篇 `@zh1 @en1` 渲染为 [1,2]，三篇及以上连续引用 `@zh1 @zh2 @zh3 @en1` 自动压缩为 [1–4]。删改正文引用后，后续编号自动重新排序。

文末列表在 `01_写作区/03_后置/90_参考文献.typ` 中生成，包含一级无编号标题与组件调用两行：

#code_block(lang: "typst", ```typst
#heading(level: 1, numbering: none)[参考文献]
#zju-bibliography(standard: thesis-info.options.csl_standard)
```)

`#zju-bibliography` 内部自动读取 `01_写作区/references.bib` 且不重复输出标题，请勿在同一文件中另写原生 `#bibliography(...)` 或手工编写文献条目。

== 双语著录规则与标准切换

模板根据条目是否包含汉字自动区分中英文文献，并在渲染层分别套用对应的双语标点与缩写规则：

#doc_table(
  columns: (9em, 1fr),
  head: ([项目], [渲染规则]),
  col-align: (left, left),
  rows: (
    ([中文条目], [超过三名作者时保留「等」（「等」前无多余空格），使用中文全角标点。]),
    ([英文条目], [超过三名作者时输出 `et al.`，统一使用英文半角标点（`, ` / `. ` / `: `）与连字符。]),
    ([专著版次], [中文 `edition = {2}` 输出「2 版」；英文 `edition = {3}` 输出 `3rd ed.`。]),
    ([学位论文], [完整输出培养单位名称（如「浙江大学」）。]),
  ),
  caption: [表 4-1　中英文双语著录规则],
)

在 `00_论文信息.typ` 中修改 `options.csl_standard` 即可切换国标版本：默认值 `"2025"` 对应 GB/T 7714—2025；设为 `"2015"` 时切换为 GB/T 7714—2015（英文作者姓氏大写，双语 `et al.`、版次与顺序编码规则保持不变）。
