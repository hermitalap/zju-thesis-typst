// ═══════════════════════════════════════════════════════════════════════════
//  doc_theme.typ — 《浙江大学医学院博士学位论文模板使用手册》主题与组件
//  版式：A4 纵向，四边 2.5 cm，克制双色（浙大蓝 + 中性灰阶），纯 Typst 0.15 离线编译。
// ═══════════════════════════════════════════════════════════════════════════

// ── 1 · 配色（双色体系：中性墨色 + 浙大蓝）─────────────────────────────────
#let c_ink       = rgb("#18181B")   // 标题与重点文字
#let c_body      = rgb("#27272A")   // 正文
#let c_muted     = rgb("#52525B")   // 次级说明、表注、签名
#let c_faint     = rgb("#8E95A2")   // 页眉页脚、代码语言标签
#let c_rule      = rgb("#E2E8F0")   // 细分隔线、卡片边框
#let c_rule_mid  = rgb("#CBD5E1")   // 表格中线
#let c_rule_dark = rgb("#334155")   // 表格顶底线
#let c_surface   = rgb("#F8FAFC")   // 代码块与表头底色
#let c_code_head = rgb("#F1F5F9")   // 代码块顶栏底色
#let c_code_bd   = rgb("#DDE4EE")   // 代码块四周边框
#let c_accent    = rgb("#0B4F9C")   // 主强调色（浙大蓝）
#let c_accent_bg = rgb("#EFF6FF")   // 信息提示底色 / Q 徽标底色
#let c_warn_bg   = rgb("#FFFBEB")   // 注意提示底色
#let c_warn_bar  = rgb("#B45309")   // 注意提示左竖条

// ── 2 · 字体 ──────────────────────────────────────────────────────────────
#let f_sans = ("Microsoft YaHei", "SimHei")
#let f_body = ("Microsoft YaHei", "SimSun")
#let f_mono = ("Consolas", "Cascadia Mono", "Microsoft YaHei")

// ── 3 · 小工具 ────────────────────────────────────────────────────────────
#let mono(body, size: 8.5pt) = text(font: f_mono, size: size, fill: c_ink, body)
#let eyebrow(body) = text(font: f_sans, size: 7.4pt, fill: c_faint, tracking: 0.12em, body)

// ── 4 · 页眉页脚 ──────────────────────────────────────────────────────────
#let running_head = context {
  let pg = here().position().page
  let heads = query(heading.where(level: 1))
  let before = heads.filter(h => h.location().page() < pg)
  let onpage = heads.filter(h => h.location().page() == pg)
  let cur = if onpage.len() > 0 and onpage.first().location().position().y < 150pt {
    onpage.first().body
  } else if before.len() > 0 {
    before.last().body
  } else if onpage.len() > 0 {
    onpage.first().body
  } else {
    [目录]
  }
  block(width: 100%, {
    set par(first-line-indent: 0em)
    grid(
      columns: (1fr, auto),
      align: (left + horizon, right + horizon),
      text(font: f_sans, size: 7.5pt, fill: c_faint)[浙江大学医学院博士学位论文模板使用手册],
      text(font: f_sans, size: 7.5pt, fill: c_muted)[#cur],
    )
    v(3pt)
    line(length: 100%, stroke: 0.45pt + c_rule)
  })
}

#let running_foot = context {
  align(center, text(font: f_sans, size: 8pt, fill: c_faint, counter(page).display()))
}

// ── 5 · 代码块（四周边框 + 顶部语言栏，与提示框和引用块彻底区分）──────────
#let code_block(body, lang: none, above: 7pt, below: 8pt) = block(
  width: 100%, above: above, below: below, breakable: false,
  fill: c_surface, stroke: 0.6pt + c_code_bd, radius: 3pt, clip: true,
  {
    set par(first-line-indent: 0em)
    if lang != none {
      block(
        width: 100%, fill: c_code_head,
        stroke: (bottom: 0.45pt + c_code_bd),
        inset: (x: 10pt, y: 3.5pt),
        above: 0pt, below: 0pt,
        text(font: f_mono, size: 7.2pt, fill: c_muted, tracking: 0.04em, lang),
      )
    }
    block(
      width: 100%,
      inset: (x: 11pt, y: 8pt),
      above: 0pt, below: 0pt,
      {
        set par(leading: 0.78em, spacing: 0.45em, first-line-indent: 0em, justify: false)
        set text(font: f_mono, size: 8.2pt, fill: c_ink)
        show raw.where(block: true): set text(font: f_mono, size: 8.2pt)
        body
      },
    )
  },
)

