//! 浙大论文助手 — 纯 Typst 一键编译出版与版本管理（eframe 0.38 / glow）。
//!
//! 用法：
//! * `浙大论文助手.exe` — 打开主界面；
//! * `浙大论文助手.exe --smoke-test` — 无头自检：不建窗口、不碰 GPU，用
//!   `MissingGlyphPolicy::Panic` 逐一排版全部界面字符串，检查零缺字、项目根发现、
//!   三项就绪检查（typst / VS Code+Tinymist / git）与成品状态，全部通过才退出 0；
//! * `浙大论文助手.exe --capture <目录>`（别名 `--capture-dir` / `--screenshot-dir`）
//!   — 依次截取「编译出版 / 版本管理 / 环境状态 / 回退确认」四张 PNG 后自动退出，用于设计走查。
//!
//! 字体合规：不内嵌任何微软专有字体字节，只在运行时从 `C:\Windows\Fonts` 读取本机已安装字体；
//! 缺字体时给中文诊断而不是豆腐块。

mod app;
mod builder;
mod env_check;
mod git_ops;
mod project;
mod runner;
mod text;
mod theme;

use std::path::PathBuf;

use app::App;
use project::Project;

/// 覆盖中文、圈号 ①、摄氏度 ℃、间隔号 · 的最小自检文本。
const SAMPLE_TEXT: &str = "浙大论文助手 ①℃ 摘要·参考文献";

/// 运行时候选的系统字体，按偏好排序（全部是 Windows 自带字体，不随程序分发）：
/// 先中文字体，再符号字体——界面里的 `▾` 等几何符号中文字体里没有字形，
/// 需要 Segoe UI Symbol 兜底；按钮文案本身不带表情符号。
const CJK_FONT_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\msyhbd.ttc",
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\simsun.ttc",
    r"C:\Windows\Fonts\simfang.ttf",
    r"C:\Windows\Fonts\seguiemj.ttf",
    r"C:\Windows\Fonts\seguisym.ttf",
];

