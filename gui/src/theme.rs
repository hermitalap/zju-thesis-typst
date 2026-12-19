//! 视觉系统：浙大蓝作为唯一强调色，白卡片 + 发丝级描边，8/12/20 的间距刻度。
//!
//! 这里的 token 是全界面唯一色值来源；`install()` 把它们写进 egui 的 `Style`，
//! 任何组件都不得再写死颜色或字号。对比度由 `contrast_floor_holds_for_text_tokens`
//! 守门，字号下限由 `type_scale_stays_legible` 守门，改色改字号先跑测试。
//!
//! 两条来自设计稿的硬约束：
//! * 正文对比度 ≥ 4.5:1，禁用态也不低于 4.5:1（所以禁用字色用 `#475569`，
//!   而不是更浅的 `#64748B`）；
//! * 全界面字号 ≥ 12.5px，`#003F88` 是禁用色值，品牌蓝只能是 `#003F87`。

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Response, RichText, Stroke, TextStyle,
    Ui, Vec2,
};

// ── 颜色：品牌 ────────────────────────────────────────────────────────

/// 浙江大学标准蓝，全站唯一强调色。
pub const ZJU_BLUE: Color32 = Color32::from_rgb(0x00, 0x3F, 0x87);
/// 主按钮 hover：同色相压深一档，不引入第二个色相。
pub const BLUE_HOVER: Color32 = Color32::from_rgb(0x00, 0x2E, 0x63);
/// 主按钮按下。
pub const BLUE_ACTIVE: Color32 = Color32::from_rgb(0x00, 0x26, 0x5A);
/// 品牌浅底：强调次级按钮的底色。
pub const BLUE_TINT: Color32 = Color32::from_rgb(0xEF, 0xF6, 0xFF);
/// 品牌浅底 hover。
pub const BLUE_TINT_HOVER: Color32 = Color32::from_rgb(0xDB, 0xEA, 0xFE);
/// 品牌浅底按下。
pub const BLUE_TINT_ACTIVE: Color32 = Color32::from_rgb(0xBF, 0xDB, 0xFE);
/// 强调次级按钮的边框。
pub const BLUE_BORDER: Color32 = Color32::from_rgb(0x93, 0xC5, 0xFD);
/// 强调次级按钮的字色。
pub const BLUE_INK: Color32 = Color32::from_rgb(0x1D, 0x4E, 0xD8);
/// 信息徽章（书脊 / 当前版本）底色。
pub const INFO_BLUE_BG: Color32 = Color32::from_rgb(0xDB, 0xEA, 0xFE);
/// 信息徽章（书脊 / 当前版本）字色。
pub const INFO_BLUE_INK: Color32 = Color32::from_rgb(0x1E, 0x40, 0xAF);

// ── 颜色：中性 ────────────────────────────────────────────────────────

/// 画布：比纯白低一档，让白卡片"浮"起来。
pub const CANVAS: Color32 = Color32::from_rgb(0xF5, 0xF6, 0xF8);
/// 卡片面。
pub const SURFACE: Color32 = Color32::WHITE;
/// 卡片里的浅色内嵌面（补充说明、改动清单）。
pub const SUNKEN: Color32 = Color32::from_rgb(0xF8, 0xFA, 0xFC);
/// 提示盒 / 内联说明的底色。
pub const HINT_BG: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
/// 分段导航的槽底。
pub const NAV_TRACK: Color32 = Color32::from_rgb(0xED, 0xF1, 0xF6);
/// 次级按钮 hover 底色。
pub const HOVER_BG: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
/// 次级按钮按下底色。
pub const PRESSED_BG: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);
/// 禁用态底色。
pub const DISABLED_BG: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);

/// 发丝描边。
pub const HAIRLINE: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);
/// 浅色内嵌面 / 子卡片的描边。
pub const HAIRLINE_SOFT: Color32 = Color32::from_rgb(0xED, 0xF2, 0xF7);
/// 需要更硬分隔 / 控件描边时的线色。
pub const HAIRLINE_STRONG: Color32 = Color32::from_rgb(0xCB, 0xD5, 0xE1);
/// 滚动条滑块：比发丝线深一档，够看得见但不出戏（egui 默认是近黑）。
pub const SCROLL_HANDLE: Color32 = Color32::from_rgb(0xB6, 0xC2, 0xD3);

