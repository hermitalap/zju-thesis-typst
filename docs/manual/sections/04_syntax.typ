#import "../doc_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  04_syntax.typ — 第 3 章　正文写作与模板组件
// ═══════════════════════════════════════════════════════════════════════════

= 正文写作与模板组件

写作区中的章节均为标准 `.typ` 文件。在正文或后置章节开头添加 `#import "../../00_模板文件/lib.typ": *` 后，即可调用模板提供的全部 `#zju-…` 组件。

== 标题层级与章节分页

#code_block(lang: "typst", ```typst
#import "../../00_模板文件/lib.typ": *
#zju-chapter-break()

= 绪论与排版规范示例
== 版式基准与页面规范
=== 交叉引用的书写方式
==== 四级标题与公式编号
```)

`=` 至 `====` 依次对应章、节、条、款，编号由模板自动生成（`1`、`1.1`、`1.1.1`、`1.1.1.1`）。目录默认收录至三级标题（`toc_depth: 3`），四级标题不进入目录。正文每章开头调用 `#zju-chapter-break()`：单面模式执行普通分页，双面模式强制从奇数页开始。

前置与后置大标题不参与编号且居中显示为 18 pt，写作 `#heading(level: 1, numbering: none)[摘 要]` 或 `#heading(level: 1, numbering: none)[参考文献]`，其下二级标题同样附加 `numbering: none`。书写标题时请勿手写章号、跳级或在末尾加句号。

#note_box(title: [附录中的图表编号])[
  附录标题不编号，但附录内的图表沿用正文最后一个章号继续递增（例如正文章节至第 3 章，附录 A 新增表格将编号为「表 3.1」）。若学院要求附录独立编号，需在 `00_模板文件/book.typ` 中扩展编号规则。
]

== 正文格式、列表、脚注与引用块

#code_block(lang: "typst", ```typst
正文段落直接书写，空一行分段。*重点术语* 用星号加粗，_英文变量_ 用下划线斜体。

- 计量资料：均数 ± 标准差
  - 正态分布时使用
- 计数资料：例数（百分比）

统计结果另行说明#footnote[脚注自动编号，排在当页版心底部。]。

#quote(block: true)[引用块用于摘录规范原文或文献论述。]
```)

中文加粗由 `bold.typ` 通过描边加重实现，西文保持字体原生粗体；标题、题注与 `*…*` 共用该规则，无需逐段手动设置字体或字号。无序列表使用 `-`，有序列表使用 `+`，次级列表缩进两个空格。行内代码使用反引号，多行代码使用三个反引号并标明语言。

== 交叉引用

为图表、公式或标题添加 `<标签>` 后，在正文中通过 `@标签` 引用。标签须紧跟在目标元素之后，且全篇唯一（建议按 `fig-`、`tbl-`、`eq-`、`sec-` 前缀命名）。

#code_block(lang: "typst", ```typst
如 @fig-probe 所示，宽度按版心比例设定；@tbl-basic 列出基线特征；
由 @eq-mean 可推导均数；第 @sec-method 节说明统计学表述规范。
```)

模板的 `zju-ref` 规则自动将引用渲染为可点击的跳转链接：`@fig-probe` 显示为「图 1.1」，`@tbl-basic` 显示为「表 2.1」，`@eq-mean` 显示为「式（1.1）」，`@sec-method` 输出节号 `1.1.3`（正文配合写作「第 `@sec-method` 节」）。增删元素后所有编号自动同步更新。

== 数学公式

#code_block(lang: "typst", ```typst
行内公式如 $E = mc^2$ 嵌在正文中。

$ macron(x) plus.minus s = 23.4 plus.minus 1.2 $ <eq-single>

$ macron(x) & = frac(1, n) sum_(i = 1)^n x_i \
  s & = sqrt(frac(1, n - 1) sum_(i = 1)^n (x_i - macron(x))^2) $ <eq-mean>
