//! 项目根目录发现与用户可见路径常量（单一拓扑）。
//!
//! 这个程序会被同学**双击**在 Windows 里打开，工作目录不一定是论文文件夹，因此绝不
//! 能依赖 `cwd`：先看环境变量覆写（自动化测试用），再看可执行文件所在目录及其祖先，
//! 然后从 `cwd` 逐级向上找，最后回到编译期的 crate 目录向上找。
//!
//! 只有**一种**目录拓扑，开发仓与发行包完全一致：
//!
//! ```text
//! <项目根>/
//! ├── 浙大论文助手.exe            ← 发行包放在根目录；开发仓放在 gui/target/release/
//! ├── 快速上手指南.pdf
//! ├── 模板使用手册.pdf
//! ├── 00_模板文件/                ← 模板核心、spine.typ、CSL 与校徽资源
//! ├── 01_写作区/                  ← 作者唯一编辑区（main.typ 是整书入口）
//! └── 02_输出成品/                ← 博士论文.pdf、书脊.pdf
//! ```
//!
//! 判定只看两件事：目录里同时有 `01_写作区/` 与 `00_模板文件/`。没有第二套布局，
//! 也没有「核心工具目录」间接层：模板目录永远是 `00_模板文件/`，输出目录永远是
//! `02_输出成品/`。

use std::path::{Path, PathBuf};

/// 模板核心目录（根目录下）。
pub const TEMPLATE_DIR: &str = "00_模板文件";
/// 用户唯一需要编辑的目录。
pub const WRITING_DIR: &str = "01_写作区";
/// 成品输出目录。
pub const OUTPUT_DIR: &str = "02_输出成品";

/// 整书入口（相对项目根，同时也是 `typst compile` 的输入路径）。
pub const MAIN_INPUT: &str = "01_写作区/main.typ";
/// 书脊入口（相对项目根）。
pub const SPINE_INPUT: &str = "00_模板文件/spine.typ";
/// 主论文成品（相对项目根）。
pub const THESIS_OUTPUT: &str = "02_输出成品/博士论文.pdf";
/// 书脊成品（相对项目根）。
pub const SPINE_OUTPUT: &str = "02_输出成品/书脊.pdf";

/// 放在项目根目录的《快速上手指南.pdf》。
pub const GUIDE_PDF_NAME: &str = "快速上手指南.pdf";
/// 放在项目根目录的《模板使用手册.pdf》。
pub const TEMPLATE_MANUAL_NAME: &str = "模板使用手册.pdf";

/// 环境变量覆写（自动化测试 / 二次开发用）。
pub const ROOT_ENV: &str = "ZJU_THESIS_ROOT";

/// 已定位的论文项目根目录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    root: PathBuf,
}

impl Project {
    /// 直接以 `root` 为项目根（不校验）。
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// 校验并发现一个项目根：`dir` 看起来是论文项目时返回 `Some`。
    ///
    /// 供 `discover()` 与单元测试共用，免得测试为了「临时目录」去改进程级环境变量。
    pub fn detect(dir: impl Into<PathBuf>) -> Option<Self> {
        let root = dir.into();
        looks_like_project(&root).then_some(Self { root })
    }

    /// 自动发现项目根目录（见模块文档的搜索顺序）。
    pub fn discover() -> anyhow::Result<Self> {
        let exe = std::env::current_exe().ok();
        let cwd = std::env::current_dir().ok();
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let env_override = std::env::var_os(ROOT_ENV).map(PathBuf::from);
        Self::discover_in(
            exe.as_deref(),
            cwd.as_deref(),
            &manifest,
            env_override.as_deref(),
        )
    }

