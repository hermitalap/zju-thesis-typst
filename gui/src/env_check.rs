//! 环境探测：三项纯 Typst 就绪检查（`typst` 命令行 / VS Code + Tinymist / `git`），
//! 外加只读的排版字体、西文字体与文献库信息。
//!
//! 这里只做**只读探测**，不安装任何东西、不写任何配置：
//!
//! * `typst`：`PATH` → WinGet Links / Packages → 常见安装目录；跑 `typst --version`；
//! * `VS Code + Tinymist`：VS Code 命令行入口或 `Code.exe`，再查 Tinymist 扩展
//!   （先扫 `%USERPROFILE%\.vscode\extensions` 下的 `myriad-dreamin.tinymist-*` 目录，
//!   找不到再用 `code --list-extensions` 交叉确认）；
//! * `git`：`PATH` → Git for Windows 常见目录；跑 `git --version`。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::project::Project;
use crate::runner;
use crate::text;

/// 四件套中文字体：显示名 + `C:\Windows\Fonts` 下的固定文件名。
pub const CJK_FONTS: [(&str, &str); 4] = [
    ("仿宋 FangSong", "simfang.ttf"),
    ("宋体 SimSun", "simsun.ttc"),
    ("黑体 SimHei", "simhei.ttf"),
    ("微软雅黑 Microsoft YaHei", "msyh.ttc"),
];

/// 正文西文必须用到的 Times New Roman（正则体与粗体）。
pub const LATIN_FONTS: [(&str, &str); 2] = [
    ("Times New Roman", "times.ttf"),
    ("Times New Roman Bold", "timesbd.ttf"),
];

/// VS Code 的 Typst 语言插件（tinymist）。
pub const EXT_TINYMIST: &str = "myriad-dreamin.tinymist";

/// 插件探测 / VS Code 版本探测的超时：`code --list-extensions` 冷启动偶尔很慢，不能让界面干等。
const EXTENSIONS_TIMEOUT_MS: u64 = 6_000;

/// 单个外部工具的探测结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolProbe {
    /// 是否可用（找到且能执行）。
    pub ok: bool,
    /// 一行可展示的版本号；失败时是 `text::MISSING` 或退出码说明。
    pub version: String,
    /// 解析到的可执行文件路径（扩展则是扩展目录）。
    pub path: Option<PathBuf>,
}

impl ToolProbe {
    fn missing() -> Self {
        Self {
            ok: false,
            version: text::MISSING.to_owned(),
            path: None,
        }
    }
}

/// 单个字体的探测结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontProbe {
    /// 中文显示名。
    pub label: &'static str,
    /// `C:\Windows\Fonts` 下的文件名。
    pub file: &'static str,
    /// 是否已安装。
    pub ok: bool,
}

/// `references.bib` 的探测结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibProbe {
    /// 条目数（`@` 开头的行）。
    pub entries: usize,
    /// 最后修改时间。
    pub modified: Option<SystemTime>,
}

/// 学生真正关心的三件事：界面按任务分组，而不是按工具罗列。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    /// 能编译出版：主论文 PDF + 自动测宽书脊 PDF。
    Compile,
    /// 能实时预览：VS Code + Tinymist。
    Edit,
    /// 能保存历史：Git + 本项目自己的 `.git`。
    History,
}

impl TaskKind {
    /// 三项就绪检查，界面与自检都按这个顺序。
    pub const ALL: [Self; 3] = [Self::Compile, Self::Edit, Self::History];

    /// 分组标题。
    pub fn label(self) -> &'static str {
        match self {
            Self::Compile => text::ENV_TASK_COMPILE,
            Self::Edit => text::ENV_TASK_EDIT,
            Self::History => text::ENV_TASK_HISTORY,
        }
    }

    /// 一句话说明这一组能做什么。
    pub fn lead(self) -> &'static str {
        match self {
            Self::Compile => text::ENV_TASK_COMPILE_LEAD,
            Self::Edit => text::ENV_TASK_EDIT_LEAD,
            Self::History => text::ENV_TASK_HISTORY_LEAD,
        }
    }
}

/// 环境弹窗里的一行：名称 + 一行状态 + 是否必需。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvRow {
    /// 工具或状态的中文名。
    pub label: &'static str,
    /// 版本号或状态说明（界面第二列）。
    pub detail: String,
    /// 是否已就位。
    pub ok: bool,
    /// 必需项缺失会让整组不可用；补充项只提示。
    pub required: bool,
}

impl EnvRow {
    fn probe(label: &'static str, probe: &ToolProbe, required: bool) -> Self {
        Self {
            label,
            detail: probe.version.clone(),
            ok: probe.ok,
            required,
        }
    }

