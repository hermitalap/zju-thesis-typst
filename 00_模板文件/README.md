# ZJU_thesis_typst — 纯 Typst 学位论文写作包

浙江大学医学院博士学位论文模板（收束版）。整本书只由一份源码、一个 Typst 引擎直接排出 PDF：不经过中间格式转换，不调用外部脚本做后处理，断网也能编译。编辑器预览、命令行与图形助手读取的是同一份 `.typ` 源文件。

发布包顶层有六项：

| 条目 | 内容 | 使用方式 |
|---|---|---|
| `00_模板文件/` | 模板核心 `*.typ`、两版国标 CSL、校徽与校名字标、本说明 | 只读；需要改版式时再进来 |
| `01_写作区/` | `main.typ`、`01_前置/`、`02_正文/`、`03_后置/`、`图片/`、`references.bib` | 日常写作全部在这里 |
| `02_输出成品/` | `博士论文.pdf`、`书脊.pdf` | 每次编译自动更新；不要手改 |
| `浙大论文助手.exe` | 图形助手：一键编译出版、版本管理、三项就绪检查 | 双击运行 |
| `快速上手指南.pdf` | 8 页横版速查 | 第一次使用先读它 |
| `模板使用手册.pdf` | 16 页 A4 技术参考：语法、选项、定制与排错 | 遇到细节翻它 |

开发仓库另含 `docs/`、`tools/`、`gui/`、`.agent/` 等维护目录，不进入发布包。

## 1. 环境

- Typst 0.15.1（`typst --version` 核对；命令行出稿与图形助手都要用到）。
- VS Code + Tinymist 扩展（推荐 `myriad-dreamin.tinymist` 0.15.14），用于实时预览。
- Git（版本管理的本地历史需要它；不启用历史也能正常写作与编译）。
- 本机字体：Times New Roman、仿宋、宋体、黑体、楷体；程序不内嵌任何专有字体。

## 2. 三条命令

在发布包根目录（即同时含 `00_模板文件/`、`01_写作区/` 的那一层）执行：

```text
typst compile --root . 01_写作区/main.typ 02_输出成品/博士论文.pdf
```

```text
typst query --root . 01_写作区/main.typ "<zju-pages>" --one --field value
```

```text
typst compile --root . --input pages=<N> 00_模板文件/spine.typ 02_输出成品/书脊.pdf
```

第二条读出主论文实际页数 `N`（样例为 31），第三条据此把书脊宽度算为 `max(8, ceil(N/2) × 0.1 + 2)` mm。图形助手的「编译出版」按钮就是按这三步顺序执行的；也可以直接查指南里的替代写法。

## 3. 目录与写作 API

### 3.1 `01_写作区/`

- `main.typ`：整书唯一入口，只做三件事——导入 `../00_模板文件/lib.typ`、导入 `01_前置/00_论文信息.typ`、按顺序 `#include` 各章。增删章节要同时改文件和这里的 `#include` 行。
- `01_前置/00_论文信息.typ`：元信息唯一数据源，只定义字典 `thesis-info = (thesis: (...), options: (...))`，不产生页面。题目、作者、导师、学院、专业、日期等都在这里改。封面、中英文题名页、页眉与书脊读取同一份数据。示例内容为演示用途，写作前请整项替换。
- `01_前置/`：独创性声明与版权使用授权书、前言、中英文摘要、缩略语表；`04_ABSTRACT.typ` 末尾调用 `#zju-lists()` 生成目录/图目录/表目录。
- `02_正文/`：三章样例，演示标题层级、段落、脚注、插图、公式、三线表与跨页长表。
- `03_后置/`：参考文献、附录 A/B、作者简历、可选后记、致谢。
- `图片/`：按章分目录；正文里按相对章节文件的路径引用，例如 `../图片/第1章/probe_fig.png`。
- `references.bib`：文献库（BibTeX 语法），正文用 `@键名` 引用。

### 3.2 `00_模板文件/`

| 模块 | 职责 |
|---|---|
| `lib.typ` | 唯一对外入口；`main.typ` 只导入它 |
| `tokens.typ` | 数值唯一入口：字号、行距、页边距预设 `ZJU-MARGINS`、三线表线宽、目录几何 |
| `state.typ` | 跨模块状态：页码区间、目录深度、双面印刷、长表首页页号 |
| `book.typ` | 整书装配 `zju-thesis`：页面、页眉页脚、标题/图表/表格样式、参考文献样式 |
| `components.typ` | 写作组件：`zju-table`、`zju-long-table`、`zju-figure`、`zju-bibliography`、声明签名区等 |
| `bibliography.typ` | 参考文献条目级双语规范化（纯 Typst 元素级 show 规则 + 布局守卫；见第 5 节） |
| `lists.typ`、`runtime.typ`、`pageparts.typ` | 三目录、交叉引用、页眉页脚与零件 |
| `cover.typ`、`titlepage.typ` | 封面与中英文题名页 |
| `spine.typ` | 独立书脊 PDF；直接读取 `thesis-info`，按 `--input pages=N` 自动测宽 |
| `csl/` | 本地 GB/T 7714 样式：`gb-t-7714-2025-numeric.csl`（默认）与 `gb-t-7714-2015-numeric.csl` |
| `assets/` | 校徽与校名字标（SVG 与 600 dpi PNG） |

