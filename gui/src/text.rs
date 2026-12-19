//! 界面文案。所有出现在界面上的文字都从这里取，`--smoke-test` 会逐字检查字形是否齐全。
//!
//! 文案规矩：按钮名说清动作；错误先说问题再说下一步；不出现已经删掉的功能分支
//! （旧的导出分支、元数据表单）的名字，`no_removed_concepts_survive_in_the_string_table`
//! 测试会盯着这一条；按钮里不出现任何表情符号，`no_emoji_anywhere_in_the_string_table`
//! 会盯住这一条。

/// 声明一条界面文案：既是 `pub const`，也自动登记进 [`ALL`]。
macro_rules! ui_strings {
    ($($(#[$meta:meta])* $name:ident = $value:expr;)*) => {
        $( $(#[$meta])* pub const $name: &str = $value; )*
        /// 全部静态文案，供字形自检遍历。
        pub const ALL: &[&str] = &[$($value),*];
    };
}

/// 顶栏品牌副标题。公开版不展示学院后缀；置空时顶栏只绘制品牌名，不绘制分隔符。
/// 不登记进 [`ALL`]：空字符串不应参与“文案非空且唯一”的静态检查。
pub const APP_TAGLINE: &str = "";

/// 窗口标题完整写法：与顶栏品牌名一致，不登记进 [`ALL`] 以免与
/// [`WINDOW_TITLE`] 重复。
pub const WINDOW_TITLE_FULL: &str = WINDOW_TITLE;

ui_strings! {
    /// 窗口标题（也是顶栏品牌名）。
    WINDOW_TITLE = "浙大论文助手";
    /// 品牌字形。
    BRAND_GLYPH = "浙";

    // ── 顶栏与导航 ──
    /// 一级导航：编译出版。
    NAV_PUBLISH = "编译出版";
    /// 一级导航：版本管理。
    NAV_HISTORY = "版本管理";
    /// 环境状态胶囊：三项就绪检查全部通过。
    ENV_PILL_READY = "环境就绪";
    /// 环境状态胶囊的悬停说明。
    ENV_PILL_HINT = "查看环境检测详情";
    /// 首次探测未完成时的状态点文案。
    ENV_PILL_PROBING = "检测中…";
    /// 顶栏「指南」按钮。
    GUIDE_BUTTON = "指南";
    /// 快速上手指南按钮的悬停说明。
    GUIDE_HINT = "打开《快速上手指南.pdf》";

    // ── 通用 ──
    /// 取消。
    CANCEL = "取消";
    /// 关闭。
    CLOSE = "关闭";
    /// 重新检测。
    RECHECK = "重新检测";
    /// 打开。（行内小按钮的短标签。）
    OPEN_FILE = "打开";
    /// 所在目录。
    OPEN_DIR = "所在目录";
    /// 就绪。
    OK = "正常";
    /// 未检出。
    MISSING = "未检出";
    /// 可选状态未启用（如本地历史尚未启用）。
    NOT_ENABLED = "未启用";
    /// 未知版本。
    UNKNOWN_VERSION = "版本未知";
    /// 软件已安装（只报「已安装」、无版本号时用）。
    FOUND = "已安装";
    /// 版本探测失败时的前缀。
    ENV_EXIT_CODE = "退出码";
    /// 分隔符。
    SEP = " · ";
    /// 破折号占位。
    DASH = "—";

    // ── 编译出版 ──
    /// 页面导语。
    PUB_LEAD = "一次点击，直接用 typst 编译主论文、实测页数，再按页数自动测宽生成书脊。";
    /// 主卡片标题。
    PUB_CARD_TITLE = "编译论文";
    /// 主卡片说明。
    PUB_CARD_LEAD = "会覆盖 02_输出成品 里的上一版；正文请继续在 01_写作区 里写，保存后再编译。";
    /// 主按钮。
    PUB_CTA = "编译论文与书脊";
    /// 主按钮下方的辅助行。
    PUB_CTA_HINT = "请先保存写作区文件再编译";
    /// 进度阶段：主论文 PDF。
    PUB_STAGE_THESIS = "生成主论文 PDF";
    /// 进度阶段：实测页数。
    PUB_STAGE_PAGES = "实测主论文页数";
    /// 进度阶段：书脊 PDF。
    PUB_STAGE_SPINE = "生成书脊 PDF";
    /// 编译中。
    PUB_RUNNING = "正在编译";
    /// 停止按钮。
    PUB_STOP = "停止编译";
    /// 用户主动中止编译后的结论。
    PUB_STOPPED = "已停止编译";
    /// 尚未编译。
    PUB_IDLE = "尚未编译";
    /// 已有成品时进度行的结论（与卡片头的「上次成功」保持同一口径）。
    PUB_IDLE_READY = "已有成品";
    /// 已有成品时的预期管理。
    PUB_IDLE_READY_HINT = "重新编译会覆盖上一次输出。";
    /// 尚未编译时右侧的一句预期管理。
    PUB_IDLE_HINT = "直接调用 typst compile 与 typst query，通常几秒内完成。";
    /// 上一次编译还没结束。
    PUB_BUSY = "上一次编译还没有结束。";
    /// 编译卡片头的状态：就绪。
    PUB_STATUS_READY = "就绪";
    /// 编译卡片头的状态：编译中（由 [`building`] 拼进度）。
    PUB_STATUS_BUILDING = "编译中";
    /// 编译卡片头的状态：上次成功（由 [`last_success`] 拼时间）。
    PUB_STATUS_LAST = "上次成功";
    /// 编译卡片头的状态：编译失败。
    PUB_STATUS_FAILED = "编译失败";
    /// 编译完成。
    PUB_SUCCESS = "编译完成";
    /// 编译失败。
    PUB_FAILED = "编译没有通过";
    /// 失败时给出的下一步。
    PUB_FAILED_HINT = "先看下面的技术日志最后几行，再点「查看完整日志」。";
    /// 技术日志的开关（收起标题也用它）。
    PUB_LOG = "技术日志";
    /// 展开日志。
    PUB_LOG_SHOW = "查看编译日志 ▾";
    /// 收起日志。
    PUB_LOG_HIDE = "收起编译日志";
    /// 完整日志按钮。
    PUB_LOG_OPEN = "查看完整日志";
    /// 日志为空。
    PUB_LOG_EMPTY = "这次编译还没有输出日志。";
    /// 成品文件区块。
    PUB_ARTIFACTS = "输出成品";
    /// 成品不存在。
    PUB_NO_FILE = "还没生成";
    /// PDF 成品徽章。
    ARTIFACT_PDF = "PDF";
    /// 书脊成品徽章。
    ARTIFACT_SPINE = "书脊";
    /// 上次生成。
    PUB_LAST_BUILT = "上次生成";
    /// 成品卡底部的书脊测宽说明。
    PUB_SPINE_NOTE = "书脊宽度按主论文实测页数自动计算；在 01_写作区/01_前置/00_论文信息.typ 里把 spine_thickness_mm 设为数字可显式覆盖。";
    /// 右侧「开始写作」卡片标题。
    PUB_WRITING_TITLE = "开始写作";
    /// 快捷入口区块。
    PUB_QUICK = "快捷目录与文档";
    /// 快捷入口：写作区。
    RAIL_WRITING = "打开写作区";
    /// 快捷入口：输出成品。
    RAIL_OUTPUT = "打开输出成品";
    /// 快捷入口：VS Code。
    RAIL_VSCODE = "用 VS Code 打开";
    /// 快捷入口：快速上手指南。
    RAIL_GUIDE = "快速上手指南";
    /// 快捷入口：模板使用手册。
    RAIL_MANUAL = "模板使用手册";
    /// Tinymist 实时预览提示。
    PUB_VSCODE_HINT = "实时预览：用 VS Code 打开 01_写作区/main.typ，再按 Ctrl+K V 启动 Tinymist 预览。";
    /// 论文信息说明。
    PUB_META_HINT = "论文信息（题目、姓名、导师）在 01_写作区/01_前置/00_论文信息.typ 里改，保存后重新编译即可。";
    /// 指南已在系统阅读器里打开。
    GUIDE_OPENED = "指南已在系统阅读器里打开。";

    // ── 版本管理 ──
    /// 页面导语。
    HIST_LEAD = "每保存一次就是一条可以安全回退的时间线，回退前会自动备份当前进度。";
    /// 没有改动。
    HIST_CHANGES_EMPTY = "写作区暂无未保存改动，可以放心继续写";
    /// 改动不可读。
    HIST_CHANGES_FAILED = "读不到改动列表";
    /// 改动数徽章（0 处改动也算徽章，避免布局抖动）。
    HIST_CHANGES_ZERO = "0 处改动";
    /// 快照备注占位。
    HIST_REMARK_HINT = "例如：完成第三章初稿，替换图 3.1";
    /// 备注标签。
    HIST_REMARK_LABEL = "本次改动说明";
    /// 保存按钮。
    HIST_SAVE = "保存当前进度";
    /// 保存中。
    HIST_SAVING = "正在保存…";
    /// 保存失败前缀。
    HIST_SAVE_FAILED = "保存失败";
    /// 回退失败前缀。
    HIST_ROLLBACK_FAILED = "回退失败";
    /// 撤销恢复失败前缀。
    HIST_UNDO_FAILED = "撤销失败";
    /// 没有可保存的改动。
    HIST_NOTHING_TO_SAVE = "写作区没有改动，不需要保存。";
    /// 时间线区块。
    HIST_TIMELINE = "版本时间线";
    /// 时间线为空（第一行）。
    HIST_TIMELINE_EMPTY_TITLE = "还没有保存过版本";
    /// 时间线为空（第二行）。
    HIST_TIMELINE_EMPTY_BODY = "第一次点「保存当前进度」后，这里就会出现时间线。";
    /// 回到某个版本。
    HIST_ROLLBACK = "安全回退";
    /// 回退确认标题。
    HIST_ROLLBACK_TITLE = "回到这个版本？";
    /// 回退确认正文。
    HIST_ROLLBACK_BODY = "当前写作区会先自动备份成一个可撤销的存档，再回退到这个版本。";
    /// 回退确认按钮。
    HIST_ROLLBACK_CONFIRM = "备份并回退";
    /// 回退进行中。
    HIST_ROLLBACK_RUNNING = "正在备份并回退…";
    /// 撤销恢复按钮。
    HIST_UNDO = "撤销上次恢复";
    /// 撤销确认标题。
    HIST_UNDO_TITLE = "撤销上次恢复？";
    /// 撤销确认正文。
    HIST_UNDO_BODY = "会先备份当前进度，再把写作区恢复到回退之前的样子。";
    /// 撤销确认按钮。
    HIST_UNDO_CONFIRM = "备份并撤销";
    /// 回退徽标。
    HIST_BACKUP_BADGE = "已备份";
    /// 单个版本的文件数说明。
    HIST_FILES_SUFFIX = " 个文件";
    /// 状态：新增。
    STATUS_ADDED = "新增";
    /// 状态：修改。
    STATUS_MODIFIED = "修改";
    /// 状态：删除。
    STATUS_DELETED = "删除";
    /// 状态：重命名。
    STATUS_RENAMED = "重命名";
    /// 状态：其它。
    STATUS_OTHER = "变动";
    /// 版本记录里没有文件信息。
    HIST_NO_FILES = "没有文件变化记录";
    /// 还没启用本地历史（没有 `.git`）时的说明。
    HIST_NOT_ENABLED = "这个文件包还没有启用本地历史：缺少 .git，所以现在看不到版本时间线，也不能回退或撤销。启用只会新建本地历史并保存第一个基线版本，可能顺带补一个 .gitignore 用来忽略编译产物；不会改动正文文件，也不会修改你电脑上的全局 Git 配置。";
    /// 首次启用本地历史按钮。
    HIST_ENABLE = "启用本地历史";
    /// 正在启用本地历史。
    HIST_ENABLE_RUNNING = "正在启用…";
    /// 启用成功的提示。
    HIST_ENABLED_OK = "本地历史已启用，并已保存第一个基线版本。";
    /// 启用失败的提示。
    HIST_ENABLE_FAILED = "启用本地历史失败";
    /// 找不到 git 时，版本区按钮的禁用说明。
    HIST_NO_GIT_HINT = "版本历史需要 git。在装好 Git 之前，保存、回退、撤销都不会执行；写作和编译不受影响。";

    // ── 环境状态弹窗 ──
    /// 弹窗标题。
    ENV_TITLE = "环境状态";
    /// 弹窗导语。
    ENV_LEAD = "写作环境决定能不能顺利编译与保存版本。下面三项都就位就可以开始；缺哪一项，按对应提示安装或启用，再点「重新检测」。";
    /// 三项就绪检查全部通过。
    ENV_ALL_OK = "三项就绪检查全部通过，可以开始写作。";
    /// 有检查项还缺组件。
    ENV_HAS_ISSUES = "有检查项还没就位，按下面的分组补齐即可。";
    /// 分组：编译出版。
    ENV_TASK_COMPILE = "能编译出版";
    /// 「能编译出版」这一组的说明。
    ENV_TASK_COMPILE_LEAD = "需要 Typst 命令行（typst）。它会依次编译主论文、实测页数，再按页数自动测宽生成书脊。";
    /// 分组：实时预览。
    ENV_TASK_EDIT = "能实时预览";
    /// 「能实时预览」这一组的说明。
    ENV_TASK_EDIT_LEAD = "用 VS Code 打开写作区，并装好 Tinymist 扩展（myriad-dreamin.tinymist），才能边写边看排版。";
    /// 分组：版本管理。
    ENV_TASK_HISTORY = "能保存历史";
    /// 「能保存历史」这一组的说明。
    ENV_TASK_HISTORY_LEAD = "需要 Git；本项目自己的本地历史可以在「版本管理」页一键启用（首次启用会在项目根目录建 .git 并保存基线版本）。";
    /// 离线说明。
    ENV_OFFLINE_NOTE = "编译与保存版本全程在本机完成，不依赖网络；只有首次安装这些软件时需要联网下载。";
    /// 「能保存历史」里本地历史状态行的名称。
    ENV_GIT_REPO = "本项目本地历史";
    /// `.git` 已启用。
    ENV_GIT_REPO_ON = "已启用，可以保存版本";
    /// `.git` 未启用。
    ENV_GIT_REPO_OFF = "未启用，去「版本管理」页启用";
    /// 某一项检查缺什么的前缀。
    ENV_TASK_MISSING = "缺少";
    /// 字体安装情况的前缀。
    ENV_FONT_INSTALLED = "字体已安装";
    /// 文献库为空时的补充说明。
    ENV_BIB_EMPTY = "文献库为空：能出稿，但引用会缺条目。";
    /// Git。
    ENV_GIT = "Git";
    /// VS Code。
    ENV_VSCODE = "VS Code";
    /// VS Code 的 Tinymist 扩展。
    ENV_EXT_TINYMIST = "Tinymist 扩展";
    /// Typst。
    ENV_TYPST = "Typst 命令行";
    /// 西文字体。
    ENV_FONT_LATIN = "西文字体";
    /// 参考文献条数。
    ENV_BIB_PATH = "BibTeX 文件";
    /// 缺少字体的提示。
    ENV_FONT_MISSING = "缺少字体";
    /// VS Code 已打开。
    ENV_VSCODE_OPENED = "已在 VS Code 里打开写作区";
    /// 找不到 VS Code。
    ERR_VSCODE_MISSING = "没有找到 VS Code 的安装位置。请先安装 VS Code，再回来重新检测。";
    /// 手动安装参考标题。
    ENV_INSTALL_HINT_TITLE = "手动安装参考";
    /// 安装 Typst 的提示。
    ENV_INSTALL_TYPST = "Typst：在终端运行 winget install Typst.Typst，或从 GitHub Releases 下载 typst 并把所在目录加入 PATH。";
    /// 安装 VS Code 与 Tinymist 的提示。
    ENV_INSTALL_VSCODE = "VS Code + Tinymist：安装 VS Code 后，在扩展面板搜索并安装 Tinymist（发布者 Myriad-Dreamin）。";
    /// 安装 Git 的提示。
    ENV_INSTALL_GIT = "Git：从 git-scm.com 下载 Git for Windows 并安装；版本管理需要它。";
    /// 装好后无需重启。
    ENV_INSTALL_RECHECK = "装好后回到本弹窗点「重新检测」，通常不用重启程序。";
    /// 手动安装参考里的链接：Typst 发布页。
    LINK_TYPST = "Typst 发布页";
    /// 手动安装参考里的链接：VS Code 下载页。
    LINK_VSCODE = "VS Code 下载页";
    /// 手动安装参考里的链接：Tinymist 扩展页。
    LINK_TINYMIST = "Tinymist 扩展页";
    /// 手动安装参考里的链接：Git for Windows 下载页。
    LINK_GIT = "Git for Windows 下载页";

    // ── 空状态与错误 ──
    /// 工作区路径。
    WORKSPACE = "工作区";
    /// 提示条关闭。
    DISMISS = "知道了";
    /// 找不到 typst。
    ERR_TYPST_MISSING = "没有找到 typst 命令。请先安装 Typst（例如 winget install Typst.Typst），或确认它已加入 PATH，再重新打开程序。";
    /// 缺编译入口文件。
    ERR_SOURCES_MISSING = "项目里缺少编译入口文件，请确认 01_写作区/main.typ 与 00_模板文件/spine.typ 都在。";
    /// 找不到 git。
    ERR_GIT_MISSING = "没有找到 git。请先安装 Git for Windows，再重新打开程序。";
    /// 项目目录还没启用本地历史（没有 `.git`）。
    ERR_NO_LOCAL_HISTORY = "这个文件包还没有启用本地历史（缺少 .git）。请在「版本管理」页点「启用本地历史」后再试。";
    /// 找不到快速上手指南 PDF。
    ERR_GUIDE_MISSING = "没有找到《快速上手指南.pdf》：它应当放在项目根目录（与 浙大论文助手.exe 同一层）。";
    /// 找不到模板使用手册 PDF。
    ERR_TEMPLATE_MANUAL_MISSING = "还没找到《模板使用手册.pdf》：它应当放在项目根目录（与 浙大论文助手.exe 同一层）。";
    /// 输出目录不存在。
    ERR_OUTPUT_MISSING = "02_输出成品 目录还不存在，先编译一次就会创建。";
    /// typst query 没输出页数。
    ERR_PAGES_EMPTY = "typst query 没有返回页数，无法自动测宽书脊。";
    /// typst query 返回 0。
    ERR_PAGES_ZERO = "typst query 返回页数 0，不能据此生成书脊。";
    /// 两路页数探测都失败。
    ERR_PAGES_UNREADABLE = "无法从 typst query 或主论文 PDF 得到页数，已中止书脊编译（主论文已生成）。";
    /// 主论文编译退出 0 却没写出文件。
    ERR_THESIS_NOT_WRITTEN = "typst compile 结束但没有写出 02_输出成品/博士论文.pdf，请检查输出目录权限或磁盘空间。";
    /// 书脊编译退出 0 却没写出文件。
    ERR_SPINE_NOT_WRITTEN = "typst compile 结束但没有写出 02_输出成品/书脊.pdf，请检查输出目录权限或磁盘空间。";
}

/// 官网链接（手动安装参考）。
/// Typst 发布页。
pub const TYPST_URL: &str = "https://github.com/typst/typst/releases";
/// VS Code 下载页。
pub const VSCODE_URL: &str = "https://code.visualstudio.com/download";
/// Tinymist 扩展页。
pub const TINYMIST_URL: &str =
    "https://marketplace.visualstudio.com/items?itemName=myriad-dreamin.tinymist";
/// Git for Windows 下载页。
pub const GIT_URL: &str = "https://git-scm.com/download/win";

/// 三项就绪检查的概括行：`就绪检查 2 / 3 项通过`。
pub fn task_summary(ready: usize, total: usize) -> String {
    format!("就绪检查 {ready} / {total} 项通过")
}

/// 统一环境状态文案：顶栏胶囊、底栏、环境弹窗概览共用这一句。
///
/// 入参是三项就绪检查里通过的数量，点色由同一结论 `EnvReport::tasks_all_ready`
/// 决定，因此不可能拼出「绿点 + 有检查项没就位」这种矛盾状态。
pub fn task_status_label(ready: usize, total: usize) -> String {
    if total > 0 && ready >= total {
        ENV_PILL_READY.to_owned()
    } else {
        format!("{ready}/{total} 项就绪")
    }
}

/// 某一项检查缺什么：`缺少：Tinymist 扩展`。
pub fn task_missing(blocking: &[&str]) -> String {
    format!("{}：{}", ENV_TASK_MISSING, blocking.join("、"))
}

/// 字体安装情况：`字体已安装 4 / 4`。
pub fn font_note(installed: usize, total: usize) -> String {
    format!("{ENV_FONT_INSTALLED} {installed} / {total}")
}

/// 编译卡片头：`编译中 42%`。
pub fn building(pct: f32) -> String {
    format!("{} {}", PUB_STATUS_BUILDING, percent(pct))
}

/// 编译卡片头：`上次成功 16:53`。
pub fn last_success(at: &str) -> String {
    format!("{} {}", PUB_STATUS_LAST, at)
}

/// 百分比。`42.0 -> "42%"`。
pub fn percent(pct: f32) -> String {
    format!("{:.0}%", pct.clamp(0.0, 100.0))
}

/// 用时。`128.0 -> "2 分 08 秒"`。
pub fn elapsed(secs: f32) -> String {
    let total = secs.max(0.0).round() as u64;
    if total < 60 {
        format!("{total} 秒")
    } else {
        format!("{} 分 {:02} 秒", total / 60, total % 60)
    }
}

/// 进度行：`生成书脊 PDF · 42%`。
pub fn stage_line(stage: &str, pct: f32) -> String {
    if stage.is_empty() {
        percent(pct)
    } else {
        format!("{stage} · {}", percent(pct))
    }
}

/// 页数实测结果：`主论文 31 页 · 书脊按实测页数测宽`。
pub fn pages_line(pages: u32) -> String {
    format!("主论文 {pages} 页 · 书脊按实测页数测宽")
}

/// 文件数。
pub fn files(count: usize) -> String {
    format!("{count}{HIST_FILES_SUFFIX}")
}

/// 改动文件数。
pub fn changed_files(count: usize) -> String {
    if count == 0 {
        HIST_CHANGES_ZERO.to_owned()
    } else {
        format!("{count} 处改动")
    }
}

/// 差异统计：`+128 / −36`。
pub fn diff_stat(insertions: usize, deletions: usize) -> String {
    format!("+{insertions} / −{deletions}")
}

/// 生成时间。
pub fn built_at(stamp: &str) -> String {
    format!("{PUB_LAST_BUILT} {stamp}")
}

/// 保守的文件大小显示。
pub fn size(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        // 不足 1 KB 也显示 1 KB：成品文件的体积给的是「有没有生成」的信号，
        // 显示 0 KB 会让人以为文件是空的。
        let shown = if bytes == 0 { 0.0 } else { kb.ceil().max(1.0) };
        format!("{shown:.0} KB")
    } else {
        format!("{:.1} MB", kb / 1024.0)
    }
}

/// 回退成功的提示。
pub fn rollback_ok(short: &str, backup: &str) -> String {
    format!("已回到版本 {short}，回退前的进度备份为 {backup}。")
}

/// 保存成功的提示。
pub fn saved(short: &str) -> String {
    format!("已保存为版本 {short}。")
}

/// 备份引用名。
pub fn backup_label(reference: &str) -> String {
    format!("备份 {reference}")
}

/// 已打开的提示。
pub fn opened(path: &str) -> String {
    format!("已打开 {path}")
}

/// 参考文献条数说明。
pub fn bib_entries(count: usize) -> String {
    format!("{count} 条文献")
}

/// 当前版本说明。
pub fn current_version(short: &str) -> String {
    format!("当前版本 {short}")
}

/// 工作区路径（底栏用）。
pub fn workspace(path: &str) -> String {
    format!("{WORKSPACE}：{path}")
}

/// 动态文案样例：`--smoke-test` 会把它们也过一遍字形检查。
pub fn dynamic_samples() -> Vec<String> {
    vec![
        percent(0.0),
        percent(42.4),
        percent(100.0),
        elapsed(0.0),
        elapsed(8.0),
        elapsed(128.0),
        elapsed(7290.0),
        stage_line(PUB_STAGE_THESIS, 42.0),
        stage_line("", 7.0),
        building(62.0),
        last_success("16:53"),
        pages_line(31),
        files(0),
        files(3),
        changed_files(0),
        changed_files(1),
        changed_files(27),
        diff_stat(0, 0),
        diff_stat(128, 36),
        built_at("2026-12-09 11:20"),
        size(2048),
        size(2_500_000),
        rollback_ok("1a2b3c4d", "refs/thesis/backup-20261209-112000"),
        saved("1a2b3c4d"),
        backup_label("refs/thesis/backup-20261209-112000"),
        opened(r"D:\论文\02_输出成品"),
        current_version("1a2b3c4d"),
        workspace(r"D:\论文"),
        task_summary(2, 3),
        task_status_label(0, 3),
        task_status_label(1, 3),
        task_status_label(2, 3),
        task_status_label(3, 3),
        task_missing(&[ENV_EXT_TINYMIST, ENV_TYPST]),
        font_note(4, 4),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_static_labels_are_non_empty_and_unique() {
        assert!(ALL.len() > 100, "文案表太小了：{}", ALL.len());
        let mut seen = HashSet::new();
        for label in ALL {
            assert!(!label.trim().is_empty(), "有空文案");
            assert!(seen.insert(*label), "文案重复：{label}");
        }
    }

    /// 纯 Typst 收束版：界面文案里不得再出现任何已删除功能的名字。
    ///
    /// 被删功能的旧名字拼成运行时字符串再比对，这样源码本身也不留旧名字的痕迹。
    #[test]
    fn no_removed_concepts_survive_in_the_string_table() {
        let banned = [
            concat!("Quar", "to"),
            concat!("quar", "to"),
            concat!(".q", "md"),
            concat!("q", "md"),
            concat!("Pan", "doc"),
            concat!("pan", "doc"),
            concat!("DO", "CX"),
            concat!("do", "cx"),
            concat!("Wo", "rd"),
            concat!("Py", "thon"),
            concat!("py", "thon"),
            concat!("u", "v"),
            concat!("wa", "tch"),
            concat!("Wa", "tch"),
            "监听",
            "自动重编",
            concat!(".thesis", "_core"),
            "盲审",
            "系统体检",
            "时光机",
            "一键补齐",
            "一键安装",
            "winget 补齐",
        ];
        for label in ALL {
            for term in banned {
                assert!(
                    !label.contains(term),
                    "文案「{label}」还在用过时的说法「{term}」"
                );
            }
        }
    }

    #[test]
    fn window_title_and_tagline_have_no_college_suffix() {
        assert_eq!(WINDOW_TITLE, "浙大论文助手");
        assert_eq!(WINDOW_TITLE_FULL, "浙大论文助手");
        assert!(APP_TAGLINE.is_empty(), "公开版顶栏不应展示学院副标题");
        let college = concat!("医学", "学院");
        assert!(
            !ALL.iter().any(|label| label.contains(college)),
            "文案表不应再出现学院字样"
        );
    }

    #[test]
    fn dynamic_labels_have_expected_shape() {
        assert_eq!(percent(41.6), "42%");
        assert_eq!(percent(-3.0), "0%");
        assert_eq!(percent(130.0), "100%");
        assert_eq!(elapsed(9.0), "9 秒");
        assert_eq!(elapsed(128.0), "2 分 08 秒");
        assert_eq!(stage_line(PUB_STAGE_SPINE, 50.0), "生成书脊 PDF · 50%");
        assert_eq!(stage_line("", 50.0), "50%");
        assert_eq!(pages_line(31), "主论文 31 页 · 书脊按实测页数测宽");
        assert_eq!(files(3), "3 个文件");
        assert_eq!(changed_files(0), "0 处改动");
        assert_eq!(changed_files(3), "3 处改动");
        assert_eq!(diff_stat(12, 3), "+12 / −3");
        assert_eq!(size(512), "1 KB");
        assert_eq!(size(3 * 1024 * 1024), "3.0 MB");
        assert_eq!(task_summary(2, 3), "就绪检查 2 / 3 项通过");
        assert_eq!(
            task_missing(&[ENV_EXT_TINYMIST, ENV_TYPST]),
            "缺少：Tinymist 扩展、Typst 命令行"
        );
        assert_eq!(font_note(4, 4), "字体已安装 4 / 4");
        assert_eq!(workspace(r"D:\论文"), "工作区：D:\\论文");
    }

    #[test]
    fn task_status_label_is_the_single_source_of_truth() {
        // 顶栏胶囊、底栏、环境弹窗概览共用这一句文案，点色由
        // EnvReport::tasks_all_ready 决定：就绪数不足时不可能显示「环境就绪」。
        assert_eq!(task_status_label(3, 3), ENV_PILL_READY);
        assert_eq!(task_status_label(2, 3), "2/3 项就绪");
        assert_eq!(task_status_label(1, 3), "1/3 项就绪");
        assert_eq!(task_status_label(0, 3), "0/3 项就绪");
        for (ready, total) in [(0, 3), (1, 3), (2, 3), (3, 3)] {
            let claims_ready = task_status_label(ready, total) == ENV_PILL_READY;
            assert_eq!(
                claims_ready,
                ready == total,
                "就绪 {ready}/{total} 时文案与点色不一致"
            );
        }
    }

    #[test]
    fn offline_note_separates_first_install_from_daily_offline_use() {
        // 首次安装需要联网、日常编译与版本管理完全离线，这两件事必须在同一句里讲清楚。
        assert!(ENV_OFFLINE_NOTE.contains("联网"), "必须说明首次安装要联网");
        assert!(ENV_OFFLINE_NOTE.contains("离线") || ENV_OFFLINE_NOTE.contains("本机完成"));
        assert!(
            ENV_INSTALL_RECHECK.contains("重新检测"),
            "安装完成后要告诉用户回到哪里复检"
        );
    }

    #[test]
    fn vscode_hint_names_main_typ_and_the_preview_shortcut() {
        assert!(PUB_VSCODE_HINT.contains("01_写作区/main.typ"));
        assert!(PUB_VSCODE_HINT.contains("Ctrl+K V"));
        assert!(PUB_VSCODE_HINT.contains("Tinymist"));
        assert!(PUB_META_HINT.contains("00_论文信息.typ"));
    }

    #[test]
    fn no_emoji_anywhere_in_the_string_table() {
        let with_emoji: Vec<&str> = ALL
            .iter()
            .copied()
            .filter(|label| label.chars().any(is_pictograph))
            .collect();
        assert!(
            with_emoji.is_empty(),
            "按钮和标签里不允许出现表情符号，发现：{with_emoji:?}"
        );
    }

    /// 图形符号区段：箭头、杂项符号、表情，以及变体选择符。
    /// 唯一允许的是「▾」（下拉指示）在展开日志按钮里，它是界面控件符号而非表情。
    fn is_pictograph(c: char) -> bool {
        if c == '▾' {
            return false;
        }
        matches!(
            c as u32,
            0x2190..=0x21FF | 0x2600..=0x27BF | 0x1F300..=0x1FAFF | 0xFE0F
        )
    }

    #[test]
    fn install_help_links_are_real_urls() {
        for url in [TYPST_URL, VSCODE_URL, TINYMIST_URL, GIT_URL] {
            assert!(url.starts_with("https://"), "链接必须是 https：{url}");
            assert!(!url.trim().is_empty());
        }
    }
}
