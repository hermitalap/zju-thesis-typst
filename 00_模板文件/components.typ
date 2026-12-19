// ============================================================================
// components.typ — 面向医学研究生的极简写作 API
// ----------------------------------------------------------------------------
// 公开组件：zju-table / zju-long-table / zju-figure / zju-lists（lists.typ）
// 以及声明签名、字体样张、参考文献等薄封装。所有排版能力自包含在本目录，
// 不依赖任何外部包或运行时脚本。
// ============================================================================

#import "tokens.typ": ZJU, ZJU-TBL
#import "bold.typ": zju-bold
#import "state.typ": zju-longtable-start
#import "bibliography.typ": zju-bib-entry-cell, zju-bib-seen

// ── 题注与表头零件 ──────────────────────────────────────────────────────────
// 题注：标签 + 编号（整体描边加黑）+ 1 个全角空格 + 题名
#let zju-caption(prefix, num, body) = text(
  size: ZJU-TBL.caption-size,
  zju-bold(prefix + h(0.25em) + num) + [　] + body,
)

// 表头单元格垂直居中补偿：上下等量 inset 时文字重心偏下，用负上内缩 +
// 等量下内缩把表头文字整体上移 header-shift，行高与栏目线位置不变。
#let zju-tbl-head(body) = block(
  inset: (top: -ZJU-TBL.header-shift, bottom: ZJU-TBL.header-shift),
  body,
)

// 列宽归一化：整数（如 24）按相对权重转 fr；长度/比例原样保留。
#let zju-columns(columns) = {
  if type(columns) == int { columns * 1fr } else if type(columns) == array {
    columns.map(c => if type(c) == int { c * 1fr } else { c })
  } else {
    columns
  }
}

#let zju-ncols(columns) = {
  if type(columns) == int { columns } else if type(columns) == array { columns.len() } else { 0 }
}

// 表头单元格：自动套表头垂直居中补偿；rowspan > 1 且未显式指定对齐时自动
// 加 align: horizon（纵向居中）。
#let zju-style-header-cell(cell) = {
  if type(cell) == content and cell.func() == table.cell {
    let f = cell.fields()
    let rs = f.at("rowspan", default: 1)
    let body = f.remove("body")
    if rs > 1 {
      let old-a = f.remove("align", default: none)
      f.insert("align", if old-a == none { horizon } else { old-a })
    }
    table.cell(..f, zju-tbl-head(body))
  } else {
    zju-tbl-head(cell)
  }
}

// 表体单元格：rowspan > 1 且未显式指定对齐时自动纵向居中。
#let zju-style-body-cell(cell) = {
  if type(cell) == content and cell.func() == table.cell {
    let f = cell.fields()
    let rs = f.at("rowspan", default: 1)
    if rs > 1 and f.at("align", default: none) == none {
      let body = f.remove("body")
      f.insert("align", horizon)
      table.cell(..f, body)
    } else { cell }
  } else { cell }
}

// 默认列对齐：短表首列左对齐、其余居中；长表全部居中。
#let zju-default-align(ncols, first-left: true) = range(ncols).map(i => if first-left and i == 0 { left } else { center })

// ── 标准三线表 ──────────────────────────────────────────────────────────────
// #zju-table(caption: [...], columns: (24, 24, 24, 28), header-rows: 1, ..cells)
// 前 header-rows 个逻辑行自动成为重复表头（支持 table.cell(rowspan/colspan)）；
// 顶线/底线 1.25 pt、栏目线 0.75 pt，表体 10.5 pt，rowspan 自动 align: horizon。
#let zju-table(
  caption: none,
  columns: auto,
  header-rows: 1,
  align: auto,
  ..cells
) = {
  let ncols = zju-ncols(columns)
  let cols = zju-columns(columns)
  let align-spec = if align == auto { zju-default-align(ncols, first-left: true) } else { align }
  let allc = cells.pos()
  // 按逻辑网格占用切分表头：rowspan/colspan 会改变每行实际传入的单元格个数。
  let occ = (:)
  let r = 0
  let c = 0
  let hdr = ()
  let rows = ()
  for cell in allc {
    if r >= header-rows { rows.push(cell); continue }
    while r < header-rows and occ.at(str(r) + ":" + str(c), default: false) {
      c += 1
      if c >= ncols { c = 0; r += 1 }
    }
    if r >= header-rows { rows.push(cell); continue }
    let cs = 1
    let rs = 1
    if type(cell) == content and cell.func() == table.cell {
      let f = cell.fields()
      cs = f.at("colspan", default: 1)
      rs = f.at("rowspan", default: 1)
    }
    hdr.push(cell)
    for dr in range(rs) {
      for dc in range(cs) {
        if r + dr < header-rows { occ.insert(str(r + dr) + ":" + str(c + dc), true) }
      }
    }
    c += cs
    if c >= ncols { c = 0; r += 1 }
  }
  let styled-hdr = hdr.map(zju-style-header-cell)
  let styled-rows = rows.map(zju-style-body-cell)
  let children = ()
  if header-rows > 0 {
    children.push(table.header(..styled-hdr))
    children.push(table.hline(stroke: ZJU-TBL.rule-inner))
  }
  children += styled-rows
  let tbl = table(
    columns: cols,
    stroke: none,
    inset: (x: ZJU-TBL.inset-x, y: ZJU-TBL.inset-y),
    align: align-spec,
    ..children,
  )
  let body = block(
    width: 100%,
    breakable: false,
    above: 0pt,
    below: 12pt,
    stroke: (top: ZJU-TBL.rule-outer, bottom: ZJU-TBL.rule-outer),
    inset: (y: ZJU-TBL.inset-y, x: 0pt),
    text(size: ZJU-TBL.size, tbl),
  )
  figure(kind: "zju-tbl", supplement: [表], caption: caption, body)
}