### 3.3 常用写作组件

```text
#zju-table(
  caption: [基线资料比较],
  columns: (1.4fr, 1fr, 1fr, 1fr),
  header-rows: 1,
  [组别], [例数], [年龄（岁）], [$P$ 值],
  [甲组], [31], [52.4 ± 8.1], [> 0.05],
)
```

- `#zju-table(caption:, columns:, header-rows: 1, align: auto, ..cells)`：标准三线表（顶/底线 1.25 pt、栏目线 0.75 pt、表体 10.5 pt）。前 `header-rows` 个逻辑行自动成为表头，支持 `table.cell(rowspan: ..., colspan: ...)` 合并表头；`rowspan > 1` 且未指定对齐时自动垂直居中。
- `#zju-long-table(caption:, columns:, align: auto, header: (...), ..cells)`：原生跨页长表。表头写在 `header: (...)`；每页由 Typst 原生 `table.header` 重复表头，续页自动显示「表X.Y（续）」，行不拆断。数据行多时用它，普通 `#zju-table` 不跨页。
- `#zju-figure(image("../图片/第2章/zju-wordmark.png", width: 52%), caption: [浙江大学校名]) <fig-wordmark>`：插图，题注在下。
- 交叉引用用原生 `@标签`：`@fig-*`、`@tbl-*`、`@eq-*`、`@sec-*` 均由 `show ref` 按类型自动编号并生成可点击链接。标签写在组件调用之后。
- 公式用 `$ ... $` 或 `$ ... $` 块公式；编号与交叉引用由模板接管。
- `#zju-bibliography(standard: thesis-info.options.csl_standard)`：参考文献列表入口（见第 5 节）。
- `#zju-lists()`：目录、图目录、表目录三件套，放在英文摘要末尾。
- 双面印刷：`zju-chapter-break()` 让每章从奇数物理页开始，自动补出的偶数空白页不印页眉页脚与页码。

### 3.4 常用选项（`thesis-info.options`）

| 选项 | 取值 | 作用 |
|---|---|---|
| `csl_standard` | `"2025"`（默认） / `"2015"` | 参考文献采用哪一版国标样式 |
| `margin_preset` | `"official_doc"`（默认） / `"student_template"` / `"zjuthesis"` | 页边距预设，数值在 `tokens.typ` 的 `ZJU-MARGINS` |
| `toc_depth` | 整数，默认 `3` | 目录收录到的标题层级 |
| `include_preface` | `true` / `false` | 是否收录「前言」 |
| `include_postscript` | `true` / `false`，默认 `false` | 是否收录「后记」 |
| `print_mode` | `true` / `false`，默认 `false` | 双面印刷：镜像边距、奇数页起、外侧页码 |
| `binding_gutter_mm` | 数字（mm），默认 `5` | 装订线宽度，仅 `print_mode: true` 生效 |
| `spine` | `true` / `false`，默认 `true` | 是否要求独立书脊 PDF |
| `spine_thickness_mm` | 数字（mm）或 `none` | 非 `none` 时显式覆盖书脊宽度，不再按页数推算 |

## 4. VS Code + Tinymist 预览

`.vscode/settings.json` 已配置 Tinymist 的 `rootPath`、默认入口与预览刷新选项。要点：先打开 `01_写作区/main.typ`，再按 `Ctrl+K V` 启动预览；之后编辑任一被 `#include` 的章节都会重编整本 `main.typ` 并同步。如果从章节文件直接启动预览，只会编译该章节——请关闭预览，从 `main.typ` 重新开始；`Typst Pin Main` 可以手动锁定入口，但不跨会话保存。预览与 `typst compile` 共用同一套源码和引擎，分页一致。

## 5. 参考文献与双语 GB/T 7714

`01_写作区/references.bib` 用 BibTeX 语法登记条目，正文用 `@zh1` 这样的键名引用，出现处自动排成上标方括号；列表按引用顺序编号。`90_参考文献.typ` 只写标题与 `#zju-bibliography(standard: thesis-info.options.csl_standard)`。

