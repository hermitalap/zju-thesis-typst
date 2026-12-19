#import "../guide_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  03_preview.typ — 打开 main.typ 启动实时预览
// ═══════════════════════════════════════════════════════════════════════════

#[#slide(3, "03 · 实时预览", "第 2 步 · 实时预览", "打开 main.typ，按 Ctrl+K V 启动实时预览", "预览与正式编译共用同一份源码和 Typst 引擎，预览中的分页即最终 PDF 的分页。", {
  grid(columns: (1fr, 1fr, 1fr, 1fr), column-gutter: 5pt,
    ..(
      ("1", "打开项目根目录", "用 VS Code 打开包含 00_模板文件/ 与 01_写作区/ 的顶层目录，加载 .vscode/settings.json。"),
      ("2", "打开 main.typ", "在左侧资源管理器中打开 01_写作区/main.typ，使其成为当前活动标签页。"),
      ("3", "按 Ctrl+K V", "按下快捷键（或在命令面板执行 Typst Preview: Preview Opened File），在右侧打开整书预览。"),
      ("4", "编辑任意章节", "切换到任意章节文件修改内容，预览会自动重新编译整本 main.typ 并刷新。"),
    ).map(item => card(
      title: none,
      {
        grid(columns: (auto, 1fr), column-gutter: 6pt, align: (left + horizon, left + horizon),
          box(width: 17pt, height: 17pt, radius: 50%, fill: c_blue, align(center + horizon, text(font: f_sans, size: 9pt, fill: c_white, weight: "bold", item.at(0)))),
          text(font: f_sans, size: 9.8pt, fill: c_ink, weight: "bold", item.at(1)),
        )
        v(2mm)
        text(font: f_sans, size: 8.6pt, fill: c_body, item.at(2))
      },
    )),
  )
  v(4mm)

  // 流程条
  block(width: 100%, fill: c_blue_tint, stroke: 0.5pt + c_rule, radius: 3pt, inset: (x: 9pt, y: 6pt), {
    grid(columns: (1fr, auto, 1fr, auto, 1fr), column-gutter: 6pt, align: (center + horizon, center + horizon, center + horizon, center + horizon, center + horizon),
      text(font: f_sans, size: 8.8pt, fill: c_ink, weight: "bold")[编辑任意已引入的章节文件],
      text(font: f_sans, size: 11pt, fill: c_blue, weight: "bold")[→],
      text(font: f_sans, size: 8.8pt, fill: c_ink, weight: "bold")[重新编译整本 main.typ],
      text(font: f_sans, size: 11pt, fill: c_blue, weight: "bold")[→],
      text(font: f_sans, size: 8.8pt, fill: c_ink, weight: "bold")[右侧预览同步定位与刷新],
    )
  })
  v(4mm)

  grid(columns: (1.04fr, 0.96fr), column-gutter: 6mm, align: (left + top, left + top),
    // 左：关键提醒
    block(width: 100%, {
      tip(title: [从 main.typ 启动预览], kind: "warm")[
        Tinymist 会编译启动预览时当前活动的编辑器文件。如果在单个章节文件上直接按 `Ctrl+K V`，预览窗口只会显示该章节，缺少封面、目录与其他章节。遇到此情况，关闭预览标签页，切回 `main.typ` 后重新按 `Ctrl+K V`。命令面板中的 `Typst Pin Main` 可在当前会话内固定主入口，重新打开窗口后需再次从 `main.typ` 启动。
      ]
      v(3mm)
      tip(title: [预览不自动导出 PDF], kind: "blue")[
        工作区已将 `tinymist.exportPdf` 设为 `"never"`，编辑保存时不会在写作区内生成临时 PDF 文件。正式输出论文与书脊请使用浙大论文助手或命令行编译。
      ]
    }),
    // 右：设置
    card(title: [工作区预设配置（.vscode/settings.json）], {
      code(```json
"tinymist.rootPath": "${workspaceFolder}",
"tinymist.typstExtraArgs": ["01_写作区/main.typ"],
"tinymist.exportPdf": "never",
"tinymist.preview.refresh": "onType",
"tinymist.preview.scrollSync": "onSelectionChange",
"tinymist.preview.partialRendering": false
```)
      v(2.4mm)
      text(font: f_sans, size: 8.6pt, fill: c_body)[`rootPath` 将编译根目录锁定在项目顶层，`typstExtraArgs` 指定整书入口，`refresh: "onType"` 启用即时刷新，`scrollSync` 使光标与预览位置联动。]
    }),
  )
  v(3.6mm)
  block(width: 100%, fill: c_white, stroke: 0.6pt + c_rule, radius: 3pt, inset: (x: 9pt, y: 6pt), {
    grid(columns: (auto, 1fr), column-gutter: 8pt, align: (left + horizon, left + horizon),
      text(font: f_sans, size: 8.4pt, fill: c_blue, weight: "bold")[预览核验],
      text(font: f_sans, size: 8.4pt, fill: c_body)[右侧依次显示封面、目录、正文与参考文献即表示整书预览正常；若仅显示单章，请关闭预览并回到 `main.typ` 重新按 `Ctrl+K V`。],
    )
  })
})] <p3>