    fn state(label: &'static str, ok: bool, detail: &'static str, required: bool) -> Self {
        Self {
            label,
            detail: detail.to_owned(),
            ok,
            required,
        }
    }
}

/// 任务组里的一条补充说明（字体、文献库等）。
///
/// `ok = false` 的说明用琥珀色显示，但**不会**让所属任务变红：
/// 它们只影响排版质量或引用完整性，挡不住编译本身。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvNote {
    /// 这条说明是否处于正常状态。
    pub ok: bool,
    /// 展示文本（中文，来自 `text` 或由 `text` 拼出）。
    pub text: String,
}

impl EnvNote {
    fn ok(text: String) -> Self {
        Self { ok: true, text }
    }

    fn warn(text: String) -> Self {
        Self { ok: false, text }
    }
}

/// 一项就绪检查的结论（界面只读它，不再自己数工具）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskStatus {
    /// 哪一项检查。
    pub kind: TaskKind,
    /// 必需项全部就位。
    pub ready: bool,
    /// 本组的检测行（含补充项，顺序即界面顺序）。
    pub rows: Vec<EnvRow>,
    /// 缺的必需项（中文名）；空 = 就绪。
    pub blocking: Vec<&'static str>,
    /// 补充项现状（缺失不阻塞本任务）。
    pub notes: Vec<EnvNote>,
}

impl TaskStatus {
    fn new(kind: TaskKind, rows: Vec<EnvRow>, notes: Vec<EnvNote>) -> Self {
        let blocking: Vec<&'static str> = rows
            .iter()
            .filter(|row| row.required && !row.ok)
            .map(|row| row.label)
            .collect();
        Self {
            kind,
            ready: blocking.is_empty(),
            rows,
            blocking,
            notes,
        }
    }

    /// 「缺少：Tinymist 扩展」；就绪时返回 `None`。
    pub fn missing_hint(&self) -> Option<String> {
        (!self.blocking.is_empty()).then(|| text::task_missing(&self.blocking))
    }
}

/// 一次完整的探测结果（顶栏状态点与弹窗里的每一行都来自这里）。
#[derive(Debug, Clone)]
pub struct EnvReport {
    /// Typst 命令行（编译出版必需）。
    pub typst: ToolProbe,
    /// Git。
    pub git: ToolProbe,
    /// VS Code（写作与实时预览编辑器）。
    pub vscode: ToolProbe,
    /// VS Code 的 Typst 语言插件（tinymist）。
    pub ext_tinymist: ToolProbe,
    /// 四件套中文字体。
    pub fonts: Vec<FontProbe>,
    /// 西文字体（缺失会告警，Typst 会回退）。
    pub latin_fonts: Vec<FontProbe>,
    /// `references.bib`。
    pub bib: BibProbe,
    /// 项目根是否是**本项目自己的** Git 仓库（只看 `project_root/.git`）。
    pub git_repo: bool,
}

impl EnvReport {
    /// 探测这台机器 + 当前论文项目。
    pub fn probe(project: &Project) -> Self {
        let git = probe_tool("git", &["--version"]);
        let typst = probe_tool("typst", &["--version"]);
        let vscode = probe_vscode();
        let ext_tinymist = probe_tinymist(vscode.ok.then(vscode_cli).flatten().as_deref());
        let fonts = probe_fonts(&CJK_FONTS);
        let latin_fonts = probe_fonts(&LATIN_FONTS);
        let bib = probe_bib(&project.bib_path());
        let git_repo = project.root().join(".git").exists();
        Self {
            typst,
            git,
            vscode,
            ext_tinymist,
            fonts,
            latin_fonts,
            bib,
            git_repo,
        }
    }

    /// 四件套字体已安装的数量。
    pub fn fonts_installed(&self) -> usize {
        self.fonts.iter().filter(|font| font.ok).count()
    }

