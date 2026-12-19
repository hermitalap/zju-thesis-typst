#import "../guide_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  08_history_check.typ — 版本管理、常见问题与提交前核查
// ═══════════════════════════════════════════════════════════════════════════

#[#slide(8, "08 · 版本与核查", "第 7 步 · 版本与核查", "版本管理、常见问题与提交前核查", "在写作关键节点保存版本快照，随时回退到历史状态；交稿前按清单逐项核验成稿。", {
  // 版本管理
  card(title: [版本管理（「版本管理」页）], inset: 6.5pt, {
    grid(columns: (1fr, 1fr, 1fr, 1fr), column-gutter: 5pt,
      ..(
        ("1", "启用本地历史", "首次使用时点击「启用本地历史」，在项目根目录初始化本地仓库并保存首个基线版本。"),
        ("2", "保存当前进度", "填写改动说明后点击「保存当前进度」，生成一条带时间戳的历史快照。"),
        ("3", "安全回退", "选中历史版本点击「安全回退」并确认「备份并回退」；程序会先自动备份当前写作区再执行回退。"),
        ("4", "撤销上次恢复", "回退后如需返回原状态，点击「撤销上次恢复」并确认「备份并撤销」，恢复至回退前进度。"),
      ).map(item => block(width: 100%, fill: c_blue_tint, radius: 2.5pt, inset: (x: 6pt, y: 4.5pt), {
        grid(columns: (auto, 1fr), column-gutter: 5pt, align: (left + horizon, left + horizon),
          box(width: 14pt, height: 14pt, radius: 50%, fill: c_blue, align(center + horizon, text(font: f_sans, size: 7.8pt, fill: c_white, weight: "bold", item.at(0)))),
          text(font: f_sans, size: 8.6pt, fill: c_ink, weight: "bold", item.at(1)),
        )
        v(1.2mm)
        text(font: f_sans, size: 7.8pt, fill: c_body, item.at(2))
      })),
    )
    v(2mm)
    tip([版本管理依赖本机 Git；未启用本地历史时，正文写作与 PDF 编译可正常进行。每次回退或撤销前，程序均会自动创建当前写作区的备份存档。], kind: "warm")
  })
  v(2.6mm)

  grid(columns: (1.12fr, 0.88fr), column-gutter: 5mm, align: (left + top, left + top),
    // 左：排错
    card(title: [常见问题排查], inset: 6.5pt, {
      gtable(
        columns: (37mm, 1fr),
        head: ([现象], [处理方法]),
        align: (left, left),
        size: 7.8pt,
        rows: (
          ([预览仅显示单章], [关闭预览标签页，切回 `01_写作区/main.typ` 后重新按 `Ctrl+K V`。]),
          ([找不到 `lib.typ`], [切到包含 `00_模板文件/` 与 `01_写作区/` 的项目根目录，并在编译命令中添加 `--root .`。]),
          ([中文方框或字体异常], [安装缺失的系统字体后重启 VS Code 与终端，使用 `#zju-font-sample(...)` 验证字形。]),
          ([引用处显示 `[?]`], [核对 `@键名` 与 `references.bib` 中花括号内的条目键名是否一致。]),
          ([长表续页缺少表头], [确认调用 `#zju-long-table`，并将表头写入 `header: (...)`（长表不使用 `header-rows`），勿手动分页。]),
          ([书脊宽度不符], [先执行 `typst query` 获取实际总页数再编译；送印前按印厂实测值设置 `spine_thickness_mm`。]),
          ([章节间出现空白页], [双面模式 `print_mode: true` 会自动补齐偶数空白页；提交电子版时将其设为 `false`。]),
        ),
      )
    }),
    // 右：自检
    card(title: [提交前核查清单], inset: 6.5pt, {
      grid(columns: (1fr,), row-gutter: 2.2mm,
        check-item([`00_论文信息.typ` 中的题名、姓名、学号、导师、学院与日期填写完整。], size: 8.4pt),
        check-item([全书图表编号连续，正文交叉引用准确，无问号占位。], size: 8.4pt),
        check-item([参考文献编号连续、无 `[?]`，中英文条目符合双语著录规则。], size: 8.4pt),
        check-item([中英文摘要与关键词完整，示例占位文本已全部替换。], size: 8.4pt),
        check-item([`02_输出成品/` 下的 `博士论文.pdf` 与 `书脊.pdf` 为最新编译版本。], size: 8.4pt),
        check-item([通览成稿 PDF：页码连续、附录排序正确、末页无多余空白页。], size: 8.4pt),
      )
      v(2.2mm)
      tip([如需查阅全部配置字段、组件参数、模板常量或版式定制方法，请打开根目录的《模板使用手册.pdf》。], kind: "green")
    }),
  )
})] <p8>
