# DOCX 审阅版单次生成 SOP（Agent 执行手册 · v2.0）

> **适用场景**：需要将 `zju-thesis-typst` 写作区（`01_写作区/`）一次性导出为 `.docx` 供导师批注或盲审专家评阅时，由 AI Agent 参照本 SOP 在隔离目录内搭建临时工具链、完成转换与排版整理，并在交付后彻底清理临时环境。

## 1. 定位与止损边界（核心原则）

本流程产出**审阅用 Word 文档**（默认 `02_输出成品/博士论文_审阅版.docx` 或 `博士论文_盲审版.docx`），目标是内容完整、排版整洁、便于在 Word 中直接批注修订。

### 必须满足（硬验收项）

1. **内容完整**：前置摘要、正文各章、插图、三线表/合并表头表/长表、公式与参考文献按 `01_写作区/main.typ` 实际顺序完整输出；正文零原始源码泄漏，零 `[?]` 或残留 `@key` 引用。
2. **排版整洁**：A4 页面、规范页边距、中英文统一字体、清晰四级标题样式、标准三线表（顶底线 + 表头底线，无竖线与多余内横线）、图片居中且不超版心、数学公式转为 Word 原生可编辑公式（OMML）。
3. **盲审脱敏**（仅盲审模式）：全文、表格、页眉页脚、脚注与 `docProps/*.xml` 均 0 命中中英文作者姓名、导师/合作导师姓名及学号；剔除独创性声明、作者简历、后记与致谢；清空 `core_properties` 中的 `author`、`last_modified_by` 等个人字段（保留 `title` 论文题名）。
4. **仓库零污染**：严禁修改 `00_模板文件/`、`01_写作区/`、`docs/`、`gui/`、`tools/`、`release/`；所有临时工具、脚本、缓存与预览图均置于 `.tmp_docx_export/`，交付前彻底删除。

### 明确不做（止损红线）

以下项目**严禁**消耗额外轮次去追求与 PDF 1:1 复刻：

* 与 `博士论文.pdf` 逐页对齐页码、精确分页或前置罗马/正文阿拉伯分节页码；
* 复刻封面校徽矢量排版、声明页虚线分隔、手写签名横线或书脊；
* 双面打印模式下的偶数空白补页、长表续页「表 X.Y（续）」文字标记、图目录/表目录（除非用户显式要求）；
* 公式编号严格右对齐页边（允许 `\qquad (X.Y)` 紧随公式）；
* 脱离 Word 客户端预计算目录页码（仅写入原生 TOC 域并开启打开时自动更新）；
* 连续超过 **2 轮** 修复——硬验收项全部通过即可交付，停止视觉微调。

## 2. 执行前信息确认

执行前仅确认以下两项（若用户指令已明确，直接执行）：

1. **输出模式**：`导师审阅版`（默认，保留封面信息与致谢/简历）或 `盲审版`（脱敏并移除个人章节）。
2. **输出路径**：默认 `02_输出成品/博士论文_审阅版.docx`（盲审版为 `02_输出成品/博士论文_盲审版.docx`）；若用户指定了隔离输出目录，以用户路径为准。

> **Git 忽略提示**：仓库根 `.gitignore` 默认忽略 `02_输出成品/*.pdf`，未忽略 `02_输出成品/*.docx`。若输出到根 `02_输出成品/`，`git status --short` 会显示该 `.docx` 为未跟踪文件（受跟踪文件仍须为 0 修改）。

## 3. 工具链与隔离环境

本流程采用 **Python 预处理 + Pandoc 转换 + `python-docx` 后处理** 三段式流水线。严禁直接对 `01_写作区/main.typ` 运行 `pandoc`（Pandoc 无法执行 `#zju-figure` / `#zju-table` / `#zju-long-table` 等模板函数，会导致图表丢失）。

### 3.1 隔离目录与工具检查

在工作目录创建 `.tmp_docx_export/`（或在用户限定的输出根目录下创建），所有脚本统一显式使用 `encoding="utf-8"`，并在 PowerShell 会话中设置 `$env:PYTHONIOENCODING = "utf-8"` 与 `$env:UV_CACHE_DIR = ".tmp_docx_export/uv-cache"`：