/// 把 `font_paths` 装载进 egui：默认西文字体保持主字体，系统 CJK 字体追加为 fallback。
fn install_font_chain(ctx: &egui::Context, font_paths: &[PathBuf]) -> anyhow::Result<()> {
    let mut definitions = egui::FontDefinitions::default();
    for (index, path) in font_paths.iter().enumerate() {
        let bytes = std::fs::read(path)
            .map_err(|err| anyhow::anyhow!("读取系统字体 {} 失败: {err}", path.display()))?;
        let name = format!("system_cjk_{index}");
        definitions.font_data.insert(
            name.clone(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            definitions
                .families
                .entry(family)
                .or_default()
                .push(name.clone());
        }
    }
    ctx.set_fonts(definitions);
    Ok(())
}

/// 返回 `text` 中当前字体链无法绘制的字符（排除控制字符）。
fn missing_glyphs(ctx: &egui::Context, text: &str) -> Vec<char> {
    let sample_font = egui::FontId::proportional(16.0);
    ctx.fonts_mut(|fonts| {
        text.chars()
            .filter(|c| !c.is_control() && !fonts.has_glyph(&sample_font, *c))
            .collect()
    })
}

/// 逐级追加系统字体，直到 `text` 零缺字；返回最终生效的字体链。
fn install_cjk_fonts(ctx: &egui::Context, text: &str) -> anyhow::Result<Vec<PathBuf>> {
    let available: Vec<PathBuf> = CJK_FONT_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .collect();
    if available.is_empty() {
        anyhow::bail!(
            "未找到任何系统中文字体，已尝试: {}",
            CJK_FONT_CANDIDATES.join(", ")
        );
    }
    for count in 1..=available.len() {
        install_font_chain(ctx, &available[..count])?;
        let missing = missing_glyphs(ctx, text);
        if missing.is_empty() {
            return Ok(available[..count].to_vec());
        }
        eprintln!("[fonts] 字体链（{count} 个）仍缺字形 {missing:?}，继续追加系统字体");
    }
    anyhow::bail!(
        "系统字体无法覆盖界面文本，缺少字符: {:?}；已尝试: {}",
        missing_glyphs(ctx, text),
        available
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// 自检语料：`text` 里登记的全部界面字符串 + 动态文案样例。
fn ui_text_corpus() -> String {
    let mut corpus = text::ALL.join("\n");
    corpus.push('\n');
    corpus.push_str(&text::dynamic_samples().join("\n"));
    corpus.push('\n');
    corpus.push_str(SAMPLE_TEXT);
    corpus
}

/// 运行时窗口图标：编译期嵌入的 PNG（`assets/app_icon.png`）。
///
/// 图标由 `assets/app_icon.ico` 的同一份设计导出，一份给任务栏/窗口，
/// 一份交给 `build.rs` 嵌进 exe 的资源节（资源管理器里看到的图标）。
fn window_icon() -> egui::IconData {
    const PNG: &[u8] = include_bytes!("../assets/app_icon.png");
    let image = image::load_from_memory_with_format(PNG, image::ImageFormat::Png)
        .expect("嵌入的 app_icon.png 必须能解码");
    let image = image.into_rgba8();
    let (width, height) = image.dimensions();
    egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    }
}

/// 无头自检：界面文本零缺字 + 布局不 panic + 项目根发现 + 三项就绪检查 + 成品状态。
///
/// 退出码 0 只代表这次自检全部通过：字体链覆盖全部界面文案、嵌入图标完整、无窗布局成功、
/// 项目根有效且编译入口齐全、三项就绪检查全部通过。成品状态如实打印（是否已编译过不阻断
/// 自检）；缺字体 / 缺就绪项 / 找不到项目根都会返回错误 → 非零退出。
fn run_smoke_test() -> anyhow::Result<()> {
    println!(
        "[smoke-test] 浙大论文助手 v{}（eframe glow 后端）",
        env!("CARGO_PKG_VERSION")
    );

    let ctx = egui::Context::default();
    // 自检期把缺字形变成硬失败，而不是画成豆腐块。
    ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Panic);

    let corpus = ui_text_corpus();
    let font_chain = install_cjk_fonts(&ctx, &corpus)?;
    println!(
        "[smoke-test] 字体链: {}",
        font_chain
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(" -> ")
    );

    let missing = missing_glyphs(&ctx, &corpus);
    if !missing.is_empty() {
        anyhow::bail!("界面文本仍缺字形 {missing:?}（字体链: {font_chain:?}）");
    }

    let unique: std::collections::BTreeSet<char> =
        corpus.chars().filter(|c| !c.is_whitespace()).collect();
    println!(
        "[smoke-test] 界面字符串 {} 条，动态样例 {} 条，去空白去重字符 {} 个，缺失字形: 0",
        text::ALL.len(),
        text::dynamic_samples().len(),
        unique.len()
    );

    // 窗口图标是嵌入资源，自检时顺手验证它能解码，避免发布后才发现图裂了。
    let icon = window_icon();
    if icon.width == 0
        || icon.height == 0
        || icon.rgba.len() != (icon.width * icon.height * 4) as usize
    {
        anyhow::bail!("窗口图标数据不完整: {}×{}", icon.width, icon.height);
    }
    println!(
        "[smoke-test] 窗口图标: {}×{} 像素，{} 字节 RGBA",
        icon.width,
        icon.height,
        icon.rgba.len()
    );

    // 真正跑一遍布局：Panic 策略下任何缺字都会 panic（非零退出）。
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.heading(SAMPLE_TEXT);
        for line in text::ALL {
            ui.label(*line);
        }
        for line in text::dynamic_samples() {
            ui.label(line);
        }
    });
    let shape_count = output.shapes.len();
    let texture_count = output.textures_delta.set.len();
    // 无头模式没有渲染后端消费纹理增量；epaint 对未处理 delta 会在 Drop 时 debug_assert。
    output.textures_delta.clear();
    println!("[smoke-test] 无窗布局通过: {shape_count} 个图元，{texture_count} 条纹理");

    for target in builder::Target::ALL {
        println!(
            "[smoke-test] 编译阶段 {} -> {}",
            target.label(),
            target.produces()
        );
    }
    for args in [
        builder::main_compile_args(),
        builder::pages_query_args(),
        builder::spine_compile_args(31),
    ] {
        println!("[smoke-test] typst {}", args.join(" "));
    }
    println!(
        "[smoke-test] 编译锁状态 is_building={}",
        builder::is_building()
    );

    // ── 项目根发现（真实入口 Project::discover，与 GUI 同一套逻辑）──
    let project =
        Project::discover().map_err(|err| anyhow::anyhow!("未能定位论文项目目录：{err:#}"))?;
    if !project.is_valid() {
        anyhow::bail!(
            "定位到的项目根无效（需要同时有 01_写作区/ 与 00_模板文件/）：{}",
            project.root().display()
        );
    }
    println!(
        "[smoke-test] 项目根: {} 有效=true 拓扑=单一（开发仓与 release 同一套路径）",
        project.root().display()
    );
    println!(
        "[smoke-test] 编译入口: {} 存在={} ; {} 存在={}",
        project::MAIN_INPUT,
        project.main_typ().is_file(),
        project::SPINE_INPUT,
        project.spine_typ().is_file()
    );
    println!(
        "[smoke-test] 指南: {} 存在={}",
        project.guide_pdf().display(),
        project.guide_pdf().is_file()
    );
    println!(
        "[smoke-test] 手册: {} 存在={}",
        project.template_manual().display(),
        project.template_manual().is_file()
    );
    if !project.has_sources() {
        anyhow::bail!(
            "项目根缺少编译入口：需要 {} 与 {} 都存在",
            project.main_typ().display(),
            project.spine_typ().display()
        );
    }

    // ── 三项就绪检查（与界面同一份 EnvReport::tasks）──
    let report = env_check::EnvReport::probe(&project);
    let tasks = report.tasks();
    let status = |ok: bool| if ok { "就绪" } else { "缺失" };
    println!(
        "[smoke-test] 就绪检查: typst={}（{}） | VS Code+Tinymist={}（VS Code {} + Tinymist {}） | git={}（{}）",
        status(tasks[0].ready),
        report.typst.version,
        status(tasks[1].ready),
        report.vscode.version,
        report.ext_tinymist.version,
        status(tasks[2].ready),
        report.git.version
    );
    println!(
        "[smoke-test] 就绪检查汇总: {}/{} 通过（{}）；字体 {}/{}；文献库 {} 条；本地历史已启用={}",
        report.tasks_ready(),
        tasks.len(),
        text::task_status_label(report.tasks_ready(), tasks.len()),
        report.fonts_installed(),
        report.fonts.len(),
        report.bib.entries,
        report.git_repo
    );
    println!(
        "[smoke-test] 全盘检查项: {}/{} 就位（含字体与文献库；缺 {} 项）",
        report.ready(),
        report.total(),
        report.missing_total()
    );
    println!(
        "[smoke-test] typst 路径: {}",
        report
            .typst
            .path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "—".to_owned())
    );
    println!(
        "[smoke-test] Tinymist 扩展: {}",
        report
            .ext_tinymist
            .path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "—".to_owned())
    );

    // ── 成品状态（如实打印；尚未编译过不阻断自检）──
    for artifact in builder::artifacts(&project) {
        println!(
            "[smoke-test] 成品 {} 存在={} 大小={}",
            artifact.relative,
            artifact.exists,
            if artifact.exists {
                text::size(artifact.size)
            } else {
                "—".to_owned()
            }
        );
    }

    if !report.tasks_all_ready() {
        let missing: Vec<String> = tasks
            .iter()
            .filter(|task| !task.ready)
            .map(|task| {
                format!(
                    "{}（缺少：{}）",
                    task.kind.label(),
                    task.blocking.join("、")
                )
            })
            .collect();
        anyhow::bail!("三项就绪检查未全部通过：{}", missing.join("；"));
    }

    println!(
        "[smoke-test] PASS: 全部界面文本零缺字，无头布局无 panic，项目根有效，三项就绪检查 {}/{} 通过",
        report.tasks_ready(),
        tasks.len()
    );
    Ok(())
}

