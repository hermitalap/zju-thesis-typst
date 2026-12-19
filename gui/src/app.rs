//! 主界面：顶栏（品牌 · 两段导航 · 环境状态胶囊）+ 两个视图 + 三个弹窗。
//!
//! 产品定位是「薄薄的纯 Typst 编译与版本启动器」：这里不编辑任何论文信息，只负责把
//! `typst compile` / `typst query` 流水线跑起来、把成品递到用户手上、把写作进度安全地
//! 存回本项目自己的 Git 历史。
//!
//! 三条硬约束写在这里，改界面时别破坏：
//! 1. 颜色/字号/间距只从 `theme` 取，中文文案只从 `text` 取（`--smoke-test` 会
//!    逐一做缺字检查）；
//! 2. 长任务（编译、探测、Git）一律在后台线程跑，主循环只收消息，任何一帧都不许阻塞；
//! 3. 破坏性动作（回退、撤销）必须先过确认弹窗，且 Git 侧一定先备份 ref。

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Id, Layout, Margin, RichText, Sense, Stroke,
    StrokeKind, UiBuilder, vec2,
};

use crate::builder::{self, BuildEvent};
use crate::env_check::{self, EnvReport};
use crate::git_ops::{
    self, BackupEntry, Change, ChangeStatus, Git, HistoryEntry, RepoState, Rollback, SaveOutcome,
};
use crate::project::Project;
use crate::text;
use crate::theme as t;

/// 顶栏高度。
const TOP_BAR_H: f32 = 56.0;
/// 底栏高度（左右各一段文字，不做多行）。
const STATUS_BAR_H: f32 = 32.0;
/// 展开的技术日志可视高度。
const LOG_H: f32 = 160.0;
/// 改动清单滚动上限（空态不撑高，自然收紧）。
const CHANGES_MAX_H: f32 = 168.0;
/// 版本时间线滚动上限（内容少时自适应，不留大块空白）。
const TIMELINE_MAX_H: f32 = 400.0;
/// 界面里最多保留的日志行数（超过就丢最早的一半）。
const LOG_KEEP: usize = 600;
/// 提示条自动消失的秒数。
const NOTICE_SECS: u64 = 12;
/// 截图文件名（顺序即拍摄顺序）。
const CAPTURE_NAMES: [&str; 4] = [
    "01-publish",
    "02-history",
    "03-env-modal",
    "04-confirm-rollback",
];
/// 截图前最多等多少帧（约 4.5 秒），超时也硬拍，避免卡死。
const CAPTURE_MAX_WARM: u32 = 150;

// ──────────────────────────────────────────────────────────────────────
// 状态
// ──────────────────────────────────────────────────────────────────────

/// 两个页面：产品只有这两个视图，不再有第三个入口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    /// 编译出版。
    Publish,
    /// 版本管理。
    History,
}

impl View {
    const ALL: [Self; 2] = [Self::Publish, Self::History];

    fn label(self) -> &'static str {
        match self {
            Self::Publish => text::NAV_PUBLISH,
            Self::History => text::NAV_HISTORY,
        }
    }
}

/// 快捷入口的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rail {
    Writing,
    Output,
    Vscode,
    Guide,
    Manual,
}

impl Rail {
    /// 右栏五个快捷入口的顺序（供单测锁定；界面上 Vscode 独占主位，其余四项排成 2×2 网格）。
    #[cfg_attr(not(test), allow(dead_code))]
    const ALL: [Rail; 5] = [
        Rail::Writing,
        Rail::Output,
        Rail::Vscode,
        Rail::Guide,
        Rail::Manual,
    ];

    /// 对称 2×2 快捷入口（排除已置顶的「用 VS Code 打开」，杜绝重复按钮）。
    const QUICK_GRID: [Rail; 4] = [Rail::Writing, Rail::Output, Rail::Guide, Rail::Manual];

    fn label(self) -> &'static str {
        match self {
            Self::Writing => text::RAIL_WRITING,
            Self::Output => text::RAIL_OUTPUT,
            Self::Vscode => text::RAIL_VSCODE,
            Self::Guide => text::RAIL_GUIDE,
            Self::Manual => text::RAIL_MANUAL,
        }
    }
}

/// 一次编译的最终结论。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    Success,
    Failed(String),
    Stopped,
}

/// 编译现场（日志、进度、结论）。
#[derive(Debug, Default)]
struct BuildState {
    progress: f32,
    stage: String,
    running: bool,
    started: Option<Instant>,
    elapsed: f32,
    diagnosis: Option<String>,
    outcome: Option<Outcome>,
    log: Vec<String>,
    log_open: bool,
    /// 最近一次成功编译实测到的主论文页数。
    pages: Option<u32>,
}

/// 底部状态条里的提示（浮动气泡，不用预留版面）。
#[derive(Debug, Clone)]
struct Notice {
    ok: bool,
    message: String,
    at: Instant,
}

/// 版本管理页一次读取的全部数据。
#[derive(Debug, Default)]
struct HistoryData {
    /// 本地历史是否可用（没有 `.git` / 没有 git 时按钮要安全禁用）。
    repo: RepoState,
    changes: Vec<Change>,
    history: Vec<HistoryEntry>,
    backups: Vec<BackupEntry>,
    head: String,
}

/// Git 动作的回执。
enum GitOp {
    Saved(Result<SaveOutcome, String>),
    Rolled(Result<Rollback, String>),
    Restored(Result<Rollback, String>),
    Initialized(Result<(), String>),
}

/// 待确认的破坏性动作。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Confirm {
    Rollback { hash: String, short: String },
    Undo { reference: String },
}

/// `--capture` 的拍摄状态机。
struct Capture {
    dir: PathBuf,
    index: usize,
    warm: u32,
    rx: Option<Receiver<Result<PathBuf, String>>>,
    done: bool,
    closed: bool,
}

impl Capture {
    fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self {
            dir,
            index: 0,
            warm: 0,
            rx: None,
            done: false,
            closed: false,
        }
    }
}

/// 应用主体。
pub struct App {
    project: Project,
    view: View,
    env: Option<EnvReport>,
    env_rx: Option<Receiver<EnvReport>>,
    env_open: bool,
    build: BuildState,
    build_rx: Option<Receiver<BuildEvent>>,
    artifacts: Vec<builder::Artifact>,
    git_error: Option<String>,
    history_data: HistoryData,
    hist_rx: Option<Receiver<Result<HistoryData, String>>>,
    git_busy: bool,
    git_rx: Option<Receiver<GitOp>>,
    remark: String,
    notice: Option<Notice>,
    confirm: Option<Confirm>,
    log_modal: bool,
    capture: Option<Capture>,
}

impl App {
    /// 建立界面并立刻发起一次后台环境探测。
    pub fn new(
        creation_context: &eframe::CreationContext<'_>,
        project: Project,
        capture: Option<PathBuf>,
    ) -> Self {
        t::install(&creation_context.egui_ctx);
        let artifacts = builder::artifacts(&project);
        let mut app = Self {
            project,
            view: View::Publish,
            env: None,
            env_rx: None,
            env_open: false,
            build: BuildState::default(),
            build_rx: None,
            artifacts,
            git_error: None,
            history_data: HistoryData::default(),
            hist_rx: None,
            git_busy: false,
            git_rx: None,
            remark: String::new(),
            notice: None,
            confirm: None,
            log_modal: false,
            capture: capture.map(Capture::new),
        };
        app.reload_env(&creation_context.egui_ctx);
        // 底栏「当前版本」在编译出版页也要显示，所以历史在启动时就预取一次，
        // 而不是等用户第一次点开「版本管理」。
        app.reload_history(&creation_context.egui_ctx);
        app
    }

    // ── 后台任务 ─────────────────────────────────────────────────────