1. **Pandoc（`>= 3.2`）**：执行 `pandoc --version`。若本机未安装，从 GitHub Releases 下载 Windows 便携版 zip 解压至 `.tmp_docx_export/pandoc/` 并通过绝对路径调用，无需全局安装。
2. **Python 依赖**：使用 `uv run --with python-docx --with lxml python ...` 运行脚本（缓存隔离于 `UV_CACHE_DIR`）；若无 `uv`，则在 `.tmp_docx_export/.venv` 内安装 `python-docx` 与 `lxml`。
3. **本地 CSL 复用**：直接复用仓库内既有文件，按 `01_写作区/01_前置/00_论文信息.typ` 中 `options.csl_standard` 选择：
   * `"2025"` → `00_模板文件/csl/gb-t-7714-2025-numeric.csl`
   * `"2015"` → `00_模板文件/csl/gb-t-7714-2015-numeric.csl`

## 4. 四步标准执行流程

### Step 1 · 基于 Pandoc 默认模板生成 `reference.docx`

严禁从 `python-docx` 空白文档新建 `reference.docx`（空白文档缺少 Pandoc 依赖的 `Body Text`、`First Paragraph`、`Compact`、`Block Text`、`Captioned Figure`、`Image Caption`、`Table Caption`、`TOC Heading`、`Bibliography`、`Verbatim Char`、`Table` 等样式）。

1. 先导出 Pandoc 默认样式基线：

```powershell
pandoc --print-default-data-file reference.docx > .tmp_docx_export/reference.docx
```

2. 编写 `.tmp_docx_export/make_reference_docx.py` 覆写该基线文件：
   * **页面**：A4（210 × 297 mm），页边距上/下 `2.54 cm`、左/右 `2.6 cm`（版心宽度 `15.8 cm`）。
   * **正文（`Normal` / `Body Text` / `First Paragraph`）**：小四 `12 pt`，西文 `Times New Roman`，中文 `SimSun`（若希望贴近模板正文仿宋可改 `FangSong`），1.5 倍行距，首行缩进 2 字符（`24 pt`），段前/段后 `0 pt`；`Compact` / 列表项取消首行缩进。
   * **标题（`Heading 1`–`4`）**：`SimHei` 加粗黑色，取消首行缩进，开启 `keep_with_next`；字号依次为 H1 `16 pt`（居中、开启 `page_break_before`，无需再插手动分页符）、H2 `14 pt`、H3 `12 pt`、H4 `12 pt`。
   * **题注与特殊样式**：`Image Caption` / `Table Caption` 五号 `10.5 pt` 居中；`TOC Heading` `16 pt` `SimHei` 加粗居中（避免目录标题计入 `Heading 1`）；`Verbatim Char` `Consolas` `9.5 pt`；`Bibliography` `10.5 pt` 悬挂缩进 `21 pt`。

### Step 2 · 源码预处理（`.typ` → Pandoc Markdown + 表格 JSON）

