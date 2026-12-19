// ═══════════════════════════════════════════════════════════════════════════
//  guide_theme.typ — 《浙大医学博士论文写作快速上手指南》横版主题
//  版式：16:9 横版（297 mm × 167 mm），纯 Typst 0.15 内置能力，零外部包。
//  依赖：仅本机字体 Microsoft YaHei / Noto Serif SC / Consolas，离线可编译。
// ═══════════════════════════════════════════════════════════════════════════

#let GW = 297mm
#let GH = 167mm

// ── 配色 ──────────────────────────────────────────────────────────────────
#let c_navy    = rgb("#0B2545")
#let c_navy2   = rgb("#164A7A")
#let c_ink     = rgb("#132238")
#let c_body    = rgb("#2B3A4F")
#let c_muted   = rgb("#5B6B80")
#let c_faint   = rgb("#8A99AC")
#let c_rule    = rgb("#D7DFEA")
#let c_bg      = rgb("#F6F8FB")
#let c_white   = rgb("#FFFFFF")
#let c_blue    = rgb("#0B5CAD")
#let c_blue2   = rgb("#1D7AD9")
#let c_blue_soft = rgb("#E8F1FB")
#let c_blue_tint = rgb("#F1F6FC")
#let c_crimson = rgb("#A51C30")
#let c_crimson_soft = rgb("#FBEDEF")
#let c_gold    = rgb("#A86A12")
#let c_gold_soft = rgb("#FFF6E6")
#let c_green   = rgb("#0F766E")
#let c_green_soft = rgb("#E6F4F1")
#let c_code_bg = rgb("#F4F7FA")
#let c_code_bd = rgb("#D6E0EC")

// ── 字体 ──────────────────────────────────────────────────────────────────
#let f_sans  = ("Microsoft YaHei", "Noto Sans SC")
#let f_serif = ("Noto Serif SC", "SimSun")
#let f_mono  = ("Consolas", "Cascadia Mono", "Microsoft YaHei")

// ── 小工具 ────────────────────────────────────────────────────────────────
#let page-no(n) = if n < 10 { "0" + str(n) } else { str(n) }

#let pill(body, fill: c_blue_soft, color: c_blue, size: 7.8pt) = box(
  fill: fill, radius: 2pt, inset: (x: 5pt, y: 2pt),
  text(font: f_sans, size: size, fill: color, weight: "bold", body),
)

#let card(title: none, body, fill: c_white, border: c_rule, inset: 8pt, radius: 3pt, title-color: c_blue) = block(
  width: 100%, fill: fill, stroke: 0.6pt + border, radius: radius, inset: inset,
  {
    set par(leading: 0.68em, spacing: 0.7em, first-line-indent: 0em, justify: false)
    if title != none {
      block(below: 4pt, grid(
        columns: (auto, 1fr), column-gutter: 5pt, align: (left + horizon, left + horizon),
        box(width: 2.6pt, height: 9.5pt, fill: title-color, radius: 1pt),
        text(font: f_sans, size: 10pt, fill: c_ink, weight: "bold", title),
      ))
    }
    body
  },
)

#let code(body, size: 8.2pt, above: 0pt, below: 0pt) = block(
  width: 100%, above: above, below: below, fill: c_code_bg,
  stroke: 0.55pt + c_code_bd, radius: 2.5pt,
  inset: (left: 8pt, right: 7pt, top: 5.5pt, bottom: 5.5pt), breakable: false,
  {
    set par(leading: 0.56em, spacing: 0.3em, first-line-indent: 0em, justify: false)
    set text(font: f_mono, size: size, fill: c_ink)
    show raw.where(block: true): set text(font: f_mono, size: size)
    body
  },
)

#let tip(body, title: none, kind: "blue") = {
  let fill = if kind == "warm" { c_gold_soft } else if kind == "green" { c_green_soft } else { c_blue_soft }
  let bar = if kind == "warm" { c_gold } else if kind == "green" { c_green } else { c_blue }
  block(
    width: 100%, fill: fill, stroke: (left: 2.4pt + bar), radius: 2pt,
    inset: (left: 8pt, right: 8pt, top: 5.5pt, bottom: 5.5pt),
    {
      set par(leading: 0.66em, spacing: 0.6em, first-line-indent: 0em, justify: false)
      set text(size: 8.8pt, fill: c_body)
      if title != none {
        block(below: 2.5pt, text(font: f_sans, size: 8.2pt, fill: bar, weight: "bold", title))
      }
      body
    },
  )
}