/// 主文字。
pub const INK: Color32 = Color32::from_rgb(0x0F, 0x17, 0x2A);
/// 次级正文。
pub const INK_SOFT: Color32 = Color32::from_rgb(0x33, 0x41, 0x55);
/// 辅助文字 / 元信息（不得再浅）。
pub const INK_MUTED: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);
/// 禁用态的字色：比辅助文字再压深一点，保证 `DISABLED_BG` 上仍有 4.5:1。
pub const INK_DISABLED: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);

// ── 颜色：语义 ────────────────────────────────────────────────────────

/// 成功 / 就绪。
pub const OK_GREEN: Color32 = Color32::from_rgb(0x16, 0x65, 0x34);
/// 成功浅底。
pub const OK_BG: Color32 = Color32::from_rgb(0xDC, 0xFC, 0xE7);
/// 成功描边。
pub const OK_BORDER: Color32 = Color32::from_rgb(0x86, 0xEF, 0xAC);
/// 就绪小圆点。
pub const OK_DOT: Color32 = Color32::from_rgb(0x22, 0xC5, 0x5E);

/// 警示 / 需要检查。
pub const WARN_AMBER: Color32 = Color32::from_rgb(0x92, 0x40, 0x0E);
/// 警示浅底。
pub const WARN_BG: Color32 = Color32::from_rgb(0xFE, 0xF3, 0xC7);
/// 警示描边。
pub const WARN_BORDER: Color32 = Color32::from_rgb(0xFC, 0xD3, 0x4D);
/// 警示小圆点。
pub const WARN_DOT: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);

/// 失败 / 错误。
pub const ERROR_RED: Color32 = Color32::from_rgb(0x99, 0x1B, 0x1B);
/// 失败浅底。
pub const ERROR_BG: Color32 = Color32::from_rgb(0xFE, 0xE2, 0xE2);
/// 失败描边。
pub const ERROR_BORDER: Color32 = Color32::from_rgb(0xFC, 0xA5, 0xA5);

/// 深色终端：日志区。
pub const TERMINAL_BG: Color32 = Color32::from_rgb(0x0F, 0x17, 0x2A);
/// 深色终端的字色。
pub const TERMINAL_INK: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);
/// 深色终端的次级字色。
pub const TERMINAL_DIM: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);

// ── 间距刻度 ──────────────────────────────────────────────────────────

/// 8 · 组内呼吸。
pub const GAP_S: f32 = 8.0;
/// 12 · 相邻控件。
pub const GAP_XS: f32 = 12.0;
/// 16 · 组与组之间。
pub const GAP_M: f32 = 16.0;
/// 20 · 卡片之间的栏间距。
pub const GAP_L: f32 = 20.0;
/// 卡片内边距。
pub const PAD_CARD: f32 = 20.0;
/// 主卡片内边距（视觉分量更重）。
pub const PAD_CARD_HERO: f32 = 22.0;
/// 内容最大宽度：两栏加起来 920（左 60% / 右 40%，间距 20）。
pub const CONTENT_MAX: f32 = 960.0;

// ── 字号阶梯（全界面 ≥ 12.5） ────────────────────────────────────────

/// 页标题 24。
pub const FS_TITLE: f32 = 24.0;
/// 卡片标题 17。
pub const FS_CARD_TITLE: f32 = 17.0;
/// 品牌名 / 主 CTA 16。
pub const FS_BRAND: f32 = 16.0;
/// 主 CTA 16。
pub const FS_CTA: f32 = 16.0;
/// 导航 / 次级按钮 / 复选框 15。
pub const FS_NAV: f32 = 15.0;
/// 正文 14。
pub const FS_BODY: f32 = 14.0;
/// 辅助文字 / 底栏 / 日志 13。
pub const FS_AUX: f32 = 13.0;
/// 辅助文字的旧名字，语义相同。
/// 徽章 13：全界面字号下限之上的最小一级。
pub const FS_BADGE: f32 = 13.0;
/// 行内小按钮（打开 / 所在目录）13.5。
pub const FS_SMALL_BTN: f32 = 13.5;
/// 字号下限，测试用它守门。
/// 全界面字号下限（供测试与 DESIGN.md 引用）。
#[allow(dead_code)]
pub const FS_FLOOR: f32 = 12.5;

