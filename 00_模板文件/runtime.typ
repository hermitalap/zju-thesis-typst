// ============================================================================
// runtime.typ — 页眉 / 页脚 / 交叉引用渲染
// ----------------------------------------------------------------------------
// 页眉：正文起左「浙江大学博士学位论文」+ 右「章号 章标题」+ 0.6 pt 横线；
// 页脚：前置大写罗马数字、正文阿拉伯数字；双面模式外侧页码；
// 交叉引用：用 Typst 0.15 的 show ref 规则接管 @label 的显示，按 kind 独立
// 计数图/表/公式，并统一产出可点击的 /Link 注释。
// ============================================================================

#import "tokens.typ": ZJU
#import "state.typ": zju-bounds, zju-print-mode
#import "pageparts.typ": zju-page-label

// ── 页眉：正文起「浙江大学博士学位论文」+ 右侧「章号 章标题」+ 0.6 pt 横线 ──
// 页眉显式指定 font: ZJU.header-font（Times New Roman + SimSun），不继承正文仿宋。
// 双面模式下偶数页页眉改为论文题目。
#let zju-running-head(m) = context {
  let b = zju-bounds.get()
  let p = here().page()
  if p >= b.body {
    let inner = if zju-print-mode.get() and calc.even(p) {
      m.title_zh
    } else {
      let hs = query(heading).filter(h =>
        h.level == 1 and h.location().page() <= p and h.location().page() >= b.body
      )
      if hs.len() == 0 { return }
      let cur = hs.last()
      // 后置页（参考文献 / 附录 / 作者简历 / 后记）的一级标题不编号，页眉只放标题
      let num = if cur.numbering != none {
        numbering(cur.numbering, ..counter(heading).at(cur.location())) + h(0.45em)
      } else {
        []
      }
      [浙江大学博士学位论文] + h(1fr) + num + cur.body
    }
    block(
      width: 100%,
      above: 0pt,
      below: 0pt,
      inset: (bottom: 2pt),
      stroke: (bottom: ZJU.header-rule),
      text(size: ZJU.header-size, font: ZJU.header-font, inner),
    )
  }
}

// ── 页脚：前置页大写罗马数字、正文起阿拉伯数字 ──────────────────────────────
// 单面居中；双面改为外侧页码：奇数页靠右、偶数页靠左。
#let zju-page-footer = context {
  let b = zju-bounds.get()
  let p = here().page()
  if p >= b.roman {
    let label = text(size: ZJU.header-size, font: ZJU.header-font, zju-page-label(p, b))
    if zju-print-mode.get() {
      if calc.odd(p) { align(right, label) } else { align(left, label) }
    } else {
      align(center, label)
    }
  }
}

// ── 交叉引用：@label → 按 kind 独立编号的「图 1.1 / 表 2.1 / 式（1.1）」──
// Typst 0.15 的 @label 生成 ref 元素；show ref 规则可读取目标元素及其位置。
// 每条引用都包进 link(el.location())，生成 PDF /Link 注释（默认纯黑无下划线）。
#let zju-ref(it) = context {
  let el = it.element
  if el == none { return it }
  let dest = el.location()
  if el.func() == heading {
    let num = if el.numbering != none {
      numbering(el.numbering, ..counter(heading).at(el.location()))
    } else {
      []
    }
    return link(dest, num)
  }
  if el.func() == figure {
    let ch = counter(heading).at(el.location()).first()
    let kind = el.kind
    let peers = query(figure)
      .filter(f => f.caption != none and type(f.kind) == str and f.kind == kind)
      .filter(f => counter(heading).at(f.location()).first() == ch)
    let idx = peers.position(f => f.location() == el.location()) + 1
    let num = numbering("1.1", ch, idx)
    let sup = if kind == "zju-tbl" { [表] } else if kind == "zju-fig" { [图] } else { [] }
    return link(dest, if sup == [] { num } else { sup + h(0.22em) + num })
  }
  if el.func() == math.equation {
    let ch = counter(heading).at(el.location()).first()
    let idx = counter(math.equation).at(el.location()).first()
    let num = numbering("1.1", ch, idx)
    return link(dest, [式（] + num + [）])
  }
  it
}