```)

行内公式夹在 `$…$` 之间；独立公式前后留空格并独占一段，标签置于公式之后。独立公式按「(章.序)」自动编号且每章重置。多行推导用 `&` 对齐、`\` 换行；`macron(x)` 排版 x̄，`plus.minus` 排版 ±，`frac(a, b)` 排版分式，`sum_(i = 1)^n` 排版求和。建议在数学模式下输入统计符号，避免直接粘贴 Unicode 组合字符。

== 插图

#code_block(lang: "typst", ```typst
#zju-figure(
  image("../图片/第1章/probe_fig.png", width: 62%),
  caption: [排版自检示意图],
) <fig-probe>
```)

#spec_item([zju-figure], sig: [(body, caption: none)])[
  图在上、题注在下，按「图 章.序」自动编号并每章重置。图片路径相对于当前章节文件书写（`02_正文/` 下写作 `../图片/第1章/...`）。`width` 支持百分比或绝对长度，省略时按原图尺寸排版且不超过版心宽度。位图建议使用 300 dpi 及以上的 PNG 或 JPG。
]

== 标准三线表与合并表头

#code_block(lang: "typst", ```typst
#zju-table(
  caption: [两组对象基线特征比较（$macron(x) plus.minus s$，演示数据）],
  columns: (24, 24, 24, 28),
  align: (left, center, center, center),
  header-rows: 1,
  [特　征], [甲组（n = 31）], [乙组（n = 31）], [P 值],
  [年龄（岁）], [45.2 ± 8.6], [44.8 ± 9.0], [0.812],
  [性别（男/女，例）], [17 / 14], [18 / 13], [0.795],
) <tbl-basic>
```)

#spec_item([zju-table], sig: [(caption: none, columns: auto, header-rows: 1, align: auto, ..cells)])[
  表题居中排在表上方（10.5 pt），顶底线 1.25 pt、栏目线 0.75 pt，无竖线。`columns` 传入整数时按相对权重换算为 `fr`；`header-rows` 指定表头占用的逻辑行数；`align` 默认首列左对齐、其余列居中。普通三线表整体不可跨页，剩余空间不足时整表移至下一页。表注可使用 `#super[a]` 等上标小写字母紧跟表格后另起一段。
]

多行合并表头时，将 `header-rows` 设为表头总逻辑行数，并在表头单元格内使用 `table.cell(rowspan: n)` 或 `table.cell(colspan: n)`；被合并占据的网格位置不再重复填写：

#code_block(lang: "typst", ```typst
#zju-table(
  caption: [两组对象前后某项指标水平变化（演示数据）],
  columns: (26, 25, 25, 24),
  align: (left, center, center, center),
  header-rows: 3,
  table.cell(rowspan: 3)[组别], table.cell(colspan: 2)[观察指标], table.cell(rowspan: 3)[P 值],
  table.cell(colspan: 2)[指标 1（$macron(x) plus.minus s$）],
  [前测], [后测],
  [甲组（n = 31）], [12.4 ± 2.1], [10.2 ± 1.9], [0.312],
  [乙组（n = 31）], [12.6 ± 2.0], [10.1 ± 1.8], [0.296],
) <tbl-merged>
```)

== 跨页长表

#code_block(lang: "typst", ```typst
#zju-long-table(
  caption: [56 条演示记录汇总（演示数据）],
  columns: (10, 26, 20, 22, 22, 20),
  align: (center, center, right, right, right, center),
  header: ([编号], [类别], [数量], [均值], [占比（%）], [状态]),
  [S01], [甲类], [3 214], [1 482], [8.6], [通过],
  [S02], [乙类], [2 876], [1 395], [7.9], [通过],
  // 其余数据行
) <tbl-long>
```)

#spec_item([zju-long-table], sig: [(caption: none, columns: auto, align: auto, header: (), ..cells)])[
  长表通过 `header` 数组定义表头（不使用 `header-rows`），`..cells` 仅填数据行，默认全列居中。表体自动跨页断开且单行不拆分，每页顶部自动重复表头，续页自动标注「表X.Y（续）」，题注仅在首页出现并与表格首行绑定防止孤立。编号与 `zju-table` 共用同一章级计数器，无需手工分页或拆分表格。
]

== 目录、声明签名与字体自检

#spec_item([zju-lists], sig: [()])[
  一次生成目录、图目录与表目录三部分并各自另起一页，所有条目支持点击跳转。全书仅在 `01_写作区/01_前置/04_ABSTRACT.typ` 末尾调用一次；目录深度由 `options.toc_depth` 控制，图目录与表目录自动收录所有带题注的 `zju-figure`、`zju-table` 与 `zju-long-table`。
]

#spec_item([zju-decl-sign / zju-decl-sep], sig: [([body]) / ()])[
  用于 `01_独创性声明.typ` 的签名栏排版。`#zju-decl-sign[...]` 将全角空格 EM SPACE（U+2003）渲染为 0.5 pt 签名下划线，将 EN SPACE（U+2002）保留为字段间隙；`#zju-decl-sep()` 在两份声明之间绘制黑色虚线。声明正文应保持学校原文。
]

#spec_item([zju-font-sample], sig: [(family, body)])[
  输出指定字体样本以检验本机字库是否完整，`family` 支持 `"SimSun"`、`"FangSong"`、`"SimHei"` 与 `"KaiTi"`。
]