/// 命令行里与截图有关的参数。
#[derive(Debug, Default, PartialEq, Eq)]
struct Cli {
    capture: Option<PathBuf>,
}

/// 解析 `--capture <dir>` / `--capture-dir <dir>` / `--screenshot-dir <dir>`。
fn parse_cli<I: IntoIterator<Item = String>>(args: I) -> Cli {
    let mut cli = Cli::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let as_path = |value: Option<String>| value.filter(|value| !value.starts_with("--"));
        match arg.as_str() {
            "--capture" | "--capture-dir" | "--screenshot-dir" => {
                if let Some(dir) = as_path(iter.next()) {
                    cli.capture = Some(PathBuf::from(dir));
                }
            }
            other if other.starts_with("--capture=") || other.starts_with("--screenshot-dir=") => {
                if let Some((_, dir)) = other.split_once('=') {
                    cli.capture = Some(PathBuf::from(dir));
                }
            }
            _ => {}
        }
    }
    cli
}

/// 没有指定目录时，截图落到系统临时目录下。
fn fallback_capture_dir() -> PathBuf {
    std::env::temp_dir().join("zju-thesis-shots")
}

fn main() -> eframe::Result<()> {
    let argv: Vec<String> = std::env::args().skip(1).collect();

    if argv.iter().any(|arg| arg == "--smoke-test") {
        return match run_smoke_test() {
            Ok(()) => Ok(()),
            Err(err) => {
                eprintln!("[smoke-test] FAIL: {err:#}");
                std::process::exit(1);
            }
        };
    }

    let cli = parse_cli(argv);
    let capture = cli.capture.map(|dir| {
        if dir.as_os_str().is_empty() {
            fallback_capture_dir()
        } else {
            dir
        }
    });
    if let Some(dir) = &capture {
        println!("[capture] 截图目录: {}", dir.display());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(text::WINDOW_TITLE_FULL)
        .with_icon(window_icon())
        .with_inner_size([1040.0, 700.0])
        .with_min_inner_size([880.0, 600.0]);
    if capture.is_some() {
        viewport = viewport.with_inner_size([1080.0, 740.0]);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "zju-thesis-assistant",
        native_options,
        Box::new(move |creation_context| {
            // 字体必须在 App::new 之前装好：顶栏与两个视图的第一帧就要用到中文。
            let ctx = &creation_context.egui_ctx;
            match install_cjk_fonts(ctx, &ui_text_corpus()) {
                Ok(chain) => {
                    println!(
                        "[gui] 系统字体链: {}",
                        chain
                            .iter()
                            .map(|path| path.display().to_string())
                            .collect::<Vec<_>>()
                            .join(" -> ")
                    );
                }
                Err(err) => eprintln!("[gui] 中文字体加载失败：{err:#}"),
            }
            // 仅 debug 构建启用缺字 panic，release 避免用户输入生僻字时崩溃。
            #[cfg(debug_assertions)]
            ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Panic);

            let project = match Project::discover() {
                Ok(project) => project,
                Err(err) => {
                    eprintln!("[gui] 未能定位论文项目目录: {err:#}");
                    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                    Project::at(cwd)
                }
            };
            let app = App::new(creation_context, project, capture);
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_flag_accepts_space_and_equals_forms() {
        let cli = parse_cli(["--capture".to_owned(), r"D:\shots".to_owned()]);
        assert_eq!(cli.capture, Some(PathBuf::from(r"D:\shots")));
        let cli = parse_cli(["--screenshot-dir=D:\\a".to_owned()]);
        assert_eq!(cli.capture, Some(PathBuf::from(r"D:\a")));
        let cli = parse_cli(["--capture-dir".to_owned()]);
        assert_eq!(cli.capture, None, "缺少目录时不应吞掉后续参数");
        let cli = parse_cli(["--capture".to_owned(), "--smoke-test".to_owned()]);
        assert_eq!(cli.capture, None, "下一个开关不能被当成目录");
    }

    #[test]
    fn corpus_covers_every_registered_string() {
        let corpus = ui_text_corpus();
        for line in text::ALL {
            assert!(corpus.contains(line), "语料缺少字符串：{line}");
        }
        for sample in text::dynamic_samples() {
            assert!(corpus.contains(&sample));
        }
    }

    #[test]
    fn embedded_icon_decodes_to_rgba_pixels() {
        let icon = window_icon();
        assert!(icon.width > 0 && icon.height > 0);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
    }

    #[test]
    fn fallback_capture_dir_is_under_system_temp() {
        let dir = fallback_capture_dir();
        assert!(dir.starts_with(std::env::temp_dir()));
        assert!(dir.ends_with("zju-thesis-shots"));
    }
}
