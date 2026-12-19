#import "../guide_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  07_publish.typ — 编译出稿：图形助手与命令行
// ═══════════════════════════════════════════════════════════════════════════

#[#slide(7, "07 · 编译与出稿", "第 6 步 · 编译与出稿", "编译论文与书脊：图形助手或命令行", "主论文 PDF 与书脊 PDF 一次生成；书脊宽度根据主论文实测总页数自动计算。", {
  grid(columns: (1.02fr, 0.98fr), column-gutter: 5mm, align: (left + top, left + top),
    // 左：GUI
    card(title: [图形助手（`浙大论文助手.exe`）], {
      // 模拟窗口
      block(width: 100%, fill: c_white, stroke: 0.6pt + c_rule, radius: 3pt, inset: 0pt, {
        block(width: 100%, fill: c_navy, radius: (top-left: 3pt, top-right: 3pt), inset: (x: 8pt, y: 5pt), {
          grid(columns: (1fr, auto, auto, auto), column-gutter: 8pt, align: (left + horizon, left + horizon, left + horizon, right + horizon),
            text(font: f_sans, size: 8.2pt, fill: c_white, weight: "bold")[浙大论文助手 · 浙江大学医学院],
            text(font: f_sans, size: 7.6pt, fill: rgb("#9CC4F0"), weight: "bold")[编译出版],
            text(font: f_sans, size: 7.6pt, fill: rgb("#B9D3EE"))[版本管理],
            pill([环境就绪], fill: rgb(255, 255, 255, 16%), color: rgb("#A7F3D0"), size: 6.8pt),
          )
        })
        block(width: 100%, inset: (x: 8pt, y: 6pt), {
          grid(columns: (auto, 1fr), column-gutter: 6pt, align: (left + horizon, left + horizon),
            box(fill: c_blue, radius: 2.5pt, inset: (x: 9pt, y: 4.5pt), text(font: f_sans, size: 8.8pt, fill: c_white, weight: "bold")[编译论文与书脊]),
            text(font: f_sans, size: 7.8pt, fill: c_muted)[编译主论文 → 查询实测页数 → 生成书脊 PDF],
          )
          v(2.6mm)
          grid(columns: (1fr, 1fr), column-gutter: 5pt,
            block(width: 100%, fill: c_blue_tint, radius: 2pt, inset: (x: 6pt, y: 4pt), {
              text(font: f_sans, size: 7.4pt, fill: c_muted)[输出成品]
              v(0.8mm)
              text(font: f_mono, size: 8.2pt, fill: c_ink, weight: "bold")[博士论文.pdf]
            }),
            block(width: 100%, fill: c_blue_tint, radius: 2pt, inset: (x: 6pt, y: 4pt), {
              text(font: f_sans, size: 7.4pt, fill: c_muted)[输出成品]
              v(0.8mm)
              text(font: f_mono, size: 8.2pt, fill: c_ink, weight: "bold")[书脊.pdf]
            }),
          )
        })
      })
      v(2.4mm)
      text(size: 8.4pt)[点击顶栏右侧状态入口可打开「环境状态」面板，查看三项检测结果：编译出版（Typst 与字体）、实时预览（VS Code 与 Tinymist）、保存历史（Git 与本地历史）。补齐缺失项后点击「重新检测」。]
      v(2mm)
      text(size: 8.4pt)[右侧「开始写作」面板提供顶部主按钮*用 VS Code 打开*，下方四宫格快捷按钮对应*打开写作区*、*打开输出成品*、*快速上手指南*与*模板使用手册*。]
      v(2mm)
      tip([编译前请先保存写作区文件；每次编译会覆盖 `02_输出成品/` 中的旧版 PDF。如需指定书脊厚度，可在 `00_论文信息.typ` 中设置 `spine_thickness_mm`。], kind: "blue")
    }),
    // 右：CLI
    block(width: 100%, {
      card(title: [命令行编译（在项目根目录执行）], {
        code(size: 7.2pt, ```powershell
typst compile --root . 01_写作区/main.typ 02_输出成品/博士论文.pdf
typst query --root . 01_写作区/main.typ "<zju-pages>" --one --field value
typst compile --root . --input pages=31 00_模板文件/spine.typ 02_输出成品/书脊.pdf
```)
        v(2.2mm)
        text(size: 8.4pt)[第一条命令编译主论文 PDF；第二条命令查询实测总页数 `N`；第三条命令将 `pages=` 替换为 `N` 后生成书脊 PDF。Typst 0.15.1 执行 `typst query` 时会在 stderr 打印一条弃用提示，退出码仍为 0，不影响总页数输出与书脊编译。]
      })
      v(3.2mm)
      card(title: [书脊宽度计算规则], {
        block(width: 100%, fill: c_blue_tint, radius: 2pt, inset: (x: 8pt, y: 5pt), {
          text(font: f_mono, size: 8.6pt, fill: c_ink, weight: "bold")[书脊宽度 = max(8, ceil(N / 2) × 0.1 + 2) mm]
        })
        v(2.2mm)
        text(size: 8.4pt)[按双面印刷每张纸 0.1 mm（即 2 页计 0.1 mm）加 2 mm 装订余量估算，最小 8 mm。例如 160 页对应 10 mm，200 页对应 12 mm。书脊高度 297 mm，上下各留 12 mm 安全边，题目过长时自动缩小字号与段距。]
        v(2.2mm)
        text(size: 8.4pt)[印前请与打印店核对实际纸厚，并在 `options.spine_thickness_mm` 中填入实测毫米数；如无需独立书脊，将 `options.spine` 设为 `false`。]
      })
      v(3.2mm)
      tip([图形助手与上方三条命令完全等价；在终端直接运行这三条命令即可得到相同的 `博士论文.pdf` 与 `书脊.pdf`。], kind: "green")
    }),
  )
})] <p7>
