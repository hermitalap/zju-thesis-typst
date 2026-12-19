// ============================================================================
// book.typ — 整书装配 zju-thesis（唯一允许顶层 set/show 的模块）
// ----------------------------------------------------------------------------
// 用法（01_写作区/main.typ）：
//   #import "../00_模板文件/lib.typ": *
//   #import "01_前置/00_论文信息.typ": thesis-info
//   #show: zju-thesis.with(thesis-info)
//   #include "01_前置/01_独创性声明.typ"
//   ...
// 装配顺序：封面 → 中文题名页 → 英文题名页 → 正文（含前置/后置）。
// ============================================================================

#import "tokens.typ": ZJU, ZJU-TBL, ZJU-MARGINS
#import "bold.typ": zju-bold, zju-has-cjk
#import "state.typ": zju-bounds, zju-print-mode, zju-toc-depth
#import "pageparts.typ": zju-numbering
#import "cover.typ": zju-cover
#import "titlepage.typ": zju-title-page-en, zju-title-page-zh
#import "runtime.typ": zju-page-footer, zju-running-head, zju-ref
#import "components.typ": zju-caption
#import "bibliography.typ": zju-bib-seen

#let zju-thesis(info, doc) = {
  let m = (title_zh: "", author_zh: "") + info.at("thesis", default: (:))
  let opts = info.at("options", default: (:))
  let print-mode = opts.at("print_mode", default: false)
  let toc-depth = opts.at("toc_depth", default: 3)
  let preset-name = opts.at("margin_preset", default: "official_doc")
  let preset = ZJU-MARGINS.at(preset-name, default: ZJU-MARGINS.official_doc)
  let margins = (
    top: preset.top * 1cm,
    bottom: preset.bottom * 1cm,
    left: preset.left * 1cm,
    right: preset.right * 1cm,
    header: preset.header * 1cm,
    footer: preset.footer * 1cm,
  )
  let gutter = opts.at("binding_gutter_mm", default: 5) * 1mm
  let m = m + (margins: margins, gutter: gutter, print_mode: print-mode, toc_depth: toc-depth)

  set document(title: m.title_zh, author: m.author_zh)
  zju-print-mode.update(print-mode)

  // ── 1. 封面与两页题名页（绝对定位，页边距 0）──────────────────────────────
  zju-cover(m)
  zju-title-page-zh(m)
  zju-title-page-en(m)

  // ── 2. 正文页面与文字 ────────────────────────────────────────────────────
  // 页眉/页脚锚点按学校官方模板的物理位置反算（Typst 0.15.1 实测标定）。
  let zju-header-ascent = calc.max(
    (68.64pt - (m.margins.header + 1.26pt)) / 0.9088,
    0pt,
  )
  let zju-footer-descent = calc.max(842pt - m.margins.footer - 787.58pt, 0pt)
  set page(
    paper: "a4",
    margin: if m.print_mode {
      (
        top: m.margins.top,
        bottom: m.margins.bottom,
        inside: m.margins.left + m.gutter,
        outside: m.margins.right,
      )
    } else {
      (
        top: m.margins.top,
        bottom: m.margins.bottom,
        left: m.margins.left,
        right: m.margins.right,
      )
    },
    binding: if m.print_mode { left } else { auto },
    header: zju-running-head(m),
    footer: zju-page-footer,
    header-ascent: zju-header-ascent,
    footer-descent: zju-footer-descent,
    numbering: none,
  )
  zju-toc-depth.update(toc-depth)
  set text(font: ZJU.body-font, size: ZJU.body-size, lang: "zh", region: "cn")
  set par(
    leading: ZJU.leading,
    spacing: ZJU.leading,
    first-line-indent: (amount: ZJU.indent, all: true),
    justify: true,
  )
  set heading(numbering: "1.1.1.1")
  set figure(numbering: n => context numbering("1.1", counter(heading).get().first(), n))
  set math.equation(numbering: n => context numbering("(1.1)", counter(heading).get().first(), n))

  // ── 3. 行内加粗：CJK 用描边，西文保留真实 bold ───────────────────────────
  show strong: it => {
    if zju-has-cjk(it.body) { zju-bold(it.body) } else { it }
  }

  // ── 4. 标题 ──────────────────────────────────────────────────────────────
  // 行高补偿：show 规则用 block 包住标题文本时，block 只统计字面外框，
  // 每侧补 (1.948 - 0.684) × size ≈ 1.264 × size 才能得到正常行距。
  let zju-hc(s) = s * 1.264
  let zju-h-above = 12pt
  let zju-h-below = 6pt

  show heading: it => {
    if it.level == 1 {
      if it.numbering != none {
        // 章首重置图、表、公式计数器（按 kind 独立计数）
        counter(figure.where(kind: "zju-fig")).update(0)
        counter(figure.where(kind: "zju-tbl")).update(0)
        counter(math.equation).update(0)
        let num = context numbering(it.numbering, ..counter(heading).get())
        block(
          above: zju-h-above + zju-hc(ZJU.h1-size),
          below: zju-h-below + zju-hc(ZJU.h1-size),
          text(size: ZJU.h1-size, zju-bold(num + h(0.5em) + it.body)),
        )
      } else {
        // 前置/后置的一级标题（声明、前言、摘要、目录、参考文献、附录……）
        // 居中排 18 pt；显式 width: 100% 保证居中相对整行生效。
        block(
          width: 100%,
          above: zju-h-above + zju-hc(ZJU.front-title-size),
          below: zju-h-below + zju-hc(ZJU.front-title-size),
          align(center, text(size: ZJU.front-title-size, zju-bold(it.body))),
        )
      }
    } else if it.level == 2 {
      if it.numbering != none {
        let num = context numbering(it.numbering, ..counter(heading).get())
        block(
          above: zju-h-above + zju-hc(ZJU.h2-size),
          below: zju-h-below + zju-hc(ZJU.h2-size),
          text(size: ZJU.h2-size, zju-bold(num + h(0.5em) + it.body)),
        )
      } else if repr(it.body).contains("版权使用授权书") {
        // 独创性声明与版权使用授权书是两页同级标题，字号一致；整块下移 auth-offset。
        block(
          width: 100%,
          above: zju-h-above + zju-hc(ZJU.front-title-size) + ZJU.auth-offset,
          below: zju-h-below + zju-hc(ZJU.front-title-size),
          align(center, text(size: ZJU.front-title-size, zju-bold(it.body))),
        )
      } else {
        block(
          above: zju-h-above + zju-hc(ZJU.h2-size),
          below: zju-h-below + zju-hc(ZJU.h2-size),
          text(size: ZJU.h2-size, zju-bold(it.body)),
        )
      }
    } else if it.level == 3 {
      if it.numbering != none {
        let num = context numbering(it.numbering, ..counter(heading).get())
        block(
          above: zju-h-above + zju-hc(ZJU.h3-size),
          below: zju-h-below + zju-hc(ZJU.h3-size),
          text(size: ZJU.h3-size, zju-bold(num + h(0.5em) + it.body)),
        )
      } else {
        block(
          above: zju-h-above + zju-hc(ZJU.h3-size),
          below: zju-h-below + zju-hc(ZJU.h3-size),
          text(size: ZJU.h3-size, zju-bold(it.body)),
        )
      }
    } else {
      if it.numbering != none {
        let num = context numbering(it.numbering, ..counter(heading).get())
        block(
          above: 6pt + zju-hc(ZJU.body-size),
          below: zju-hc(ZJU.body-size),
          text(size: ZJU.body-size, zju-bold(num + h(0.5em) + it.body)),
        )
      } else {
        block(
          above: 6pt + zju-hc(ZJU.body-size),
          below: zju-hc(ZJU.body-size),
          text(size: ZJU.body-size, zju-bold(it.body)),
        )
      }
    }
  }

  // ── 5. 图与表：题注 + 三线表外壳 ─────────────────────────────────────────
  // 表：题注在上、表体在下；长表题注 sticky 防孤立，表体自身可跨页。
  show figure.where(kind: "zju-tbl"): it => context {
    let ch = counter(heading).get().first()
    let idx = counter(figure.where(kind: "zju-tbl")).get().first()
    let num = numbering("1.1", ch, idx)
    let cap-body = if it.caption == none { [] } else { it.caption.body }
    let brk = type(it.body) == content and it.body.func() == block and it.body.fields().at("breakable", default: false)
    block(above: 0pt, below: 12pt, width: 100%, breakable: brk, {
      block(above: 12pt, below: 0pt, sticky: true, width: 100%, align(center, zju-caption([表], num, cap-body)))
      v(ZJU-TBL.caption-above)
      it.body
    })
  }
  // 让 figure 自身的块可断开，长表才能跨页续排（短表由内层 block 保持完整）。
  show figure.where(kind: "zju-tbl"): set block(breakable: true)

  // 图：图在上、题注在下。
  show figure.where(kind: "zju-fig"): it => context {
    let ch = counter(heading).get().first()
    let idx = counter(figure.where(kind: "zju-fig")).get().first()
    let num = numbering("1.1", ch, idx)
    let cap-body = if it.caption == none { [] } else { it.caption.body }
    block(above: 10pt, below: 12pt, breakable: false, width: 100%, {
      align(center, it.body)
      v(6pt)
      align(center, zju-caption([图], num, cap-body))
    })
  }

  // ── 6. 交叉引用与文献引用 ─────────────────────────────────────────────────
  show ref: zju-ref
  show cite: it => super(it)
  // 参考文献：五号（10.5 pt）、悬挂缩进 2 字、行距 1.1em、左对齐。
  // 条目内容的双语规范化（中英混排的 et al. / 半角标点 / 英文版次 / 等前空格）
  // 由 bibliography.typ 的 `show grid.cell.where(x: 1)` 在 zju-bibliography
  // 的作用域内完成；本规则只负责条目版式，不读取或改写任何文献文本。
  show bibliography: it => {
    set text(size: 10.5pt)
    set par(leading: 1.1em, first-line-indent: 0pt, hanging-indent: 2em, justify: false, spacing: 14.4pt)
    it
  }

  // ── 7. 行间公式上下留白 ───────────────────────────────────────────────────
  show math.equation.where(block: true): it => block(
    above: 6pt,
    below: 6pt,
    inset: (top: 9pt, bottom: 9pt),
    it,
  )

  // ── 8. 脚注区与页码的净空 ─────────────────────────────────────────────────
  set footnote.entry(clearance: 5pt)
  show footnote.entry: it => block(inset: (bottom: 7pt), it)

  // ── 9. 双面印刷：pagebreak(to: odd/even) 自动补出的空白页不印页眉页脚 ─────
  // 纯 Typst 原生 show 规则，无需任何 PDF 后处理。
  show selector.or(pagebreak.where(to: "odd"), pagebreak.where(to: "even")): set page(header: none, footer: none)
  show selector.or(pagebreak.where(to: "odd"), pagebreak.where(to: "even")): set page(numbering: none)

  // ── 10. 分页区间：roman（声明后首个一级标题）与 body（首个编号章）──────────
  context {
    let hs = query(heading)
    let l1 = hs.filter(h => h.level == 1)
    let decl = l1.find(h => repr(h.body).contains("独创性声明"))
    let decl-page = if decl == none { 0 } else { decl.location().page() }
    let after = l1
      .filter(h => h.location().page() > decl-page)
      .map(h => h.location().page())
    let roman = if after.len() > 0 { after.first() } else { 1 }
    let body-hs = l1
      .filter(h => h.numbering != none)
      .map(h => h.location().page())
    let body = if body-hs.len() > 0 { body-hs.first() } else { roman }
    zju-bounds.update((roman: roman, body: body))
  }

  doc

  // ── 11. 页数事实：供 `typst query` 读取主论文实际总页数（书脊自动测宽）────
  context [#metadata(counter(page).final().first()) <zju-pages>]

  // ── 12. 双语参考文献布局守卫（bibliography.typ）────────────────────────────
  // Typst 0.15.1 的 bibliography 把每条文献排成两列 grid，条目级规则挂在
  // x=1 的正文单元格上。若未来引擎改动布局导致规则不再命中，这里在编译期
  // 显式失败，而不是静默回退到未规范化的中文 locale 文本。
  context {
    let cites = query(cite).len()
    let seen = zju-bib-seen.final()
    assert(cites == 0 or seen >= 1, message: "zju-bibliography: 文献条目规范化未生效（Typst bibliography 布局可能已变更，请核对 00_模板文件/bibliography.typ）")
  }
}