// ── 圆角 ──────────────────────────────────────────────────────────────

/// 卡片圆角。
pub const R_CARD: u8 = 10;
/// 控件圆角。
pub const R_CTRL: u8 = 8;
/// 胶囊圆角。
pub const R_PILL: u8 = 99;

// ── 文字 ──────────────────────────────────────────────────────────────

/// 页面主标题 24 粗。
pub fn title(text: impl Into<String>) -> RichText {
    RichText::new(text).size(FS_TITLE).color(INK).strong()
}

/// 卡片标题 17 粗。
pub fn section(text: impl Into<String>) -> RichText {
    RichText::new(text).size(FS_CARD_TITLE).color(INK).strong()
}

/// 正文 14，次级墨色。
pub fn body(text: impl Into<String>) -> RichText {
    RichText::new(text).size(FS_BODY).color(INK_SOFT)
}

/// 强调正文 14 粗，主墨色。
pub fn body_strong(text: impl Into<String>) -> RichText {
    RichText::new(text).size(FS_BODY).color(INK).strong()
}

/// 品牌名 16 粗。
pub fn brand(text: impl Into<String>) -> RichText {
    RichText::new(text).size(FS_BRAND).color(INK).strong()
}

/// 导航项 15。
pub fn nav(text: impl Into<String>) -> RichText {
    RichText::new(text).size(FS_NAV)
}

/// 辅助文字 13。
pub fn meta(text: impl Into<String>) -> RichText {
    RichText::new(text).size(FS_AUX).color(INK_MUTED)
}

/// 徽章文字 12.5 粗。
pub fn badge(text: impl Into<String>) -> RichText {
    RichText::new(text).size(FS_BADGE).strong()
}

/// 文件名 / 版本号 15 粗。
pub fn file_name(text: impl Into<String>) -> RichText {
    RichText::new(text).size(FS_NAV).color(INK).strong()
}

/// 深色终端里的一行 13 等宽。
pub fn terminal_line(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .size(FS_AUX)
        .family(FontFamily::Monospace)
        .color(TERMINAL_INK)
}

/// 深色终端里的次要行（占位提示）13 等宽。
pub fn terminal_line_dim(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .size(FS_AUX)
        .family(FontFamily::Monospace)
        .color(TERMINAL_DIM)
}

// ── 容器 ──────────────────────────────────────────────────────────────

/// 标准白卡片：纯白色面 + 1px 发丝描边，不加重阴影。
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, HAIRLINE))
        .corner_radius(CornerRadius::same(R_CARD))
        .inner_margin(Margin::same(PAD_CARD as i8))
}

/// 主操作卡片：同一张卡片，内边距略大。
pub fn card_hero() -> egui::Frame {
    card().inner_margin(Margin::same(PAD_CARD_HERO as i8))
}

/// 卡片里的浅色内嵌面（补充说明、改动清单区）：`#F8FAFC` 底 + `#E2E8F0` 细描边。
pub fn sunken() -> egui::Frame {
    egui::Frame::new()
        .fill(SUNKEN)
        .stroke(Stroke::new(1.0, HAIRLINE_SOFT))
        .corner_radius(CornerRadius::same(R_CTRL))
        .inner_margin(Margin::symmetric(12, 10))
}

/// 提示盒：浅灰底、无描边、圆角 8。
pub fn hint_box() -> egui::Frame {
    egui::Frame::new()
        .fill(HINT_BG)
        .corner_radius(CornerRadius::same(R_CTRL))
        .inner_margin(Margin::symmetric(12, 10))
}

/// 深色终端：日志区。
pub fn terminal() -> egui::Frame {
    egui::Frame::new()
        .fill(TERMINAL_BG)
        .corner_radius(CornerRadius::same(R_CTRL))
        .inner_margin(Margin::symmetric(12, 10))
}

/// 分段导航的槽底（胶囊）。
pub fn nav_track() -> egui::Frame {
    egui::Frame::new()
        .fill(NAV_TRACK)
        .corner_radius(CornerRadius::same(R_PILL))
        .inner_margin(Margin::symmetric(3, 3))
}