    /// 缺哪些字体（中文名）。
    pub fn fonts_missing(&self) -> Vec<&'static str> {
        self.fonts
            .iter()
            .filter(|font| !font.ok)
            .map(|font| font.label)
            .collect()
    }

    /// 出稿硬性项总数：三项就绪检查 + 四件套字体 + 非空文献库。
    pub fn total(&self) -> usize {
        TaskKind::ALL.len() + self.fonts.len() + 1
    }

    /// 三项就绪检查全部通过，且字体 / 文献库也齐全。
    pub fn all_ok(&self) -> bool {
        self.tasks_all_ready() && self.missing_total() == 0
    }

    /// 统一口径下还缺几项（并集口径：同一项只计一次）。
    pub fn missing_total(&self) -> usize {
        let mut labels: Vec<&'static str> = self
            .tasks()
            .iter()
            .flat_map(|task| task.blocking.iter().copied())
            .collect();
        labels.extend(self.fonts_missing());
        if self.bib.entries == 0 {
            labels.push(text::ENV_BIB_PATH);
        }
        labels.sort_unstable();
        labels.dedup();
        labels.len()
    }

    /// 统一口径下已经就位的项数（`total - missing_total`）。
    pub fn ready(&self) -> usize {
        self.total().saturating_sub(self.missing_total())
    }

    /// 三项就绪检查的唯一真相源：顶栏胶囊、底栏状态、环境弹窗概览都只读这个数组。
    pub fn tasks(&self) -> [TaskStatus; 3] {
        [self.compile_task(), self.edit_task(), self.history_task()]
    }

    /// 三项就绪检查里通过的数量。
    pub fn tasks_ready(&self) -> usize {
        self.tasks().iter().filter(|task| task.ready).count()
    }

    /// 三项检查是否全部通过（顶栏胶囊、底栏、弹窗概览共用这个结论）。
    pub fn tasks_all_ready(&self) -> bool {
        self.tasks().iter().all(|task| task.ready)
    }

    /// 「能编译出版」：只需 Typst 命令行；字体与文献库只作本组补充说明。
    fn compile_task(&self) -> TaskStatus {
        let rows = vec![EnvRow::probe(text::ENV_TYPST, &self.typst, true)];
        let mut notes = Vec::new();
        let missing = self.fonts_missing();
        if missing.is_empty() {
            notes.push(EnvNote::ok(text::font_note(
                self.fonts_installed(),
                self.fonts.len(),
            )));
        } else {
            notes.push(EnvNote::warn(format!(
                "{} {}",
                text::ENV_FONT_MISSING,
                missing.join("、")
            )));
        }
        if self.bib.entries == 0 {
            notes.push(EnvNote::warn(text::ENV_BIB_EMPTY.to_owned()));
        } else {
            notes.push(EnvNote::ok(text::bib_entries(self.bib.entries)));
        }
        let latin_installed = self.latin_fonts.iter().filter(|font| font.ok).count();
        if latin_installed == self.latin_fonts.len() {
            notes.push(EnvNote::ok(format!(
                "{} {latin_installed} / {}",
                text::ENV_FONT_LATIN,
                self.latin_fonts.len()
            )));
        } else {
            let missing_latin: Vec<&str> = self
                .latin_fonts
                .iter()
                .filter(|font| !font.ok)
                .map(|font| font.label)
                .collect();
            notes.push(EnvNote::warn(format!(
                "{} {}",
                text::ENV_FONT_MISSING,
                missing_latin.join("、")
            )));
        }
        TaskStatus::new(TaskKind::Compile, rows, notes)
    }

    /// 「能实时预览」：VS Code + Tinymist 扩展都必须就位。
    fn edit_task(&self) -> TaskStatus {
        let rows = vec![
            EnvRow::probe(text::ENV_VSCODE, &self.vscode, true),
            EnvRow::probe(text::ENV_EXT_TINYMIST, &self.ext_tinymist, true),
        ];
        TaskStatus::new(TaskKind::Edit, rows, Vec::new())
    }

    /// 「能保存历史」：Git 命令必须就位；本项目自己的本地历史（`.git`）是可选状态行——
    /// 发行包刚解压时没有 `.git`，在「版本管理」页一键启用即可，不应把顶栏就绪检查标红。
    fn history_task(&self) -> TaskStatus {
        let detail = if self.git_repo {
            text::ENV_GIT_REPO_ON
        } else {
            text::ENV_GIT_REPO_OFF
        };
        let rows = vec![
            EnvRow::probe(text::ENV_GIT, &self.git, true),
            EnvRow::state(text::ENV_GIT_REPO, self.git_repo, detail, false),
        ];
        TaskStatus::new(TaskKind::History, rows, Vec::new())
    }
}

/// `C:\Windows\Fonts`（允许被环境变量覆盖，便于测试与非常规安装）。
pub fn font_dir() -> PathBuf {
    std::env::var_os("ZJU_FONT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\Fonts"))
}

/// 探测一组字体文件是否存在。
pub fn probe_fonts(list: &[(&'static str, &'static str)]) -> Vec<FontProbe> {
    let dir = font_dir();
    list.iter()
        .map(|(label, file)| FontProbe {
            label,
            file,
            ok: dir.join(file).is_file(),
        })
        .collect()
}

/// 数 `.bib` 里的条目数（`@` 开头的行），空行与注释行忽略。
pub fn count_bib_entries(text: &str) -> usize {
    text.lines()
        .map(str::trim)
        .filter(|line| line.starts_with('@'))
        .count()
}