样例文献库含 3 条中文与 3 条英文条目，覆盖 `[1]` 单篇、`[1,2]` 连续与 `[1-4]` 合并三种引用形态，并触发 GB/T 7714 的「超过 3 位作者取前三位 + 等 / et al.」规则。中英文混合编排由 `00_模板文件/bibliography.typ` 在纯 Typst 元素层完成（`show bibliography` 作用域内对条目正文单元格做规范化，编号、排序、作者截断与正文上标引用仍由内置 CSL 引擎生成），规则如下：

- **语言判定**：先剔除 CSL 在中文 locale 下注入的术语「等」「版」，若剩余文本仍含汉字即判为中文条目，否则判为英文条目。这是按条目文本做的通用判定，不读取或硬编码任何 bib 键、作者名或样例字符串。注意：英文条目若在题名或作者里夹有汉字会被判为中文；中文条目若通篇只有罗马字也会被判为英文——请按规范语言著录。
- **英文条目**：作者超过 3 位时显示前三位加 `et al.`；作者分隔、题名副标题、版本说明、出版项与页码起止之间使用半角标点（`, `、`. `、`: `、`-`）；英文版次按序数词书写（`edition = {3}` → `3rd ed.`，`2` → `2nd ed.`，`1` → `1st ed.`，11–13 用 `th`；`edition = {2nd}`/`{3rd}` 这类已带序数后缀的写法同样规范为 `2nd ed.`/`3rd ed.`），不再显示「3 版」；英文题名内部的冒号、缩写、小数点与原有空格原样保留（如 `A study : with ...` 不会被压成 `A study: ...`）。
- **中文条目（2025 默认）**：作者分隔用全角逗号，超过 3 位作者时在第三位后接「等」，且「，等.」之间没有多余空格；其余标点、版次（如 `2 版`）与出版地保持中文著录习惯。
- **学位论文**：Typst 0.15.1 不把 BibTeX 的 `school`/`institution` 映射为 CSL 的 `publisher`，而本地 CSL 的学位论文出版项只读 `publisher`。因此 `@phdthesis` / `@mastersthesis` 请同时写 `publisher = {培养单位}`（与 `school` 同值），例如 `[4] …[D]. 杭州：浙江大学，2024.`；英文条目同理显示 `University of Oxford`。
- **两版国标**：`csl_standard: "2025"`（默认）与 `"2015"` 均输出双语规则。2015 模式保留该版 CSL 的原生风格：英文姓名大写、半角标点，英文条目同样得到 `et al.` 与 `3rd ed.`；中文条目保留 2015 原生的半角逗号与「等」（如 `陈立新, 王海燕, 刘晓峰, 等.`），`[4]` 为 `杭州: 浙江大学, 2024`。切换方式见 `00_论文信息.typ` 的 `options.csl_standard`；改后重新编译即可，无需改正文。
- **纯 Typst 实现与升级提示**：语言判定、标点与版次处理都在 `00_模板文件/bibliography.typ` 内完成；不引入外部样式包，不做 PDF 后处理。该模块依赖 Typst 0.15.1 将每条文献排成两列 grid 的当前实现（非公开 API），`book.typ` 末尾有编译期守卫：若未来引擎改变布局导致规则不再命中，编译会显式失败而不会静默退回未规范化的文本。升级 Typst 后请先重跑样例门禁并核对参考文献页。当前仅翻译 CSL 实际输出的「等」与数字 `N 版`（含 `2nd 版`/`3rd 版` 这类已带序数后缀的写法）两类本地化术语；这两版 CSL 未输出的其他中文术语不在处理范围。

写自己的文献时，请保留 `langid`，并确保英文条目用拉丁字母著录、中文条目用规范汉字；标题中的标点按原题录入即可。

## 6. 定制与排错

- 数值（字号、行距、线宽、边距预设）只改 `tokens.typ`；元信息只改 `00_论文信息.typ`；不要在章节里写顶层 `set`/`show`。
- 改模板后重新编译，并依次检查：31 页样例、目录页码、图表编号与交叉引用、长表续页表头、参考文献页、书脊宽度。
- 报错先看第一条：找不到 `lib.typ` 多半是没在根目录编译或漏了 `--root .`；缺字是系统字体不全；引用显示 `[?]` 是键名不在 `references.bib`；`Typst Pin Main` 不跨会话保存。
- 更多步骤、选项与示例见根目录《模板使用手册.pdf》和《快速上手指南.pdf》。

## 7. 版本与安全

- 图形助手的版本管理使用项目自己的本地历史，不读写电脑上的全局 Git 配置；未启用时只提示，不影响写作与编译。
- 回退与撤销前都会先把当前写作区备份成可撤销存档；快照采用原子写入，不用覆盖式还原静默丢掉未保存改动。
- 发版由仓库维护者在干净提交上用 `tools/build_release.py --out release --force` 重建，再用 `tools/verify_release.py` 校验（manifest 逐文件 SHA-256、磁盘文件集零多余、临时副本独立编译、负向用例）。使用者不必运行这些维护脚本。