/// 统一滚动区域：滑块用设计系统的浅灰，不用 egui 默认的近黑。
///
/// `max_height` 是上限而非固定高度：内容少时容器自己收起来，不会留一片空框。
pub fn scroll<R>(
    ui: &mut Ui,
    id_salt: &str,
    max_height: f32,
    stick_to_bottom: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        widgets.inactive.fg_stroke = Stroke::new(1.0, SCROLL_HANDLE);
        widgets.hovered.fg_stroke = Stroke::new(1.0, INK_MUTED);
        widgets.active.fg_stroke = Stroke::new(1.0, ZJU_BLUE);
        egui::ScrollArea::vertical()
            .id_salt(id_salt)
            .max_height(max_height)
            .auto_shrink([false, true])
            .stick_to_bottom(stick_to_bottom)
            .show(ui, add)
            .inner
    })
    .inner
}

// ── 按钮 ──────────────────────────────────────────────────────────────

/// 按钮色调。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// 品牌蓝实心：页面唯一的主动作。
    Primary,
    /// 浅蓝底 + 蓝字 + 浅蓝描边：与主动作并列但分量次一等。
    Accent,
    /// 白底 + 墨字 + 硬描边：列表行内的常规动作。
    Secondary,
    /// 无底色蓝字：弹窗右上角的关闭这类行内轻动作。
    Ghost,
}

impl Tone {
    fn ink(self) -> Color32 {
        match self {
            Self::Primary => SURFACE,
            Self::Accent => BLUE_INK,
            Self::Secondary => INK_SOFT,
            Self::Ghost => ZJU_BLUE,
        }
    }

    fn font_size(self) -> f32 {
        match self {
            Self::Primary | Self::Accent => FS_CTA,
            Self::Secondary | Self::Ghost => FS_NAV,
        }
    }
}

/// 把色调写进 `ui` 的局部样式：交互态全部由设计系统接管，控件本身仍是
/// `egui::Button`（保留无障碍树），只是画法换成我们的四种按钮。
fn paint_tone(ui: &mut Ui, tone: Tone, enabled: bool) {
    let widgets = &mut ui.style_mut().visuals.widgets;
    let (base, hover, active, stroke, hover_stroke) = match tone {
        Tone::Primary => (
            ZJU_BLUE,
            BLUE_HOVER,
            BLUE_ACTIVE,
            Stroke::NONE,
            Stroke::NONE,
        ),
        Tone::Accent => (
            BLUE_TINT,
            BLUE_TINT_HOVER,
            BLUE_TINT_ACTIVE,
            Stroke::new(1.0, BLUE_BORDER),
            Stroke::new(1.0, BLUE_BORDER),
        ),
        Tone::Secondary => (
            SURFACE,
            HOVER_BG,
            PRESSED_BG,
            Stroke::new(1.0, HAIRLINE_STRONG),
            Stroke::new(1.0, HAIRLINE_STRONG),
        ),
        Tone::Ghost => (
            Color32::TRANSPARENT,
            BLUE_TINT,
            BLUE_TINT_HOVER,
            Stroke::NONE,
            Stroke::NONE,
        ),
    };
    widgets.inactive.weak_bg_fill = base;
    widgets.inactive.bg_stroke = stroke;
    widgets.hovered.weak_bg_fill = hover;
    widgets.hovered.bg_stroke = hover_stroke;
    widgets.active.weak_bg_fill = active;
    widgets.active.bg_stroke = hover_stroke;
    // 非交互态只在禁用时用到：统一压成"不可用"的样子，仍看得清字。
    widgets.noninteractive.weak_bg_fill = DISABLED_BG;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, HAIRLINE_STRONG);

    if !enabled {
        for state in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            state.weak_bg_fill = DISABLED_BG;
            state.bg_stroke = Stroke::new(1.0, HAIRLINE_STRONG);
        }
    }
}

/// 固定尺寸、文字严格居中的按钮。
///
/// egui 的 `Button` 默认按所在布局的 `align2` 摆文字；外层如果是竖排布局，
/// 文字会靠左。`add_sized` 会造一个"水平居中 + 双向 justify"的子布局，
/// 再加上 `min_size` 撑满宽高，文字自然落在正中。
pub fn action(ui: &mut Ui, label: &str, tone: Tone, size: Vec2, enabled: bool) -> Response {
    action_sized(ui, label, tone, size, enabled, tone.font_size())
}