/// 探测 `references.bib`。
pub fn probe_bib(path: &Path) -> BibProbe {
    let entries = match std::fs::read_to_string(path) {
        Ok(text) => count_bib_entries(&text),
        Err(_) => 0,
    };
    let modified = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok();
    BibProbe { entries, modified }
}

/// 在 `PATH` 与常见安装位置里查找可执行文件（不调用 shell）。
pub fn which(name: &str) -> Option<PathBuf> {
    runner::resolve_program(name)
}

/// 跑一次 `--version` 并取第一行；失败返回 `None`。
fn version_of(path: &Path, args: &[&str]) -> Option<String> {
    version_of_timeout(
        path,
        args,
        std::time::Duration::from_millis(EXTENSIONS_TIMEOUT_MS),
    )
}

/// 带超时的版本探测：`code --version` 冷启动偶尔较慢，超时按「未检出」处理而不是卡住。
fn version_of_timeout(path: &Path, args: &[&str], timeout: std::time::Duration) -> Option<String> {
    match runner::run_hidden_any_timeout(path, args, &std::env::temp_dir(), timeout) {
        Ok(out) if out.exit_code == 0 => {
            let line = out
                .stdout
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
            Some(if line.is_empty() {
                text::UNKNOWN_VERSION.to_owned()
            } else {
                line
            })
        }
        Ok(out) => Some(format!("{} {}", text::ENV_EXIT_CODE, out.exit_code)),
        Err(_) => None,
    }
}

/// 探测一个会打印版本号的工具。
pub fn probe_tool(name: &str, version_args: &[&str]) -> ToolProbe {
    let Some(path) = which(name) else {
        return ToolProbe::missing();
    };
    match version_of(&path, version_args) {
        Some(version) => ToolProbe {
            ok: !version.starts_with(text::ENV_EXIT_CODE),
            version,
            path: Some(path),
        },
        None => ToolProbe {
            ok: false,
            version: text::MISSING.to_owned(),
            path: Some(path),
        },
    }
}

/// VS Code 的标准安装位置（`code` 命令不在 `PATH` 时用）。
///
/// 顺序：先命令行入口 `code.cmd`，再图形界面 `Code.exe`（打开写作区时用它，
/// 不会闪一个控制台窗口）。
pub fn vscode_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let mut push_base = |base: PathBuf| {
        candidates.push(base.join("bin").join("code.cmd"));
        candidates.push(base.join("Code.exe"));
    };
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        push_base(
            PathBuf::from(local)
                .join("Programs")
                .join("Microsoft VS Code"),
        );
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        push_base(PathBuf::from(program_files).join("Microsoft VS Code"));
    }
    if let Some(program_files_x86) = std::env::var_os("ProgramFiles(x86)") {
        push_base(PathBuf::from(program_files_x86).join("Microsoft VS Code"));
    }
    candidates
}

/// VS Code 命令行入口：`code --version` / `--list-extensions` 都走它。
pub fn vscode_cli() -> Option<PathBuf> {
    which("code")
        .filter(|path| path.is_file())
        .or_else(|| vscode_candidates().into_iter().find(|path| path.is_file()))
}

/// VS Code 图形界面可执行文件（打开写作区用；不会闪控制台）。
pub fn vscode_exe() -> Option<PathBuf> {
    vscode_candidates()
        .into_iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("Code.exe"))
        .find(|path| path.is_file())
}

/// 探测 VS Code。
pub fn probe_vscode() -> ToolProbe {
    let Some(path) = vscode_cli() else {
        return ToolProbe::missing();
    };
    match version_of(&path, &["--version"]) {
        Some(version) => ToolProbe {
            ok: !version.starts_with(text::ENV_EXIT_CODE),
            version,
            path: Some(path),
        },
        None => ToolProbe {
            ok: false,
            version: text::MISSING.to_owned(),
            path: Some(path),
        },
    }
}

