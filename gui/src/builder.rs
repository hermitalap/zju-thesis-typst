//! 纯 Typst 编译驱动：一次按钮 → 主论文 PDF → 实测页数 → 自动测宽书脊 PDF。
//!
//! 命令行契约（全部在项目根目录、`--root .` 执行，见 [`main_compile_args`] /
//! [`pages_query_args`] / [`spine_compile_args`]）：
//!
//! 1. `typst compile --root . 01_写作区/main.typ 02_输出成品/博士论文.pdf`
//! 2. `typst query --root . 01_写作区/main.typ "<zju-pages>" --one --field value`
//! 3. `typst compile --root . --input pages=<N> 00_模板文件/spine.typ 02_输出成品/书脊.pdf`
//!
//! 全程只调用 `typst` 一个外部程序：不起后台守护进程、不碰其它工具链、不拼 shell 字符串。
//! 进度是三个确定阶段（主论文 → 页数 → 书脊）；`typst` 的 stdout/stderr 原样进日志，
//! 失败时由 [`friendly_diagnosis`] 翻成可行动的下一步。

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Instant, SystemTime};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::project::{MAIN_INPUT, Project, SPINE_INPUT, SPINE_OUTPUT, THESIS_OUTPUT};
use crate::runner;
use crate::text;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 界面日志最多保留的行数。
pub const LOG_CAPACITY: usize = 800;

/// 主论文成品文件名（界面成品卡的「PDF」徽章）。
pub const OUTPUT_PDF: &str = "博士论文.pdf";
/// 书脊成品文件名（界面成品卡的「书脊」徽章）。
pub const OUTPUT_SPINE: &str = "书脊.pdf";

static BUILDING: AtomicBool = AtomicBool::new(false);
static CANCELLED: AtomicBool = AtomicBool::new(false);
static CHILD_PID: AtomicU32 = AtomicU32::new(0);

/// 编译目标：产品只有两步，主论文之后紧接着自动测宽书脊。
///
/// 进度条把它当作「阶段」使用：[`Target::ALL`] 是界面与测试的唯一顺序来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// 主论文 PDF。
    Thesis,
    /// 从实测页数自动测宽的书脊 PDF。
    Spine,
}

impl Target {
    /// 阶段顺序（也是两个输出成品的顺序）。
    pub const ALL: [Target; 2] = [Target::Thesis, Target::Spine];

    /// 界面标签。
    pub fn label(self) -> &'static str {
        match self {
            Self::Thesis => text::PUB_STAGE_THESIS,
            Self::Spine => text::PUB_STAGE_SPINE,
        }
    }

    /// 这一步产出哪个成品文件（相对输出目录）。
    pub fn produces(self) -> &'static str {
        match self {
            Self::Thesis => OUTPUT_PDF,
            Self::Spine => OUTPUT_SPINE,
        }
    }
}

/// 后台线程推给界面的事件。
#[derive(Debug, Clone)]
pub enum BuildEvent {
    /// 进度：百分比 + 阶段（`Thesis` / `Spine` 的中文名）。
    Progress { pct: f32, stage: String },
    /// 一行日志（已带 `[stderr]` 前缀的走同一条）。
    Log(String),
    /// 给普通人看的一句诊断（失败时才有）。
    Diagnosis(String),
    /// 结束。
    Done {
        ok: bool,
        exit_code: i32,
        elapsed_secs: f32,
        cancelled: bool,
        /// 主论文页数（query 成功时才有）。
        pages: Option<u32>,
    },
}

/// 一份成品文件的现场状态。
#[derive(Debug, Clone)]
pub struct Artifact {
    /// 文件名。
    pub name: &'static str,
    /// 绝对路径。
    pub path: PathBuf,
    /// 是否已经生成。
    pub exists: bool,
    /// 最后修改时间。
    pub modified: Option<SystemTime>,
    /// 字节数。
    pub size: u64,
    /// 相对项目根的路径（git 风格 `/`，供日志与冒烟输出）。
    pub relative: &'static str,
}