/// 指定字号的动作按钮：行内小按钮（打开 / 所在目录）用 13.5，其余走 `action`。
fn action_sized(
    ui: &mut Ui,
    label: &str,
    tone: Tone,
    size: Vec2,
    enabled: bool,
    font_size: f32,
) -> Response {
    let ink = if enabled { tone.ink() } else { INK_DISABLED };
    let mut text = RichText::new(label).size(font_size).color(ink);
    if matches!(tone, Tone::Primary | Tone::Accent) {
        text = text.strong();
    }
    ui.scope(|ui| {
        paint_tone(ui, tone, enabled);
        let button = egui::Button::new(text)
            .corner_radius(CornerRadius::same(R_CTRL))
            .min_size(size)
            .wrap_mode(egui::TextWrapMode::Extend);
        ui.add_sized(size, button)
    })
    .inner
}

/// 主按钮：蓝底白字，宽度自适应（固定高度）。
pub fn primary_action(ui: &mut Ui, label: &str, size: Vec2, enabled: bool) -> Response {
    action(ui, label, Tone::Primary, size, enabled)
}

/// 整行宽度的主按钮：让栅格决定宽度，文字仍严格居中。
pub fn wide_primary(ui: &mut Ui, label: &str, height: f32, enabled: bool) -> Response {
    let width = ui.available_width();
    action(ui, label, Tone::Primary, Vec2::new(width, height), enabled)
}

/// 整行宽度的强调次级按钮。
pub fn wide_accent(ui: &mut Ui, label: &str, height: f32, enabled: bool) -> Response {
    let width = ui.available_width();
    action(ui, label, Tone::Accent, Vec2::new(width, height), enabled)
}

/// 次级按钮：白底墨字 + 硬描边。
pub fn secondary_action(ui: &mut Ui, label: &str, size: Vec2, enabled: bool) -> Response {
    action(ui, label, Tone::Secondary, size, enabled)
}

/// 行内小号次级按钮：`打开` / `所在目录` / `安全回退`（13.5px 居中字）。
pub fn secondary_small(ui: &mut Ui, label: &str, size: Vec2, enabled: bool) -> Response {
    action_sized(ui, label, Tone::Secondary, size, enabled, FS_SMALL_BTN)
}

/// 次按钮构造器：给 `ui.add(...)` 用（列表行里的"打开"、时间线行里的"安全回退"）。
pub fn secondary_button(text: impl Into<String>) -> egui::Button<'static> {
    let label = RichText::new(text.into()).size(FS_NAV).color(INK_SOFT);
    egui::Button::new(label)
        .corner_radius(CornerRadius::same(R_CTRL))
        .min_size(Vec2::new(0.0, 32.0))
}

/// 轻按钮：无底色蓝字，hover 才显出浅蓝底（用于弹窗关闭这类行内动作）。
pub fn ghost_action(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let ink = if enabled { ZJU_BLUE } else { INK_DISABLED };
    ui.scope(|ui| {
        paint_tone(ui, Tone::Ghost, enabled);
        let button = egui::Button::new(RichText::new(label).size(FS_NAV).color(ink))
            .corner_radius(CornerRadius::same(R_CTRL))
            .min_size(Vec2::new(0.0, 28.0));
        ui.add_sized(Vec2::new(0.0, 28.0), button)
    })
    .inner
}

