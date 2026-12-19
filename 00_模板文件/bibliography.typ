// ============================================================================
// bibliography.typ — 参考文献条目级双语规范化（纯 Typst，零外部依赖）
// ----------------------------------------------------------------------------
// 背景：Typst 0.15.1 内置的 CSL 引擎按整篇文档的 `lang` 统一选术语，不在 CSL
// 层支持逐条按语言切换（CSL-M 的 `<layout locale="...">` 不生效）。因此中文
// locale 下，英文条目会带「等」「N 版」与全角标点；中文条目在「，」与「等」
// 之间还会多出一个排版空格。纯 CSL 无法同时满足中英混排。
//
// 做法（纯 Typst 元素级 show 规则，不改 CSL 引擎、不后处理 PDF）：
//   Typst 0.15 把每条参考文献排成两列 grid：x=0 是 `[n]` 编号单元格（含回链），
//   x=1 是条目正文。`show bibliography`（book.typ 装配层）之内挂
//   `show grid.cell.where(x: 1): zju-bib-entry-cell`：把条目正文 content 树
//   展平为纯文本 → 判定语言 → 仅对英文条目规范化 → 以同一段式重新输出。
//   编号、排序、作者截断、卷期页码与正文上标引用全部仍由内置 CSL 引擎原生生成。
//
// 语言判定：去掉 CSL 在中文 locale 下注入的两个中文术语「等」「版」后，若仍
//   含汉字（\p{Han}）即为中文条目，否则为英文条目。判定只看条目文本，不读取
//   或硬编码任何 bib 键/作者名/样例字符串，对按语言规范著录的中英混合 bib 通用
//   （英文条目不含汉字；若英文条目夹有汉字，会被判为中文条目）。
//
// 规范化规则：
//   中文条目：保留「等」、全角标点与中文版次（如 `2 版`）；只去掉全角逗号与
//             「等」之间的多余空格（`， 等` → `，等`）。
//   英文条目：
//     - 全角标点还原为半角：`，`→`, `、`：`→`: `、`；`→`; `、`（`→`(`、
//       `）`→`)`、`．`→`.`、全角空格→普通空格；
//     - 术语 `等` → `et al.`，并合并其后的重复句点（`et al..` → `et al.`）；
//     - 版次 `N 版`（可带句点）→ 英文序数词 + `ed.`（1st/2nd/3rd/4th…，
//       11–13 与 111–113 等用 th）；`2nd 版`/`3rd 版` 这类已带序数后缀的写法
//       同样规范为 `2nd ed.`/`3rd ed.`；非数字版次（如 `Second`、`Rev. ed.`）原样保留；
//     - 折叠多余空白；不触碰标题内部原有的冒号、小数点、缩写与页码范围。
//   2015 兼容模式：CSL 原生输出半角标点与大写英文名；这里同样把英文条目的
//   `等` / `N 版` 规范为 `et al.` / `Nth ed.`，中文条目保持 CSL 的 2015 风格。
//
// 兼容性守卫：`show grid.cell` 依赖 Typst 0.15.1 的当前排版实现（非公开 API）。
//   `zju-bib-seen` 记录被规范化的条目正文单元格数；book.typ 在整书装配末尾
//   断言“有引用时至少规范化过 1 条”。若未来 Typst 改变布局，编译会显式失败，
//   不会静默回退到未规范化的中文 locale 文本。升级 Typst 后请先核对本文件。
// ============================================================================

// 被规范化的条目正文单元格计数（供 book.typ 末尾守卫断言读取）
#let zju-bib-seen = state("zju-bib-seen", 0)

// 将条目正文 content 树展平为纯文本。
// 当前 Typst bibliography 输出由 pdf-marker-tag / sequence / text 组成；
// 这里按字段递归：text → 字符串，children → 拼接，body / child → 递归。
// 未知节点忽略（纯文本转换不应吞掉可见文字；若升级后出现新节点类型，
// 守卫计数仍会命中，但请对照 p27 实测输出核对）。
#let zju-bib-plain(it) = {
  let f = it.fields()
  if f.at("text", default: none) != none {
    return f.at("text")
  }
  if f.at("children", default: none) != none {
    return f.at("children").map(zju-bib-plain).join("")
  }
  if f.at("body", default: none) != none {
    return zju-bib-plain(f.at("body"))
  }
  if f.at("child", default: none) != none {
    return zju-bib-plain(f.at("child"))
  }
  ""
}

// 条目语言判定：剔除中文 locale 注入的术语「等」「版」后仍含汉字 → 中文条目。
#let zju-bib-is-zh(raw) = {
  let residual = raw.replace("等", "").replace("版", "")
  residual.find(regex("\p{Han}")) != none
}

// 英文序数词（仅处理正整数版次）：1st / 2nd / 3rd / 4th …；11–13 用 th。
#let zju-bib-ordinal(n) = {
  let k = calc.rem(n, 100)
  let suffix = if k >= 11 and k <= 13 {
    "th"
  } else {
    let d = calc.rem(n, 10)
    if d == 1 { "st" } else if d == 2 { "nd" } else if d == 3 { "rd" } else { "th" }
  }
  str(n) + suffix
}

// 中文条目：仅消除全角逗号与「等」之间的排版空格；全角标点与版次原样保留。
#let zju-bib-normalize-zh(s) = {
  s.replace(regex("，\\s*等"), "，等")
}

// 英文条目：半角标点 + et al. + 英文序数版次；标题原有标点/数字不受影响。
#let zju-bib-normalize-en(s) = {
  // 全角 → 半角（中文 locale 的 CSL 分隔符与括号）
  for (fw, half) in (
    ("，", ", "),
    ("：", ": "),
    ("；", "; "),
    ("（", "("),
    ("）", ")"),
    ("．", "."),
    ("\u{3000}", " "),
  ) {
    s = s.replace(fw, half)
  }
  // et-al 术语（CSL 的 zh locale 输出「等」；保留 et al. 后的英文句点）
  s = s.replace("等", "et al.")
  // 版次术语：`3 版` / `3 版.` → `3rd ed.`；`2nd 版` / `3rd 版` 这类已带英文序数
  // 后缀的写法（BibTeX 常见：edition = {2nd}）→ `2nd ed.` / `3rd ed.`。
  s = s.replace(regex("(\\d+)\\s*版\\.?"), m => zju-bib-ordinal(int(m.captures.at(0))) + " ed.")
  s = s.replace(regex("(\\d+)(st|nd|rd|th)\\s*版\\.?"), m => m.captures.at(0) + m.captures.at(1) + " ed.")
  // `等.` 紧跟外层句点时会得到 `et al..`，合并为一个句点
  s = s.replace(regex("et al\\.\\s*\\."), "et al.")
  // 折叠空白并去首尾空白；不删除标题原有标点前的空格（如 "A study : ..." 原样保留）
  s = s.replace(regex("\\s+"), " ")
  s = s.replace(regex("^\\s+|\\s+$"), "")
  s
}

// `show grid.cell.where(x: 1)` 的替换函数：x=1 是条目正文单元格。
// 返回 state 更新 content 与规范化后的文本（同一段式，继承 show bibliography
// 里的 10.5 pt / 1.1em / 悬挂缩进 2 字 / 左对齐 / 段间距 14.4 pt）。
#let zju-bib-entry-cell(it) = {
  let raw = zju-bib-plain(it.body)
  let normalized = if zju-bib-is-zh(raw) {
    zju-bib-normalize-zh(raw)
  } else {
    zju-bib-normalize-en(raw)
  }
  zju-bib-seen.update(n => n + 1) + text(normalized)
}