    /// 重新探测环境（后台线程，结果回到 `env`）。
    fn reload_env(&mut self, ctx: &egui::Context) {
        if self.env_rx.is_some() {
            return;
        }
        let project = self.project.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(EnvReport::probe(&project));
        });
        self.env_rx = Some(rx);
        ctx.request_repaint();
    }

    /// 读取改动列表 + 版本时间线 + 备份（后台线程）。
    fn reload_history(&mut self, ctx: &egui::Context) {
        if self.hist_rx.is_some() {
            return;
        }
        let project = self.project.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<HistoryData> {
                // 只认「本项目自己的 .git」：发行包解压到别人的仓库里时，绝不拿
                // 父仓库的状态冒充本项目改动，而是明确告诉界面「还没启用」。
                let repo = git_ops::repo_state(&project);
                if repo != RepoState::Ready {
                    return Ok(HistoryData {
                        repo,
                        ..HistoryData::default()
                    });
                }
                let git = Git::open(&project)?;
                let history = git.history(git_ops::HISTORY_LIMIT)?;
                // 「当前版本」对准写作区时间线：取最近一条触及 `01_写作区/` 的提交。
                // 仓库 HEAD 可能是 GUI / 打包等提交，直接显示会让版本号与列表对不上。
                let head = history
                    .first()
                    .map(|entry| entry.short.clone())
                    .unwrap_or_else(|| git.head_short());
                Ok(HistoryData {
                    repo,
                    changes: git.changes()?,
                    history,
                    backups: git.list_backups(),
                    head,
                })
            })()
            .map_err(|err| format!("{err:#}"));
            let _ = tx.send(result);
        });
        self.hist_rx = Some(rx);
        ctx.request_repaint();
    }

    fn set_view(&mut self, view: View, ctx: &egui::Context) {
        if self.view == view {
            return;
        }
        self.view = view;
        if view == View::History {
            self.reload_history(ctx);
        }
    }

    /// 主循环里的收信人：所有后台结果都在这里落到界面状态上。
    fn pump(&mut self, ctx: &egui::Context) {
        if let Some(result) = take_result(&mut self.env_rx) {
            match result {
                Ok(report) => self.env = Some(report),
                Err(()) => self.notify(false, text::ENV_HAS_ISSUES.to_owned()),
            }
        }

        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = &self.build_rx {
            loop {
                match receiver.try_recv() {
                    Ok(event) => events.push(event),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for event in events {
            self.apply_build_event(event);
        }
        if disconnected && self.build.running {
            self.build.running = false;
            self.build_rx = None;
            self.build.outcome = Some(Outcome::Failed(text::PUB_FAILED_HINT.to_owned()));
        }
        if self.build.running {
            if let Some(started) = self.build.started {
                self.build.elapsed = started.elapsed().as_secs_f32();
            }
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        if let Some(result) = take_result(&mut self.hist_rx) {
            match result {
                Ok(Ok(data)) => {
                    self.history_data = data;
                    self.git_error = None;
                }
                Ok(Err(err)) => {
                    self.git_error = Some(format!("{} {err}", text::HIST_CHANGES_FAILED))
                }
                Err(()) => self.git_error = Some(text::HIST_CHANGES_FAILED.to_owned()),
            }
        }

        if let Some(result) = take_result(&mut self.git_rx) {
            self.git_busy = false;
            match result {
                Ok(op) => self.apply_git_op(op, ctx),
                Err(()) => self.notify(false, text::HIST_CHANGES_FAILED.to_owned()),
            }
        }
    }

    /// 把一次 Git 回执落到提示条上。
    fn apply_git_op(&mut self, op: GitOp, ctx: &egui::Context) {
        match op {
            GitOp::Saved(Ok(SaveOutcome::Committed { short, .. })) => {
                self.remark.clear();
                self.notify(true, text::saved(&short));
                self.reload_history(ctx);
            }
            GitOp::Saved(Ok(SaveOutcome::NothingToDo)) => {
                self.notify(true, text::HIST_NOTHING_TO_SAVE.to_owned());
            }
            GitOp::Saved(Err(err)) => {
                self.notify(false, format!("{} {err}", text::HIST_SAVE_FAILED));
            }
            GitOp::Rolled(Ok(rollback)) => {
                self.notify(true, text::rollback_ok(&rollback.short, &rollback.backup));
                self.reload_history(ctx);
            }
            GitOp::Rolled(Err(err)) => {
                self.notify(false, format!("{} {err}", text::HIST_ROLLBACK_FAILED));
            }
            GitOp::Restored(Ok(rollback)) => {
                self.notify(true, text::rollback_ok(&rollback.short, &rollback.backup));
                self.reload_history(ctx);
            }
            GitOp::Restored(Err(err)) => {
                self.notify(false, format!("{} {err}", text::HIST_UNDO_FAILED));
            }
            GitOp::Initialized(Ok(())) => {
                self.notify(true, text::HIST_ENABLED_OK.to_owned());
                self.reload_history(ctx);
            }
            GitOp::Initialized(Err(err)) => {
                self.notify(false, format!("{} {err}", text::HIST_ENABLE_FAILED));
            }
        }
    }

    fn apply_build_event(&mut self, event: BuildEvent) {
        match event {
            BuildEvent::Progress { pct, stage } => {
                self.build.progress = pct;
                if !stage.is_empty() {
                    self.build.stage = stage;
                }
            }
            BuildEvent::Log(line) => self.push_log(line),
            BuildEvent::Diagnosis(diagnosis) => self.build.diagnosis = Some(diagnosis),
            BuildEvent::Done {
                ok,
                exit_code,
                elapsed_secs,
                cancelled,
                pages,
            } => {
                self.build.running = false;
                self.build_rx = None;
                self.build.elapsed = elapsed_secs;
                if ok {
                    self.build.progress = 100.0;
                    self.build.pages = pages;
                }
                self.build.outcome =
                    Some(if cancelled {
                        Outcome::Stopped
                    } else if ok {
                        Outcome::Success
                    } else {
                        Outcome::Failed(self.build.diagnosis.take().unwrap_or_else(|| {
                            format!("{} ({})", text::PUB_FAILED_HINT, exit_code)
                        }))
                    });
                self.artifacts = builder::artifacts(&self.project);
            }
        }
    }

    fn push_log(&mut self, line: String) {
        self.build.log.push(line);
        if self.build.log.len() > LOG_KEEP {
            self.build.log.drain(..LOG_KEEP / 2);
        }
    }

    /// 启动一次编译（后台线程，进度从 `builder` 的通道回来）。
    fn start_build(&mut self, ctx: &egui::Context) {
        match builder::start(&self.project) {
            Ok(receiver) => {
                let log_open = self.build.log_open;
                self.build = BuildState {
                    running: true,
                    started: Some(Instant::now()),
                    log_open,
                    ..BuildState::default()
                };
                self.build_rx = Some(receiver);
                self.notice = None;
                ctx.request_repaint();
            }
            Err(err) => self.notify(false, format!("{err:#}")),
        }
    }

    fn save_snapshot(&mut self, ctx: &egui::Context) {
        if self.git_busy || self.history_data.repo != RepoState::Ready {
            return;
        }
        let project = self.project.clone();
        let remark = self.remark.trim().to_owned();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = Git::open(&project)
                .and_then(|git| git.save_snapshot(&remark))
                .map_err(|err| format!("{err:#}"));
            let _ = tx.send(GitOp::Saved(result));
        });
        self.git_busy = true;
        self.git_rx = Some(rx);
        ctx.request_repaint();
    }

    fn rollback(&mut self, hash: &str, ctx: &egui::Context) {
        if self.git_busy || self.history_data.repo != RepoState::Ready {
            return;
        }
        let project = self.project.clone();
        let hash = hash.to_owned();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = Git::open(&project)
                .and_then(|git| git.rollback_to(&hash))
                .map_err(|err| format!("{err:#}"));
            let _ = tx.send(GitOp::Rolled(result));
        });
        self.git_busy = true;
        self.git_rx = Some(rx);
        ctx.request_repaint();
    }

    fn undo_restore(&mut self, reference: &str, ctx: &egui::Context) {
        if self.git_busy || self.history_data.repo != RepoState::Ready {
            return;
        }
        let project = self.project.clone();
        let reference = reference.to_owned();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = Git::open(&project)
                .and_then(|git| git.restore_from_backup(&reference))
                .map_err(|err| format!("{err:#}"));
            let _ = tx.send(GitOp::Restored(result));
        });
        self.git_busy = true;
        self.git_rx = Some(rx);
        ctx.request_repaint();
    }

    /// 首次启用本地历史：在项目根目录独立建仓、写本地身份与安全忽略清单、
    /// 存第一个基线版本（全部在后台线程里做，界面不阻塞）。
    fn enable_history(&mut self, ctx: &egui::Context) {
        if self.git_busy {
            return;
        }
        let project = self.project.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = Git::open(&project)
                .and_then(|git| git.init_local_history())
                .map_err(|err| format!("{err:#}"));
            let _ = tx.send(GitOp::Initialized(result));
        });
        self.git_busy = true;
        self.git_rx = Some(rx);
        ctx.request_repaint();
    }

    /// 打开《快速上手指南》：单入口，直接把随包的 PDF 交给系统阅读器。
    fn open_guide(&mut self) {
        let path = self.project.guide_pdf();
        if !path.is_file() {
            self.notify(
                false,
                format!("{} {}", text::ERR_GUIDE_MISSING, path.display()),
            );
            return;
        }
        match builder::open_path(&path) {
            Ok(()) => self.notify(true, text::GUIDE_OPENED.to_owned()),
            Err(err) => self.notify(false, format!("{err:#}")),
        }
    }

    fn open_path(&mut self, path: &Path) {
        if let Err(err) = builder::open_path(path) {
            self.notify(false, format!("{err:#}"));
        }
    }

    fn notify(&mut self, ok: bool, message: String) {
        self.notice = Some(Notice {
            ok,
            message,
            at: Instant::now(),
        });
    }

    // ── 顶栏 ─────────────────────────────────────────────────────────

    fn top_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, TOP_BAR_H), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, t::SURFACE);

        // 左：品牌标 + 名称（副标题非空时才追加分隔符与副标题）。
        let brand_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 20.0, rect.center().y - 14.0),
            vec2(360.0, 28.0),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(brand_rect)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (mark, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(mark, CornerRadius::same(6), t::ZJU_BLUE);
                painter.text(
                    mark.center(),
                    Align2::CENTER_CENTER,
                    text::BRAND_GLYPH,
                    egui::FontId::proportional(14.0),
                    t::SURFACE,
                );
                ui.label(t::brand(text::WINDOW_TITLE));
                if !text::APP_TAGLINE.is_empty() {
                    ui.label(t::meta(text::SEP));
                    ui.label(t::meta(text::APP_TAGLINE));
                }
            },
        );

        // 中：两段式导航（胶囊槽底 + 白色选中片）。
        let nav_size = vec2(182.0, 36.0);
        let nav_rect = egui::Rect::from_center_size(rect.center(), nav_size);
        ui.scope_builder(UiBuilder::new().max_rect(nav_rect), |ui| {
            t::nav_track().show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.horizontal(|ui| {
                    for view in View::ALL {
                        if t::nav_pill(ui, view.label(), self.view == view).clicked() {
                            self.set_view(view, ctx);
                        }
                    }
                });
            });
        });

        // 右：单一环境状态入口（指南已归入右栏 2×2 快捷网格，顶栏不重复堆按钮）。
        let right_rect = egui::Rect::from_min_max(
            egui::pos2(rect.right() - 220.0, rect.top()),
            egui::pos2(rect.right() - 20.0, rect.bottom()),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(right_rect)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                self.env_pill(ui);
            },
        );

        // 顶栏底边：一条发丝线，不靠阴影分层。
        ui.painter().line_segment(
            [
                rect.left_bottom() - vec2(0.0, 0.5),
                rect.right_bottom() - vec2(0.0, 0.5),
            ],
            Stroke::new(1.0, t::HAIRLINE),
        );
    }

    /// 环境结论的唯一出口：顶栏胶囊、底栏、环境弹窗概览都从这里取文案与点色。
    ///
    /// 返回 `(文案, 三项就绪检查是否全部通过)`；`None` 表示首次探测还没回来。
    fn env_status(&self) -> Option<(String, bool)> {
        self.env.as_ref().map(env_conclusion)
    }

    /// 环境状态胶囊：一个状态点 + 一句结论，点开环境检测弹窗。
    fn env_pill(&mut self, ui: &mut egui::Ui) {
        let width = 128.0;
        let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
        let painter = ui.painter().clone();
        painter.rect(
            rect,
            CornerRadius::same(t::R_PILL),
            if response.hovered() {
                t::HINT_BG
            } else {
                t::SURFACE
            },
            Stroke::new(1.0, t::HAIRLINE),
            StrokeKind::Inside,
        );
        let (label, dot_color) = match self.env_status() {
            Some((label, ok)) => (label, if ok { t::OK_DOT } else { t::WARN_DOT }),
            None => (text::ENV_PILL_PROBING.to_owned(), t::INK_DISABLED),
        };
        // 圆点 + 文案整体在胶囊内水平居中（固定 128 宽，避免不同结论文案导致胶囊抖动）。
        let font = egui::FontId::proportional(t::FS_AUX + 0.5);
        let galley = painter.layout_no_wrap(label, font, t::INK_SOFT);
        let dot_size = 8.0;
        let gap = 6.0;
        let content_w = dot_size + gap + galley.size().x;
        let start_x = rect.center().x - content_w / 2.0;
        painter.circle_filled(
            egui::pos2(start_x + dot_size / 2.0, rect.center().y),
            3.5,
            dot_color,
        );
        painter.galley(
            egui::pos2(
                start_x + dot_size + gap,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            t::INK_SOFT,
        );
        let response = response.on_hover_text(text::ENV_PILL_HINT);
        if response.clicked() {
            self.env_open = true;
        }
    }

    // ── 底部状态条 / 浮动提示 ────────────────────────────────────────

    /// 浮动提示条：贴着状态条往上弹，12 秒后自动消失，不预留版面。
    fn notice_toast(&mut self, ctx: &egui::Context) {
        let expired = self
            .notice
            .as_ref()
            .is_some_and(|notice| notice.at.elapsed().as_secs() >= NOTICE_SECS);
        if expired {
            self.notice = None;
            return;
        }
        let Some(notice) = self.notice.clone() else {
            return;
        };
        let mut dismiss = false;
        let (bg, border, dot_color, ink) = if notice.ok {
            (t::OK_BG, t::OK_BORDER, t::OK_DOT, t::OK_GREEN)
        } else {
            (t::ERROR_BG, t::ERROR_BORDER, t::ERROR_RED, t::ERROR_RED)
        };
        egui::Area::new(Id::unique("notice-toast"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -46.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(bg)
                    .stroke(Stroke::new(1.0, border))
                    .corner_radius(CornerRadius::same(t::R_PILL))
                    .inner_margin(Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.set_max_width(620.0);
                        ui.horizontal(|ui| {
                            t::dot(ui, dot_color);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&notice.message).size(t::FS_BODY).color(ink),
                                )
                                .wrap(),
                            );
                            if t::ghost_action(ui, text::DISMISS, true).clicked() {
                                dismiss = true;
                            }
                        });
                    });
            });
        if dismiss {
            self.notice = None;
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, STATUS_BAR_H), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, t::SURFACE);

        // 左：工作区路径；右栏固定宽度，两侧都不允许换行。
        let left_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 20.0, rect.top()),
            egui::pos2(rect.right() - 320.0, rect.bottom()),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(left_rect)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                let full = self.project.root().display().to_string();
                ui.add(egui::Label::new(t::meta(text::workspace(&full))).truncate())
                    .on_hover_text(&full);
            },
        );

        // 右：当前版本 hash（环境状态已在顶栏右侧单一展示，底栏不重复）。
        let right_rect = egui::Rect::from_min_max(
            egui::pos2(rect.right() - 240.0, rect.top()),
            egui::pos2(rect.right() - 20.0, rect.bottom()),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(right_rect)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                if !self.history_data.head.is_empty() {
                    ui.label(t::meta(text::current_version(&self.history_data.head)));
                }
            },
        );

        // 顶边：一条发丝线，不做阴影分层。
        ui.painter().line_segment(
            [
                rect.left_top() + vec2(0.0, 0.5),
                rect.right_top() + vec2(0.0, 0.5),
            ],
            Stroke::new(1.0, t::HAIRLINE),
        );
    }

    // ── 视图一：编译出版 ─────────────────────────────────────────────

    fn publish_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        page_header(ui, text::NAV_PUBLISH, text::PUB_LEAD);
        ui.add_space(t::GAP_M);

        let total = ui.available_width();
        let left_width = ((total - t::GAP_L) * 0.60).max(400.0);
        let right_width = (total - t::GAP_L - left_width).max(280.0);

        // 栏间距就是 GAP_L 本身：不要叠加 horizontal 的默认 item_spacing。
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(left_width);
                self.build_card(ui, ctx);
                ui.add_space(t::GAP_M);
                self.artifacts_card(ui);
            });
            ui.add_space(t::GAP_L);
            ui.vertical(|ui| {
                ui.set_width(right_width);
                self.rail_card(ui);
            });
        });
    }

    fn build_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        t::card_hero().show(ui, |ui| {
            ui.set_width(ui.available_width());

            // 卡头：左标题，右克制状态（日常用圆点+文字，仅在编译中/失败时用胶囊）。
            ui.horizontal(|ui| {
                ui.label(t::section(text::PUB_CARD_TITLE));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.build_status_pill(ui);
                });
            });

            ui.add_space(4.0);
            ui.add(egui::Label::new(t::meta(text::PUB_CARD_LEAD)).wrap());
            ui.add_space(t::GAP_M);

            let running = self.build.running;
            // 预期管理不再占据可见版面（避免三遍重复）；改为主按钮悬停提示。
            let hover_hint = if self.last_success_clock().is_some() {
                text::PUB_IDLE_READY_HINT
            } else {
                text::PUB_IDLE_HINT
            };
            if t::wide_primary(ui, text::PUB_CTA, 44.0, !running)
                .on_hover_text(hover_hint)
                .clicked()
            {
                self.start_build(ctx);
            }

            if self.build.running || self.build.outcome.is_some() {
                ui.add_space(t::GAP_XS);
                self.progress_area(ui);
            }
            ui.add_space(t::GAP_XS);
            self.aux_row(ui);
        });
    }

    /// 卡头状态：仅编译中/失败用胶囊强调，常态用轻量状态点+文字，避免与主按钮抢焦点。
    fn build_status_pill(&self, ui: &mut egui::Ui) {
        if self.build.running {
            t::chip(ui, &text::building(self.build.progress), t::Chip::Info);
            return;
        }
        if matches!(self.build.outcome, Some(Outcome::Failed(_))) {
            t::chip(ui, text::PUB_STATUS_FAILED, t::Chip::Danger);
            return;
        }
        match self.last_success_clock() {
            Some(at) => t::status_inline(ui, true, &text::last_success(&at)),
            None => {
                ui.label(t::meta(text::PUB_STATUS_READY));
            }
        }
    }

    /// 最近一次成功编译的完成时刻（取输出文件里最新的修改时间）。
    fn last_success_clock(&self) -> Option<String> {
        self.artifacts
            .iter()
            .filter_map(|artifact| artifact.modified)
            .max()
            .map(format_clock)
    }

    /// 主按钮下方的单行状态与日志开关：合并空态提示，杜绝三遍重复说「保存后覆盖」。
    fn aux_row(&mut self, ui: &mut egui::Ui) {
        let ready = self.last_success_clock().is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if !self.build.running && self.build.outcome.is_none() {
                t::dot(ui, if ready { t::OK_DOT } else { t::HAIRLINE_STRONG });
                ui.label(t::meta(if ready {
                    text::PUB_IDLE_READY
                } else {
                    text::PUB_IDLE
                }));
            } else {
                ui.add(egui::Label::new(t::meta(text::PUB_CTA_HINT)).truncate());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let toggle = if self.build.log_open {
                    text::PUB_LOG_HIDE
                } else {
                    text::PUB_LOG_SHOW
                };
                if t::ghost_action(ui, toggle, true).clicked() {
                    self.build.log_open = !self.build.log_open;
                }
            });
        });
        if !self.build.log_open {
            return;
        }
        ui.add_space(t::GAP_S);
        t::terminal().show(ui, |ui| {
            ui.set_width(ui.available_width());
            t::scroll(ui, "build-log", LOG_H, true, |ui| {
                ui.set_min_height(LOG_H - 24.0);
                if self.build.log.is_empty() {
                    ui.label(t::terminal_line_dim(text::PUB_LOG_EMPTY));
                }
                for line in &self.build.log {
                    ui.add(
                        egui::Label::new(t::terminal_line(line))
                            .truncate()
                            .sense(Sense::hover()),
                    );
                }
            });
        });
        ui.add_space(6.0);
        if t::ghost_action(ui, text::PUB_LOG_OPEN, true).clicked() {
            self.log_modal = true;
        }
    }

    /// 进度 / 结论区：编译中给阶段 + 用时 + 停止；结束后给一句人话 + 下一步。
    fn progress_area(&mut self, ui: &mut egui::Ui) {
        if self.build.running {
            let pct = self.build.progress;
            ui.horizontal(|ui| {
                ui.label(t::meta(text::stage_line(&self.build.stage, pct)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(t::meta(text::elapsed(self.build.elapsed)));
                });
            });
            ui.add_space(6.0);
            ui.scope(|ui| {
                ui.visuals_mut().extreme_bg_color = t::HINT_BG;
                ui.add(
                    egui::ProgressBar::new((pct / 100.0).clamp(0.0, 1.0))
                        .desired_width(ui.available_width())
                        .desired_height(6.0)
                        .corner_radius(CornerRadius::same(t::R_PILL))
                        .fill(t::ZJU_BLUE),
                );
            });
            ui.add_space(t::GAP_S);
            ui.horizontal(|ui| {
                if t::ghost_action(ui, text::PUB_STOP, true).clicked() {
                    let _ = builder::cancel();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(t::meta(text::PUB_RUNNING));
                });
            });
            return;
        }

        match self.build.outcome.clone() {
            Some(Outcome::Success) => {
                ui.horizontal(|ui| {
                    t::status_pill(ui, true, text::PUB_SUCCESS);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(t::meta(text::elapsed(self.build.elapsed)));
                    });
                });
                if let Some(pages) = self.build.pages {
                    ui.add_space(t::GAP_S);
                    ui.label(t::meta(text::pages_line(pages)));
                }
            }
            Some(Outcome::Stopped) => {
                ui.horizontal(|ui| {
                    t::chip(ui, text::PUB_STOPPED, t::Chip::Warn);
                });
            }
            Some(Outcome::Failed(diagnosis)) => {
                ui.horizontal(|ui| {
                    t::status_pill(ui, false, text::PUB_FAILED);
                });
                ui.add_space(t::GAP_S);
                t::hint_box().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(t::body(diagnosis)).wrap());
                    ui.add_space(4.0);
                    ui.label(t::meta(text::PUB_FAILED_HINT));
                    ui.add_space(6.0);
                    if t::ghost_action(ui, text::PUB_LOG_OPEN, true).clicked() {
                        self.build.log_open = true;
                        self.log_modal = true;
                    }
                });
            }
            None => {}
        }
    }

    fn artifacts_card(&mut self, ui: &mut egui::Ui) {
        let artifacts = self.artifacts.clone();
        t::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(t::section(text::PUB_ARTIFACTS));
            ui.add_space(t::GAP_XS);
            for (index, artifact) in artifacts.iter().enumerate() {
                if index > 0 {
                    ui.add_space(t::GAP_S);
                    hairline_soft(ui);
                    ui.add_space(t::GAP_S);
                }
                self.artifact_row(ui, artifact);
            }
            ui.add_space(t::GAP_XS);
            hairline_soft(ui);
            ui.add_space(t::GAP_S);
            ui.add(egui::Label::new(t::meta(text::PUB_SPINE_NOTE)).wrap());
        });
    }

    fn artifact_row(&mut self, ui: &mut egui::Ui, artifact: &builder::Artifact) {
        let (badge, fill, ink) = if artifact.name == builder::OUTPUT_SPINE {
            (text::ARTIFACT_SPINE, t::INFO_BLUE_BG, t::INFO_BLUE_INK)
        } else {
            (text::ARTIFACT_PDF, t::ERROR_BG, t::ERROR_RED)
        };
        ui.horizontal(|ui| {
            artifact_badge(ui, badge, fill, ink);
            ui.add_space(10.0);
            let name = if artifact.exists {
                t::file_name(artifact.name)
            } else {
                t::file_name(artifact.name).color(t::INK_MUTED)
            };
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(name);
                let detail = if artifact.exists {
                    match artifact.modified {
                        Some(stamp) => format!(
                            "{} · {}",
                            text::size(artifact.size),
                            text::built_at(&format_stamp(stamp))
                        ),
                        None => text::size(artifact.size),
                    }
                } else {
                    text::PUB_NO_FILE.to_owned()
                };
                ui.label(t::meta(detail));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if t::secondary_small(ui, text::OPEN_DIR, vec2(80.0, 30.0), artifact.exists)
                    .clicked()
                    && let Some(parent) = artifact.path.parent()
                {
                    let parent = parent.to_path_buf();
                    self.open_path(&parent);
                }
                if t::secondary_small(ui, text::OPEN_FILE, vec2(58.0, 30.0), artifact.exists)
                    .clicked()
                {
                    let path = artifact.path.clone();
                    self.open_path(&path);
                }
            });
        });
    }

    /// 右栏「开始写作」：顶部唯一 VS Code 强调入口 + 对称 2×2 快捷网格 + 预览提示。
    fn rail_card(&mut self, ui: &mut egui::Ui) {
        t::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(t::section(text::PUB_WRITING_TITLE));
            ui.add_space(t::GAP_XS);
            if t::wide_accent(ui, text::RAIL_VSCODE, 42.0, true).clicked() {
                self.rail(Rail::Vscode);
            }

            ui.add_space(t::GAP_M);
            ui.label(t::meta(text::PUB_QUICK));
            ui.add_space(t::GAP_S);

            // 对称 2×2 网格：写作区 / 输出成品 / 快速上手指南 / 模板使用手册（无重复按钮）。
            let gap = t::GAP_S;
            let button_width = ((ui.available_width() - gap) / 2.0).floor();
            // 行距与列距同为 gap：作用域内清掉纵向 item_spacing，只在两行之间显式加 gap。
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (row_index, row) in Rail::QUICK_GRID.chunks(2).enumerate() {
                    if row_index > 0 {
                        ui.add_space(gap);
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for action in row {
                            let response = t::secondary_action(
                                ui,
                                action.label(),
                                vec2(button_width, 38.0),
                                true,
                            );
                            // 指南入口的悬停补充说明（原顶栏「指南」按钮的说明文案不丢）。
                            let response = if *action == Rail::Guide {
                                response.on_hover_text(format!(
                                    "{} · {}",
                                    text::GUIDE_BUTTON,
                                    text::GUIDE_HINT
                                ))
                            } else {
                                response
                            };
                            if response.clicked() {
                                self.rail(*action);
                            }
                        }
                    });
                }
            });

            ui.add_space(t::GAP_M);
            t::hint_box().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(t::meta(text::PUB_VSCODE_HINT)).wrap());
                ui.add_space(6.0);
                ui.add(egui::Label::new(t::meta(text::PUB_META_HINT)).wrap());
            });
        });
    }

    fn rail(&mut self, action: Rail) {
        match action {
            Rail::Writing => {
                let path = self.project.writing_dir();
                self.open_path(&path);
            }
            Rail::Output => {
                let path = self.project.output_dir();
                if path.is_dir() {
                    self.open_path(&path);
                } else {
                    self.notify(false, text::ERR_OUTPUT_MISSING.to_owned());
                }
            }
            Rail::Vscode => match env_check::open_vscode(&self.project) {
                Ok(()) => self.notify(true, text::ENV_VSCODE_OPENED.to_owned()),
                Err(err) => self.notify(false, format!("{} {err:#}", text::ERR_VSCODE_MISSING)),
            },
            Rail::Guide => self.open_guide(),
            Rail::Manual => {
                let path = self.project.template_manual();
                if path.is_file() {
                    self.open_path(&path);
                } else {
                    self.notify(false, text::ERR_TEMPLATE_MANUAL_MISSING.to_owned());
                }
            }
        }
    }

    // ── 视图二：版本管理 ─────────────────────────────────────────────

    fn history_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        page_header(ui, text::NAV_HISTORY, text::HIST_LEAD);
        ui.add_space(t::GAP_M);

        // 本地历史还没准备好：给一句清楚的中文原因和（能启用时的）启用入口。
        // 这两种状态下不渲染保存/回退/撤销按钮，动作自然不会误触；正常状态版面完全不变。
        match self.history_data.repo {
            RepoState::NoGitBinary => {
                warn_strip(ui, text::ERR_GIT_MISSING);
                ui.add_space(t::GAP_S);
                ui.label(t::meta(text::HIST_NO_GIT_HINT));
                return;
            }
            RepoState::NoRepo => {
                warn_strip(ui, text::HIST_NOT_ENABLED);
                ui.add_space(t::GAP_M);
                let label = if self.git_busy {
                    text::HIST_ENABLE_RUNNING
                } else {
                    text::HIST_ENABLE
                };
                if t::wide_primary(ui, label, 42.0, !self.git_busy).clicked() {
                    self.enable_history(ctx);
                }
                return;
            }
            RepoState::Ready => {}
        }

        if let Some(error) = self.git_error.clone() {
            warn_strip(ui, &format!("{} {error}", text::HIST_CHANGES_FAILED));
            ui.add_space(t::GAP_M);
        }

        // 左 42% 保存进度，右 58% 版本时间线；两栏自然贴合内容，不再硬撑大块空框。
        let total = ui.available_width();
        let left_width = ((total - t::GAP_L) * 0.42).max(310.0);
        let right_width = (total - t::GAP_L - left_width).max(340.0);
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(left_width);
                self.changes_card(ui, ctx);
            });
            ui.add_space(t::GAP_L);
            ui.vertical(|ui| {
                ui.set_width(right_width);
                self.timeline_card(ui);
            });
        });
    }

    fn changes_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let changes = self.history_data.changes.clone();
        t::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(t::section(text::HIST_SAVE));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if changes.is_empty() {
                        ui.label(t::meta(text::changed_files(0)));
                    } else {
                        t::chip(ui, &text::changed_files(changes.len()), t::Chip::Info);
                    }
                });
            });
            ui.add_space(t::GAP_XS);

            // 改动清单：空态收成一行浅底提示条，有改动时再展开滚动列表。
            t::sunken().show(ui, |ui| {
                ui.set_width(ui.available_width());
                if changes.is_empty() {
                    ui.add(egui::Label::new(t::meta(text::HIST_CHANGES_EMPTY)).wrap());
                } else {
                    t::scroll(ui, "changes-list", CHANGES_MAX_H, false, |ui| {
                        for (index, change) in changes.iter().enumerate() {
                            change_row(ui, change, index % 2 == 1);
                        }
                    });
                }
            });

            ui.add_space(t::GAP_M);
            ui.label(t::body(text::HIST_REMARK_LABEL));
            ui.add_space(6.0);
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.remark)
                    .hint_text(text::HIST_REMARK_HINT)
                    .desired_width(ui.available_width())
                    .margin(Margin::symmetric(10, 9)),
            );
            let submitted =
                edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.add_space(t::GAP_M);
            let label = if self.git_busy {
                text::HIST_SAVING
            } else {
                text::HIST_SAVE
            };
            let enabled =
                self.history_data.repo == RepoState::Ready && !self.git_busy && !changes.is_empty();
            let clicked = t::wide_primary(ui, label, 40.0, enabled).clicked();
            if enabled && (clicked || submitted) {
                self.save_snapshot(ctx);
            }
        });
    }

    fn timeline_card(&mut self, ui: &mut egui::Ui) {
        let history = self.history_data.history.clone();
        let head = self.history_data.head.clone();
        let backup = self.history_data.backups.first().cloned();
        let busy = self.git_busy;
        let ready = self.history_data.repo == RepoState::Ready;
        t::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(t::section(text::HIST_TIMELINE));
                if !head.is_empty() {
                    ui.add_space(6.0);
                    ui.label(t::meta(text::current_version(&head)));
                }
                if let Some(backup) = &backup {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let enabled = ready && !busy;
                        if t::secondary_small(ui, text::HIST_UNDO, vec2(108.0, 30.0), enabled)
                            .clicked()
                        {
                            self.confirm = Some(Confirm::Undo {
                                reference: backup.reference.clone(),
                            });
                        }
                    });
                }
            });
            ui.add_space(t::GAP_XS);
            hairline_soft(ui);

            if history.is_empty() {
                ui.add_space(t::GAP_L);
                ui.vertical_centered(|ui| {
                    ui.label(t::body_strong(text::HIST_TIMELINE_EMPTY_TITLE));
                    ui.add_space(4.0);
                    ui.label(t::meta(text::HIST_TIMELINE_EMPTY_BODY));
                });
                ui.add_space(t::GAP_L);
                return;
            }
            t::scroll(ui, "timeline", TIMELINE_MAX_H, false, |ui| {
                for (index, entry) in history.iter().enumerate() {
                    if index > 0 {
                        hairline_soft(ui);
                    }
                    self.timeline_row(ui, entry);
                }
            });
        });
    }

    /// 时间线一条：扁平发丝分隔行（不套子卡片），干净呈现标题 + 单行元信息 + 右侧回退按钮。
    fn timeline_row(&mut self, ui: &mut egui::Ui, entry: &HistoryEntry) {
        let is_head = !self.history_data.head.is_empty() && entry.short == self.history_data.head;
        let ready = self.history_data.repo == RepoState::Ready;
        let backed_up = self
            .history_data
            .backups
            .iter()
            .any(|backup| backup.short == entry.short);
        let busy = self.git_busy;
        let subject = if entry.subject.is_empty() {
            text::DASH.to_owned()
        } else {
            entry.subject.clone()
        };
        let files_text = if entry.files.is_empty() {
            text::HIST_NO_FILES.to_owned()
        } else {
            text::files(entry.files.len())
        };
        egui::Frame::new()
            .inner_margin(Margin::symmetric(0, 11))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let button_w = 88.0;
                    let text_w = (ui.available_width() - button_w - t::GAP_XS).max(140.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(text_w);
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.add(egui::Label::new(t::file_name(subject.clone())).truncate())
                            .on_hover_text(&subject);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let meta_line = format!(
                                "{} · {} · {} · {}",
                                format_stamp_short(entry.timestamp),
                                entry.short,
                                text::diff_stat(entry.insertions, entry.deletions),
                                files_text,
                            );
                            ui.add(egui::Label::new(t::meta(meta_line)).truncate())
                                .on_hover_text(format_datetime(entry.timestamp));
                            if backed_up {
                                t::chip(ui, text::HIST_BACKUP_BADGE, t::Chip::Info);
                            }
                        });
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let enabled = ready && !busy && !is_head;
                        let label = if busy {
                            text::HIST_ROLLBACK_RUNNING
                        } else {
                            text::HIST_ROLLBACK
                        };
                        if t::secondary_small(ui, label, vec2(button_w, 30.0), enabled).clicked() {
                            self.confirm = Some(Confirm::Rollback {
                                hash: entry.hash.clone(),
                                short: entry.short.clone(),
                            });
                        }
                    });
                });
            });
    }

    // ── 弹窗 ─────────────────────────────────────────────────────────

    fn env_modal(&mut self, ctx: &egui::Context) {
        if !self.env_open {
            return;
        }
        let response = egui::Modal::new(Id::unique("env-modal"))
            .frame(modal_frame().inner_margin(Margin::same(22)))
            .backdrop_color(backdrop())
            .show(ctx, |ui| {
                // 标准 600px 桌面弹窗宽度：四周留出遮罩呼吸感，杜绝右半边大面积空洞。
                ui.set_width(600.0);
                self.env_modal_body(ui, ctx);
            });
        if response.should_close() {
            self.env_open = false;
        }
    }

    fn env_modal_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let all_ok = self.env.as_ref().is_some_and(EnvReport::all_ok);
        ui.horizontal(|ui| {
            let title_resp = ui.label(t::title(text::ENV_TITLE));
            if all_ok {
                title_resp.on_hover_text(text::ENV_LEAD);
            }
            if let Some((conclusion, tasks_ready)) = self.env_status() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    t::status_inline(ui, tasks_ready, &conclusion);
                });
            }
        });
        if !all_ok {
            ui.add_space(4.0);
            ui.add(egui::Label::new(t::meta(text::ENV_LEAD)).wrap());
        }
        ui.add_space(t::GAP_XS);

        // 内容区自适应窗口高度：就绪态在 600px 宽下自然收紧至 ~460px，无滚动条。
        let screen_h = ctx.content_rect().height();
        let max_h = (screen_h - 170.0).clamp(180.0, 560.0);
        t::scroll(ui, "env-body", max_h, false, |ui| {
            self.env_modal_content(ui, ctx);
        });

        ui.add_space(t::GAP_XS);
        hairline_soft(ui);
        ui.add_space(t::GAP_XS);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = t::GAP_S;
            if t::primary_action(ui, text::RECHECK, vec2(108.0, 34.0), true).clicked() {
                self.reload_env(ctx);
            }
            if t::secondary_action(ui, text::CLOSE, vec2(84.0, 34.0), true).clicked() {
                self.env_open = false;
            }
        });
    }

    fn env_modal_content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        let Some(env) = self.env.clone() else {
            ui.label(t::body(text::ENV_PILL_PROBING));
            ui.add_space(t::GAP_M);
            if ui.add(t::secondary_button(text::RECHECK)).clicked() {
                self.reload_env(ctx);
            }
            return;
        };

        // 状态概览条：扁平无嵌套框，右侧轻量计数与工具行状态列共轴。
        let all_ok = env.all_ok();
        let total = env_check::TaskKind::ALL.len();
        t::hint_box().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(t::body_strong(if all_ok {
                        text::ENV_ALL_OK
                    } else {
                        text::ENV_HAS_ISSUES
                    }))
                    .wrap(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(t::meta(text::task_summary(env.tasks_ready(), total)));
                });
            });
            ui.add_space(2.0);
            ui.add(egui::Label::new(t::meta(text::ENV_OFFLINE_NOTE)).wrap());
        });

        // 按三件事分组：就绪组不重复挂「● 正常」且折叠长说明（悬停标题可见）；缺项组立刻展开指引。
        for (index, task) in env.tasks().into_iter().enumerate() {
            ui.add_space(t::GAP_S);
            if index > 0 {
                hairline_soft(ui);
                ui.add_space(t::GAP_S);
            }
            ui.horizontal(|ui| {
                ui.label(t::file_name(task.kind.label()))
                    .on_hover_text(task.kind.lead());
                if !task.ready {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        t::chip(ui, text::MISSING, t::Chip::Danger);
                    });
                }
            });
            if !task.ready {
                ui.add(egui::Label::new(t::meta(task.kind.lead())).wrap());
            }
            ui.add_space(2.0);
            for row in &task.rows {
                tool_row(ui, row.label, &row.detail, row.ok, row.required);
            }
            if let Some(hint) = task.missing_hint() {
                ui.add_space(2.0);
                ui.label(RichText::new(hint).size(t::FS_AUX).color(t::WARN_AMBER));
            }
            if !task.notes.is_empty() {
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (note_idx, note) in task.notes.iter().enumerate() {
                        if note_idx > 0 {
                            ui.label(t::meta(text::SEP));
                        }
                        ui.label(RichText::new(&note.text).size(t::FS_AUX).color(if note.ok {
                            t::INK_MUTED
                        } else {
                            t::WARN_AMBER
                        }));
                    }
                });
            }
        }

        // 缺项时的手动安装参考（只读文字，不自动装任何东西）。
        if !env.all_ok() {
            ui.add_space(t::GAP_M);
            ui.label(t::section(text::ENV_INSTALL_HINT_TITLE));
            ui.add_space(t::GAP_S);
            t::hint_box().show(ui, |ui| {
                ui.set_width(ui.available_width());
                for line in [
                    text::ENV_INSTALL_TYPST,
                    text::ENV_INSTALL_VSCODE,
                    text::ENV_INSTALL_GIT,
                    text::ENV_INSTALL_RECHECK,
                ] {
                    ui.add(egui::Label::new(t::meta(line)).wrap());
                    ui.add_space(2.0);
                }
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for (label, url) in [
                        (text::LINK_TYPST, text::TYPST_URL),
                        (text::LINK_VSCODE, text::VSCODE_URL),
                        (text::LINK_TINYMIST, text::TINYMIST_URL),
                        (text::LINK_GIT, text::GIT_URL),
                    ] {
                        ui.hyperlink_to(label, url);
                        ui.add_space(8.0);
                    }
                });
            });
        }
    }

    fn log_modal(&mut self, ctx: &egui::Context) {
        if !self.log_modal {
            return;
        }
        let response = egui::Modal::new(Id::unique("log-modal"))
            .frame(modal_frame())
            .backdrop_color(backdrop())
            .show(ctx, |ui| {
                ui.set_width(760.0);
                ui.horizontal(|ui| {
                    ui.label(t::section(text::PUB_LOG));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if t::ghost_action(ui, text::CLOSE, true).clicked() {
                            self.log_modal = false;
                        }
                    });
                });
                ui.add_space(t::GAP_S);
                t::terminal().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    t::scroll(ui, "full-log", 460.0, false, |ui| {
                        if self.build.log.is_empty() {
                            ui.label(t::terminal_line_dim(text::PUB_LOG_EMPTY));
                        }
                        for line in &self.build.log {
                            ui.label(t::terminal_line(line));
                        }
                    });
                });
            });
        if response.should_close() {
            self.log_modal = false;
        }
    }

    fn confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.confirm.clone() else {
            return;
        };
        let (title, body, action) = match &confirm {
            Confirm::Rollback { .. } => (
                text::HIST_ROLLBACK_TITLE,
                text::HIST_ROLLBACK_BODY,
                text::HIST_ROLLBACK_CONFIRM,
            ),
            Confirm::Undo { .. } => (
                text::HIST_UNDO_TITLE,
                text::HIST_UNDO_BODY,
                text::HIST_UNDO_CONFIRM,
            ),
        };
        let mut close = false;
        let mut fire = false;
        let response = egui::Modal::new(Id::unique("confirm-modal"))
            .frame(modal_frame())
            .backdrop_color(backdrop())
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.label(t::section(title));
                ui.add_space(t::GAP_S);
                ui.add(egui::Label::new(t::body(body)).wrap());
                ui.add_space(t::GAP_M);
                hairline_soft(ui);
                ui.add_space(t::GAP_XS);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = t::GAP_S;
                    if t::primary_action(ui, action, vec2(144.0, 36.0), true).clicked() {
                        fire = true;
                        close = true;
                    }
                    if t::secondary_action(ui, text::CANCEL, vec2(84.0, 36.0), true).clicked() {
                        close = true;
                    }
                });
            });
        if response.should_close() {
            close = true;
        }
        if close {
            self.confirm = None;
        }
        if fire {
            match confirm {
                Confirm::Rollback { hash, .. } => self.rollback(&hash, ctx),
                Confirm::Undo { reference } => self.undo_restore(&reference, ctx),
            }
        }
    }

    // ── `--capture` 截图流水线 ───────────────────────────────────────

    fn capture_tick(&mut self, ctx: &egui::Context) {
        let Some(mut capture) = self.capture.take() else {
            return;
        };
        if capture.done {
            if !capture.closed {
                capture.closed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            self.capture = Some(capture);
            return;
        }

        if let Some(receiver) = &capture.rx {
            match receiver.try_recv() {
                Ok(Ok(path)) => {
                    println!("[capture] {}", path.display());
                    capture.rx = None;
                    capture.warm = 0;
                    capture.index += 1;
                }
                Ok(Err(err)) => {
                    eprintln!("[capture] 截图失败：{err}");
                    capture.rx = None;
                    capture.warm = 0;
                    capture.index += 1;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    capture.rx = None;
                    capture.warm = 0;
                    capture.index += 1;
                }
            }
            if capture.index >= CAPTURE_NAMES.len() {
                capture.done = true;
            }
            ctx.request_repaint();
            self.capture = Some(capture);
            return;
        }

        if capture.index >= CAPTURE_NAMES.len() {
            capture.done = true;
            self.capture = Some(capture);
            ctx.request_repaint();
            return;
        }

        if capture.warm == 0 {
            self.prepare_capture(capture.index, ctx);
        }
        // 第 4 张是「回退确认」：只有确实存在可回退的旧版本（或可撤销的备份）时才拍；
        // 否则如实跳过，不拿一张与版本管理页重复的图冒充确认弹窗。
        if capture.index == 3 && self.confirm.is_none() && self.hist_rx.is_none() {
            println!(
                "[capture] 跳过 {}：当前没有可回退的历史版本或备份",
                CAPTURE_NAMES[3]
            );
            capture.index += 1;
            capture.warm = 0;
            ctx.request_repaint();
            self.capture = Some(capture);
            return;
        }
        capture.warm += 1;
        let ready = self.capture_ready(capture.index);
        if (capture.warm >= 26 && ready) || capture.warm > CAPTURE_MAX_WARM {
            let (tx, rx) = mpsc::channel();
            let dir = capture.dir.clone();
            let index = capture.index;
            ctx.request_screenshot(move |image| {
                let _ = tx.send(save_png(&dir, index, image.as_ref()));
            });
            capture.rx = Some(rx);
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        self.capture = Some(capture);
    }

    fn prepare_capture(&mut self, index: usize, ctx: &egui::Context) {
        match index {
            0 => {
                self.view = View::Publish;
                self.env_open = false;
                self.log_modal = false;
                self.confirm = None;
                self.build.log_open = false;
            }
            1 => {
                self.env_open = false;
                self.log_modal = false;
                self.confirm = None;
                if self.view != View::History {
                    self.view = View::History;
                    self.reload_history(ctx);
                }
            }
            2 => {
                self.view = View::Publish;
                self.log_modal = false;
                self.confirm = None;
                if self.env.is_none() && self.env_rx.is_none() {
                    self.reload_env(ctx);
                }
                self.env_open = true;
            }
            3 => {
                // 回退确认弹窗（版本管理页上）——只展示确认框，不执行任何 Git 动作。
                self.env_open = false;
                self.log_modal = false;
                if self.view != View::History {
                    self.view = View::History;
                    self.reload_history(ctx);
                }
                if self.confirm.is_none() {
                    if let Some(entry) = self
                        .history_data
                        .history
                        .iter()
                        .find(|entry| entry.short != self.history_data.head)
                    {
                        self.confirm = Some(Confirm::Rollback {
                            hash: entry.hash.clone(),
                            short: entry.short.clone(),
                        });
                    } else if let Some(backup) = self.history_data.backups.first() {
                        self.confirm = Some(Confirm::Undo {
                            reference: backup.reference.clone(),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    fn capture_ready(&self, index: usize) -> bool {
        match index {
            // 编译出版页要截到底栏「当前版本」，历史必须也已经回来
            // （否则截图里的版本号是空的）。
            0 => {
                (self.env.is_some() || self.env_rx.is_none())
                    && self.hist_rx.is_none()
                    && (!self.history_data.head.is_empty()
                        || self.history_data.repo != RepoState::Ready
                        || self.git_error.is_some())
            }
            1 => {
                self.hist_rx.is_none()
                    && (!self.history_data.history.is_empty()
                        || self.history_data.repo != RepoState::Ready
                        || self.git_error.is_some())
            }
            2 => self.env.is_some(),
            // 确认弹窗：历史读完且确实选中了一个可回退条目（或没有可回退项时直接不再等）。
            3 => self.confirm.is_some() || self.hist_rx.is_none(),
            _ => true,
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.pump(&ctx);

        egui::Panel::top("app-top-bar")
            .frame(egui::Frame::new())
            .show(ui, |ui| self.top_bar(ui, &ctx));

        egui::Panel::bottom("app-status-bar")
            .frame(egui::Frame::new())
            .show_separator_line(false)
            .show(ui, |ui| self.status_bar(ui));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(t::CANVAS)
                    .inner_margin(Margin::symmetric(0, 0)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        column(ui, |ui| match self.view {
                            View::Publish => self.publish_view(ui, &ctx),
                            View::History => self.history_view(ui, &ctx),
                        });
                    });
            });

        self.notice_toast(&ctx);
        self.env_modal(&ctx);
        self.log_modal(&ctx);
        self.confirm_modal(&ctx);
        self.capture_tick(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        t::CANVAS.to_normalized_gamma_f32()
    }
}

// ──────────────────────────────────────────────────────────────────────
// 无状态小工具
// ──────────────────────────────────────────────────────────────────────

/// 非破坏性地取一条一次性结果；通道断开返回 `Err(())` 并清空槽位。
fn take_result<T>(slot: &mut Option<Receiver<T>>) -> Option<Result<T, ()>> {
    let received = match slot.as_ref() {
        None => return None,
        Some(receiver) => match receiver.try_recv() {
            Ok(value) => Some(Ok(value)),
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Some(Err(())),
        },
    };
    *slot = None;
    received
}

/// 居中内容列：超宽时留白而不是把行宽拉满；窗口两侧各留 20px 呼吸位。
fn column<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let available = ui.available_rect_before_wrap();
    let width = (available.width() - 2.0 * t::GAP_L).clamp(0.0, t::CONTENT_MAX);
    let rect = egui::Rect::from_min_size(
        egui::pos2(
            available.center().x - width / 2.0,
            available.top() + t::GAP_L,
        ),
        vec2(width, (available.height() - t::GAP_L).max(0.0)),
    );
    ui.scope_builder(UiBuilder::new().max_rect(rect), add).inner
}

/// 页面标题 + 一句导语。
fn page_header(ui: &mut egui::Ui, title: &str, lead: &str) {
    ui.label(t::title(title));
    ui.add_space(6.0);
    ui.add(egui::Label::new(t::meta(lead)).wrap());
}

/// 柔和发丝分隔线：用于卡片内部列表行与弹窗分区之间。
fn hairline_soft(ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, t::HAIRLINE_SOFT),
    );
}

/// 成品类型徽章：13px 深色字。
fn artifact_badge(ui: &mut egui::Ui, label: &str, fill: Color32, ink: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(46.0, 22.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(t::FS_BADGE),
        ink,
    );
}

/// 把环境报告折成「三处界面共用」的一套结论：文案 + 点色。
///
/// 结论只按三项就绪检查给出；字体、文献库这类补充项只写进弹窗的分组说明，
/// 不会把整盘标成不可用。
fn env_conclusion(env: &EnvReport) -> (String, bool) {
    let total = env_check::TaskKind::ALL.len();
    let ready = env.tasks_ready();
    (text::task_status_label(ready, total), ready == total)
}

/// 环境弹窗里的一行工具：左翼（固定 136px 名称 + 版本号）+ 右翼（贴右状态），整行 24px 统一垂直居中。
///
/// 状态列与顶栏「● 环境就绪」、概览条「3 / 3 项通过」落在同一条右对齐纵轴上，消除右侧空洞与基线偏移。
fn tool_row(ui: &mut egui::Ui, label: &str, version: &str, ok: bool, required: bool) {
    let row_w = ui.available_width();
    let status_w = 84.0;
    let name_w = 136.0;
    let detail_w = (row_w - name_w - status_w - 16.0).max(120.0);

    ui.allocate_ui_with_layout(
        vec2(row_w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.allocate_ui_with_layout(
                vec2(name_w, 24.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(name_w);
                    ui.label(t::body(label));
                },
            );
            ui.allocate_ui_with_layout(
                vec2(detail_w, 24.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(detail_w);
                    ui.add(egui::Label::new(t::meta(version)).truncate())
                        .on_hover_text(version);
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ok {
                    t::status_inline(ui, true, text::OK);
                } else if required {
                    t::chip(ui, text::MISSING, t::Chip::Danger);
                } else {
                    t::chip(ui, text::NOT_ENABLED, t::Chip::Neutral);
                }
            });
        },
    );
}

/// 改动列表的一行：状态徽章 + 文件名 + 所在小节路径；斑马纹交替淡底。
fn change_row(ui: &mut egui::Ui, change: &Change, zebra: bool) {
    let kind = match change.status {
        ChangeStatus::Added => t::Chip::Success,
        ChangeStatus::Modified => t::Chip::Info,
        ChangeStatus::Deleted => t::Chip::Danger,
        ChangeStatus::Renamed | ChangeStatus::Other => t::Chip::Neutral,
    };
    let frame = if zebra {
        t::sunken()
    } else {
        egui::Frame::new().inner_margin(Margin::symmetric(t::GAP_XS as i8, 10))
    };
    let relative = change.path.trim_start_matches("01_写作区/");
    let name = relative.rsplit('/').next().unwrap_or(relative).to_owned();
    let section = relative
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_owned())
        .unwrap_or_default();
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            t::chip(ui, status_label(change.status), kind);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.add(egui::Label::new(t::body_strong(name.clone())).truncate());
                if !section.is_empty() {
                    ui.add(egui::Label::new(t::meta(section.clone())).truncate());
                }
            });
        });
    });
}