编写 `.tmp_docx_export/typ_to_md.py`，只读解析 `01_写作区/`，采用**两遍扫描**（第一遍收集全部章节与标签映射，第二遍解析交叉引用与正文），输出 `.tmp_docx_export/thesis.md` 与 `.tmp_docx_export/tables.json`：

 1. **读取元信息**：解析 `01_写作区/01_前置/00_论文信息.typ` 中的 `thesis`（中英文题名、作者、学号、导师、合作导师、专业、研究方向、学院、提交日期）与 `options`（`csl_standard`、`include_preface`、`include_postscript`）。
 2. **展开章节顺序**：读取 `01_写作区/main.typ`，同时匹配顶层 `#include "..."` 与 `#if` 块内不带 `#` 的 `include "..."`（正则 `#?include\s+"([^"]+)"`），结合 `include_preface` / `include_postscript` 决定是否收录前言与后记。
    * **盲审过滤**：强制跳过 `01_独创性声明.typ`、`93_作者简历.typ`、`94_后记.typ`、`95_致谢.typ`；收集非空敏感词表（`author_zh`、`author_en`、`supervisor_zh`、`supervisor_en`、`co_supervisor_zh`、`co_supervisor_en`、`student_id`），在封面与正文中替换为 `***`；原值为空的字段（如空合作导师）直接隐藏该行，避免生成虚假的 `***` 行。
 3. **生成简易封面页**：在文档顶部写入规范居中的中英文题名、作者、学号、导师、专业、研究方向、学院与日期（盲审版脱敏），后接分页符。
 4. **标题与计数器**：
    * 同时支持正文 `=`–`====` 与前置/后置 `#heading(level: 1, numbering: none)[...]`、`#heading(level: 2, numbering: none)[...]`；
    * 保留标题中的全角空格（如 `附录 A　补充材料示例`）；
    * 将计算出的编号前缀直接写入正文各级标题文本（如 `1 绪论...`、`1.1 ...`、`1.1.1.1 ...`），确保目录与正文 `@sec-*` 引用一致；记录标题末尾附着的 `<sec-*>` 映射。
 5. **模板宏与控制指令处理**：
    * **替换占位**：`#zju-lists()`（位于 `04_ABSTRACT.typ` 末尾）替换为 `ZJUTOCPLACEHOLDER`；`#zju-bibliography(...)` 替换为 Pandoc refs 容器 `::: {#refs}\n:::`（确保参考文献落在「参考文献」章节原位，留在附录与致谢之前）。
    * **剥壳保留正文**：`#zju-decl-sign[...]` 与 `#zju-font-sample("Font")[...]` 剥离外层宏壳，保留内部文字为普通段落。
    * **移除控制调用**：移除 `#import ...`、`#show ...`、`#zju-chapter-break()`、`#zju-decl-sep()`。
 6. **插图（`#zju-figure`）**：
    * 提取 `image("相对路径", width: ...)` 与 `caption: [...]`，相对路径以**当前章节 `.typ` 文件所在目录**为基准解析为绝对路径；
    * 百分比宽度按版心 `15.8 cm` 换算（保留至后处理校验 `<= 14.5 cm`）；
    * 输出标准 Markdown 图片与图注（`图 X.Y ...`），记录 `<fig-*>` 映射。
 7. **三线表与长表（`#zju-table` / `#zju-long-table` → 占位符 + JSON）**：
    * Pandoc 将 HTML `<table>` 转为 `.docx` 时会扁平化合并单元格，因此**禁止走 HTML 表格路线**。
    * 解析 `caption`、`columns`（相对整数权重）、`align`、`header-rows`（普通/合并表）或 `header: (...)`（长表）及单元格列表；用二维网格占用表（occupancy matrix）还原 `table.cell(rowspan: ..., colspan: ...)[...]` 的物理行列坐标，将结构化表数据写入 `.tmp_docx_export/tables.json`，在 `thesis.md` 原位输出表题（`表 X.Y ...`）与唯一占位符（如 `ZJUTABLEPLACEHOLDER_0`），记录 `<tbl-*>` 映射。
 8. **数学公式**：
    * **块公式与行内公式判定**：开 `$` 后紧跟空白（`$ ... $`）视为独立公式 `$$...$$`，紧跟非空白（`$P$`、`$n$`）视为行内公式 `$...$`；提取独立公式后的 `<eq-*>` 标签并记录 `式（X.Y）` 映射。
    * **Typst → LaTeX 替换**：Typst 数学换行符是**单个反斜杠** `\`，需转为 LaTeX `\\`；含 `&` 与换行的多行公式将 `& =` 规范为 `&=` 并包裹 `\begin{aligned} ... \end{aligned}`；高频记号替换涵盖 `macron(x)` → `\bar{x}`、`plus.minus` → `\pm`、`frac(a, b)` → `\frac{a}{b}`、`sum_(i = 1)^n` → `\sum_{i = 1}^{n}`、`sqrt(...)` → `\sqrt{...}`、`chi` → `\chi`、`alpha` → `\alpha` 等；独立公式末尾可追加 `\qquad (X.Y)` 显示编号。
 9. **两遍交叉引用与文献分流**：
    * 第一遍完成全部标签收集后，第二遍将匹配已记录标签的 `@fig-*`、`@tbl-*`、`@eq-*`、`@sec-*`（含跨章前向引用）替换为中文编号（`图 X.Y`、`表 X.Y`、`式（X.Y）`、`1.1.3`）；
    * 其余 `@bibkey` 转为 `[@bibkey]`，相邻多个引用合并为 `[@k1; @k2]` 交由 `--citeproc` 渲染（未被引用的 `.bib` 条目默认不输出，属正常学术行为）。
10. **行内格式与保护**：
    * 转换 `#strong[...]` / `*...*` → `**...**`、`#emph[...]` / `_..._` → `*...*`、`#footnote[...]` → `^[...]`、`#super[...]` → `^...^`、`#quote(block: true)[...]` → `> ...`、Typst 编号列表 `+ ` → `1. `；
    * 反引号行内代码跨度原样保护，避免普通文本转义破坏代码内容。

