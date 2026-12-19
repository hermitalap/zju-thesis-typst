// ============================================================================
// spine.typ — 独立书脊 PDF（纯 Typst，自动测宽）
// ----------------------------------------------------------------------------
// 用法（在仓库根目录）：
//   typst query --root . 01_写作区/main.typ "<zju-pages>" --one --field value
//   typst compile --root . --input pages=<N> 00_模板文件/spine.typ 02_输出成品/书脊.pdf
//
// 宽度公式：max(8, ceil(pages / 2) * 0.1 + 2) mm，其中 pages 为主论文实际总页数。
// 题名、作者直接读取 01_写作区/01_前置/00_论文信息.typ 的 thesis-info 单一真源。
// 竖排「题目 / 作者姓名 / 浙江大学」三段，段距约 3 cm，仿宋四号 14 pt。
// ============================================================================

#import "../01_写作区/01_前置/00_论文信息.typ": thesis-info

#let zju-spine-pages = int(sys.inputs.at("pages", default: "1"))
#let zju-spine-explicit = thesis-info.at("options", default: (:)).at("spine_thickness_mm", default: none)
#let zju-spine-width-mm = if zju-spine-explicit != none {
  float(zju-spine-explicit)
} else {
  calc.max(8.0, calc.ceil(zju-spine-pages / 2) * 0.1 + 2.0)
}
#let zju-spine-width = zju-spine-width-mm * 1mm
#let zju-spine-title = thesis-info.at("thesis", default: (:)).at("title_zh", default: "")
#let zju-spine-author = thesis-info.at("thesis", default: (:)).at("author_zh", default: "")
#let zju-spine-school = "浙江大学"

// CJK 统一表意文字 + 全角标点 + CJK 符号：竖排时逐字正立
#let zju-is-upright(c) = c.match(regex("[\u4E00-\u9FFF\u3000-\u303F\uFF00-\uFFEF]")) != none

// 把字符串切成「正立段 / 旋转段」序列，避免逐字判断把拉丁单词拆散。
#let zju-vertical-runs(s) = {
  let runs = ()
  let buf = ""
  let upright = none
  for c in str(s).clusters() {
    let u = zju-is-upright(c)
    if upright == none {
      upright = u
      buf = c
    } else if u == upright {
      buf += c
    } else {
      runs.push((upright: upright, text: buf))
      upright = u
      buf = c
    }
  }
  if buf != "" { runs.push((upright: upright, text: buf)) }
  runs
}

// 一段竖排文字
#let zju-vertical(s, size: 14pt) = {
  let items = ()
  for r in zju-vertical-runs(s) {
    if r.upright {
      for c in r.text.clusters() {
        if c == " " {
          items.push(v(size * 0.4))
        } else {
          items.push(text(size: size, c))
        }
      }
    } else {
      // 拉丁/数字整段顺时针旋转 90°；reflow: true 让旋转后的盒尺寸参与堆叠。
      for part in r.text.split(" ") {
        if part == "" {
          items.push(v(size * 0.4))
        } else {
          let w = measure(box(text(size: size, part))).width
          items.push(rotate(
            -90deg,
            reflow: true,
            box(width: w, height: size, align(center + horizon, text(size: size, part))),
          ))
        }
      }
    }
  }
  stack(dir: ttb, spacing: size * 0.12, ..items)
}

// 三段竖排（题目 / 作者姓名 / 浙江大学），段距 gap。
#let zju-spine-stack(size, gap) = stack(
  dir: ttb,
  spacing: gap,
  zju-vertical(zju-spine-title, size: size),
  zju-vertical(zju-spine-author, size: size),
  zju-vertical(zju-spine-school, size: size),
)

// 版面：高度 297 mm，上下各留 12 mm 安全边；长题目自动等比缩小字号与段距。
#page(
  width: zju-spine-width,
  height: 297mm,
  margin: 0pt,
  header: none,
  footer: none,
  numbering: none,
  context {
    let avail = 297mm - 2 * 12mm
    let gap = 3cm
    let size = 14pt
    let h = measure(zju-spine-stack(size, gap)).height
    let k = if h <= avail { 1 } else { avail / h }
    set text(font: ("Times New Roman", "FangSong"), lang: "zh")
    align(center + horizon, zju-spine-stack(size * k, gap * k))
  },
)
