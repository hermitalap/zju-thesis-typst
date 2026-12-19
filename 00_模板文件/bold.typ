// ============================================================================
// bold.typ — 中文描边加粗（仿宋/宋体无真实粗体，weight: 700 会静默失效）
// ============================================================================

// 单段描边加粗：默认描边 0.028em，可覆写
#let zju-bold(body, stroke-width: 0.028em) = text(stroke: stroke-width + black, body)

// 是否含 CJK 统一表意文字（U+4E00–U+9FFF）
#let zju-has-cjk(body) = repr(body).contains(regex("[一-鿿]"))

// 兼容别名（题名页等模块使用）
#let has-cjk = zju-has-cjk