### Step 3 · 调用 Pandoc 生成初稿 `.docx`

在仓库根目录执行（按 `csl_standard` 选用 `2025` 或 `2015`）：

```powershell
.tmp_docx_export\pandoc\pandoc.exe .tmp_docx_export/thesis.md `
  --from=markdown+tex_math_dollars+footnotes+superscript `
  --to=docx `
  --citeproc `
  --bibliography=01_写作区/references.bib `
  --csl=00_模板文件/csl/gb-t-7714-2025-numeric.csl `
  --reference-doc=.tmp_docx_export/reference.docx `
  --output=.tmp_docx_export/draft.docx
```

### Step 4 · `python-docx` 单次后处理与精修

编写 `.tmp_docx_export/polish_docx.py`，对 `.tmp_docx_export/draft.docx` 做**单次确定性后处理**，保存至目标路径：

1. **原生三线表构建（替换 `ZJUTABLEPLACEHOLDER_*`）**：
   * 读取 `.tmp_docx_export/tables.json`，用 `python-docx` 与 `lxml` 直接构建 Word 表格（支持 `gridSpan`、`vMerge` 合并表头与跨页长表）；
   * **边框与条件样式**：`w:tblBorders` 设 `top`/`bottom` 为 `single sz="10"`（`1.25 pt`），`left`/`right`/`insideH`/`insideV` 设为 `nil`；显式将 `w:tblLook` 的 `firstRow`/`lastRow`/`firstColumn`/`lastColumn` 全部置 `"0"`，彻底关闭默认表格样式的多余条件横线；
   * **表头底线与纵向合并**：在表头最末行的单元格写入 `bottom single sz="6"`（`0.75 pt`）；若某列为纵向合并表头（`vMerge`），将底线写在其**末行续接 `<w:tc>`** 上，避免底线缺口；
   * **列宽与分页**：按 `columns` 相对权重与 `gridSpan` 折算并写入 `tblGrid`/`tblW`/`tcW`；为所有表头行写入 `<w:tblHeader/>`，为所有数据行写入 `<w:cantSplit/>`；表体字号 `10.5 pt`，首列左对齐、其余居中；
   * **表内公式**：若表题注或单元格含 `$...$`，用 Pandoc 将公式片段转为 OMML 节点后注入对应段落。
2. **图片尺寸与居中**：检查所有内联图片宽度，超过 `14.5 cm` 时等比缩放至 `14.5 cm`；图片段落与 `Image Caption` 段落居中并取消首行缩进。
3. **双语参考文献清理**：
   * 定位范围：从文本为 `参考文献` 的 `Heading 1` 到下一个 `Heading 1` 之间（避免假定位于文末）；
   * **英文条目判定**：因本地 CSL 默认 `zh-CN` 会输出 `等` 与 `版`，判定前先临时剔除 `等`、`版` 再检查是否含汉字；确认属英文条目后，将 `等` 规范化为 `et al.`（消除 `et al..`）、将 `(\d+)\s*版` 转为序数英文版次（如 `2nd ed.`、`3rd ed.`）、将全角标点转为半角并补齐空格；
   * **重复授予单位清理**：针对同时含 `school` 与 `publisher` 的学位论文条目，将 `([^;；，,]+)[;；]\s*\1` 折叠为单次机构名；
   * 参考文献段落统一 `10.5 pt`、悬挂缩进 `21 pt`。
4. **目录域、页眉页脚与元数据**：
   * 将 `ZJUTOCPLACEHOLDER` 替换为 `TOC Heading` 样式的「目 录」标题 + Word 原生目录域（`TOC \o "1-3" \h \z \u`），并在 `word/settings.xml` 写入 `<w:updateFields w:val="true"/>`；
   * 页眉居中显示论文中文题名（`9 pt` 浅灰 + 底细线），页脚居中插入 Word `PAGE` 域；勾选 `different_first_page_header_footer = True` 隐藏封面页眉页脚；
   * 按模式写入 `core_properties`（盲审版清空 `author`、`last_modified_by`、`comments`、`category`、`identifier`，保留 `title`）。

## 5. 自动化质量校验（Gate）

编写 `.tmp_docx_export/verify_docx.py` 对成品执行程序化校验，全部通过即达标：

| 检查项 | 验收标准 |
| --- | --- |
| 文件可读性 | `python-docx` 正常加载，全部内部 XML well-formed，体积 > 30 KB |
| 结构完整性 | `Heading 1` 数量等于按模式展开的章节数（`TOC Heading` 不计入）；`len(doc.tables)` 等于 `#zju-table` + `#zju-long-table` 总数；内联图片数等于 `#zju-figure` 数 |
| 零源码泄漏 | 正文段落、表格单元格中 `#zju-[\w-]+`、`#(import\|show\|include\|heading\|footnote\|strong\|emph\|super\|quote)\b`、`<(fig\|tbl\|eq\|sec)-[\w-]+>` 与占位符命中数为 `0`（扫描 `table.cell(` 时排除 `Verbatim Char` 行内代码跨度） |
| 零引用失效 | `[?]`、`???` 与残留 `@key` 命中数为 `0`，且参考文献区条目数 > 0 |
| 公式转换 | 统计全部 `<m:oMath>` 与独立 `<m:oMathPara>` 节点数（含独立公式时 `oMathPara > 0`），且公式文本层无原始 LaTeX 残留 |
| 盲审脱敏（仅盲审版） | 敏感词表在正文、表格、页眉页脚、脚注及全部 `docProps/*.xml` 中均为 `0` 命中，禁用章节 `0` 命中，`author`/`last_modified_by` 为空 |