/// 把常见报错翻译成「下一步做什么」。
pub fn friendly_diagnosis(stderr: &str, exit_code: i32) -> String {
    let lowered = stderr.to_lowercase();
    let rules: [(&[&str], &str); 6] = [
        // 引用 / 标签的报错常带 "does not exist"，必须先于「找不到文件」判断。
        (
            &["label", "reference", "citation", "bibliography", "csl"],
            "正文里有引用或标签没对上：检查 @key 是否拼错、labels 是否重复、references.bib 是否缺条目。",
        ),
        (
            &[
                "unknown font family",
                "font not found",
                "failed to load font",
            ],
            "缺少排版字体。请确认本机已安装模板要求的字体（仿宋、宋体、黑体、Times New Roman），装好后再编译一次。",
        ),
        (
            &[
                "file not found",
                "failed to load file",
                "no such file",
                "path does not exist",
            ],
            "有文件找不到。检查 01_写作区 里的图片、章节 import 与 references.bib 路径是否写错。",
        ),
        (
            &[
                "permission denied",
                "access is denied",
                "os error 5",
                "拒绝访问",
                "being used by another process",
            ],
            "输出文件被占用了。先把 02_输出成品 里打开的 PDF 关掉，再重新编译一次。",
        ),
        (
            &["no space", "disk full", "磁盘空间不足"],
            "磁盘空间不足。清理一下磁盘，再重新编译。",
        ),
        (
            &["syntax error", "unexpected", "expected"],
            "Typst 源码有语法错误。看下面技术日志里提到的文件和行号，改好再编译。",
        ),
    ];
    for (needles, message) in rules {
        if needles.iter().any(|needle| lowered.contains(needle)) {
            return message.to_owned();
        }
    }
    format!(
        "{}（typst 退出码 {exit_code}）。请展开技术日志看最后几行报错，改好后再点一次编译。",
        text::PUB_FAILED
    )
}

/// 成品文件的现场状态：两个成品永远列出，没有就显示「还没生成」。
pub fn artifacts(project: &Project) -> Vec<Artifact> {
    [(OUTPUT_PDF, THESIS_OUTPUT), (OUTPUT_SPINE, SPINE_OUTPUT)]
        .iter()
        .map(|(name, relative)| {
            let path = project.output_dir().join(name);
            let meta = std::fs::metadata(&path).ok().filter(|meta| meta.is_file());
            Artifact {
                name,
                exists: meta.is_some(),
                modified: meta.as_ref().and_then(|m| m.modified().ok()),
                size: meta.map(|m| m.len()).unwrap_or(0),
                path,
                relative,
            }
        })
        .collect()
}

