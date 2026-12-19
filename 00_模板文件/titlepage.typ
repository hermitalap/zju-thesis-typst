// ============================================================================
// components/titlepage.typ — 中文/英文题名页
// ----------------------------------------------------------------------------
// A4、margin 0、绝对定位；题目不加下划线（仅保留居中排版）。
// R5C：题名区按「实测文本块高度 + 校徽净空」流式排版——题名顶端/块宽/校徽位置
// 沿用定稿版式，题名字号随实际行数逐级下调（16pt → 9pt，0.5pt 一档），保证题名
// 墨迹底缘与校徽顶缘之间始终留有正净空；到下限仍放不下时 panic 给出明确提示，
// 绝不静默截断、绝不压字。
// ============================================================================

#import "tokens.typ": ZJU
#import "bold.typ": has-cjk, zju-bold
#import "pageparts.typ": zju-en-sign-row, zju-fit-size, zju-sign-row

// ---------------------------------------------------------------------------
// R5C 题名流式排版工具
// ---------------------------------------------------------------------------
// 定稿版式把题名当成 1–2 行：题名块顶端 89pt、块宽 376pt、校徽顶缘 140/150pt。
// 195 字符英文题名实测 4 行（16pt 时块高 73.6pt），墨迹底缘会压到校徽上。
// 这里改为按实测文本块高度排布：顶端/块宽/校徽位置均沿用定稿值，只让字号从设计
// 字号 16pt 逐档下调，保证「题名墨迹底缘 ≤ 校徽顶缘 − 净空」。
#let zju-tp = (
  title-top: 89pt,      // 题名块顶端（定稿）
  width: 376pt,         // 题名块宽（定稿）
  dx: 110pt,            // 题名块左缘（定稿，视觉居中）
  emblem-zh: 140pt,     // 中文页校徽顶缘（定稿）
  emblem-en: 150pt,     // 英文页校徽顶缘（定稿）
  clearance: 8pt,       // 题名墨迹底缘 → 校徽顶缘的最小净空
  ink-ratio: 0.28,      // 行盒底缘 → 墨迹底缘的经验余量（PyMuPDF 实测 0.14–0.25em）
  ink-abs: 0.5pt,
  max-size: 16pt,       // 设计字号（定稿）
  min-size: 9pt,        // 下限：再小已不适合学位论文题名
  step: 0.5pt,
)

// 可选字段防御读取：键缺失或值为 none 时回退 default。
// 与构建层 write_meta_typ 的默认值合并互为双保险（旧版 meta.typ 缺新字段时不炸）。
#let zju-meta-field(m, key, default: "") = {
  let v = m.at(key, default: default)
  if v == none { default } else { v }
}

// 字号阶梯：16pt → 9pt，每 0.5pt 一档
#let zju-tp-ladder() = {
  let sizes = ()
  let i = 0
  while zju-tp.max-size - zju-tp.step * i >= zju-tp.min-size {
    sizes.push(zju-tp.max-size - zju-tp.step * i)
    i += 1
  }
  sizes
}

// 题名块：测量与渲染共用的唯一构造入口（首行缩进 0、居中、不两端对齐）
#let zju-tp-box(title, size, weight: "regular", fakebold: false) = block(
  width: zju-tp.width,
  {
    set par(leading: 0.65em, first-line-indent: 0pt, justify: false)
    align(center + horizon, text(
      size: size,
      weight: weight,
      if fakebold { zju-bold(title) } else { title },
    ))
  },
)

// 按「不压校徽、不超块宽」选出最大字号并返回排好的题名块；放不下时明确报错。
// 返回值是 context 内容，调用方直接交给 place(...) 即可（place 会在布局时求值）。
#let zju-tp-title(title, ceiling, weight: "regular", fakebold: false) = context {
  let title = str(title)
  let max-ink = ceiling - zju-tp.title-top - zju-tp.clearance
  // 题名墨迹高度 = 文本块实测高度 + 行盒底缘到字形墨迹底缘的修正量
  let ink-height(size) = (
    measure(zju-tp-box(title, size, weight: weight, fakebold: fakebold)).height
      + size * zju-tp.ink-ratio
      + zju-tp.ink-abs
  )
  // 最宽不可断片段宽度：CJK 可逐字断行故跳过；空白隔开的长英文单词必须 ≤ 块宽。
  let widest-token(size) = {
    let widest = 0pt
    for token in title.split(regex("\s+")) {
      if token == "" or has-cjk(token) { continue }
      let w = measure(text(
        size: size,
        weight: weight,
        if fakebold { zju-bold(token) } else { token },
      )).width
      if w > widest { widest = w }
    }
    widest
  }
  let chosen = none
  let blocked-by = "行数过多"
  for size in zju-tp-ladder() {
    let widest = widest-token(size)
    if widest > zju-tp.width {
      blocked-by = "最长不可断片段实测 " + repr(widest) + "，超过题名块宽"
      continue
    }
    let ink = ink-height(size)
    if ink <= max-ink {
      chosen = size
      break
    }
  }
  if chosen == none {
    panic(
      "题名页排版失败：题名缩到最小字号 " + repr(zju-tp.min-size)
        + " 仍放不下（" + blocked-by + "）。\n"
        + "题名（" + str(title.len()) + " 字符）：" + title + "\n"
        + "题名区：顶端 " + repr(zju-tp.title-top) + "、块宽 " + repr(zju-tp.width)
        + "；校徽顶缘 " + repr(ceiling) + "；要求净空 ≥ " + repr(zju-tp.clearance)
        + "，题名墨迹高度上限 " + repr(max-ink) + "。\n"
        + "请按学校手册缩短题名（中文 ≤ 35 字、英文 ≤ 200 字符），"
        + "或改用副题名/缩写；不要用压字或改页边距绕过。",
    )
  }
  zju-tp-box(title, chosen, weight: weight, fakebold: fakebold)
}