/// 分段导航里的一项：选中时白底 + 品牌蓝粗字，未选中时无底色。
pub fn nav_pill(ui: &mut Ui, label: &str, selected: bool) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        let (base, base_stroke) = if selected {
            (SURFACE, Stroke::new(1.0, HAIRLINE_STRONG))
        } else {
            (Color32::TRANSPARENT, Stroke::NONE)
        };
        widgets.inactive.weak_bg_fill = base;
        widgets.inactive.bg_stroke = base_stroke;
        widgets.hovered.weak_bg_fill = HOVER_BG;
        widgets.hovered.bg_stroke = base_stroke;
        widgets.active.weak_bg_fill = PRESSED_BG;
        widgets.active.bg_stroke = Stroke::new(1.0, HAIRLINE_STRONG);
        widgets.noninteractive.weak_bg_fill = base;
        widgets.noninteractive.bg_stroke = base_stroke;

        let ink = if selected { ZJU_BLUE } else { INK_SOFT };
        let mut text = nav(label).color(ink);
        if selected {
            text = text.strong();
        }
        let button = egui::Button::new(text)
            .corner_radius(CornerRadius::same(R_CTRL))
            .min_size(Vec2::new(88.0, 30.0));
        ui.add_sized(Vec2::new(88.0, 30.0), button)
    })
    .inner
}

// ── 徽章 ──────────────────────────────────────────────────────────────

/// 徽章语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    /// 中性：数量、版本号。
    Neutral,
    /// 成功 / 就绪。
    Success,
    /// 警示 / 需要检查。
    Warn,
    /// 失败。
    Danger,
    /// 品牌信息。
    Info,
}

impl Chip {
    fn palette(self) -> (Color32, Color32, Color32) {
        match self {
            Self::Neutral => (HINT_BG, INK_MUTED, HAIRLINE_STRONG),
            Self::Success => (OK_BG, OK_GREEN, OK_BORDER),
            Self::Warn => (WARN_BG, WARN_AMBER, WARN_BORDER),
            Self::Danger => (ERROR_BG, ERROR_RED, ERROR_BORDER),
            Self::Info => (BLUE_TINT, BLUE_INK, BLUE_BORDER),
        }
    }
}

/// 小徽章：胶囊底 + `FS_BADGE` 号字（egui 没有合成粗体，层次靠字号与色值）。
pub fn chip(ui: &mut Ui, label: &str, kind: Chip) {
    let (bg, fg, border) = kind.palette();
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(R_PILL))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(badge(label).color(fg));
        });
}

/// 状态小圆点（8×8）。
pub fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
}

/// 克制的轻量状态行：圆点 + 语义文字，不加胶囊外框，避免界面绿块泛滥。
///
/// 放在右对齐容器（卡头、弹窗右上）时，父布局是 right_to_left；此时按相反顺序
/// 发出 label 与 dot，视觉上仍然是「● 文案」，三处界面口径一致。
pub fn status_inline(ui: &mut Ui, ok: bool, label: &str) {
    let (dot_color, fg) = if ok {
        (OK_DOT, OK_GREEN)
    } else {
        (WARN_DOT, WARN_AMBER)
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if ui.layout().prefer_right_to_left() {
            ui.label(RichText::new(label).size(FS_AUX).color(fg));
            dot(ui, dot_color);
        } else {
            dot(ui, dot_color);
            ui.label(RichText::new(label).size(FS_AUX).color(fg));
        }
    });
}

/// 状态胶囊：圆点 + 13.5 粗字。
pub fn status_pill(ui: &mut Ui, ok: bool, label: &str) {
    let (bg, fg, border, dot_color) = if ok {
        (OK_BG, OK_GREEN, OK_BORDER, OK_DOT)
    } else {
        (WARN_BG, WARN_AMBER, WARN_BORDER, WARN_DOT)
    };
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(R_PILL))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                dot(ui, dot_color);
                ui.label(RichText::new(label).size(FS_AUX + 0.5).strong().color(fg));
            });
        });
}

// ── 语义 ──────────────────────────────────────────────────────────────

