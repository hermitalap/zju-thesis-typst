#import "../guide_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  05_syntax.typ — 常用 .typ 语法速查
// ═══════════════════════════════════════════════════════════════════════════

#[#slide(5, "05 · .typ 语法速查", "第 4 步 · 常用语法", "常用 .typ 语法速查：标题、正文、引用、公式与插图", "在章节文件开头添加 #import \"../../00_模板文件/lib.typ\": * 后，即可直接调用模板提供的全部组件。", {
  grid(columns: (1fr, 1fr), column-gutter: 5mm, row-gutter: 2.2mm,
    // 1 标题
    card(title: [标题与分页], inset: 5.5pt, {
      code(size: 7.8pt, ```typst
= 绪论与排版规范示例
== 版式基准与页面规范
=== 交叉引用的书写方式
==== 四级标题与公式编号
```)
      v(2mm)
      text(size: 8.2pt)[`=` 至 `====` 分别对应章、节、条、款，编号自动生成；每章开头调用 `#zju-chapter-break()`。前置与后置大标题使用 `numbering: none`，勿手写编号或跳级。]
    }),
    // 2 正文
    card(title: [正文元素], inset: 5.5pt, {
      code(size: 7.8pt, ```typst
*重点术语* 用星号加粗，_英文变量_ 用下划线斜体。
- 无序列表：均数 ± 标准差
  - 第二层缩进两个空格
+ 有序列表
统计结果另行说明#footnote[脚注自动编号。]。
#quote(block: true)[引用块用于摘录规范原文。]
```)
      v(2mm)
      text(size: 8.2pt)[中文加粗通过描边加重实现，西文使用字族粗体；脚注自动编号并排在当页底部；引用块左侧带有细竖线。]
    }),
    // 3 交叉引用
    card(title: [交叉引用（`@标签`）], inset: 5.5pt, {
      code(size: 7.8pt, ```typst
@fig-probe   → 图 1.1
@tbl-basic   → 表 2.1
@eq-mean     → 式（1.1）
@sec-method  → 1.1.3（正文写作「第 @sec-method 节」）
```)
      v(2mm)
      text(size: 8.2pt)[标签紧跟在目标元素之后，如 `<fig-probe>`、`<tbl-basic>`、`<eq-mean>`、`<sec-method>`；编译后自动生成可点击的内部跳转链接。]
    }),
    // 4 公式
    card(title: [数学公式], inset: 5.5pt, {
      code(size: 7.8pt, ```typst
行内：$E = mc^2$
$ macron(x) plus.minus s = 23.4 plus.minus 1.2 $ <eq-single>
$ macron(x) & = frac(1, n) sum_(i = 1)^n x_i \
  s & = sqrt(frac(1, n - 1) sum_(i = 1)^n (x_i - macron(x))^2) $ <eq-mean>
```)
      v(2mm)
      text(size: 8.2pt)[独立公式 `$ … $` 独占一段，标签写在公式后；`&` 控制对齐，`\` 控制换行；编号格式为「(章.序)」，每章重置。]
    }),
    // 5 插图
    card(title: [插图（`zju-figure`）], inset: 5.5pt, {
      code(size: 7.8pt, ```typst
#zju-figure(
  image("../图片/第1章/probe_fig.png", width: 62%),
  caption: [排版自检示意图],
) <fig-probe>
```)
      v(2mm)
      text(size: 8.2pt)[图在上、题注在下，按「图 章.序」编号；路径相对于当前章节文件书写；位图建议使用 300 dpi 及以上的 PNG 或 JPG。]
    }),
    // 6 统计量
    card(title: [医学统计量写法], inset: 5.5pt, {
      gtable(
        columns: (24mm, 1fr, 1fr),
        head: ([资料类型], [写法], [说明]),
        align: (left, left, left),
        size: 7.6pt,
        rows: (
          ([正态计量], [`12.4 ± 2.1`], [均数 ± 标准差]),
          ([计数资料], [`24（32.0%）`], [例数（百分比）]),
          ([检验统计量], [`t = 2.31，P = 0.021`], [P 值保留三位小数]),
          ([置信区间], [`1.8（95%CI：0.6～3.0）`], [区间使用浪纹线连接]),
        ),
      )
    }),
  )
})] <p5>
