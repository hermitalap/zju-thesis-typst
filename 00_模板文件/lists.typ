// ============================================================================
// components/lists.typ — 目录 / 图目录 / 表目录
// ----------------------------------------------------------------------------
// DEC-06（26.12.09_04）：主目录收 H1/H2/H3 三级（H1 恒收；H2 仅 depth>=2；
// H3 仅 depth>=3；H4 及更深不收）。条目基线距 23 pt（验收 22–24 pt），
// 章行（H1）14 pt 加黑顶格 + 段前 0.5em（7 pt）；H2 12 pt 缩进 19.2 pt；
// H3 12 pt 缩进 38.4 pt；LOF/LOT 条目 12 pt、基线距同样 23 pt。章号无尾点。
// DEC-07（26.12.09_04）：三目录标题源码字符串保持「目录」「图目录」「表目录」，
// 禁止硬编码全角空格，字距由 zju-spaced-title() 的 h(1em) 排版实现。
// DEC-16（26.12.11_04）：条目改为三列网格（编号 / 正文 / 页码）。正文列在 1fr
// 内自由折行，折行行与正文首字左对齐（悬挂缩进）；点前导是行内
// box(width: 1fr) 重复点号，只填满「所在行」的剩余宽度——单行条目填满整行，
// 多行条目只填满末行；点前导始终止于页码列前 5 pt，页码列不随折行漂移。
// 样例文档用长题注验证折行（图目录/表目录多行条目）。
// ============================================================================

#import "tokens.typ": ZJU, ZJU-LIST
#import "bold.typ": zju-bold
#import "state.typ": zju-bounds, zju-toc-depth
#import "pageparts.typ": zju-page-label, zju-chapter-break

// 目录条目树：H1 恒收；H2/H3 按 zju-toc-depth（2 = 章 + 节，3 = 再收三级）收；
// 只收正文有编号章节下的子标题（前置/后置的二级标题不进目录）。
// 条目字段：head = 编号（前置/后置的一级标题无编号，为 none）；body = 标题正文；
// gap = 编号与正文的间距（none 表示按行字号取 0.5em，与旧版 h(0.5em) 一致）。
#let zju-toc-items(b) = {
  let hs = query(heading).filter(hd => hd.outlined and hd.location().page() >= b.roman)
  let depth = zju-toc-depth.get()
  let items = ()
  let in-chapter = false
  // 注意：循环变量不能叫 h，否则会遮蔽 Typst 的 h() 间距函数。
  for hd in hs {
    let p = hd.location().page()
    if hd.level == 1 {
      in-chapter = hd.numbering != none
      items.push((
        head: if hd.numbering == none {
          none
        } else {
          numbering(hd.numbering, ..counter(heading).at(hd.location()))
        },
        body: hd.body,
        gap: none,
        page: p,
        loc: hd.location(),
        indent: 0pt,
        level: 1,
      ))
    } else if hd.level <= depth and in-chapter and hd.numbering != none {
      items.push((
        head: numbering(hd.numbering, ..counter(heading).at(hd.location())),
        body: hd.body,
        gap: none,
        page: p,
        loc: hd.location(),
        indent: if hd.level == 2 { ZJU-LIST.indent-2 } else { ZJU-LIST.indent-3 },
        level: hd.level,
      ))
    }
  }
  items
}

// 图目录/表目录条目：head =「图/表」+ 编号（二字距由 h(0.25em) 实现），
// body = 题注正文（题注长时在正文列内折行），gap = 12 pt（原全角空格宽度）。
#let zju-float-items(b, kind, symbol) = {
  let fs = query(figure).filter(f => f.kind == kind and f.caption != none)
  let items = ()
  let seen = (:)
  for f in fs {
    let p = f.location().page()
    if p < b.body {
      continue
    }
    let ch = counter(heading).at(f.location()).first()
    let key = repr(ch)
    let idx = seen.at(key, default: 0) + 1
    seen.insert(key, idx)
    items.push((
      head: zju-bold(symbol) + h(0.25em) + numbering("1.1", ch, idx),
      body: f.caption.body,
      gap: 12pt,
      page: p,
      loc: f.location(),
      indent: 0pt,
      level: 2,
    ))
  }
  items
}

// 目录类标题：源码字符串逐字以 1em 间距排开（h() 不产生 PDF 文本字符，
// 文本层仍是连续汉字；字距只在版面上实现）。title-gap 由 ZJU-LIST 提供。
#let zju-spaced-title(s) = {
  let cs = s.clusters()
  let parts = ()
  for (i, c) in cs.enumerate() {
    parts.push(c)
    if i < cs.len() - 1 {
      parts.push(h(ZJU-LIST.title-gap))
    }
  }
  parts.join()
}

