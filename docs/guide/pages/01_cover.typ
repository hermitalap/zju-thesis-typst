#import "../guide_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  01_cover.typ — 封面：标题、根目录结构、日常流程
// ═══════════════════════════════════════════════════════════════════════════

#page(width: GW, height: GH, margin: 0pt, fill: gradient.linear(c_navy, c_navy2, angle: 135deg), header: none, footer: none, numbering: none, {
  // 背景装饰圆
  place(top + right, dx: -16mm, dy: -30mm, circle(radius: 64mm, fill: rgb(255, 255, 255, 5%)))
  place(bottom + right, dx: 24mm, dy: 38mm, circle(radius: 50mm, fill: rgb(255, 255, 255, 4%)))
  place(top + left, dx: -22mm, dy: 98mm, circle(radius: 38mm, fill: rgb(255, 255, 255, 3%)))

  block(width: GW, height: GH, inset: (left: 15mm, right: 15mm, top: 10mm, bottom: 7mm), {
    set text(font: f_sans, size: 9.4pt, fill: c_white, lang: "zh", region: "cn")
    set par(leading: 0.68em, spacing: 0.7em, justify: false, first-line-indent: 0em)
    show raw.where(block: false): it => box(
      fill: rgb(255, 255, 255, 12%), inset: (x: 2.6pt, y: 0.6pt), radius: 1.5pt,
      text(font: f_mono, size: 0.92em, fill: rgb("#DCEBFF"), it.text),
    )

    // 顶部品牌行
    grid(columns: (1fr, auto), align: (left, right),
      text(font: f_sans, size: 8pt, fill: rgb("#9CC4F0"), weight: "bold", tracking: 0.16em)[ZHEJIANG UNIVERSITY],
      text(font: f_sans, size: 8pt, fill: rgb("#B9D3EE"), tracking: 0.06em)[医学博士学位论文模板 · 快速上手],
    )
    v(4.2mm)

    // 主标题
    text(font: f_serif, size: 30pt, fill: c_white, weight: "bold")[浙大医学博士论文]
    v(0.6mm)
    text(font: f_serif, size: 30pt, fill: c_white, weight: "bold")[写作快速上手指南]
    v(2.6mm)
    text(font: f_sans, size: 10.2pt, fill: rgb("#D7E6F7"))[从环境安装到输出论文与书脊 PDF，按步骤完成首次编译；]
    v(0.4mm)
    text(font: f_sans, size: 10.2pt, fill: rgb("#D7E6F7"))[页面版式、图表编号、目录与双语参考文献由 Typst 与模板自动生成。]
    v(2.6mm)

    // 标签
    grid(columns: (auto, auto, auto), column-gutter: 5pt,
      pill([临床 / 基础医学博士研究生], fill: rgb(255, 255, 255, 12%), color: rgb("#E3F0FF"), size: 7.6pt),
      pill([纯 Typst · 离线编译], fill: rgb(255, 255, 255, 12%), color: rgb("#E3F0FF"), size: 7.6pt),
      pill([Windows 10 / 11], fill: rgb(255, 255, 255, 12%), color: rgb("#E3F0FF"), size: 7.6pt),
    )
    v(4mm)

    // 根目录结构
    text(font: f_sans, size: 8pt, fill: rgb("#9CC4F0"), weight: "bold", tracking: 0.06em)[根目录结构]
    v(1.6mm)
    block(width: 100%, fill: rgb(255, 255, 255, 7%), stroke: 0.5pt + rgb(255, 255, 255, 16%), radius: 3pt, inset: (x: 8pt, y: 4.5pt), {
      set par(leading: 0.5em, spacing: 0.3em)
      let rows = (
        ("00_模板文件/", "排版引擎、模板模块、国标 CSL 与校徽资源，日常写作无需修改", "只读"),
        ("01_写作区/", "论文信息、前置页、正文各章、后置页、插图与 references.bib", "日常编辑"),
        ("02_输出成品/", "编译生成的 博士论文.pdf 与 书脊.pdf 存放目录", "输出产物"),
        ("浙大论文助手.exe", "桌面程序，提供一键编译、版本管理与环境状态检测", "图形入口"),
        ("快速上手指南.pdf", "入门操作步骤，覆盖环境安装、实时预览、常用语法与编译流程", "入门指南"),
        ("模板使用手册.pdf", "完整技术参考，覆盖全部配置项、组件接口、版式定制与常见问题", "参考手册"),
      )
      for (i, r) in rows.enumerate() {
        if i > 0 {
          v(1.9pt)
          line(length: 100%, stroke: 0.35pt + rgb(255, 255, 255, 12%))
          v(1.9pt)
        }
        grid(columns: (42mm, 1fr, auto), column-gutter: 6pt, align: (left + horizon, left + horizon, right + horizon),
          text(font: f_mono, size: 8.2pt, fill: rgb("#EAF3FF"), weight: "bold", r.at(0)),
          text(font: f_sans, size: 8.2pt, fill: rgb("#C9DBEF"), r.at(1)),
          pill(r.at(2), fill: rgb(255, 255, 255, 14%), color: rgb("#EAF3FF"), size: 7pt),
        )
      }
    })
    v(3.6mm)

    // 日常流程
    text(font: f_sans, size: 8pt, fill: rgb("#9CC4F0"), weight: "bold", tracking: 0.06em)[日常流程：编辑 → 编译 → 输出]
    v(1.6mm)
    grid(columns: (1fr, 1fr, 1fr), column-gutter: 6pt,
      ..(
        ("① 编辑", "在 VS Code 中编辑 01_写作区 内的 .typ 源文件"),
        ("② 编译", "在浙大论文助手中点击「编译论文与书脊」，或执行 typst 命令"),
        ("③ 输出", "在 02_输出成品 目录查看最新的 博士论文.pdf 与 书脊.pdf"),
      ).map(item => block(
        width: 100%, fill: rgb(255, 255, 255, 7%), stroke: 0.5pt + rgb(255, 255, 255, 14%), radius: 3pt, inset: 6.5pt,
        {
          text(font: f_sans, size: 9.2pt, fill: c_white, weight: "bold", item.at(0))
          v(1mm)
          text(font: f_sans, size: 8pt, fill: rgb("#C9DBEF"), item.at(1))
        },
      )),
    )
    v(1fr)

    // 页脚
    line(length: 100%, stroke: 0.4pt + rgb(255, 255, 255, 18%))
    v(2pt)
    grid(columns: (1fr, auto), align: (left, right),
      text(font: f_sans, size: 7.2pt, fill: rgb("#9FB8D4"))[配套桌面程序：浙大论文助手.exe · 适用环境：Typst 0.15.1 / VS Code + Tinymist 0.15.14],
      text(font: f_sans, size: 7.2pt, fill: rgb("#9FB8D4"))[ZJU THESIS KIT · 2026.12],
    )
  })
})