**可选版面巡检（不阻塞交付）**：若本机可用 Word COM（导出 PDF 须传**绝对路径**，调用 `Fields.Update` 与 `TablesOfContents(1).Update`）或 LibreOffice，可转临时 PDF 并用 PyMuPDF 做几何巡检（每表恰好 3 条横线、0 竖线、图片 ≤ `14.5 cm` 且与题注同页、封面无页眉页脚）；无渲染器时降级为纯 XML Gate。

若 Gate 未通过，仅针对失败项修复脚本并重跑（**最多 2 轮**），严禁为细微版面差异继续循环。

## 6. 清理与交付汇报

1. **彻底清理**：删除整个 `.tmp_docx_export/` 目录并核验其已不存在（受限环境下可经回收站移除）。
2. **仓库洁净检查**：执行 `git status --short`，确认仓库受跟踪文件 `0` 修改，未执行任何 `git commit` 或 `git push`。
3. **向用户汇报**：简明列出：
   * 成品路径、文件体积与 SHA-256（若做了 Word 渲染可附页数）；
   * Gate 校验摘要（章节/图片/表格/OMML 公式/参考文献数、源码泄漏 0、盲审脱敏结果）；
   * 提醒用户：首次在 Word 中打开时若弹出「更新域」提示，点击「是」即可自动填充目录页码。