/// 读 VS Code 已安装插件列表（小写化、去空行）。
///
/// 只信任退出码为 0 的输出：VS Code 正在升级时命令行会返回非零，这时宁可回退目录探测，
/// 也不要弹出假的插件缺失提示。
pub fn list_vscode_extensions(code: &Path) -> Vec<String> {
    let timeout = std::time::Duration::from_millis(EXTENSIONS_TIMEOUT_MS);
    match runner::run_hidden_any_timeout(
        code,
        &["--list-extensions"],
        &std::env::temp_dir(),
        timeout,
    ) {
        Ok(out) if out.exit_code == 0 => out
            .stdout
            .lines()
            .map(|line| line.trim().to_ascii_lowercase())
            .filter(|line| !line.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// 候选的 VS Code 扩展目录：稳定版与 Insiders（`%USERPROFILE%\.vscode*\extensions`）。
pub fn vscode_extension_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let profile = PathBuf::from(profile);
        dirs.push(profile.join(".vscode").join("extensions"));
        dirs.push(profile.join(".vscode-insiders").join("extensions"));
    }
    dirs
}

/// 在扩展目录里找已安装的 Tinymist：目录名形如 `myriad-dreamin.tinymist-0.15.14-win32-x64`，
/// 且目录内确实有 `package.json`。
pub fn tinymist_in_extension_dirs(dirs: &[PathBuf]) -> Option<ToolProbe> {
    let prefix = format!("{EXT_TINYMIST}-");
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut matches: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.to_ascii_lowercase().starts_with(&prefix))
            })
            .filter(|path| path.join("package.json").is_file())
            .collect();
        matches.sort();
        if let Some(path) = matches.pop() {
            let folder = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let version = folder
                .strip_prefix(&prefix)
                .map(|rest| rest.split('-').next().unwrap_or(rest).to_owned())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| text::FOUND.to_owned());
            return Some(ToolProbe {
                ok: true,
                version,
                path: Some(path),
            });
        }
    }
    None
}

/// 探测 Tinymist 扩展：先看扩展目录（快且不依赖命令行），找不到再问 `code --list-extensions`。
pub fn probe_tinymist(vscode_cli: Option<&Path>) -> ToolProbe {
    if let Some(probe) = tinymist_in_extension_dirs(&vscode_extension_dirs()) {
        return probe;
    }
    if let Some(cli) = vscode_cli {
        let installed = list_vscode_extensions(cli);
        let wanted = EXT_TINYMIST.to_ascii_lowercase();
        if installed.iter().any(|entry| entry == &wanted) {
            return ToolProbe {
                ok: true,
                version: text::FOUND.to_owned(),
                path: None,
            };
        }
    }
    ToolProbe::missing()
}