// 目录条目：三列网格（编号 auto + 正文 1fr + 页码 auto）。
// - 编号列 align top：多行条目里编号与正文首行同排；
// - 正文列、页码列 align bottom：页码与末行同基线；
// - 正文列内 box(width: 1fr) 的点前导只填充本行剩余宽度 ⇒ 多行条目只在末行带点；
// - 点前导固定 12 pt（章行 14 pt 也不放大），各级条目点号视觉一致；
// - 折行行从正文列左边缘起排 = 与首行正文左对齐（悬挂缩进）。
// DEC-13：整行（标题 + 点前导 + 页码）包进 link() 生成 PDF /Link 注释；
// 只加链接，grid 结构与字号/缩进/间距一律不动（measure 高度不变 → 基线距不漂移）。
// 目标用显式页目的地 (page, x, y) 而不是 link(位置)：Typst 会为标题额外登记
// 「命名目的地」（/Names/Dests），而 link(标题位置) 只写 /Dest 字符串名；
// PDFium（Chrome/Edge 内置阅读器）按 UTF-16 解释该名字，中文名匹配失败，
// 点击无反应。显式页目的地不经过名字表，所有阅读器都能直接跳转。
#let zju-list-grid(head, body, page-no, head-gap: 0.5em, indent: 0pt, size: 12pt, bold: false) = grid(
  columns: (auto, 1fr),
  column-gutter: head-gap,
  align: (left + top, left + bottom),
  box(text(size: size, {
    let head-text = if head == none { h(indent) } else { h(indent) + head }
    if bold { zju-bold(head-text) } else { head-text }
  })),
  block(width: 100%)[
    #text(size: size, if bold { zju-bold(body) } else { body })
    #h(0.3em)
    #box(width: 1fr, text(size: 12pt, repeat([.], gap: 0.22em)))
    #h(0.3em)
    #text(size: size, page-no)
  ],
)

#let zju-list-row(dest, body) = link(dest, body)

// 目录正文。基线距 23 pt 的精确做法：stack(spacing: 0pt) 里每条目前插入
// v(entry-baseline - 单行行盒高度)，行盒按该行字号实测（12 pt → 8.2 pt，
// 14 pt → 9.57 pt），故 14 pt 章行与 12 pt 节行混排也是同一基线步长 23.00。
// 不能 measure() 整个折行条目：无界宽度下 1fr 列量不出真实折行高度，v() 会
// 得到极小（负）间距、条目互相压叠；折行条目由自身行高占位，v() 只补足
// 「末行行盒 → 下一条目」的固定间距，与单行条目视觉一致。
// 章行（H1）再额外插一个 chapter-before（= 0.5em × 14 pt）段前留白。
// 注意：measure() 只量不含链接的 zju-list-grid；链接目的地由 loc.position() 算出。
// 若把 link 一起放进 measure，目录自身高度会反过来影响 position，触发
// Typst「measured element did not stabilize」不收敛警告。
#let zju-list-body(items, b, size: 12pt, bold: false) = context {
  let parts = ()
  // 上一行的单行行盒高度：间距按「上一行」字号补足，14 pt 章行与 12 pt 节行
  // 交替时步长才是恒定的 23 pt（若按当前行量，章行→节行会多出 2 pt）。
  let prev-h = 0pt
  for (i, it) in items.enumerate() {
    let loc = it.loc
    let row-size = if it.level == 1 {
      ZJU-LIST.toc1-size
    } else if it.level == 3 {
      ZJU-LIST.toc3-size
    } else {
      size
    }
    let head-gap = if it.head == none {
      0pt
    } else if it.gap == none {
      0.5 * row-size
    } else {
      it.gap
    }
    let plain = zju-list-grid(
      it.head,
      it.body,
      zju-page-label(it.page, b),
      head-gap: head-gap,
      indent: it.indent,
      size: row-size,
      bold: if it.level == 1 { true } else { bold },
    )
    let row = zju-list-row((page: loc.page(), x: loc.position().x, y: loc.position().y), plain)
    if i > 0 {
      parts.push(v(ZJU-LIST.entry-baseline - prev-h))
      if it.level == 1 {
        parts.push(v(ZJU-LIST.chapter-before))
      }
    }
    parts.push(row)
    prev-h = measure(text(size: row-size, [字])).height
  }
  stack(dir: ttb, spacing: 0pt, ..parts)
}

// 三目录标题走一级「无编号」标题：字号 18 pt、居中、仿宋描边加黑（book.typ 的
// show heading 规则统一处理前置/后置一级标题版式）。这里只把标题字号令牌
// 显式套在正文上，保证 ZJU-LIST.title-size 是唯一数值入口。
#let zju-list-heading(body) = heading(
  level: 1,
  numbering: none,
  outlined: false,
  text(size: ZJU-LIST.title-size, body),
)

#let zju-toc() = context {
  let b = zju-bounds.get()
  zju-list-body(zju-toc-items(b), b, size: ZJU-LIST.toc2-size)
}

#let zju-lof() = context {
  let b = zju-bounds.get()
  zju-list-body(zju-float-items(b, "zju-fig", [图]), b, size: ZJU-LIST.float-size)
}

#let zju-lot() = context {
  let b = zju-bounds.get()
  zju-list-body(zju-float-items(b, "zju-tbl", [表]), b, size: ZJU-LIST.float-size)
}

// 目录三件套（在 04_ABSTRACT.typ 末尾显式调用 #zju-lists() 插入）
// 三个标题各自另起一页；打印模式下由 zju-chapter-break() 强制奇数页起。
// DEC-07：标题字符串必须是干净的「目录」「图目录」「表目录」三个字，
// 字距由 zju-spaced-title() 逐字插入 h(1em) 实现。
#let zju-lists() = {
  zju-chapter-break()
  zju-list-heading(zju-spaced-title("目录"))
  v(6pt)
  zju-toc()
  zju-chapter-break()
  zju-list-heading(zju-spaced-title("图目录"))
  v(6pt)
  zju-lof()
  zju-chapter-break()
  zju-list-heading(zju-spaced-title("表目录"))
  v(6pt)
  zju-lot()
}