/// 用系统默认程序打开一个路径（不经过 shell 拼串）。
pub fn open_path(path: &Path) -> anyhow::Result<()> {
    let shown = path.display().to_string();
    if !path.exists() {
        anyhow::bail!("{}", text::opened(&shown));
    }
    #[cfg(windows)]
    {
        // `cmd /C start` 需要一次无引号传入；用 Command 的 raw arg 语义最稳。
        let mut command = Command::new("cmd");
        command
            .args(["/C", "start", "", shown.as_str()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        command.spawn()?;
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open").arg(&shown).spawn()?;
    }
    Ok(())
}

// ──────────────────────────────────────────────────────────────────────
// 命令行契约（纯函数，单测逐字钉死）
// ──────────────────────────────────────────────────────────────────────

/// 第一步：`typst compile --root . 01_写作区/main.typ 02_输出成品/博士论文.pdf`
pub fn main_compile_args() -> Vec<String> {
    vec![
        "compile".to_owned(),
        "--root".to_owned(),
        ".".to_owned(),
        MAIN_INPUT.to_owned(),
        THESIS_OUTPUT.to_owned(),
    ]
}

/// 第二步：`typst query --root . 01_写作区/main.typ "<zju-pages>" --one --field value`
///
/// `--root .` 与相对路径都相对项目根（子进程 cwd = 项目根），所以无论 exe 放在仓库根、
/// `release/` 还是 `gui/target/release/`，命令完全相同。
pub fn pages_query_args() -> Vec<String> {
    vec![
        "query".to_owned(),
        "--root".to_owned(),
        ".".to_owned(),
        MAIN_INPUT.to_owned(),
        "<zju-pages>".to_owned(),
        "--one".to_owned(),
        "--field".to_owned(),
        "value".to_owned(),
    ]
}

/// 第三步：`typst compile --root . --input pages=<N> 00_模板文件/spine.typ 02_输出成品/书脊.pdf`
pub fn spine_compile_args(pages: u32) -> Vec<String> {
    vec![
        "compile".to_owned(),
        "--root".to_owned(),
        ".".to_owned(),
        "--input".to_owned(),
        format!("pages={pages}"),
        SPINE_INPUT.to_owned(),
        SPINE_OUTPUT.to_owned(),
    ]
}

/// 把 `typst query --one --field value` 的 stdout 解析成正页数（`31` / `31\n`）。
///
/// 兼容 Windows 换行与首尾空白；非数字、0、负数一律拒绝（绝不把坏值喂给书脊）。
pub fn parse_pages(stdout: &str) -> anyhow::Result<u32> {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        anyhow::bail!("{}", text::ERR_PAGES_EMPTY);
    }
    let pages: u32 = trimmed.parse().map_err(|_| {
        anyhow::anyhow!(
            "读到的页数不是正整数：{:?}。请检查 00_模板文件 是否与当前程序配套。",
            trimmed
        )
    })?;
    if pages == 0 {
        anyhow::bail!("{}", text::ERR_PAGES_ZERO);
    }
    Ok(pages)
}

/// 从已生成 PDF 的原始字节里数页数（备用手段：`typst query` 不可用时的独立来源）。
///
/// 数 `/Type /Page`（后面不能紧跟 `s`，否则是 `/Pages`）与 `/Count N` 两者取大；
/// 只要数出至少 1 页即可让书脊按页数编译，两者都没有才返回 `None`。
pub fn pdf_page_count(bytes: &[u8]) -> Option<u32> {
    fn scan(haystack: &[u8], needle: &[u8], skip_suffix: Option<&[u8]>) -> Option<u32> {
        let mut count: u32 = 0;
        let mut from = 0usize;
        while let Some(offset) = find_from(haystack, needle, from) {
            let tail = &haystack[offset + needle.len()..];
            from = offset + needle.len();
            if let Some(suffix) = skip_suffix
                && tail.starts_with(suffix)
            {
                continue;
            }
            count += 1;
        }
        (count > 0).then_some(count)
    }

    let page_objects = scan(bytes, b"/Type /Page", Some(b"s"));
    let counts = scan(bytes, b"/Count ", None);
    // `/Count N` 的第一个数字才是总数；取两者最大值在正常 PDF 上恒等于 `/Count`。
    let declared = counts.and_then(|_| {
        let offset = find_from(bytes, b"/Count ", 0)?;
        let digits: String = bytes[offset + 7..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .map(|&byte| byte as char)
            .collect();
        digits.parse::<u32>().ok().filter(|count| *count > 0)
    });
    page_objects.into_iter().chain(declared).max()
}

/// 在字节切片里从 `from` 起查找 `needle` 的偏移。
fn find_from(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from >= haystack.len() || haystack.len() - from < needle.len() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|offset| from + offset)
}

/// 页数探测的结果与来源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagesProbe {
    /// 实测页数。
    pub pages: u32,
    /// 来源：`query`（`<zju-pages>` 元数据）或 `pdf`（PDF 页对象计数）。
    pub source: &'static str,
}

/// 第一步主论文编译之后取页数：先 `typst query`，失败再尝试数已生成 PDF 的页数。
///
/// 两个来源都拿不到时返回错误，**绝不**用猜测的页数编译书脊。
pub fn probe_pages(
    typst: &Path,
    root: &Path,
    thesis_pdf: &Path,
    emit: &mut dyn FnMut(String),
) -> anyhow::Result<PagesProbe> {
    let args = pages_query_args();
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    match runner::run_hidden_path(typst, &arg_refs, root) {
        Ok(out) => {
            if !out.stderr.trim().is_empty() {
                emit(format!("[stderr] {}", out.stderr.trim()));
            }
            if out.exit_code == 0 {
                match parse_pages(&out.stdout) {
                    Ok(pages) => {
                        return Ok(PagesProbe {
                            pages,
                            source: "query",
                        });
                    }
                    Err(err) => emit(format!("[pages] typst query 输出不可用：{err:#}")),
                }
            } else {
                emit(format!(
                    "[pages] typst query 退出码 {}：{}",
                    out.exit_code,
                    out.stderr.trim()
                ));
            }
        }
        Err(err) => emit(format!("[pages] 调用 typst query 失败：{err:#}")),
    }
    match std::fs::read(thesis_pdf) {
        Ok(bytes) => match pdf_page_count(&bytes) {
            Some(pages) => {
                emit(format!("[pages] 改用 PDF 页对象计数：{pages} 页"));
                Ok(PagesProbe {
                    pages,
                    source: "pdf",
                })
            }
            None => anyhow::bail!("{}", text::ERR_PAGES_UNREADABLE),
        },
        Err(err) => anyhow::bail!(
            "读不到主论文 PDF（{}）来数页数：{err}",
            thesis_pdf.display()
        ),
    }
}

