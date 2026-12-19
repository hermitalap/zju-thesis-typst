#import "../guide_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  06_tables_bib.typ — 三线表、跨页长表与双语参考文献
// ═══════════════════════════════════════════════════════════════════════════

#[#slide(6, "06 · 图表与参考文献", "第 5 步 · 表格与文献", "三线表、跨页长表与双语参考文献", "模板自动生成表格三线、跨页续表头与双语著录格式，写作时只需替换数据、题注与文献库。", {
  grid(columns: (1.06fr, 0.94fr), column-gutter: 5mm, align: (left + top, left + top),
    // 左：表格
    block(width: 100%, {
      card(title: [标准三线表（`zju-table`）], inset: 6pt, {
        code(size: 7.8pt, ```typst
#zju-table(
  caption: [两组对象基线特征比较（演示数据）],
  columns: (24, 24, 24, 28),
  align: (left, center, center, center),
  header-rows: 1,
  [特　征], [甲组（n = 31）], [乙组（n = 31）], [P 值],
  [年龄（岁）], [45.2 ± 8.6], [44.8 ± 9.0], [0.812],
  [性别（男/女，例）], [17 / 14], [18 / 13], [0.795],
) <tbl-basic>
```)
        v(1.6mm)
        text(size: 8.2pt)[`columns` 中的整数按相对权重换算为 `fr`；`header-rows` 指定表头占用的逻辑行数；默认首列左对齐、其余列居中；顶底线 1.25 pt、栏目线 0.75 pt，无竖线。合并表头在表头单元格中使用 `table.cell(rowspan: n)` 或 `table.cell(colspan: n)`，普通三线表整体不跨页。]
      })
      v(2.4mm)
      card(title: [跨页长表（`zju-long-table`）], inset: 6pt, {
        code(size: 7.8pt, ```typst
#zju-long-table(
  caption: [56 条演示记录汇总（演示数据）],
  columns: (10, 26, 20, 22, 22, 20),
  header: ([编号], [类别], [数量], [均值], [占比（%）], [状态]),
  [S01], [甲类], [3 214], [1 482], [8.6], [通过],
  // …其余数据行…
) <tbl-long>
```)
        v(1.6mm)
        text(size: 8.2pt)[表头传入 `header` 数组（长表不使用 `header-rows`）；表体跨页断开且单行不拆分，每页自动重复表头，续页自动标注「表X.Y（续）」，题注仅在首页显示。]
      })
    }),
    // 右：参考文献
    card(title: [参考文献（`references.bib` + `@key`）], inset: 6pt, {
      code(size: 7.8pt, ```typst
正文：@zh1 → [1]；@zh1 @en1 → [1,2]；
      @zh1 @zh2 @zh3 @en1 → [1–4]；@en2 → [5]
文末：#zju-bibliography(standard: thesis-info.options.csl_standard)
```)
      v(1.8mm)
      text(size: 8.2pt)[文献条目保存在 `01_写作区/references.bib`（BibTeX 格式）。正文用 `@键名` 引用，上标编号按首次出现顺序自动生成；文末列表由 `03_后置/90_参考文献.typ` 输出，`csl_standard` 支持 `"2025"`（默认）与 `"2015"`，在 `00_论文信息.typ` 中切换。]
      v(2mm)
      gtable(
        columns: (22mm, 1fr),
        head: ([规则], [输出效果]),
        align: (left, left),
        size: 7.9pt,
        rows: (
          ([中文条目], [保留「等」与中文标点，「等」前无多余空格。]),
          ([英文条目], [输出 `et al.` 与半角标点（`, ` / `. ` / `: `）。]),
          ([专著版次], [英文 `edition = {3}` 输出 `3rd ed.`；中文 `edition = {2}` 输出「2 版」。]),
          ([学位论文], [`school` 与 `publisher` 同时填写培养单位，如「浙江大学」。]),
          ([语言判定], [按条目是否含汉字自动识别中英文，建议同步标注 `langid`。]),
        ),
      )
      v(1.8mm)
      tip([建议从 Zotero 或 EndNote 直接导出 BibTeX 覆盖 `references.bib`。作者超过三人时，模板自动截断为前三作者加「等」或 `et al.`，无需在 bib 条目中手写。], kind: "green")
    }),
  )
})] <p6>