// ── 原生跨页长表 ────────────────────────────────────────────────────────────
// #zju-long-table(caption: [...], columns: (10, 26, 20, 22, 22, 20),
//                 header: ([编号], [类别], ...), ..cells)
// 表头由 Typst 原生 table.header 在每页重复；首行跨列单元格在首页为零高度，
// 续页自动显示「表X.Y（续）」。表体可跨页断开，行不拆断。
#let zju-long-table(
  caption: none,
  columns: auto,
  align: auto,
  header: (),
  ..cells
) = {
  let ncols = zju-ncols(columns)
  let cols = zju-columns(columns)
  let align-spec = if align == auto { zju-default-align(ncols, first-left: false) } else { align }
  let styled-hdr = header.map(zju-style-header-cell)
  let cont = table.cell(
    colspan: ncols,
    inset: (x: 0pt, top: 0pt, bottom: 2pt),
    align: center,
    context {
      if here().page() > zju-longtable-start.get() {
        let ch = counter(heading).get().first()
        let idx = counter(figure.where(kind: "zju-tbl")).get().first()
        zju-bold([表] + h(0.25em) + numbering("1.1", ch, idx)) + [（续）]
      } else {
        box(width: 0pt, height: 0pt)
      }
    },
  )
  let tbl = table(
    columns: cols,
    stroke: none,
    inset: (x: ZJU-TBL.inset-x, y: ZJU-TBL.inset-y),
    align: align-spec,
    table.header(cont, ..styled-hdr),
    table.hline(stroke: ZJU-TBL.rule-inner),
    ..cells.pos().map(zju-style-body-cell),
  )
  let body = block(
    width: 100%,
    breakable: true,
    above: 0pt,
    below: 12pt,
    stroke: (top: ZJU-TBL.rule-outer, bottom: ZJU-TBL.rule-outer),
    inset: (y: ZJU-TBL.inset-y, x: 0pt),
    {
      context zju-longtable-start.update(here().page())
      text(size: ZJU-TBL.size, tbl)
    },
  )
  figure(kind: "zju-tbl", supplement: [表], caption: caption, body)
}

// ── 插图 ────────────────────────────────────────────────────────────────────
// #zju-figure(image("../图片/第1章/probe_fig.png", width: 62%), caption: [...]) <fig-probe>
#let zju-figure(body, caption: none) = figure(
  kind: "zju-fig",
  supplement: [图],
  caption: caption,
  body,
)

// ── 独创性声明 / 版权使用授权书签名区 ───────────────────────────────────────
// 签名区：上方留一个空白行；EM SPACE（U+2003）渲染为 0.5 pt 下划线，
// EN SPACE（U+2002）不画线，作为字段间隙。
#let zju-decl-sign(body) = block(width: 100%, above: 16pt, below: 0pt)[
  #v(23.25pt)
  #set par(spacing: 2.6em, first-line-indent: 0pt, justify: false)
  #show "\u{2003}": s => underline(s, stroke: 0.5pt, offset: 2.5pt)
  #body
]

// 独创性声明与版权使用授权书之间的黑色虚线分隔线
#let zju-decl-sep() = block(
  width: 100%,
  above: 58pt,
  below: 34pt,
  stroke: (bottom: (thickness: 0.7pt, dash: "dashed")),
)

// ── 常用字体自测样张 ────────────────────────────────────────────────────────
#let zju-font-sample(family, body) = block(width: 100%, below: 6pt)[
  #set text(font: ("Times New Roman", family))
  #body
]

// ── 参考文献（GB/T 7714 顺序编码制，本地 CSL，离线）─────────────────────────
// 2025 为现行国标（默认）；2015 仅兼容旧稿。
// 条目级双语规范化见 bibliography.typ：在 bibliography 的作用域内挂
// `show grid.cell.where(x: 1)`，仅重写条目正文单元格的语言相关术语与标点；
// 编号、排序、作者截断与正文上标引用仍由内置 CSL 引擎生成。
// 公开 API 不变：`#zju-bibliography(standard: "2025" | "2015")`。
#let zju-bibliography(standard: "2025") = {
  let csl = if standard == "2015" {
    "csl/gb-t-7714-2015-numeric.csl"
  } else {
    "csl/gb-t-7714-2025-numeric.csl"
  }
  show grid.cell.where(x: 1): zju-bib-entry-cell
  bibliography("../01_写作区/references.bib", style: csl, title: none)
}