/// 启动一次「编译出版」。成功返回事件流；已经在编译时直接报错。
///
/// 失败语义：拿不到 typst、缺输入文件或上一轮还在跑 → 立即返回 `Err`（界面弹提示）；
/// 子进程中途失败 → 通过 [`BuildEvent::Done`] 报告，不 panic、不静默成功。
pub fn start(project: &Project) -> anyhow::Result<Receiver<BuildEvent>> {
    if !acquire() {
        anyhow::bail!("{}", text::PUB_BUSY);
    }
    CANCELLED.store(false, Ordering::SeqCst);

    let typst = match runner::resolve_program("typst") {
        Some(path) => path,
        None => {
            release();
            anyhow::bail!("{}", text::ERR_TYPST_MISSING);
        }
    };
    if !project.has_sources() {
        release();
        anyhow::bail!(
            "{}（{} / {}）",
            text::ERR_SOURCES_MISSING,
            project.main_typ().display(),
            project.spine_typ().display()
        );
    }
    let root = project.root().to_path_buf();
    let thesis = project.thesis_pdf();
    let spine = project.spine_pdf();

    let (sender, receiver) = channel();
    thread::spawn(move || {
        let started = Instant::now();
        let mut log_tail: Vec<String> = Vec::new();
        let mut emit = |line: String| {
            if log_tail.len() >= LOG_CAPACITY {
                log_tail.remove(0);
            }
            log_tail.push(line.clone());
            let _ = sender.send(BuildEvent::Log(line));
        };

        let outcome = run_pipeline(&typst, &root, &thesis, &spine, &sender, &mut emit);
        CHILD_PID.store(0, Ordering::SeqCst);
        let cancelled = CANCELLED.load(Ordering::SeqCst);
        let elapsed_secs = started.elapsed().as_secs_f32();
        match outcome {
            Ok(pages) if !cancelled => {
                let _ = sender.send(BuildEvent::Done {
                    ok: true,
                    exit_code: 0,
                    elapsed_secs,
                    cancelled: false,
                    pages: Some(pages),
                });
            }
            Ok(_) => {
                let _ = sender.send(BuildEvent::Done {
                    ok: false,
                    exit_code: -1,
                    elapsed_secs,
                    cancelled: true,
                    pages: None,
                });
            }
            Err((exit_code, diagnosis)) => {
                if !cancelled {
                    let _ = sender.send(BuildEvent::Diagnosis(diagnosis));
                }
                let _ = sender.send(BuildEvent::Done {
                    ok: false,
                    exit_code,
                    elapsed_secs,
                    cancelled,
                    pages: None,
                });
            }
        }
        release();
    });

    Ok(receiver)
}

/// 三个阶段的流水线；返回主论文实测页数，或 `(退出码, 诊断)`。
fn run_pipeline(
    typst: &Path,
    root: &Path,
    thesis: &Path,
    spine: &Path,
    sender: &std::sync::mpsc::Sender<BuildEvent>,
    emit: &mut dyn FnMut(String),
) -> Result<u32, (i32, String)> {
    // ── 阶段 1：主论文 ──
    let _ = sender.send(BuildEvent::Progress {
        pct: 5.0,
        stage: Target::Thesis.label().to_owned(),
    });
    emit(format!("[1/3] typst {}", main_compile_args().join(" ")));
    let args = main_compile_args();
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    match run_streaming(typst, &arg_refs, root, emit) {
        Ok(out) if out.exit_code == 0 => {}
        Ok(out) => {
            return Err((
                out.exit_code,
                friendly_diagnosis(&out.stderr, out.exit_code),
            ));
        }
        Err(err) => {
            return Err((-1, format!("{}（{}）", text::ERR_TYPST_MISSING, err)));
        }
    }
    if !thesis.is_file() {
        return Err((-1, text::ERR_THESIS_NOT_WRITTEN.to_owned()));
    }
    let _ = sender.send(BuildEvent::Progress {
        pct: 60.0,
        stage: Target::Thesis.label().to_owned(),
    });

    // ── 阶段 2：实测页数 ──
    let _ = sender.send(BuildEvent::Progress {
        pct: 70.0,
        stage: text::PUB_STAGE_PAGES.to_owned(),
    });
    emit("[2/3] typst query 读取 <zju-pages>".to_owned());
    let probe = match probe_pages(typst, root, thesis, emit) {
        Ok(probe) => probe,
        Err(err) => return Err((-1, format!("{err:#}"))),
    };
    emit(format!(
        "[pages] 主论文实测 {} 页（来源：{}）",
        probe.pages, probe.source
    ));
    let _ = sender.send(BuildEvent::Progress {
        pct: 80.0,
        stage: text::PUB_STAGE_PAGES.to_owned(),
    });

    // ── 阶段 3：书脊（按实测页数自动测宽）──
    let _ = sender.send(BuildEvent::Progress {
        pct: 85.0,
        stage: Target::Spine.label().to_owned(),
    });
    let args = spine_compile_args(probe.pages);
    emit(format!("[3/3] typst {}", args.join(" ")));
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    match run_streaming(typst, &arg_refs, root, emit) {
        Ok(out) if out.exit_code == 0 => {}
        Ok(out) => {
            return Err((
                out.exit_code,
                format!(
                    "主论文已生成，但书脊编译失败（退出码 {}）：{}",
                    out.exit_code,
                    friendly_diagnosis(&out.stderr, out.exit_code)
                ),
            ));
        }
        Err(err) => {
            return Err((-1, format!("主论文已生成，但无法启动书脊编译：{err}")));
        }
    }
    if !spine.is_file() {
        return Err((-1, text::ERR_SPINE_NOT_WRITTEN.to_owned()));
    }
    let _ = sender.send(BuildEvent::Progress {
        pct: 100.0,
        stage: Target::Spine.label().to_owned(),
    });
    Ok(probe.pages)
}

