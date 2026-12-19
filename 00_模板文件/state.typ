// ============================================================================
// state.typ — 整书渲染状态（分页区间 / 打印模式 / 目录深度 / 长表起点）
// ============================================================================

// 分页区间：roman = 前置罗马页码起始物理页；body = 正文阿拉伯页码起始物理页
#let zju-bounds = state("zju-bounds", (roman: 2147483647, body: 2147483647))

// 目录深度（2 = 章 + 节；3 = 再收三级标题）
#let zju-toc-depth = state("zju-toc-depth", 3)

// 双面印刷模式：镜像边距、奇数页起章、外侧页码、奇偶页眉
#let zju-print-mode = state("zju-print-mode", false)

// 跨页长表起始物理页（由 zju-long-table 在表体前写入）
#let zju-longtable-start = state("zju-longtable-start", 0)