    /// `discover()` 的纯函数内核：不读任何进程级全局状态，便于单元测试覆盖开发仓、
    /// 发行包、release 子目录、以及「exe 在任意目录但 cwd 在项目内」等组合。
    ///
    /// 顺序：
    /// 1. 显式环境变量覆写（只接受确实像项目根的目录）；
    /// 2. 可执行文件所在目录及其祖先（exe 在项目根、`release/` 或 `gui/target/release/`）；
    /// 3. 当前工作目录及其祖先；
    /// 4. 编译期 crate 目录向上（`cargo run` / `cargo test`）。
    pub fn discover_in(
        exe: Option<&Path>,
        cwd: Option<&Path>,
        manifest_dir: &Path,
        env_override: Option<&Path>,
    ) -> anyhow::Result<Self> {
        let mut tried: Vec<PathBuf> = Vec::new();

        if let Some(candidate) = env_override {
            if let Some(project) = Self::detect(candidate) {
                return Ok(project);
            }
            tried.push(candidate.to_path_buf());
        }

        if let Some(exe) = exe
            && let Some(dir) = exe.parent()
        {
            for ancestor in dir.ancestors() {
                if let Some(project) = Self::detect(ancestor) {
                    return Ok(project);
                }
                tried.push(ancestor.to_path_buf());
            }
        }

        if let Some(cwd) = cwd {
            for ancestor in cwd.ancestors() {
                if let Some(project) = Self::detect(ancestor) {
                    return Ok(project);
                }
                tried.push(ancestor.to_path_buf());
            }
        }

        for ancestor in manifest_dir.ancestors() {
            if let Some(project) = Self::detect(ancestor) {
                return Ok(project);
            }
        }

        anyhow::bail!(
            "找不到论文项目目录（需要同时包含 `{WRITING_DIR}/` 与 `{TEMPLATE_DIR}/`）。请把 `浙大论文助手.exe` 放在论文文件夹根目录或 release 文件夹后双击；已尝试：{}",
            tried
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join("；")
        )
    }

    /// 项目根目录。
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 模板核心目录 `00_模板文件/`。
    pub fn template_dir(&self) -> PathBuf {
        self.root.join(TEMPLATE_DIR)
    }

    /// `01_写作区/`。
    pub fn writing_dir(&self) -> PathBuf {
        self.root.join(WRITING_DIR)
    }

    /// `02_输出成品/`。
    pub fn output_dir(&self) -> PathBuf {
        self.root.join(OUTPUT_DIR)
    }

    /// `01_写作区/references.bib`。
    pub fn bib_path(&self) -> PathBuf {
        self.writing_dir().join("references.bib")
    }

    /// 整书入口 `01_写作区/main.typ`。
    pub fn main_typ(&self) -> PathBuf {
        self.root.join(MAIN_INPUT)
    }

    /// 书脊入口 `00_模板文件/spine.typ`。
    pub fn spine_typ(&self) -> PathBuf {
        self.root.join(SPINE_INPUT)
    }

    /// 主论文成品 `02_输出成品/博士论文.pdf`。
    pub fn thesis_pdf(&self) -> PathBuf {
        self.root.join(THESIS_OUTPUT)
    }

    /// 书脊成品 `02_输出成品/书脊.pdf`。
    pub fn spine_pdf(&self) -> PathBuf {
        self.root.join(SPINE_OUTPUT)
    }

    /// 放在项目根目录的《快速上手指南.pdf》。
    pub fn guide_pdf(&self) -> PathBuf {
        self.root.join(GUIDE_PDF_NAME)
    }

    /// 放在项目根目录的《模板使用手册.pdf》。
    pub fn template_manual(&self) -> PathBuf {
        self.root.join(TEMPLATE_MANUAL_NAME)
    }

    /// 该目录看起来是不是论文项目根。
    pub fn is_valid(&self) -> bool {
        looks_like_project(&self.root)
    }

    /// 编译出版所需的关键输入是否齐全。
    pub fn has_sources(&self) -> bool {
        self.main_typ().is_file() && self.template_dir().join("spine.typ").is_file()
    }
}