/// 需要用户注意的琥珀色横条。
fn warn_strip(ui: &mut egui::Ui, message: &str) {
    egui::Frame::new()
        .fill(t::WARN_BG)
        .stroke(Stroke::new(1.0, t::WARN_BORDER))
        .corner_radius(CornerRadius::same(t::R_CTRL))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                t::dot(ui, t::WARN_DOT);
                // 说明文字可能很长（例如「尚未启用本地历史」的完整解释），必须换行而不是截断。
                ui.add(egui::Label::new(t::body(message)).wrap());
            });
        });
}

/// 弹窗外框。
fn modal_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(t::SURFACE)
        .stroke(Stroke::new(1.0, t::HAIRLINE_STRONG))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(24))
}

/// 弹窗遮罩：一层低透明度墨蓝，不用纯黑。
fn backdrop() -> Color32 {
    Color32::from_rgba_unmultiplied(15, 23, 42, 96)
}

/// 成品时间戳：`12-09 11:20`。
fn format_stamp(time: SystemTime) -> String {
    let stamp: chrono::DateTime<chrono::Local> =
        chrono::DateTime::<chrono::Utc>::from(time).with_timezone(&chrono::Local);
    stamp.format("%m-%d %H:%M").to_string()
}

/// 提交时间（紧凑版）：`12-09 11:20`。
fn format_stamp_short(unix: i64) -> String {
    chrono::DateTime::from_timestamp(unix, 0)
        .map(|stamp| {
            stamp
                .with_timezone(&chrono::Local)
                .format("%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| text::DASH.to_owned())
}

/// 提交时间：`2026-12-09 11:20`。
fn format_datetime(unix: i64) -> String {
    chrono::DateTime::from_timestamp(unix, 0)
        .map(|stamp| {
            stamp
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| text::DASH.to_owned())
}

/// 时刻（只到分钟）：`16:53`。
fn format_clock(time: SystemTime) -> String {
    let stamp: chrono::DateTime<chrono::Local> =
        chrono::DateTime::<chrono::Utc>::from(time).with_timezone(&chrono::Local);
    stamp.format("%H:%M").to_string()
}

fn status_label(status: ChangeStatus) -> &'static str {
    match status {
        ChangeStatus::Added => text::STATUS_ADDED,
        ChangeStatus::Modified => text::STATUS_MODIFIED,
        ChangeStatus::Deleted => text::STATUS_DELETED,
        ChangeStatus::Renamed => text::STATUS_RENAMED,
        ChangeStatus::Other => text::STATUS_OTHER,
    }
}

/// 把 egui 截图写成 PNG（RGBA，行序自顶向下）。
fn save_png(dir: &Path, index: usize, image: &egui::ColorImage) -> Result<PathBuf, String> {
    let [width, height] = image.resolution();
    let name = CAPTURE_NAMES.get(index).copied().unwrap_or("shot");
    let path = dir.join(format!("{name}.png"));
    let buffer = image::RgbaImage::from_raw(width as u32, height as u32, image.as_raw().to_vec())
        .ok_or_else(|| "截图缓冲区与窗口尺寸不一致".to_owned())?;
    buffer
        .save(&path)
        .map_err(|err| format!("保存 {} 失败：{err}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env_check::TaskKind;

    #[test]
    fn two_views_are_the_two_product_pages() {
        assert_eq!(View::ALL.len(), 2);
        assert_eq!(View::Publish.label(), text::NAV_PUBLISH);
        assert_eq!(View::History.label(), text::NAV_HISTORY);
    }

    /// 右栏 5 个快捷入口：顺序与文案锁定。
    #[test]
    fn rail_has_five_quick_entries_in_order() {
        assert_eq!(Rail::ALL.len(), 5);
        assert_eq!(
            Rail::ALL.map(Rail::label),
            [
                text::RAIL_WRITING,
                text::RAIL_OUTPUT,
                text::RAIL_VSCODE,
                text::RAIL_GUIDE,
                text::RAIL_MANUAL
            ]
        );
        assert_eq!(text::RAIL_WRITING, "打开写作区");
        assert_eq!(text::RAIL_OUTPUT, "打开输出成品");
        assert_eq!(text::RAIL_VSCODE, "用 VS Code 打开");
        assert_eq!(text::RAIL_GUIDE, "快速上手指南");
        assert_eq!(text::RAIL_MANUAL, "模板使用手册");
    }

    #[test]
    fn every_change_status_has_a_plain_chinese_label() {
        for status in [
            ChangeStatus::Added,
            ChangeStatus::Modified,
            ChangeStatus::Deleted,
            ChangeStatus::Renamed,
            ChangeStatus::Other,
        ] {
            assert!(!status_label(status).is_empty());
            assert!(
                status_label(status)
                    .chars()
                    .all(|c| c.is_ascii() || !c.is_ascii_whitespace())
            );
        }
        assert_eq!(status_label(ChangeStatus::Added), text::STATUS_ADDED);
        assert_eq!(status_label(ChangeStatus::Deleted), text::STATUS_DELETED);
    }

    #[test]
    fn capture_names_are_four_and_ordered() {
        assert_eq!(CAPTURE_NAMES.len(), 4);
        assert_eq!(CAPTURE_NAMES[0], "01-publish");
        assert_eq!(CAPTURE_NAMES[1], "02-history");
        assert_eq!(CAPTURE_NAMES[2], "03-env-modal");
        assert_eq!(CAPTURE_NAMES[3], "04-confirm-rollback");
    }

    #[test]
    fn timestamps_render_without_panicking() {
        assert_eq!(format_datetime(0).len(), 16, "应形如 2026-12-09 11:20");
        assert_eq!(format_stamp(SystemTime::UNIX_EPOCH).len(), 11);
        assert_eq!(format_stamp_short(0).len(), 11, "应形如 12-09 11:20");
    }

    /// 顶栏胶囊、底栏状态、环境弹窗概览共用同一个三检查结论（单一真相源）。
    #[test]
    fn env_conclusion_shares_one_verdict_across_three_surfaces() {
        let project = Project::discover().expect("测试应当在仓库内运行");
        let report = EnvReport::probe(&project);
        let total = TaskKind::ALL.len();

        let (label, ok) = env_conclusion(&report);
        assert_eq!(ok, report.tasks_all_ready(), "绿/黄由三项检查共同决定");
        assert_eq!(label, text::task_status_label(report.tasks_ready(), total));
        assert_eq!(label, text::ENV_PILL_READY, "本机三项就绪检查应全部通过");
        assert_eq!(ok, label == text::ENV_PILL_READY, "三处不可能给出相反结论");

        // 任一项缺失让三处一起转为「未就绪」，并指出缺什么。
        let mut hard_missing = EnvReport::probe(&project);
        hard_missing.ext_tinymist.ok = false;
        let (label, ok) = env_conclusion(&hard_missing);
        assert!(!ok);
        assert_ne!(label, text::ENV_PILL_READY);
        assert_eq!(label, text::task_status_label(total - 1, total));
        assert_eq!(
            hard_missing.tasks()[1].missing_hint().as_deref(),
            Some("缺少：Tinymist 扩展")
        );

        let mut aux_missing = EnvReport::probe(&project);
        for font in &mut aux_missing.fonts {
            font.ok = false;
        }
        assert_eq!(
            env_conclusion(&aux_missing),
            (text::ENV_PILL_READY.to_owned(), true),
            "补充项缺失不改变整体就绪结论"
        );
    }

    /// 构建状态机：进度 → 成功（带页数）/ 失败（带诊断）/ 停止 / 通道断开。
    #[test]
    fn build_events_update_progress_outcome_and_artifacts() {
        let project = Project::discover().expect("测试应当在仓库内运行");
        let mut app = test_app(&project);

        app.apply_build_event(BuildEvent::Progress {
            pct: 60.0,
            stage: text::PUB_STAGE_THESIS.to_owned(),
        });
        assert_eq!(app.build.progress, 60.0);
        assert_eq!(app.build.stage, text::PUB_STAGE_THESIS);

        app.apply_build_event(BuildEvent::Log("hello".to_owned()));
        assert_eq!(app.build.log, vec!["hello".to_owned()]);

        app.apply_build_event(BuildEvent::Diagnosis("缺字体".to_owned()));
        app.apply_build_event(BuildEvent::Done {
            ok: false,
            exit_code: 1,
            elapsed_secs: 2.5,
            cancelled: false,
            pages: None,
        });
        assert!(!app.build.running);
        assert_eq!(app.build.elapsed, 2.5);
        assert_eq!(
            app.build.outcome,
            Some(Outcome::Failed("缺字体".to_owned()))
        );
        assert!(app.build.pages.is_none());

        // 成功：记录实测页数并把进度置满。
        app.build.running = true;
        app.apply_build_event(BuildEvent::Done {
            ok: true,
            exit_code: 0,
            elapsed_secs: 1.2,
            cancelled: false,
            pages: Some(31),
        });
        assert_eq!(app.build.outcome, Some(Outcome::Success));
        assert_eq!(app.build.progress, 100.0);
        assert_eq!(app.build.pages, Some(31));

        // 用户停止：不算成功也不算失败（即便 exit_code 非零）。
        app.build.running = true;
        app.apply_build_event(BuildEvent::Done {
            ok: false,
            exit_code: -1,
            elapsed_secs: 0.4,
            cancelled: true,
            pages: None,
        });
        assert_eq!(app.build.outcome, Some(Outcome::Stopped));
        assert_eq!(app.build.pages, Some(31), "停止不覆盖上一次实测页数");

        // 失败但没有给诊断：兜底文案必须带退出码，不能空白。
        app.build.running = true;
        app.apply_build_event(BuildEvent::Done {
            ok: false,
            exit_code: 7,
            elapsed_secs: 0.1,
            cancelled: false,
            pages: None,
        });
        match app.build.outcome.clone() {
            Some(Outcome::Failed(message)) => assert!(message.contains("7"), "{message}"),
            other => panic!("应为失败结论：{other:?}"),
        }
    }

    /// 输入缺失时点「编译论文与书脊」必须弹出失败提示，且不进入「编译中」状态。
    #[test]
    fn start_build_without_sources_notifies_failure_and_stays_idle() {
        let empty = std::env::temp_dir().join(format!("zju-gui-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&empty);
        let mut app = test_app(&Project::at(&empty));
        let ctx = egui::Context::default();
        app.start_build(&ctx);
        assert!(!app.build.running, "预检失败不应进入编译中状态");
        assert!(app.build_rx.is_none(), "失败时不应挂上事件通道");
        let notice = app.notice.as_ref().expect("失败必须给出提示条");
        assert!(!notice.ok);
        assert!(!notice.message.trim().is_empty());
    }

    /// 构建测试用 App：不创建窗口，直接装配最小状态。
    fn test_app(project: &Project) -> App {
        let artifacts = builder::artifacts(project);
        App {
            project: project.clone(),
            view: View::Publish,
            env: None,
            env_rx: None,
            env_open: false,
            build: BuildState::default(),
            build_rx: None,
            artifacts,
            git_error: None,
            history_data: HistoryData::default(),
            hist_rx: None,
            git_busy: false,
            git_rx: None,
            remark: String::new(),
            notice: None,
            confirm: None,
            log_modal: false,
            capture: None,
        }
    }
}