// ── 6 · 提示框（仅用于前置条件或易错提醒，左竖条语义唯一）─────────────────
#let note_box(body, title: none, kind: "info", above: 7pt, below: 8pt) = {
  let fill = if kind == "warn" { c_warn_bg } else { c_accent_bg }
  let bar  = if kind == "warn" { c_warn_bar } else { c_accent }
  block(
    width: 100%, above: above, below: below, breakable: false,
    fill: fill, stroke: (left: 2.2pt + bar), radius: (top-right: 2.5pt, bottom-right: 2.5pt),
    inset: (left: 11pt, right: 11pt, top: 8pt, bottom: 8pt),
    {
      set par(first-line-indent: 0em, leading: 0.86em, spacing: 0.7em, justify: false)
      set text(size: 9pt, fill: c_body)
      if title != none {
        block(below: 0.86em, text(font: f_sans, size: 10.5pt, fill: bar, weight: "bold", title))
      }
      body
    },
  )
}

// ── 7 · 配置项 / API 说明条目（轻量化顶细线，无厚重色块）──────────────────
#let spec_item(key, body, sig: none, above: 6pt, below: 6pt) = block(
  width: 100%, above: above, below: below, breakable: false,
  {
    set par(first-line-indent: 0em)
    line(length: 100%, stroke: 0.5pt + c_rule)
    v(6pt)
    grid(
      columns: (auto, 1fr), column-gutter: 12pt, align: (left + horizon, right + horizon),
      text(font: f_mono, size: 9pt, fill: c_accent, weight: "bold", key),
      if sig == none { [] } else { text(font: f_mono, size: 8pt, fill: c_muted, sig) },
    )
    v(4.5pt)
    block(width: 100%, {
      set par(first-line-indent: 0em, leading: 0.88em, spacing: 0.75em, justify: false)
      set text(size: 9.2pt, fill: c_body)
      body
    })
  },
)

// ── 8 · 数据表格（克制表头底色 + 细行线）──────────────────────────────────
#let doc_table(
  columns: auto,
  head: (),
  rows: (),
  note: none,
  col-align: auto,
  size: 8.8pt,
  above: 7pt,
  below: 8pt,
  caption: none,
  breakable: false,
) = block(
  width: 100%, above: above, below: below, breakable: breakable,
  {
    set par(first-line-indent: 0em, leading: 0.82em, spacing: 0.5em, justify: false)
    if caption != none {
      block(width: 100%, below: 6pt, sticky: true, text(font: f_sans, size: 8.6pt, fill: c_muted, weight: "bold", caption))
    }
    set text(size: size, fill: c_body)
    show raw.where(block: false): it => text(font: f_mono, size: size - 0.3pt, fill: c_ink, it.text)
    let body = ()
    for (i, r) in rows.enumerate() {
      for cell in r { body.push(cell) }
      if i < rows.len() - 1 { body.push(table.hline(stroke: 0.4pt + c_rule)) }
    }
    table(
      columns: columns,
      align: if col-align == auto { left } else { col-align },
      inset: (x: 7pt, y: 4.5pt),
      stroke: none,
      table.hline(stroke: 0.9pt + c_rule_dark),
      table.header(..head.map(h => table.cell(fill: c_surface, text(font: f_sans, size: size - 0.1pt, fill: c_ink, weight: "bold", h)))),
      table.hline(stroke: 0.6pt + c_rule_mid),
      ..body,
      table.hline(stroke: 0.9pt + c_rule_dark),
    )
    if note != none {
      v(4.5pt)
      text(size: size - 0.5pt, fill: c_muted, note)
    }
  },
)