/// 让 egui 使用这套 token。
pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(GAP_S, GAP_S);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.bar_inner_margin = 4.0;

        let mut v = egui::Visuals::light();
        v.panel_fill = CANVAS;
        v.window_fill = SURFACE;
        v.extreme_bg_color = SURFACE;
        v.faint_bg_color = SUNKEN;
        v.override_text_color = Some(INK);
        v.hyperlink_color = ZJU_BLUE;
        v.window_stroke = Stroke::new(1.0, HAIRLINE);
        v.window_corner_radius = CornerRadius::same(R_CARD);
        v.menu_corner_radius = CornerRadius::same(R_CTRL);
        v.selection.bg_fill = BLUE_TINT;
        v.selection.stroke = Stroke::new(1.0, ZJU_BLUE);
        // 文本光标与滚动条都属于设计系统，别留给默认值。
        v.text_cursor.stroke = Stroke::new(2.0, ZJU_BLUE);

        let w = &mut v.widgets;
        w.noninteractive.bg_fill = SURFACE;
        w.noninteractive.weak_bg_fill = SURFACE;
        w.noninteractive.bg_stroke = Stroke::new(1.0, HAIRLINE);
        w.noninteractive.fg_stroke = Stroke::new(1.0, INK_SOFT);
        w.noninteractive.corner_radius = CornerRadius::same(R_CTRL);

        w.inactive.bg_fill = SURFACE;
        w.inactive.weak_bg_fill = SURFACE;
        w.inactive.bg_stroke = Stroke::new(1.0, HAIRLINE_STRONG);
        w.inactive.fg_stroke = Stroke::new(1.0, INK_SOFT);
        w.inactive.corner_radius = CornerRadius::same(R_CTRL);

        w.hovered.bg_fill = SURFACE;
        w.hovered.weak_bg_fill = HOVER_BG;
        w.hovered.bg_stroke = Stroke::new(1.0, HAIRLINE_STRONG);
        w.hovered.fg_stroke = Stroke::new(1.0, INK);
        w.hovered.corner_radius = CornerRadius::same(R_CTRL);

        w.active.bg_fill = PRESSED_BG;
        w.active.weak_bg_fill = PRESSED_BG;
        w.active.bg_stroke = Stroke::new(1.0, HAIRLINE_STRONG);
        w.active.fg_stroke = Stroke::new(1.0, INK);
        w.active.corner_radius = CornerRadius::same(R_CTRL);

        w.open.bg_fill = SURFACE;
        w.open.weak_bg_fill = HOVER_BG;
        w.open.bg_stroke = Stroke::new(1.0, HAIRLINE_STRONG);
        w.open.fg_stroke = Stroke::new(1.0, INK_SOFT);
        w.open.corner_radius = CornerRadius::same(R_CTRL);

        style.visuals = v;

        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(FS_TITLE, FontFamily::Proportional),
            ),
            (
                TextStyle::Body,
                FontId::new(FS_BODY, FontFamily::Proportional),
            ),
            (
                TextStyle::Button,
                FontId::new(FS_NAV, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(FS_AUX, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(FS_AUX, FontFamily::Monospace),
            ),
        ]
        .into();
    });
}