/// 目录是否是一个可用的论文项目根：同时有 `01_写作区/` 与 `00_模板文件/`。
pub fn looks_like_project(dir: &Path) -> bool {
    dir.join(WRITING_DIR).is_dir() && dir.join(TEMPLATE_DIR).is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一个临时项目根（同一测试进程内按 tag 唯一，结束前删除）。
    fn temp_project(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zju-proj-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(WRITING_DIR)).unwrap();
        std::fs::create_dir_all(dir.join(TEMPLATE_DIR)).unwrap();
        std::fs::create_dir_all(dir.join(OUTPUT_DIR)).unwrap();
        dir
    }

    #[test]
    fn discovers_this_repository_from_cargo_manifest() {
        let project = Project::discover().expect("开发期必须能从 crate 目录向上找到仓库根");
        assert!(
            project.writing_dir().is_dir(),
            "定位到的根目录缺少 01_写作区：{}",
            project.root().display()
        );
        assert!(
            project.template_dir().is_dir(),
            "定位到的根目录缺少 00_模板文件：{}",
            project.root().display()
        );
        assert!(project.has_sources(), "仓库里必须有 main.typ 与 spine.typ");
        assert!(project.guide_pdf().ends_with(GUIDE_PDF_NAME));
        assert!(project.template_manual().ends_with(TEMPLATE_MANUAL_NAME));
        assert_eq!(
            project.template_manual(),
            project.root().join(TEMPLATE_MANUAL_NAME)
        );
    }

    /// 单一拓扑：发行包根目录（exe 与 00_模板文件/01_写作区/02_输出成品 同级）就是项目根。
    #[test]
    fn release_root_layout_is_detected_from_executable_directory() {
        let root = temp_project("release-root");
        let exe = root.join("浙大论文助手.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let elsewhere = temp_project("elsewhere-cwd");

        let project = Project::discover_in(
            Some(&exe),
            Some(&elsewhere),
            &root.join("not-a-manifest"),
            None,
        )
        .expect("exe 放在发行包根目录时必须识别为项目根");
        assert_eq!(project.root(), root.as_path());
        assert!(project.is_valid());
        assert!(!root.join("gui").exists(), "发行包里没有 gui/ 也应成立");
        assert_eq!(project.template_dir(), root.join(TEMPLATE_DIR));
        assert_eq!(project.output_dir(), root.join(OUTPUT_DIR));

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&elsewhere);
    }

    /// 开发仓：exe 在 `gui/target/release/` 时沿祖先向上找到仓库根（与发行包同一套判定）。
    #[test]
    fn dev_build_executable_finds_repository_root_via_ancestors() {
        let root = temp_project("dev-root");
        std::fs::create_dir_all(root.join("01_写作区")).unwrap();
        let exe = root
            .join("gui")
            .join("target")
            .join("release")
            .join("zju-thesis-assistant.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"MZ").unwrap();
        let elsewhere = temp_project("dev-cwd");

        let project = Project::discover_in(Some(&exe), Some(&elsewhere), &root.join("gui"), None)
            .expect("开发期 exe 必须沿祖先找到仓库根");
        assert_eq!(project.root(), root.as_path());
        assert!(project.is_valid());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&elsewhere);
    }

    /// 发行包布局里的 `release/` 子目录：exe 在 `release/`，根就是 `release/` 本身。
    #[test]
    fn exe_inside_release_subdirectory_resolves_that_directory() {
        let repo = temp_project("release-repo");
        let release = repo.join("release");
        std::fs::create_dir_all(release.join(WRITING_DIR)).unwrap();
        std::fs::create_dir_all(release.join(TEMPLATE_DIR)).unwrap();
        std::fs::create_dir_all(release.join(OUTPUT_DIR)).unwrap();
        let exe = release.join("浙大论文助手.exe");
        std::fs::write(&exe, b"MZ").unwrap();

        // cwd 在仓库根也没关系：可执行文件所在目录优先。
        let project = Project::discover_in(Some(&exe), Some(&repo), &repo.join("gui"), None)
            .expect("release 目录是合法项目根");
        assert_eq!(project.root(), release.as_path());

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn cwd_and_manifest_are_fallbacks_when_exe_is_elsewhere() {
        let root = temp_project("fallback-root");
        std::fs::write(root.join(MAIN_INPUT), "// main").unwrap();
        std::fs::write(root.join(SPINE_INPUT), "// spine").unwrap();
        // exe 所在目录不能长得像项目根（否则它会先被当作项目根命中）。
        let exe_dir =
            std::env::temp_dir().join(format!("zju-proj-fallback-exe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&exe_dir);
        std::fs::create_dir_all(&exe_dir).unwrap();
        let exe = exe_dir.join("exe").join("zju-thesis-assistant.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"MZ").unwrap();

        // cwd 在项目子目录：向上找到根。
        let nested = root.join(WRITING_DIR).join("01_前置");
        std::fs::create_dir_all(&nested).unwrap();
        let via_cwd = Project::discover_in(Some(&exe), Some(&nested), &exe_dir, None)
            .expect("cwd 回退必须能找到项目根");
        assert_eq!(via_cwd.root(), root.as_path());

        // 只有编译期 manifest 在项目附近（cargo run 场景）。
        let via_manifest = Project::discover_in(
            Some(Path::new(
                r"C:\definitely\not\here\zju-thesis-assistant.exe",
            )),
            Some(Path::new(r"C:\definitely\not\here")),
            &root.join("gui"),
            None,
        )
        .expect("manifest 回退必须能找到项目根");
        assert_eq!(via_manifest.root(), root.as_path());
        assert!(via_manifest.has_sources());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&exe_dir);
    }

    #[test]
    fn env_override_wins_and_invalid_override_is_ignored() {
        let root = temp_project("override");
        let other = temp_project("override-other");
        let found = Project::discover_in(None, Some(&other), &other.join("manifest"), Some(&root))
            .expect("环境变量覆写优先");
        assert_eq!(found.root(), root.as_path());

        // 覆写指向无效目录 → 回退正常搜索。
        let fake = other.join("not-a-project");
        std::fs::create_dir_all(&fake).unwrap();
        let found = Project::discover_in(
            Some(&other.join("no-exe").join("app.exe")),
            Some(&other),
            &other.join("manifest"),
            Some(&fake),
        )
        .expect("无效覆写应回退");
        assert_eq!(found.root(), other.as_path());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn missing_project_reports_what_was_tried() {
        let temp = std::env::temp_dir().join(format!("zju-proj-none-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        let err = Project::discover_in(
            Some(&temp.join("a").join("b").join("exe.exe")),
            Some(&temp.join("c").join("d")),
            &temp.join("manifest"),
            None,
        )
        .expect_err("没有任何项目标志时必须报错");
        let message = format!("{err:#}");
        assert!(message.contains("找不到论文项目目录"));
        assert!(message.contains("01_写作区"));
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn looks_like_project_requires_writing_dir_and_template_dir() {
        let temp = std::env::temp_dir().join(format!("zju-proj-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        assert!(!looks_like_project(&temp), "空目录不是项目根");

        std::fs::create_dir_all(temp.join(WRITING_DIR)).unwrap();
        assert!(!looks_like_project(&temp), "只有写作区、没有模板目录不算");
        std::fs::create_dir_all(temp.join(TEMPLATE_DIR)).unwrap();
        assert!(looks_like_project(&temp));

        std::fs::remove_dir_all(temp.join(TEMPLATE_DIR)).unwrap();
        std::fs::create_dir_all(temp.join(OUTPUT_DIR)).unwrap();
        assert!(!looks_like_project(&temp), "只有输出目录不算项目根");

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn derived_paths_are_joined_under_root_with_explicit_names() {
        let project = Project::at(PathBuf::from(r"D:\demo"));
        assert_eq!(
            project.writing_dir(),
            PathBuf::from(r"D:\demo").join(WRITING_DIR)
        );
        assert_eq!(
            project.output_dir(),
            PathBuf::from(r"D:\demo").join(OUTPUT_DIR)
        );
        assert_eq!(
            project.template_dir(),
            PathBuf::from(r"D:\demo").join(TEMPLATE_DIR)
        );
        assert_eq!(
            project.main_typ(),
            PathBuf::from(r"D:\demo").join(MAIN_INPUT)
        );
        assert_eq!(
            project.spine_typ(),
            PathBuf::from(r"D:\demo").join(SPINE_INPUT)
        );
        assert_eq!(
            project.thesis_pdf(),
            PathBuf::from(r"D:\demo").join(THESIS_OUTPUT)
        );
        assert_eq!(
            project.spine_pdf(),
            PathBuf::from(r"D:\demo").join(SPINE_OUTPUT)
        );
        assert_eq!(
            project.guide_pdf(),
            PathBuf::from(r"D:\demo").join(GUIDE_PDF_NAME)
        );
        assert_eq!(
            project.template_manual(),
            PathBuf::from(r"D:\demo").join(TEMPLATE_MANUAL_NAME)
        );
        assert_eq!(
            project.bib_path(),
            PathBuf::from(r"D:\demo")
                .join(WRITING_DIR)
                .join("references.bib")
        );
    }
}