// ---------------------------------------------------------------------------
// 中文题名页
// ---------------------------------------------------------------------------
#let zju-title-page-zh(m) = page(
  paper: "a4",
  margin: 0pt,
  header: none,
  footer: none,
  numbering: none,
  [
    #set text(font: ("Times New Roman", "SimSun"), size: 12pt, lang: "zh")

    // 论文题目（设计字号 16 pt 加黑，无下划线）
    // 顶端/块宽/居中位置沿用定稿版式；字号由 zju-tp-title 按实测行数决定，
    // 保证题名墨迹底缘与校徽（顶缘 140pt）之间始终留有净空（R5C）。
    #place(left + top, dx: zju-tp.dx, dy: zju-tp.title-top, zju-tp-title(
      zju-meta-field(m, "title_zh"),
      zju-tp.emblem-zh,
      fakebold: true,
    ))

    // 校徽：加大到 2.5 cm，并让上下留白近似对称（题名页顶部 → 校徽 160 →
    // 签名区 252），避免原来 2.15 cm 时挤住签名行。
    #place(center + top, dy: 140pt, image(
      ZJU.asset-dir + "/zju-emblem.svg",
      width: 2.5cm,
    ))

    // 签名（两行间距加大到 38 pt，给手写签名留出空间）
    // 标签盒宽必须 ≥ 悬挂标点后的实测宽度（15pt × 6 字 + 冒号 ≈ 98.15pt），
    // 留 1.85pt 余量；dx 反推保证墨迹起点 159.9pt。
    // 横线右缘与评阅人/委员列对齐（490.7pt），避免前两条只有 169pt、
    // 右缘比其余短一截（Gate B M7）。左缘无法左移：标签墨迹右缘实测 265.6pt，
    // 横线起点必须在其右侧。
    #place(left + top, dx: 105pt, dy: 252pt, zju-sign-row(
      [论文作者签名：],
      15pt,
      label-w: 100pt,
      line-w: 205pt,
      gutter: 9.05pt,
    ))
    #place(left + top, dx: 105pt, dy: 290pt, zju-sign-row(
      [指导教师签名：],
      15pt,
      label-w: 100pt,
      line-w: 205pt,
      gutter: 9.05pt,
    ))

    // 评阅人
    // 评阅人（行间距 14pt = 原 8.7pt + 5pt，26.12.11 用户要求）
    #place(left + top, dx: 105.55pt, dy: 340.7pt, stack(
      spacing: 14pt,
      zju-sign-row(
        [论文评阅人1：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
      zju-sign-row(
        [评阅人2：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
      zju-sign-row(
        [评阅人3：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
      zju-sign-row(
        [评阅人4：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
      zju-sign-row(
        [评阅人5：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
    ))

    // 答辩委员会主席与委员
    // 「答辩委员会主席：」8 字全角 ≈ 111.2pt，悬挂后实测 104.25pt；label-w 101.15 会折行，
    // 故取 106pt + gutter 8pt，dx 反推使标签右缘 209pt、下划线起点 217pt 不变。
    // 行间距 14pt = 原 8.85pt + 5pt；栈起点下移 5pt，使主席→委员1 的间距
    // 同样 +5pt（否则只有委员之间变宽）。答辩日期随之下移 5pt 保持空隙。
    #place(left + top, dx: 103.0pt, dy: 514pt, zju-sign-row(
      [答辩委员会主席：],
      14pt,
      label-w: 106pt,
      line-w: 200pt,
      gutter: 8pt,
    ))
    #place(left + top, dx: 105.55pt, dy: 544pt, stack(
      spacing: 14pt,
      zju-sign-row(
        [委员1：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
      zju-sign-row(
        [委员2：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
      zju-sign-row(
        [委员3：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
      zju-sign-row(
        [委员4：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
      zju-sign-row(
        [委员5：],
        14pt,
        label-w: 100pt,
        line-w: 200pt,
        gutter: 11.15pt,
      ),
    ))

    // 答辩日期（整行水平居中：标签墨迹 69.5 pt + 间隙 14.4 pt + 下划线 78 pt）
    #place(center + top, dy: 720pt, grid(
      columns: (auto, 78pt),
      align: (left + horizon, center + horizon),
      column-gutter: 14.4pt,
      text(size: 14pt, [答辩日期：]),
      block(
        width: 78pt,
        height: 16pt,
        stroke: (bottom: 0.5pt),
        inset: (bottom: 2pt),
        align(center + horizon, zju-fit-size(
          zju-meta-field(m, "defense_date_zh"),
          14pt,
          78pt,
        )),
      ),
    ))
  ],
)

// ---------------------------------------------------------------------------
// 英文题名页
// ---------------------------------------------------------------------------
#let zju-title-page-en(m) = page(
  paper: "a4",
  margin: 0pt,
  header: none,
  footer: none,
  numbering: none,
  [
    #set text(font: ("Times New Roman", "SimSun"), size: 12pt, lang: "zh")

    // Thesis title（设计字号 16 pt 加粗，无下划线）
    // 同中文页：顶端/块宽/居中位置沿用定稿版式，字号按实测行数决定，
    // 保证与校徽（顶缘 150pt）之间的净空（R5C：195 字符题名不再压校徽）。
    #place(left + top, dx: zju-tp.dx, dy: zju-tp.title-top, zju-tp-title(
      zju-meta-field(m, "title_en"),
      zju-tp.emblem-en,
      weight: "bold",
    ))

    // Emblem：2.5 cm，上下留白与中文题名页一致
    #place(center + top, dy: 150pt, image(
      ZJU.asset-dir + "/zju-emblem.svg",
      width: 2.5cm,
    ))

    // Signatures（两行间距 38 pt；字号取 SSOT title_page_signatures.size_pt = 15，
    // 中英题名页一致；label-w 按 15/14 等比放大，下划线起点维持 266 pt）
    #place(left + top, dx: 95pt, dy: 252pt, zju-en-sign-row(
      [Author's signature:],
      size: 15pt,
      label-w: 137.0pt,
      line-w: 190pt,
      gutter: 12.9pt,
    ))
    #place(left + top, dx: 80pt, dy: 290pt, zju-en-sign-row(
      [Supervisor's signature:],
      size: 15pt,
      label-w: 162.2pt,
      line-w: 190pt,
      gutter: 1.2pt,
    ))

    // Reviewers
    // Reviewers（行间距 14pt = 原 8.5pt + 5pt）
    #place(left + top, dx: 110pt, dy: 336.2pt, stack(
      spacing: 14pt,
      zju-en-sign-row(
        [Thesis reviewer 1:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
      zju-en-sign-row(
        [Thesis reviewer 2:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
      zju-en-sign-row(
        [Thesis reviewer 3:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
      zju-en-sign-row(
        [Thesis reviewer 4:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
      zju-en-sign-row(
        [Thesis reviewer 5:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
    ))

    // Chair + committee
    #place(left + top, dx: 110pt, dy: 504.4pt, zju-en-sign-row(
      [Chair:],
      label-w: 120.5pt,
      line-w: 200pt,
      gutter: 3.5pt,
    ))
    #place(left + top, dx: 96pt, dy: 528pt)[#text(
      size: 12pt,
    )[(Committee of oral defence)]]
    #place(left + top, dx: 110pt, dy: 541.8pt, stack(
      spacing: 14.0pt,
      zju-en-sign-row(
        [Committeeman 1:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
      zju-en-sign-row(
        [Committeeman 2:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
      zju-en-sign-row(
        [Committeeman 3:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
      zju-en-sign-row(
        [Committeeman 4:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
      zju-en-sign-row(
        [Committeeman 5:],
        label-w: 120.5pt,
        line-w: 200pt,
        gutter: 3.5pt,
      ),
    ))

    // Date of oral defence（整行水平居中）
    #place(center + top, dy: 720pt, grid(
      columns: (auto, 66pt),
      align: (left + horizon, center + horizon),
      column-gutter: 0.7pt,
      text(size: 14pt, [Date of oral defence:]),
      block(
        width: 66pt,
        height: 16pt,
        stroke: (bottom: 0.5pt),
        inset: (bottom: 2pt),
        align(center + horizon, zju-fit-size(
          zju-meta-field(m, "defense_date_en"),
          14pt,
          60pt,
        )),
      ),
    ))
  ],
)