#let num-step(n, title, body, color: c_blue) = grid(
  columns: (16pt, 1fr), column-gutter: 7pt, align: (left + top, left + top),
  box(width: 15pt, height: 15pt, radius: 50%, fill: color, align(center + horizon, text(font: f_sans, size: 8.2pt, fill: c_white, weight: "bold", str(n)))),
  block({
    set par(leading: 0.66em, spacing: 0.55em, first-line-indent: 0em, justify: false)
    text(font: f_sans, size: 9.2pt, fill: c_ink, weight: "bold", title)
    if body != none { linebreak(); text(size: 8.8pt, fill: c_body, body) }
  }),
)

#let gtable(columns: auto, head: (), rows: (), align: auto, size: 8.6pt, row-lines: true) = {
  set text(font: f_sans, size: size, fill: c_body)
  set par(leading: 0.62em, spacing: 0.4em, first-line-indent: 0em, justify: false)
  show raw.where(block: false): it => text(font: f_mono, size: size - 0.4pt, fill: c_ink, it.text)
  let body = ()
  for r in rows {
    for cell in r { body.push(cell) }
    if row-lines { body.push(table.hline(stroke: 0.35pt + c_rule)) }
  }
  table(
    columns: columns, align: align, inset: (x: 5pt, y: 4pt), stroke: none,
    table.header(..head.map(h => table.cell(fill: c_blue_tint, text(font: f_sans, size: size - 0.2pt, fill: c_blue, weight: "bold", h)))),
    table.hline(stroke: 0.6pt + c_rule),
    ..body,
    table.hline(stroke: 0.6pt + c_rule),
  )
}

#let check-item(body, size: 8.8pt) = grid(
  columns: (10pt, 1fr), column-gutter: 5pt, align: (left + top, left + top),
  box(width: 8pt, height: 8pt, stroke: 0.8pt + c_blue, radius: 1.2pt, inset: 0pt),
  block({ set par(leading: 0.62em, first-line-indent: 0em, justify: false); text(size: size, fill: c_body, body) }),
)

// ── 内页版式 ──────────────────────────────────────────────────────────────
#let slide(n, sec, kicker, title, lead, body) = page(
  width: GW, height: GH, margin: 0pt, fill: c_bg, header: none, footer: none, numbering: none,
  {
    set text(font: f_sans, size: 9.4pt, fill: c_body, lang: "zh", region: "cn")
    set par(leading: 0.70em, spacing: 0.8em, justify: false, first-line-indent: 0em)
    show raw.where(block: false): it => box(
      fill: c_blue_tint, inset: (x: 2.6pt, y: 0.6pt), radius: 1.5pt,
      text(font: f_mono, size: 0.92em, fill: c_ink, it.text),
    )
    show link: set text(fill: c_blue)
    block(width: GW, height: GH, inset: (left: 12mm, right: 12mm, top: 7.5mm, bottom: 6mm), {
      block(width: 100%, height: 100%, grid(columns: (1fr,), rows: (auto, 1fr, auto), row-gutter: 0pt,
        // 页眉
        block(width: 100%, {
          grid(columns: (1fr, auto), align: (left, right),
            text(font: f_sans, size: 7.4pt, fill: c_blue, weight: "bold", tracking: 0.08em)[ZJU THESIS KIT · 快速上手],
            text(font: f_sans, size: 7.4pt, fill: c_muted, tracking: 0.04em)[#sec],
          )
          v(2pt)
          line(length: 100%, stroke: 0.6pt + c_rule)
        }),
        // 正文
        block(width: 100%, above: 4.2mm, below: 2.5mm, {
          text(font: f_sans, size: 7.8pt, fill: c_blue, weight: "bold", tracking: 0.06em, kicker)
          v(1.2mm)
          text(font: f_serif, size: 20.5pt, fill: c_ink, weight: "bold", title)
          v(1.6mm)
          text(font: f_sans, size: 9.2pt, fill: c_muted, lead)
          v(3.2mm)
          body
        }),
        // 页脚
        block(width: 100%, {
          line(length: 100%, stroke: 0.5pt + c_rule)
          v(2pt)
          grid(columns: (1fr, auto), align: (left, right),
            text(font: f_sans, size: 7.2pt, fill: c_faint)[浙大医学博士论文写作快速上手指南],
            text(font: f_sans, size: 7.6pt, fill: c_blue, weight: "bold")[#page-no(n) / 08],
          )
        }),
      ))
    })
  },
)
