#import "../doc_theme.typ": *

// ═══════════════════════════════════════════════════════════════════════════
//  03_meta.typ — 第 2 章　论文信息与排版选项
// ═══════════════════════════════════════════════════════════════════════════

= 论文信息与排版选项

封面、中英文题名页、页眉与书脊的全部元信息统一维护在 `01_写作区/01_前置/00_论文信息.typ` 中。修改该文件并重新编译后，全书各处引用同步更新。

== 字典结构

`00_论文信息.typ` 定义了一个名为 `thesis-info` 的 Typst 字典，包含 `thesis`（论文基本信息）与 `options`（排版选项）两个子字典：

#code_block(lang: "typst", ```typst
#let thesis-info = (
  thesis: (
    title_zh: "浙江大学学位论文 Typst 模板使用示例文档",
    title_en: "Usage Guide and Example Document for the ...",
    author_zh: "示例作者",
    // 其余字段按文件内模板填写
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
```)

该文件采用 Typst 字典语法：键名后接冒号，字符串加双引号，条目以逗号分隔，数组使用圆括号表示（如 `("", "", "", "", "")`）。请保留 `thesis` 与 `options` 两个子字典及 `options` 中的全部九个键；`main.typ` 直接读取 `include_preface` 与 `include_postscript`，`90_参考文献.typ` 直接读取 `csl_standard`，删除这些键会导致编译报错。

== 题名、作者、导师与学科信息

#spec_item([title_zh / title_en], sig: [字符串 · 必填])[
  中英文论文题名。中文建议不超过 35 字，英文不超过 200 字符。封面同时排版中英文题名，中英文题名页分别引用 `title_zh` 与 `title_en`。题名页根据实测行数在 16 pt 至 9 pt 之间逐档缩号以避开校徽；缩至 9 pt 仍超出高度时，编译器会报错并提示精简题名。
]

#spec_item([author_zh / author_en / student_id], sig: [字符串])[
  `author_zh` 用于封面「申请人姓名」与书脊竖排；`student_id` 印于封面右上角「学号」栏。英文字段中当前仅 `title_en` 与 `defense_date_en` 参与版面渲染，其余英文信息保留于字典中备用。
]

#spec_item([supervisor_zh / co_supervisor_zh], sig: [字符串])[
  `supervisor_zh` 填入「指导教师（职称）」，姓名与职称间用全角空格分隔（如「李 四　教授」）。`co_supervisor_zh` 非空时在导师下方增加「合作导师」行，留空则隐藏该行。
]

#spec_item([major_zh / research_direction_zh / college_zh], sig: [字符串])[
  对应封面「专业名称」「研究方向」与「所在学院」。专业与学院按培养方案标准名称填写；`research_direction_zh` 留空时仍保留标签行。
]

== 封面顶部栏、日期与答辩信息

#spec_item([classification_code / unit_code / security_level], sig: [字符串])[
  对应封面顶部四栏（含学号）。分类号填学科对应类号（如 `R4`）；浙江大学单位代码固定为 `10335`；非涉密论文将 `security_level` 留空（勿填「公开」），模板仅输出空白下划线。
]

#spec_item([submit_date_zh], sig: [字符串 · 封面底部])[
  显示在封面底部居中，建议采用中文数字年月（如「二〇二七年三月」）。
]

#spec_item([defense_date_zh / defense_date_en], sig: [字符串])[
  答辩日期，分别印在中文题名页「答辩日期：」与英文题名页「Date of oral defence:」横线上，超宽时自动缩号；留空则保留空白横线。
]

#spec_item([reviewer\_\* / chair\_\* / committee\_\*], sig: [数组或字符串])[
  `reviewer_*` 与 `committee_*` 各为 5 项字符串数组，`chair_*` 为答辩委员会主席。当前版本题名页为评阅人与答辩委员会保留手写签名横线，不自动填入姓名。
]

== 排版选项

`options` 下的九个键控制参考文献标准、页边距、目录层级、双面打印与书脊输出：

#doc_table(
  columns: (12.6em, 6.6em, 1fr),
  head: ([键名], [默认值], [说明]),
  col-align: (left, center, left),
  size: 8.6pt,
  breakable: true,
  rows: (
    ([`csl_standard`], [`"2025"`], [参考文献国标版本。`"2025"` 为现行标准，`"2015"` 用于兼容旧稿。]),
    ([`margin_preset`], [`official_doc`], [页边距预设，支持 `official_doc`、`student_template` 与 `zjuthesis`。]),
    ([`toc_depth`], [`3`], [目录收录层级。`3` 收录章、节、三级节，`2` 仅收录章与节。]),
    ([`include_preface`], [`true`], [设为 `false` 时跳过引入「前言」。]),
    ([`include_postscript`], [`false`], [设为 `true` 时引入「后记」。]),
    ([`print_mode`], [`false`], [设为 `true` 时启用双面排版：奇偶页距镜像、每章从奇数页起、页码移至外侧。]),
    ([`binding_gutter_mm`], [`5`], [装订线宽度（mm），仅在 `print_mode: true` 时并入内侧页边距。]),
    ([`spine`], [`true`], [设为 `false` 时跳过独立书脊编译，`02_输出成品/` 仅输出正文 PDF。]),
    ([`spine_thickness_mm`], [`none`], [留 `none` 时按总页数自动测宽；填入数字则按该毫米数输出书脊。]),
  ),
  caption: [表 2-1　`options` 排版选项总表],
)

三档页边距预设（上 / 下 / 左 / 右，单位 cm）如下：`official_doc` 为 2.8 / 2.2 / 2.4 / 2.2（学校规定版式）；`student_template` 为 3.0 / 2.5 / 2.6 / 2.6（装订余量较大）；`zjuthesis` 为 2.0 / 2.0 / 2.5 / 2.5（窄边距）。页眉距上边界 2.0 cm，页脚距下边界 1.75 cm，不随预设改变。

#note_box(title: [电子版与送印版切换])[
  提交电子版时保持 `print_mode: false`（单面排版）。送印前改为 `print_mode: true`，并按装订方式设置 `binding_gutter_mm`（胶装通常为 5 mm，线圈装订为 8～10 mm）。双面模式下，系统在每章前自动补齐的偶数空白页不输出页眉、页脚与页码。
]
