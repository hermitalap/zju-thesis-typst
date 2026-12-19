// ============================================================================
// 00_论文信息.typ — 论文元信息唯一数据源（纯 Typst 字典 thesis-info）
// ----------------------------------------------------------------------------
// 本文件只保存数据，不产生任何页面。封面、中英文题名页、页眉、书脊都从这里
// 读取；改完保存后重新编译即可，无需手工同步任何副本。
//
// 字段说明：
//   title_zh / title_en            中英文题目（软上限：中文 ≤35 字 / 英文 ≤200 字符）
//   author_zh / author_en          作者姓名
//   student_id                     学号（封面右上）
//   supervisor_zh / supervisor_en  导师姓名
//   co_supervisor_zh / _en         合作导师（留空则封面不显示该行）
//   major_* / research_direction_* / college_*  专业 / 研究方向 / 学院
//   submit_date_zh / _en           提交日期（封面用中文数字年月，如 二〇二七年三月）
//   classification_code / unit_code / security_level  分类号 / 单位代码 / 密级
//                                  （非涉密必须留空，不得填写「公开」）
//   reviewer_* / chair_* / committee_* / defense_date_*  评阅答辩信息（留空保留横线）
//   options.csl_standard           参考文献标准："2025"（默认，现行国标）| "2015"
//   options.margin_preset          页边距预设：official_doc | student_template | zjuthesis
//   options.toc_depth              目录深度：3 = 章 + 节 + 三级节
//   options.include_preface        是否收录「前言」
//   options.include_postscript     是否收录「后记」（示例默认关闭）
//   options.print_mode             双面印刷：true 时镜像边距 + 奇数页起 + 外侧页码
//   options.binding_gutter_mm      装订线宽度（mm，仅 print_mode: true 生效）
//   options.spine                  是否生成独立书脊 PDF
//   options.spine_thickness_mm     书脊厚度覆盖值（none = 按总页数自动估算）
//
// 安全默认值：可选字段留空即保留签名横线 / 不显示该行；所有字段均可省略，
// 模板侧对缺失键使用防御读取。
// ============================================================================

#let thesis-info = (
  thesis: (
    // ---- 题名 ----
    title_zh: "浙江大学学位论文 Typst 模板使用示例文档",
    title_en: "Usage Guide and Example Document for the Zhejiang University Dissertation Typst Template",

    // ---- 作者与导师 ----
    author_zh: "示例作者",
    author_en: "Author Name",
    student_id: "12345678",
    supervisor_zh: "导师姓名",
    supervisor_en: "Supervisor Name",
    co_supervisor_zh: "",
    co_supervisor_en: "",

    // ---- 学科信息 ----
    major_zh: "外科学",
    major_en: "Surgery",
    research_direction_zh: "填写研究方向",
    research_direction_en: "Research Direction",
    college_zh: "浙江大学医学院",
    college_en: "Zhejiang University School of Medicine",

    // ---- 封面与题名页 ----
    submit_date_zh: "二〇二七年三月",
    submit_date_en: "March 2027",
    classification_code: "R4",
    unit_code: "10335",
    security_level: "",

    // ---- 评阅人与答辩委员会（各 5 条；留空即保留签名横线）----
    reviewer_zh: ("", "", "", "", ""),
    reviewer_en: ("", "", "", "", ""),
    chair_zh: "",
    chair_en: "",
    committee_zh: ("", "", "", "", ""),
    committee_en: ("", "", "", "", ""),
    defense_date_zh: "",
    defense_date_en: "",
  ),

  options: (
    csl_standard: "2025",
    margin_preset: "official_doc",
    toc_depth: 3,
    include_preface: true,
    include_postscript: false,
    print_mode: false,
    binding_gutter_mm: 5,
    spine: true,
    spine_thickness_mm: none,
  ),
)