/// 用 VS Code 打开项目根（用户随后打开 `01_写作区/main.typ` 并按 Ctrl+K V 预览）。
pub fn open_vscode(project: &Project) -> anyhow::Result<()> {
    let exe = vscode_exe();
    let cli = vscode_cli();
    let Some(launcher) = exe.or(cli) else {
        anyhow::bail!("{}", text::ERR_VSCODE_MISSING);
    };
    let root = project.root().display().to_string();
    let mut command = std::process::Command::new("cmd");
    command
        .args(["/C", "start", ""])
        .arg(&launcher)
        .arg(root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .spawn()
        .map_err(|err| anyhow::anyhow!("{}: {err}", text::ERR_VSCODE_MISSING))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zju-env-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn counts_bib_entries_and_ignores_comments() {
        let text = "@article{a,\n title={x}}\n\n% comment\n@book{b}\n";
        assert_eq!(count_bib_entries(text), 2);
    }

    #[test]
    fn probes_real_bibliography_of_this_project() {
        let project = Project::discover().expect("必须能找到本仓库");
        let probe = probe_bib(&project.bib_path());
        assert!(project.bib_path().exists(), "references.bib 必须存在");
        assert!(probe.entries >= 2, "示例文献库至少应有多条文献");
        assert!(probe.modified.is_some(), "应能读到修改时间");
    }

    #[test]
    fn detects_installed_chinese_fonts_on_this_machine() {
        let dir = font_dir();
        let fonts = probe_fonts(&CJK_FONTS);
        assert_eq!(fonts.len(), 4);
        for font in &fonts {
            println!(
                "{} -> {} ({})",
                font.label,
                dir.join(font.file).display(),
                font.ok
            );
        }
        // 本机（Windows）必须至少装上仿宋与宋体，否则论文排版不可行。
        assert!(
            fonts.iter().any(|f| f.file == "simfang.ttf" && f.ok),
            "缺少仿宋 simfang.ttf"
        );
        assert!(
            fonts.iter().any(|f| f.file == "simsun.ttc" && f.ok),
            "缺少宋体 simsun.ttc"
        );
    }

    #[test]
    fn locates_typst_and_git_on_this_machine() {
        let typst = probe_tool("typst", &["--version"]);
        println!("typst: {typst:?}");
        assert!(
            typst.ok,
            "本机必须能探测到 typst 命令行（PATH 或 WinGet 安装位置）"
        );
        assert!(
            typst.version.to_ascii_lowercase().starts_with("typst"),
            "typst --version 首行应以 typst 开头：{:?}",
            typst.version
        );

        let git = probe_tool("git", &["--version"]);
        println!("git: {git:?}");
        assert!(git.ok, "本机必须能探测到 git");
    }

    #[test]
    fn vscode_probe_and_tinymist_probe_stay_consistent() {
        let project = Project::discover().expect("必须能找到本仓库");
        let report = EnvReport::probe(&project);
        println!(
            "vscode: ok={} version={:?} path={:?}",
            report.vscode.ok, report.vscode.version, report.vscode.path
        );
        println!(
            "tinymist: ok={} version={:?} path={:?}",
            report.ext_tinymist.ok, report.ext_tinymist.version, report.ext_tinymist.path
        );

        // 没有 VS Code 时仍可能从扩展目录残留里读到 Tinymist，但本机两者都应就位。
        assert!(
            report.vscode.ok,
            "本机必须能探测到 VS Code（命令行或标准安装位置）"
        );
        assert!(report.ext_tinymist.ok, "本机必须能探测到 Tinymist 扩展");
        assert!(
            report
                .ext_tinymist
                .path
                .as_ref()
                .is_none_or(|path| path.is_dir()),
            "扩展探测路径若存在必须是真实目录"
        );
        if let Some(path) = &report.vscode.path {
            assert!(path.is_file(), "VS Code 命令行入口必须是文件：{path:?}");
        }
    }

    #[test]
    fn tinymist_extension_directory_detection_is_precise() {
        let base = temp_dir("extdirs");
        // 空目录：未安装。
        assert!(tinymist_in_extension_dirs(std::slice::from_ref(&base)).is_none());

        // 只有名字像、没有 package.json：不算。
        let fake = base.join("myriad-dreamin.tinymist-9.9.9-win32-x64");
        std::fs::create_dir_all(&fake).unwrap();
        assert!(tinymist_in_extension_dirs(std::slice::from_ref(&base)).is_none());

        // 其它扩展：不算。
        let other = base.join("someone.other-1.0.0");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("package.json"), "{}").unwrap();
        assert!(tinymist_in_extension_dirs(std::slice::from_ref(&base)).is_none());

        // 真实形状：myriad-dreamin.tinymist-<ver>-win32-x64/package.json。
        std::fs::write(fake.join("package.json"), "{}").unwrap();
        let probe =
            tinymist_in_extension_dirs(std::slice::from_ref(&base)).expect("应识别出 Tinymist");
        assert!(probe.ok);
        assert_eq!(probe.version, "9.9.9");
        assert_eq!(probe.path.as_deref(), Some(fake.as_path()));

        // 多个版本并存：取排序靠后的（字典序最大）那个目录，仍是已安装。
        let newer = base.join("myriad-dreamin.tinymist-0.20.0-win32-x64");
        std::fs::create_dir_all(&newer).unwrap();
        std::fs::write(newer.join("package.json"), "{}").unwrap();
        let probe = tinymist_in_extension_dirs(std::slice::from_ref(&base)).unwrap();
        assert!(probe.version == "9.9.9" || probe.version == "0.20.0");

        // 第一个候选目录不存在、第二个有：目录列表中的任一命中都算。
        let missing = base.join("does-not-exist");
        let probe = tinymist_in_extension_dirs(&[missing, base.clone()]).unwrap();
        assert!(probe.ok);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn full_report_counts_are_consistent() {
        let project = Project::discover().expect("必须能找到本仓库");
        let report = EnvReport::probe(&project);
        assert!(report.fonts_installed() <= report.fonts.len());
        assert_eq!(
            report.fonts_missing().len(),
            report.fonts.len() - report.fonts_installed()
        );
        assert!(report.ready() <= report.total(), "就绪项不可能多于必检项");
        assert_eq!(
            report.ready(),
            report.total() - report.missing_total(),
            "ready 与 missing_total 必须互补"
        );
        assert!(
            report.git_repo,
            "本机开发仓库必须是 Git 仓库（有项目 .git）"
        );
        assert_eq!(
            report.tasks_ready(),
            TaskKind::ALL.len(),
            "本机三项就绪检查应全部通过"
        );
        assert_eq!(report.missing_total(), 0, "本机不应缺任何硬性项");
        assert_eq!(report.ready(), report.total());
        assert!(report.all_ok(), "本机三项就绪检查与字体/文献库都应就绪");

        // 三项检查：顺序固定、组内必需项齐全、结论与缺项同源。
        let tasks = report.tasks();
        assert_eq!(tasks.len(), TaskKind::ALL.len());
        for (task, kind) in tasks.iter().zip(TaskKind::ALL) {
            assert_eq!(task.kind, kind);
            assert!(!task.kind.label().trim().is_empty());
            assert!(!task.kind.lead().trim().is_empty());
            assert_eq!(
                task.ready,
                task.rows.iter().all(|row| !row.required || row.ok),
                "任务就绪结论必须只由本组必需项推出"
            );
            assert_eq!(task.ready, task.blocking.is_empty());
            assert_eq!(
                task.blocking.len(),
                task.rows
                    .iter()
                    .filter(|row| row.required && !row.ok)
                    .count()
            );
            assert_eq!(task.missing_hint().is_none(), task.ready);
        }
        assert_eq!(
            report.tasks_ready(),
            report.tasks().iter().filter(|task| task.ready).count()
        );
        assert_eq!(
            report.tasks_all_ready(),
            report.tasks_ready() == TaskKind::ALL.len()
        );
        assert_eq!(
            report.all_ok(),
            report.tasks_all_ready() && report.missing_total() == 0
        );
    }

    /// 统一口径：点色（`all_ok`）与缺失数（`missing_total`）必须同源，
    /// 任何组合下都不允许出现「绿点 + 还缺 N 项」或「琥珀点 + 缺 0 项」。
    #[test]
    fn unified_status_never_contradicts_itself() {
        let project = Project::discover().expect("必须能找到本仓库");
        let report = EnvReport::probe(&project);
        // 最多缺：typst、VS Code、Tinymist、git（4 项必需）+ 字体 + 文献库。
        let max_missing = 4 + report.fonts.len() + 1;
        assert!(report.missing_total() <= max_missing);

        assert_eq!(report.all_ok(), report.missing_total() == 0);
        assert_eq!(
            report.all_ok(),
            report.tasks_all_ready() && report.missing_total() == 0
        );
        assert_eq!(report.ready() + report.missing_total(), report.total());
        // 胶囊文案与点色同源（三处界面共用同一结论）。
        assert_eq!(
            report.tasks_all_ready(),
            text::task_status_label(report.tasks_ready(), TaskKind::ALL.len())
                == text::ENV_PILL_READY,
            "胶囊文案必须与点色同源"
        );

        // 破坏一个当前就绪的项 → 恰好缺项 +1，且一定不再「就绪」。
        let base = report.missing_total();
        let mut broken = report.clone();
        if broken.typst.ok {
            let ready_before = broken.tasks_ready();
            let compile_was_ready = broken.tasks()[0].ready;
            broken.typst.ok = false;
            assert_eq!(broken.missing_total(), base + 1);
            assert!(!broken.all_ok());
            assert_eq!(
                broken.tasks_ready(),
                ready_before - usize::from(compile_was_ready),
                "缺 typst 只该让「能编译出版」掉一项"
            );
        }

        // 字体与文献库是补充项：缺了不挡三项检查，但严格口径（all_ok）必须为假。
        let mut only_font = report.clone();
        for font in &mut only_font.fonts {
            font.ok = false;
        }
        only_font.bib.entries = 0;
        assert!(
            only_font.tasks_all_ready(),
            "字体/文献库缺失不挡三项就绪检查"
        );
        assert!(!only_font.all_ok(), "字体缺失、文献库为空都不算全盘就绪");
        assert_eq!(
            only_font.missing_total(),
            only_font.fonts.len() + 1,
            "缺项 = 字体数 + 文献库，且不重复计检查项"
        );

        // 全部补齐 → 就绪且缺 0 项（与机器现状无关）。
        let mut healed = report.clone();
        healed.typst.ok = true;
        healed.git.ok = true;
        healed.git_repo = true;
        healed.vscode.ok = true;
        healed.ext_tinymist.ok = true;
        for font in &mut healed.fonts {
            font.ok = true;
        }
        healed.bib.entries = 1;
        assert!(healed.all_ok());
        assert_eq!(healed.missing_total(), 0);
        assert_eq!(
            text::task_status_label(healed.tasks_ready(), TaskKind::ALL.len()),
            text::ENV_PILL_READY
        );

        // 只缺本地历史（git 命令在、`.git` 没有）：三项就绪检查仍全部通过，
        // 但「能保存历史」组里的可选行如实显示「未启用」，不阻塞顶栏胶囊。
        let mut no_history = healed.clone();
        no_history.git_repo = false;
        let tasks = no_history.tasks();
        assert!(
            tasks[2].ready,
            "git 命令在时「能保存历史」就绪；本地历史可在版本管理页一键启用"
        );
        assert!(tasks[2].blocking.is_empty());
        let repo_row = tasks[2]
            .rows
            .iter()
            .find(|row| row.label == text::ENV_GIT_REPO)
            .expect("必须有本地历史状态行");
        assert!(!repo_row.ok && !repo_row.required, "本地历史是可选状态行");
        assert_eq!(repo_row.detail, text::ENV_GIT_REPO_OFF);
        assert!(tasks[0].ready && tasks[1].ready, "另外两项检查不受影响");
        assert_eq!(no_history.tasks_ready(), TaskKind::ALL.len());
        assert!(
            no_history.all_ok(),
            "发行包刚解压（无 .git）时三项就绪检查应全绿"
        );
        assert_eq!(no_history.missing_total(), 0);
        assert_eq!(
            text::task_status_label(no_history.tasks_ready(), TaskKind::ALL.len()),
            text::ENV_PILL_READY
        );
    }

    /// 三项检查的映射：每一组只认自己的必需项；缺项只影响对应那一组。
    #[test]
    fn three_checks_map_to_the_tools_they_need() {
        let project = Project::discover().expect("必须能找到本仓库");
        let mut report = EnvReport::probe(&project);
        report.typst.ok = true;
        report.git.ok = true;
        report.git_repo = true;
        report.vscode.ok = true;
        report.ext_tinymist.ok = true;

        let tasks = report.tasks();
        let labels = |index: usize| -> Vec<&'static str> {
            tasks[index].rows.iter().map(|row| row.label).collect()
        };
        assert_eq!(labels(0), vec![text::ENV_TYPST]);
        assert_eq!(labels(1), vec![text::ENV_VSCODE, text::ENV_EXT_TINYMIST]);
        assert_eq!(labels(2), vec![text::ENV_GIT, text::ENV_GIT_REPO]);
        assert!(tasks.iter().all(|task| task.ready));
        assert_eq!(tasks[0].kind, TaskKind::Compile);
        assert_eq!(tasks[1].kind, TaskKind::Edit);
        assert_eq!(tasks[2].kind, TaskKind::History);

        // 缺 typst → 只有「能编译出版」不可用，且提示里点名缺什么。
        let mut no_typst = report.clone();
        no_typst.typst.ok = false;
        let tasks = no_typst.tasks();
        assert!(!tasks[0].ready);
        assert_eq!(tasks[0].blocking, vec![text::ENV_TYPST]);
        assert!(tasks[1].ready && tasks[2].ready);
        assert!(
            tasks[0]
                .missing_hint()
                .is_some_and(|hint| hint.contains(text::ENV_TYPST))
        );
        assert!(tasks[1].missing_hint().is_none());
        assert_eq!(no_typst.tasks_ready(), 2);

        // 缺 Tinymist → 「能实时预览」不可用，并提示缺扩展。
        let mut no_tinymist = report.clone();
        no_tinymist.ext_tinymist.ok = false;
        let tasks = no_tinymist.tasks();
        assert!(!tasks[1].ready);
        assert_eq!(tasks[1].blocking, vec![text::ENV_EXT_TINYMIST]);
        assert!(tasks[0].ready && tasks[2].ready);
        assert!(
            tasks[1]
                .missing_hint()
                .is_some_and(|hint| hint.contains(text::ENV_EXT_TINYMIST))
        );

        // 缺 VS Code → 同样只有「能实时预览」不可用，且与缺扩展一起点名两项。
        let mut no_vscode = report.clone();
        no_vscode.vscode.ok = false;
        no_vscode.ext_tinymist.ok = false;
        let tasks = no_vscode.tasks();
        assert!(!tasks[1].ready);
        assert_eq!(
            tasks[1].blocking,
            vec![text::ENV_VSCODE, text::ENV_EXT_TINYMIST]
        );
        assert_eq!(no_vscode.tasks_ready(), 2);

        // 缺 git → 只有「能保存历史」不可用。
        let mut no_git = report.clone();
        no_git.git.ok = false;
        let tasks = no_git.tasks();
        assert!(!tasks[2].ready);
        assert_eq!(tasks[2].blocking, vec![text::ENV_GIT]);
        assert!(tasks[0].ready && tasks[1].ready);
        assert_eq!(no_git.tasks_ready(), 2);
    }

    /// 缺单个辅助项（字体、西文字体）不应该把三项检查标成不可用。
    #[test]
    fn missing_aux_items_do_not_block_any_check() {
        let project = Project::discover().expect("必须能找到本仓库");
        let mut report = EnvReport::probe(&project);
        report.typst.ok = true;
        report.git.ok = true;
        report.git_repo = true;
        report.vscode.ok = true;
        report.ext_tinymist.ok = true;

        for font in &mut report.fonts {
            font.ok = false;
        }
        for font in &mut report.latin_fonts {
            font.ok = false;
        }
        report.bib.entries = 0;
        assert!(
            report.tasks_all_ready(),
            "字体/文献库缺失不应把三项检查标成不可用"
        );
        assert_eq!(report.tasks_ready(), TaskKind::ALL.len());
        assert!(!report.all_ok());

        // 「能编译出版」的补充行如实报告字体缺失与文献库为空。
        let compile = report.tasks()[0].clone();
        assert!(compile.ready);
        assert!(
            compile
                .notes
                .iter()
                .any(|note| !note.ok && note.text.contains(text::ENV_FONT_MISSING))
        );
        assert!(
            compile
                .notes
                .iter()
                .any(|note| !note.ok && note.text.contains("文献库为空"))
        );
    }
}