/// 跑一条 typst 命令：stdout 按行实时进日志，stderr 读完后再解码进日志。
fn run_streaming(
    typst: &Path,
    args: &[&str],
    root: &Path,
    emit: &mut dyn FnMut(String),
) -> anyhow::Result<runner::CmdOutput> {
    let mut command = Command::new(typst);
    command
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let mut child = command
        .spawn()
        .map_err(|err| anyhow::anyhow!("无法启动 typst：{err}"))?;
    CHILD_PID.store(child.id(), Ordering::SeqCst);

    let stderr_handle = child.stderr.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buffer = Vec::new();
            let _ = pipe.read_to_end(&mut buffer);
            runner::decode_windows_bytes(&buffer)
        })
    });

    let mut stdout_text = String::new();
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.split(b'\n').map_while(Result::ok) {
            let decoded = runner::decode_windows_bytes(&line);
            let line = decoded.trim_end_matches('\r');
            stdout_text.push_str(line);
            stdout_text.push('\n');
            if !line.trim().is_empty() {
                emit(line.to_owned());
            }
        }
    }

    let stderr = stderr_handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    for line in stderr.lines().filter(|line| !line.trim().is_empty()) {
        emit(format!("[stderr] {line}"));
    }

    let status = child
        .wait()
        .map_err(|err| anyhow::anyhow!("等待 typst 退出失败：{err}"))?;
    Ok(runner::CmdOutput {
        exit_code: status.code().unwrap_or(-1),
        stdout: stdout_text,
        stderr,
    })
}

/// 请求停止当前编译（连同子进程树一起结束，不留僵死进程）。
///
/// 返回 `false` 表示当前没有在跑的编译。
pub fn cancel() -> bool {
    let pid = CHILD_PID.load(Ordering::SeqCst);
    if pid == 0 {
        return false;
    }
    CANCELLED.store(true, Ordering::SeqCst);
    let pid = pid.to_string();
    let _ = runner::run_hidden(
        "taskkill",
        &["/PID", pid.as_str(), "/T", "/F"],
        &std::env::temp_dir(),
    );
    true
}

/// 当前是否在编译。
pub fn is_building() -> bool {
    BUILDING.load(Ordering::SeqCst)
}

fn acquire() -> bool {
    !BUILDING.swap(true, Ordering::SeqCst)
}

