// ============================================================================
// components/cover.typ — 封面（DEC-02 / DEC-03 / DEC-04，ADR D-63）
// ----------------------------------------------------------------------------
// A4、margin 0、绝对定位；校名字标 6 cm（dy 180）、校徽 3.2 cm（dy 300）、
// 中文题目 dy 420、英文题目 dy 460、信息栏 dy 560、底部日期 dy 750。
// 参考 target 手调版：%TEMP%\zju-cover-export\cover_audit.typ。
// ============================================================================

#import "tokens.typ": ZJU, ZJU-COVER-META
#import "bold.typ": zju-bold
#import "pageparts.typ": zju-cover-top, zju-cover-meta-block

// 可选字段防御读取：键缺失或值为 none 时回退 default。
// 与构建层 write_meta_typ 的默认值合并互为双保险（旧版 meta.typ 缺字段时不炸）。
#let zju-meta-field(m, key, default: "") = {
  let v = m.at(key, default: default)
  if v == none { default } else { v }
}

// ---------------------------------------------------------------------------
// 封面
// ---------------------------------------------------------------------------
#let zju-cover(m) = page(
  paper: "a4",
  margin: 0pt,
  header: none,
  footer: none,
  numbering: none,
  [
    #set text(font: ("Times New Roman", "SimSun"), size: 12pt, lang: "zh")

    // 分类号 / 单位代码 / 密级 / 学号（DEC-02 目标版式）
    // 左列标签 4 字宽（48 pt，冒号止于 123 pt）、右列 5 字宽（60 pt，止于 450 pt）；
    // 四项下划线统一 62 pt，标签→横线间隙统一 4 pt（横线起笔 127 pt / 454 pt）。
    // D16：密级非涉密必须留空——security_level 为空串时 value 为空，只印空白下划线。
    #zju-cover-top([分类号：], zju-meta-field(m, "classification_code"), x: 75pt, next-x: 127pt)
    #zju-cover-top([单位代码：], zju-meta-field(m, "unit_code"), x: 390pt, next-x: 454pt)
    #zju-cover-top([密　级：], zju-meta-field(m, "security_level"), x: 75pt, next-x: 127pt, row: 1)
    #zju-cover-top([学　　号：], zju-meta-field(m, "student_id"), x: 390pt, next-x: 454pt, row: 1)

    // 校名（书法字标，不含校徽/英文）：dy 180pt、6 cm 宽（DEC-02）
    #place(center + top, dy: 180pt, image(ZJU.asset-dir + "/zju-wordmark.svg", width: 6cm))

    // 学位层次 24 pt，字距加宽：dy 260pt（DEC-02）
    #place(center + top, dy: 260pt, text(size: 24pt, tracking: 0.36em, zju-bold[博 士 学 位 论 文]))

    // 校徽 3.2 × 3.2 cm：dy 300pt（DEC-02）
    #place(center + top, dy: 300pt, image(ZJU.asset-dir + "/zju-emblem.svg", width: 3.2cm))

    // 中文题目（D02）：小二 18 pt 仿宋加黑、居中、无标签、无下划线；dy 420pt、块宽 470pt。
    #place(center + top, dy: 420pt, block(
      width: 470pt,
      align(center, text(
        size: 18pt,
        font: ("Times New Roman", "FangSong"),
        zju-bold(zju-meta-field(m, "title_zh")),
      )),
    ))

    // 英文题目（D02）：16 pt Times New Roman Bold、居中、无标签、无下划线；dy 460pt。
    #place(center + top, dy: 460pt, block(
      width: 470pt,
      align(center, text(size: 16pt, weight: "bold", zju-meta-field(m, "title_en"))),
    ))

    // 下部信息栏（DEC-02）：两端对齐网格，整栏无下划线；dy 560pt。
    // 合作导师留空时整行隐藏，不留空白行。
    #place(center + top, dy: 560pt, block(
      width: ZJU-COVER-META.label-w + ZJU-COVER-META.colon-w + ZJU-COVER-META.value-w,
      zju-cover-meta-block({
        let rows = (
          ("申请人姓名", zju-meta-field(m, "author_zh")),
          ("指导教师（职称）", zju-meta-field(m, "supervisor_zh")),
          ("专业名称", zju-meta-field(m, "major_zh")),
          ("研究方向", zju-meta-field(m, "research_direction_zh")),
          ("所在学院", zju-meta-field(m, "college_zh")),
        )
        if str(zju-meta-field(m, "co_supervisor_zh")).trim() != "" {
          rows.insert(2, ("合作导师", zju-meta-field(m, "co_supervisor_zh")))
        }
        rows
      }),
    ))

    // 底部日期（DEC-04 / ADR D-63）：删除「论文提交日期：」行名，只印居中中文数字年月值。
    #place(center + top, dy: 750pt, text(size: 15pt, zju-meta-field(m, "submit_date_zh")))
  ],
)