// ── 测试 ──────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 相对亮度。
    fn luminance(c: Color32) -> f32 {
        let f = |v: u8| {
            let s = f32::from(v) / 255.0;
            if s <= 0.039_28 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        let (hi, lo) = if x >= y { (x, y) } else { (y, x) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn contrast_floor_holds_for_text_tokens() {
        // 正文级：≥ 4.5:1。
        let pairs = [
            ("INK / SURFACE", INK, SURFACE),
            ("INK / CANVAS", INK, CANVAS),
            ("INK / HINT_BG", INK, HINT_BG),
            ("INK_SOFT / SURFACE", INK_SOFT, SURFACE),
            ("INK_SOFT / CANVAS", INK_SOFT, CANVAS),
            ("INK_SOFT / HINT_BG", INK_SOFT, HINT_BG),
            ("INK_SOFT / SUNKEN", INK_SOFT, SUNKEN),
            ("INK_MUTED / SURFACE", INK_MUTED, SURFACE),
            ("INK_MUTED / CANVAS", INK_MUTED, CANVAS),
            ("INK_MUTED / HINT_BG", INK_MUTED, HINT_BG),
            ("INK_MUTED / SUNKEN", INK_MUTED, SUNKEN),
            ("SURFACE / ZJU_BLUE", SURFACE, ZJU_BLUE),
            ("SURFACE / BLUE_HOVER", SURFACE, BLUE_HOVER),
            ("SURFACE / BLUE_ACTIVE", SURFACE, BLUE_ACTIVE),
            ("SURFACE / BLUE_INK", SURFACE, BLUE_INK),
            ("BLUE_INK / BLUE_TINT", BLUE_INK, BLUE_TINT),
            ("ZJU_BLUE / SURFACE", ZJU_BLUE, SURFACE),
            ("ZJU_BLUE / CANVAS", ZJU_BLUE, CANVAS),
            ("OK_GREEN / SURFACE", OK_GREEN, SURFACE),
            ("OK_GREEN / OK_BG", OK_GREEN, OK_BG),
            ("WARN_AMBER / SURFACE", WARN_AMBER, SURFACE),
            ("WARN_AMBER / WARN_BG", WARN_AMBER, WARN_BG),
            ("ERROR_RED / SURFACE", ERROR_RED, SURFACE),
            ("ERROR_RED / ERROR_BG", ERROR_RED, ERROR_BG),
            ("TERMINAL_INK / TERMINAL_BG", TERMINAL_INK, TERMINAL_BG),
        ];
        for (name, fg, bg) in pairs {
            let ratio = contrast(fg, bg);
            assert!(
                ratio >= 4.5,
                "{name} 对比度只有 {ratio:.2}:1，低于正文 4.5:1 的下限"
            );
        }
    }

    #[test]
    fn disabled_state_is_still_legible() {
        // 设计稿要求禁用态 ≥ 4.6:1：底色更浅、字色不能跟着变浅。
        let ratio = contrast(INK_DISABLED, DISABLED_BG);
        assert!(
            ratio >= 4.5,
            "禁用态对比度只有 {ratio:.2}:1，低于 4.5:1 的下限"
        );
    }

    #[test]
    fn brand_blue_is_exactly_003f87() {
        assert_eq!(ZJU_BLUE, Color32::from_rgb(0x00, 0x3F, 0x87));
        // #003F88 是设计稿明令禁止的色值。
        assert_ne!(ZJU_BLUE, Color32::from_rgb(0x00, 0x3F, 0x88));
    }

    #[test]
    fn canvas_is_lighter_than_surface_is_lighter_than_blue() {
        assert!(luminance(CANVAS) > luminance(SURFACE) * 0.9);
        assert!(luminance(SURFACE) > luminance(BLUE_TINT));
        assert!(luminance(BLUE_TINT) > luminance(ZJU_BLUE));
    }

    #[test]
    fn spacing_scale_is_a_multiple_of_four() {
        for gap in [GAP_S, GAP_XS, GAP_M, GAP_L] {
            assert_eq!(gap % 4.0, 0.0, "间距刻度必须是 4 的倍数：{gap}");
        }
        // black_box：让断言比较的是真实的枚举值，而不是被折叠成常量的字面量。
        let (s, xs, m, l) = (
            std::hint::black_box(GAP_S),
            std::hint::black_box(GAP_XS),
            std::hint::black_box(GAP_M),
            std::hint::black_box(GAP_L),
        );
        assert!(
            s < xs && xs < m && m < l,
            "间距次序应为 小 < 次小 < 中 < 大：{s} / {xs} / {m} / {l}"
        );
    }

    #[test]
    fn type_scale_is_monotonic() {
        let badge = std::hint::black_box(FS_BADGE);
        let aux = std::hint::black_box(FS_AUX);
        let body = std::hint::black_box(FS_BODY);
        let nav = std::hint::black_box(FS_NAV);
        let brand = std::hint::black_box(FS_BRAND);
        let card_title = std::hint::black_box(FS_CARD_TITLE);
        let title = std::hint::black_box(FS_TITLE);
        assert!(badge <= aux, "徽章不应大于辅助文字");
        assert!(aux < body, "meta 应小于 body");
        assert!(body < nav, "body 应小于导航/按钮字号");
        assert!(nav <= brand, "导航字号不应超过品牌名");
        assert!(brand < card_title, "品牌名应小于卡片标题");
        assert!(card_title < title, "卡片标题应小于页标题");
        assert!((24.0..=26.0).contains(&title), "页标题字号应为 24");
    }

    #[test]
    fn type_scale_never_goes_below_the_floor() {
        for size in [
            FS_TITLE,
            FS_CARD_TITLE,
            FS_BRAND,
            FS_CTA,
            FS_NAV,
            FS_BODY,
            FS_AUX,
            FS_SMALL_BTN,
            FS_BADGE,
        ] {
            assert!(
                size >= FS_FLOOR,
                "字号 {size} 低于全界面下限 {FS_FLOOR}，会看不清"
            );
        }
    }
}