fn release() {
    BUILDING.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn target_order_is_main_then_spine() {
        assert_eq!(Target::ALL, [Target::Thesis, Target::Spine]);
        assert_eq!(Target::Thesis.produces(), OUTPUT_PDF);
        assert_eq!(Target::Spine.produces(), OUTPUT_SPINE);
        assert_eq!(Target::Thesis.label(), text::PUB_STAGE_THESIS);
        assert_eq!(Target::Spine.label(), text::PUB_STAGE_SPINE);
    }

    /// 三步命令与锁定的纯 Typst 接口逐字一致：根永远 `--root .`，输入输出都是根下相对路径。
    #[test]
    fn publish_command_lines_match_the_locked_interface() {
        assert_eq!(
            main_compile_args(),
            vec![
                "compile",
                "--root",
                ".",
                "01_写作区/main.typ",
                "02_输出成品/博士论文.pdf",
            ]
        );
        assert_eq!(
            pages_query_args(),
            vec![
                "query",
                "--root",
                ".",
                "01_写作区/main.typ",
                "<zju-pages>",
                "--one",
                "--field",
                "value",
            ]
        );
        assert_eq!(
            spine_compile_args(31),
            vec![
                "compile",
                "--root",
                ".",
                "--input",
                "pages=31",
                "00_模板文件/spine.typ",
                "02_输出成品/书脊.pdf",
            ]
        );
    }

    /// 任何目标都不允许出现绝对路径、其它工具名：cwd=根 + 相对路径是单一拓扑的根。
    #[test]
    fn publish_args_are_root_relative_and_typst_only() {
        let all = [
            main_compile_args(),
            pages_query_args(),
            spine_compile_args(12),
        ];
        for args in &all {
            assert!(
                matches!(args[0].as_str(), "compile" | "query"),
                "首项应是 typst 的子命令：{args:?}"
            );
            assert!(args.iter().any(|arg| arg == "--root"));
            assert_eq!(
                args[args.iter().position(|arg| arg == "--root").unwrap() + 1],
                "."
            );
            for value in args {
                assert!(!value.contains(":\\"), "不得出现盘符绝对路径：{value}");
                assert!(!value.starts_with('/'), "不得出现绝对路径：{value}");
                assert!(!value.contains("--input") || value == "--input");
            }
        }
    }

    #[test]
    fn parse_pages_accepts_plain_integers_and_rejects_junk() {
        assert_eq!(parse_pages("31").unwrap(), 31);
        assert_eq!(parse_pages(" 31\r\n").unwrap(), 31);
        assert_eq!(parse_pages("1").unwrap(), 1);
        assert_eq!(parse_pages("200").unwrap(), 200);
        for bad in ["", "  ", "31\n32", "31 页", "-3", "abc", "31.5"] {
            assert!(parse_pages(bad).is_err(), "{bad:?} 不应被接受");
        }
        assert!(parse_pages("0").is_err(), "0 页不是合法的论文页数");
    }

    #[test]
    fn parse_pages_error_messages_are_actionable_chinese() {
        let empty = format!("{:#}", parse_pages("").unwrap_err());
        assert!(empty.contains("页数"));
        let zero = format!("{:#}", parse_pages("0").unwrap_err());
        assert!(zero.contains("0"));
    }

    #[test]
    fn pdf_page_count_reads_real_pdf_objects() {
        // 极简合成 PDF：2 个页对象 + `/Pages /Count 2`。
        let fake = b"%PDF-1.7\n1 0 obj << /Type /Pages /Kids [2 0 R 3 0 R] /Count 2 >> endobj\n2 0 obj << /Type /Page >> endobj\n3 0 obj << /Type /Page >> endobj\n%%EOF";
        assert_eq!(pdf_page_count(fake), Some(2));
        assert_eq!(pdf_page_count(b"not a pdf"), None);
        assert_eq!(pdf_page_count(b""), None);
        // 只有 /Pages 没有 /Count 时不能把 /Pages 误数成页。
        assert_eq!(pdf_page_count(b"<< /Type /Pages >>"), None);
    }

    #[test]
    fn pdf_page_count_reads_real_artifacts_when_present() {
        let project = Project::discover().expect("测试应当在仓库内运行");
        let thesis = project.thesis_pdf();
        if let Ok(bytes) = std::fs::read(&thesis) {
            let pages = pdf_page_count(&bytes).expect("真实主论文 PDF 必须能数出页数");
            assert!(pages >= 1, "页数应至少为 1：{pages}");
        }
    }

    /// 诊断：每类常见报错都翻成可行动的中文，兜底也带退出码。
    #[test]
    fn diagnoses_common_failures_in_chinese() {
        let cases: [(&str, &str); 7] = [
            ("error: unknown font family: \"FangSong\"", "字体"),
            (
                "error: file not found (path: 01_写作区/图片/x.png)",
                "找不到",
            ),
            ("error: label does not exist in document", "引用或标签"),
            ("Access is denied. (os error 5)", "占用"),
            ("No space left on device", "磁盘空间"),
            ("error: unexpected token: let", "语法错误"),
            ("something exploded in a novel way", "typst 退出码 3"),
        ];
        for (stderr, expect) in cases {
            let hint = friendly_diagnosis(stderr, 3);
            assert!(
                hint.contains(expect),
                "「{stderr}」的诊断应包含「{expect}」，实际是「{hint}」"
            );
            assert!(!hint.is_empty());
        }
    }

    #[test]
    fn artifacts_always_list_thesis_then_spine_with_explicit_paths() {
        let project = Project::discover().expect("测试应当在仓库内运行");
        let list = artifacts(&project);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, OUTPUT_PDF);
        assert_eq!(list[1].name, OUTPUT_SPINE);
        assert_eq!(list[0].relative, "02_输出成品/博士论文.pdf");
        assert_eq!(list[1].relative, "02_输出成品/书脊.pdf");
        assert_eq!(
            list[0].path,
            project.root().join("02_输出成品").join(OUTPUT_PDF)
        );
        assert_eq!(
            list[1].path,
            project.root().join("02_输出成品").join(OUTPUT_SPINE)
        );
        for artifact in &list {
            assert_eq!(artifact.exists, artifact.path.is_file());
            if artifact.exists {
                assert!(artifact.size > 0);
                assert!(artifact.modified.is_some());
            }
        }
    }

    #[test]
    fn concurrent_builds_are_rejected() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let first = acquire();
        assert!(first, "第一次应该能拿到编译锁");
        assert!(!acquire(), "第二次必须被拒绝");
        release();
        assert!(!is_building());
        assert!(acquire(), "释放之后应该能再拿到");
        release();
    }

    #[test]
    fn cancel_without_a_running_build_is_a_noop() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        release();
        CANCELLED.store(false, Ordering::SeqCst);
        assert!(!cancel(), "没有编译在跑时 cancel 应该返回 false");
        assert!(!is_building());
    }

    /// 缺输入文件时 `start` 立即报错并释放编译锁（不会卡在「编译中」）。
    #[test]
    fn start_without_sources_fails_fast_and_releases_the_lock() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        release();
        let missing = Project::at(std::env::temp_dir().join("zju-gui-not-a-project"));
        let err = start(&missing).expect_err("缺输入文件必须失败");
        assert!(
            format!("{err:#}").contains("main.typ") || format!("{err:#}").contains("01_写作区")
        );
        assert!(!is_building(), "失败后编译锁必须释放");
    }

    /// 递归复制目录（真实流水线测试用：只动 `%TEMP%` 里的副本，绝不碰仓库成品）。
    fn copy_tree(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            let src = entry.path();
            let dst = to.join(entry.file_name());
            if src.is_dir() {
                copy_tree(&src, &dst);
            } else {
                std::fs::copy(&src, &dst).unwrap();
            }
        }
    }

    /// 从 PDF 原始字节里读 MediaBox 的宽度（pt）。
    fn media_box_width_pt(pdf: &[u8]) -> Option<f64> {
        let text = String::from_utf8_lossy(pdf);
        let start = text.find("MediaBox")?;
        let rest = &text[start..];
        let open = rest.find('[')?;
        let close = rest[open..].find(']')?;
        let inner = &rest[open + 1..open + close];
        let numbers: Vec<f64> = inner
            .split_whitespace()
            .filter_map(|token| token.parse().ok())
            .collect();
        (numbers.len() == 4).then_some(numbers[2])
    }

    /// 真实流水线（临时副本）：用本机真实 `typst` 走完
    /// `compile main → query pages → compile spine`，断言两份 PDF 落盘、页数一致、
    /// 书脊宽度符合 `max(8, ceil(N/2)*0.1 + 2) mm`，并验证 `--input pages=N` 确实驱动宽度。
    ///
    /// 这是对生产代码 [`start`] 的端到端测试：只把输入复制到 `%TEMP%`，仓库里的成品不受影响。
    #[test]
    fn real_publish_pipeline_produces_both_pdfs_with_expected_spine_width() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        release();
        let source = Project::discover().expect("测试应当在仓库内运行");
        let typst =
            runner::resolve_program("typst").expect("本机必须安装 typst 才能跑真实流水线测试");
        assert!(typst.is_file());

        let stamp = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let temp =
            std::env::temp_dir().join(format!("zju-gui-pipeline-{}-{stamp}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        copy_tree(&source.template_dir(), &temp.join("00_模板文件"));
        copy_tree(&source.writing_dir(), &temp.join("01_写作区"));
        std::fs::create_dir_all(temp.join("02_输出成品")).unwrap();
        let project = Project::at(&temp);
        assert!(
            project.is_valid() && project.has_sources(),
            "临时副本必须是合法项目根"
        );
        assert!(!project.thesis_pdf().exists() && !project.spine_pdf().exists());

        let receiver = start(&project).expect("真实流水线应能启动");
        let mut logs: Vec<String> = Vec::new();
        let mut diagnosis: Option<String> = None;
        let mut done = None;
        for event in receiver {
            match event {
                BuildEvent::Log(line) => logs.push(line),
                BuildEvent::Diagnosis(text) => diagnosis = Some(text),
                BuildEvent::Done {
                    ok,
                    exit_code,
                    elapsed_secs,
                    cancelled,
                    pages,
                } => {
                    done = Some((ok, exit_code, elapsed_secs, cancelled, pages));
                    break;
                }
                BuildEvent::Progress { .. } => {}
            }
        }
        let (ok, exit_code, elapsed_secs, cancelled, pages) = done.expect("流水线必须发出 Done");
        assert!(
            ok,
            "真实流水线失败：exit={exit_code} diagnosis={diagnosis:?} logs={logs:#?}"
        );
        assert!(!cancelled);
        assert_eq!(exit_code, 0);
        assert!(!is_building(), "结束后编译锁必须释放");
        let pages = pages.expect("成功时必须带回实测页数");
        assert!(pages >= 1, "页数应至少为 1：{pages}");

        // 两份成品都真实落盘、是 PDF。
        let thesis = std::fs::read(project.thesis_pdf()).expect("博士论文.pdf 必须存在");
        let spine = std::fs::read(project.spine_pdf()).expect("书脊.pdf 必须存在");
        assert!(thesis.starts_with(b"%PDF-"), "主论文必须是 PDF");
        assert!(spine.starts_with(b"%PDF-"), "书脊必须是 PDF");
        assert_eq!(
            pdf_page_count(&thesis),
            Some(pages),
            "实测页数必须与主论文 PDF 页数一致"
        );

        // 书脊宽度：max(8, ceil(N/2)*0.1 + 2) mm（CONVENTIONS DEC-04）。
        let expected_mm = ((pages as f64 / 2.0).ceil() * 0.1 + 2.0).max(8.0);
        let width_pt = media_box_width_pt(&spine).expect("书脊 PDF 必须带 MediaBox");
        let width_mm = width_pt / 72.0 * 25.4;
        assert!(
            (width_mm - expected_mm).abs() < 0.05,
            "书脊宽度应约 {expected_mm:.2} mm，实际 {width_mm:.2} mm（{width_pt} pt）"
        );

        // 日志里应能看到三步命令与页数。
        let joined = logs.join("\n");
        assert!(
            joined.contains("typst compile --root . 01_写作区/main.typ 02_输出成品/博士论文.pdf")
        );
        assert!(joined.contains("typst query"));
        assert!(joined.contains(&format!("--input pages={pages}")));

        // `--input pages=N` 确实驱动书脊宽度：pages=200 → ceil(100)*0.1+2 = 12 mm。
        let args = spine_compile_args(200);
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = runner::run_hidden_path(&typst, &arg_refs, &temp).expect("spine compile 200");
        assert_eq!(out.exit_code, 0, "pages=200 书脊编译失败：{}", out.stderr);
        let spine_200 = std::fs::read(project.spine_pdf()).unwrap();
        let width_200 = media_box_width_pt(&spine_200).expect("MediaBox") / 72.0 * 25.4;
        assert!(
            (width_200 - 12.0).abs() < 0.05,
            "pages=200 时书脊应为 12 mm，实际 {width_200:.2} mm"
        );

        // 失败路径：把 main.typ 改坏后重跑，必须明确失败并给出中文诊断，不能静默成功。
        std::fs::write(project.main_typ(), "#let broken = (\n").unwrap();
        let receiver = start(&project).expect("坏输入也应能启动并报告失败");
        let mut failed = None;
        let mut failed_diagnosis = None;
        for event in receiver {
            match event {
                BuildEvent::Diagnosis(text) => failed_diagnosis = Some(text),
                BuildEvent::Done {
                    ok,
                    exit_code,
                    cancelled,
                    ..
                } => {
                    failed = Some((ok, exit_code, cancelled));
                    break;
                }
                _ => {}
            }
        }
        let (ok, exit_code, cancelled) = failed.expect("失败也必须发出 Done");
        assert!(!ok, "坏 main.typ 不得被报告为成功");
        assert!(!cancelled);
        assert_ne!(exit_code, 0);
        let diagnosis = failed_diagnosis.expect("失败必须给出中文诊断");
        assert!(!diagnosis.trim().is_empty());
        assert!(!is_building(), "失败后编译锁必须释放");

        println!(
            "[real-pipeline] pages={pages} spine_width_mm={width_mm:.2} elapsed={elapsed_secs:.2}s"
        );
        let _ = std::fs::remove_dir_all(&temp);
    }
}