// ── 9 · 编号步骤（序号圆点与 9.6pt 首行文字光学中心对齐）─────────────────────
//  首行基线位于格顶下 7.27pt，汉字光学中心在基线 −3.34pt；圆点中心 = 格顶 + 6.75pt − 2.82pt。
#let num_steps(items) = block(width: 100%, above: 6pt, below: 8pt, {
  set par(first-line-indent: 0em)
  grid(
    columns: (15pt, 1fr), row-gutter: 6.5pt, column-gutter: 7pt,
    align: (left + top, left + top),
    ..items.enumerate().map(p => (
      block(width: 13.5pt, height: 13.5pt, place(
        top + left, dy: -2.82pt,
        box(
          width: 13.5pt, height: 13.5pt, radius: 50%, fill: c_accent_bg,
          align(center + horizon, text(font: f_sans, size: 7.4pt, fill: c_accent, weight: "bold", str(p.at(0) + 1))),
        ),
      )),
      block({
        set par(first-line-indent: 0em, leading: 0.88em, justify: false)
        p.at(1)
      }),
    )).flatten(),
  )
})

// ── 10 · Q&A 排错条目（Q 徽标与问题首行文字光学中心对齐）─────────────────────
//  Q 徽标中心 = 格顶 + 6.40pt − 2.47pt，同样落在首行基线 −3.34pt 的光学中心。
#let qa_item(q, a) = block(
  width: 100%, above: 0pt, below: 7pt, breakable: false,
  {
    set par(first-line-indent: 0em)
    grid(
      columns: (18pt, 1fr), column-gutter: 7pt, row-gutter: 4.5pt,
      align: (left + top, left + top),
      block(width: 16pt, height: 12.8pt, place(
        top + left, dy: -2.47pt,
        box(
          width: 16pt, height: 12.8pt, radius: 2.5pt, fill: c_accent_bg,
          align(center + horizon, text(font: f_sans, size: 7.6pt, fill: c_accent, weight: "bold")[Q]),
        ),
      )),
      text(font: f_sans, size: 9.6pt, fill: c_ink, weight: "bold", q),
      [],
      block({
        set par(first-line-indent: 0em, leading: 0.88em, spacing: 0.65em, justify: false)
        set text(size: 9pt, fill: c_body)
        a
      }),
    )
    v(7pt)
    line(length: 100%, stroke: 0.45pt + c_rule)
  },
)

// ── 11 · 全文基础样式 ─────────────────────────────────────────────────────
#let manual_doc(body) = {
  set document(
    title: "浙江大学医学院博士学位论文模板使用手册",
    author: "浙江大学医学院博士学位论文模板",
    keywords: ("Typst", "学位论文", "模板", "使用手册", "浙江大学医学院"),
  )
  set page(
    paper: "a4",
    margin: (left: 2.5cm, right: 2.5cm, top: 2.5cm, bottom: 2.5cm),
    header: running_head,
    footer: running_foot,
    numbering: "1",
  )
  set text(font: f_body, size: 9.6pt, fill: c_body, lang: "zh", region: "cn")
  set par(
    leading: 0.86em,
    spacing: 1.0em,
    justify: false,
    first-line-indent: 0em,
  )
  set heading(numbering: "1.1.1")
  set list(spacing: 0.45em, indent: 1.2em, body-indent: 0.5em)
  set enum(spacing: 0.45em, indent: 1.2em, body-indent: 0.5em)

  // 行内代码：轻微底色 + 等宽，保持视觉克制
  show raw.where(block: false): it => box(
    fill: c_code_head,
    inset: (x: 3pt, y: 0.8pt),
    outset: (y: 0.4pt),
    radius: 2pt,
    text(font: f_mono, size: 8.6pt, fill: c_ink, it.text),
  )
  show link: set text(fill: c_accent)
  show ref: set text(fill: c_accent)

  // ── 标题层级（左对齐无缩进，明确字号与间距对比）──
  show heading.where(level: 1): it => block(
    above: 22pt, below: 10pt, width: 100%, sticky: true,
    {
      set par(first-line-indent: 0em)
      if it.numbering != none {
        context {
          let num = numbering("1", ..counter(heading).at(it.location()))
          text(font: f_sans, size: 8.5pt, fill: c_accent, weight: "bold", tracking: 0.08em)[第 #num 章]
        }
        v(3pt)
      }
      text(font: f_sans, size: 17.5pt, fill: c_ink, weight: "bold", it.body)
      v(7pt)
      line(length: 100%, stroke: 0.8pt + c_ink)
    },
  )
  show heading.where(level: 2): it => block(
    above: 15pt, below: 7.5pt, width: 100%, sticky: true,
    {
      set par(first-line-indent: 0em)
      if it.numbering != none {
        context text(font: f_sans, size: 11.8pt, fill: c_accent, weight: "bold",
          numbering(it.numbering, ..counter(heading).at(it.location())))
        h(0.55em)
      }
      text(font: f_sans, size: 11.8pt, fill: c_ink, weight: "bold", it.body)
    },
  )
  show heading.where(level: 3): it => block(
    above: 11pt, below: 5pt, width: 100%, sticky: true,
    {
      set par(first-line-indent: 0em)
      if it.numbering != none {
        context text(font: f_sans, size: 10.2pt, fill: c_muted, weight: "bold",
          numbering(it.numbering, ..counter(heading).at(it.location())))
        h(0.5em)
      }
      text(font: f_sans, size: 10.2pt, fill: c_ink, weight: "bold", it.body)
    },
  )

  body
}

