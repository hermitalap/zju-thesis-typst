#import "../guide_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  02_install.typ — 目录与环境安装
// ═══════════════════════════════════════════════════════════════════════════

#[#slide(2, "02 · 目录与安装", "第 1 步 · 安装环境", "目录与环境安装", "首次使用需安装 Typst 命令行与 VS Code 的 Tinymist 扩展；安装完成后可全程离线写作与编译。", {
  grid(columns: (0.92fr, 1.08fr), column-gutter: 7mm, align: (left + top, left + top),
    // 左：目录
    card(title: [内容导航], {
      let items = (
        ("01", "安装 Typst 与 Tinymist", "p2", "02"),
        ("02", "打开 main.typ 启动实时预览", "p3", "03"),
        ("03", "写作区结构与常用 .typ 语法", "p4", "04–05"),
        ("04", "三线表、长表与双语参考文献", "p6", "06"),
        ("05", "编译出稿、版本管理与核查", "p7", "07–08"),
      )
      for (i, it) in items.enumerate() {
        if i > 0 { v(2.4pt); line(length: 100%, stroke: 0.4pt + c_rule); v(2.4pt) }
        link(label(it.at(2)), grid(
          columns: (auto, 1fr, auto), column-gutter: 7pt, align: (left + horizon, left + horizon, right + horizon),
          pill(it.at(0), fill: c_blue_soft, color: c_blue, size: 7.6pt),
          text(font: f_sans, size: 9.6pt, fill: c_ink, weight: "bold", it.at(1)),
          text(font: f_mono, size: 8.4pt, fill: c_blue, weight: "bold", "p." + it.at(3)),
        ))
      }
      v(3mm)
      tip([如需在图形助手中使用「版本管理」功能，请同时在本机安装 Git；未安装 Git 不影响正文写作与 PDF 编译。], kind: "blue")
    }),
    // 右：安装
    card(title: [安装 Typst 与 Tinymist], {
      set par(leading: 0.68em, spacing: 0.7em)
      num-step(1, [安装 Typst CLI 0.15.1], [从 `typst.app` 下载 Windows 版本并将安装目录加入系统 PATH；重新打开终端后执行 `typst --version` 验证版本。])
      v(2.6mm)
      num-step(2, [安装 VS Code 扩展 Tinymist 0.15.14], [在 VS Code 扩展市场搜索并安装 `myriad-dreamin.tinymist`；工作区 `.vscode/extensions.json` 已将该扩展列为推荐项。])
      v(2.6mm)
      num-step(3, [用 VS Code 打开项目根目录], [打开包含 `00_模板文件/` 与 `01_写作区/` 的顶层目录，使 `.vscode/settings.json` 自动生效；请勿仅打开 `01_写作区/` 子目录。])
      v(3mm)
      code(```powershell
typst --version
# 输出：typst 0.15.1
```)
      v(2.4mm)
      tip([模板不依赖任何在线扩展包，国标 CSL 样式与校徽资源均已内置于 `00_模板文件/`。系统需已安装 Times New Roman、仿宋、宋体、黑体与楷体；代码块使用 Consolas。], kind: "green")
    }),
  )
  v(4mm)
  block(width: 100%, fill: c_white, stroke: 0.6pt + c_rule, radius: 3pt, inset: (x: 9pt, y: 6pt), {
    grid(columns: (auto, 1fr, 1fr, 1fr), column-gutter: 8pt, align: (left + horizon, left + horizon, left + horizon, left + horizon),
      text(font: f_sans, size: 8.4pt, fill: c_blue, weight: "bold")[安装核验],
      text(font: f_sans, size: 8.4pt, fill: c_body)[1. `typst --version` 输出 `typst 0.15.1`],
      text(font: f_sans, size: 8.4pt, fill: c_body)[2. VS Code 已启用 Tinymist 0.15.14],
      text(font: f_sans, size: 8.4pt, fill: c_body)[3. 系统已安装 Times New Roman 与四款中文字体],
    )
  })
})] <p2>
