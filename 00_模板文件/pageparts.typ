// ============================================================================
// pageparts.typ — 页面零件与共享小工具
// ============================================================================

#import "tokens.typ": ZJU, ZJU-COVER-META
#import "state.typ": zju-print-mode

// 章 / 目录 / 图目录 / 表目录 / 参考文献 / 附录 / 简历 / 后记前的分页。
// 单面：弱分页；双面：强制奇数页起章，Typst 自动补出的偶数空白页由
// book.typ 的 pagebreak show 规则隐藏页眉页脚与页码（原生，无后处理）。
#let zju-chapter-break() = {
  context {
    if zju-print-mode.get() {
      pagebreak(to: "odd")
    } else {
      pagebreak(weak: true)
    }
  }
}

// 绝对物理页号 → 页面上的页码标签（前置大写罗马 / 正文阿拉伯）
#let zju-page-label(p, b) = if p >= b.body {
  [#(p - b.body + 1)]
} else if p >= b.roman {
  numbering("I", p - b.roman + 1)
} else {
  []
}

// 标题计数器 → 数字（1 / 1.1 / 1.1.1 / 1.1.1.1）
#let zju-numbering(..nums) = {
  let n = nums.pos()
  numbering(
    if n.len() == 1 { "1" } else if n.len() == 2 { "1.1" } else if n.len() == 3 { "1.1.1" } else { "1.1.1.1" },
    ..n,
  )
}

// 自适应缩字号：值过长时不越过下划线
#let zju-fit-size(value, size, avail) = context {
  let w = measure(text(font: ZJU.body-font, size: size, lang: "zh", region: "cn", value)).width
  if w <= avail {
    text(size: size, value)
  } else {
    text(size: size * (avail / w) * 0.99, value)
  }
}

// 中 / 英题名页通用「标签 + 下划线」行
#let zju-sign-row(label, size, label-w: 93pt, line-w: 169pt, gutter: 2pt) = grid(
  columns: (label-w, line-w),
  align: (right + horizon, center + horizon),
  column-gutter: gutter,
  text(size: size, label),
  block(
    width: line-w,
    height: 16pt,
    stroke: (bottom: 0.5pt),
    inset: (bottom: 2pt),
    [],
  ),
)

#let zju-en-sign-row(label, size: 13.9pt, label-w: 126.5pt, line-w: 180pt, gutter: 2pt) = grid(
  columns: (label-w, line-w),
  align: (right + horizon, center + horizon),
  column-gutter: gutter,
  text(size: size, label),
  block(width: line-w, height: 16pt, stroke: (bottom: 0.5pt), inset: (bottom: 2pt), []),
)

// 封面顶部四字段（分类号 / 单位代码 / 密级 / 学号）
#let zju-cover-top(
  label,
  value,
  x: 75pt,
  next-x: 127pt,
  row: 0,
  line-w: 62pt,
) = {
  let label-dy = if row == 0 { 95pt } else { 120pt }
  let line-dy = if row == 0 { 90pt } else { 115pt }
  place(left + top, dx: x, dy: label-dy, text(size: 12pt, label))
  place(
    left + top,
    dx: next-x,
    dy: line-dy,
    block(
      width: line-w,
      height: 15pt,
      stroke: (bottom: 0.5pt),
      inset: (bottom: 2pt),
      align(center + horizon, text(size: 12pt, value)),
    ),
  )
}

// 把标签字符串拆成字符并在字符间插入弹性空白，使其在 label-w 内两端对齐。
#let zju-cover-meta-label(label) = {
  let chars = str(label).clusters()
  let parts = (h(ZJU-COVER-META.inset),)
  for (i, c) in chars.enumerate() {
    parts.push([#c])
    if i < chars.len() - 1 { parts.push(h(1fr)) }
  }
  parts.push(h(ZJU-COVER-META.inset))
  box(width: ZJU-COVER-META.label-w, parts.join())
}

// 一行「标签 + 冒号 + 值」；值列自适应缩字号
#let zju-cover-meta-row(label, value) = grid(
  columns: (ZJU-COVER-META.label-w, ZJU-COVER-META.colon-w, ZJU-COVER-META.value-w),
  rows: (ZJU-COVER-META.size * 1.0,),
  align: (left + horizon, left + horizon, left + horizon),
  column-gutter: 0pt,
  text(size: ZJU-COVER-META.size, font: ("Times New Roman", "SimSun"), zju-cover-meta-label(label)),
  text(size: ZJU-COVER-META.size, font: ("Times New Roman", "SimSun"), [：]),
  box(
    width: ZJU-COVER-META.value-w,
    align(left + horizon, zju-fit-size(value, ZJU-COVER-META.size, ZJU-COVER-META.value-w)),
  ),
)

// 整栏：按 (标签, 值) 列表堆叠
#let zju-cover-meta-block(rows) = stack(
  spacing: ZJU-COVER-META.row-gap,
  ..rows.map(r => zju-cover-meta-row(r.at(0), r.at(1))),
)