// 目录页大标题（显式左对齐无缩进）
#let page_title(body) = block(
  width: 100%, above: 0pt, below: 18pt,
  {
    set par(first-line-indent: 0em)
    text(font: f_sans, size: 17pt, fill: c_ink, weight: "bold", tracking: 0.16em, body)
    v(7pt)
    line(length: 100%, stroke: 0.8pt + c_ink)
  },
)

// 双栏自动目录（纵深两级，可点击跳转）
#let toc_manual(depth: 2) = context {
  let hs = query(heading).filter(h => h.level <= depth)
  set par(first-line-indent: 0em, leading: 0.9em, justify: false)
  let entries(items) = {
    for (i, h) in items.enumerate() {
      let lvl = h.level
      let num = if h.numbering != none {
        numbering(h.numbering, ..counter(heading).at(h.location()))
      } else { [] }
      let pg = counter(page).at(h.location()).first()
      v(if lvl == 1 and i > 0 { 13pt } else if lvl == 2 { 2pt } else { 0pt })
      link(h.location(), grid(
        columns: (2.2em, 1fr, 2.2em),
        align: (left + horizon, left + horizon, right + horizon),
        column-gutter: 0pt,
        text(
          font: f_sans,
          size: if lvl == 1 { 9pt } else { 8.4pt },
          fill: if lvl == 1 { c_accent } else { c_faint },
          weight: if lvl == 1 { "bold" } else { "regular" },
          num,
        ),
        grid(
          columns: (auto, 1fr), column-gutter: 5pt,
          align: (left + horizon, left + horizon),
          text(
            font: f_sans,
            size: if lvl == 1 { 9.8pt } else { 8.9pt },
            fill: if lvl == 1 { c_ink } else { c_muted },
            weight: if lvl == 1 { "bold" } else { "regular" },
            h.body,
          ),
          text(fill: c_rule_mid, box(width: 100%, height: 1em, repeat(gap: 0.32em)[.])),
        ),
        text(
          font: f_sans,
          size: 8.6pt,
          fill: if lvl == 1 { c_ink } else { c_muted },
          weight: if lvl == 1 { "bold" } else { "regular" },
          str(pg),
        ),
      ))
    }
  }
  let n = hs.len()
  let cands = hs.enumerate().filter(p => p.at(1).level == 1 and p.at(0) > 0).map(p => p.at(0))
  let split = if cands.len() == 0 { n } else {
    cands.map(b => (calc.abs(b - n / 2), b)).sorted(key: p => p.at(0)).at(0).at(1)
  }
  grid(
    columns: (1fr, 1fr),
    column-gutter: 24pt,
    entries(hs.slice(0, split)),
    entries(hs.slice(split, n)),
  )
}
