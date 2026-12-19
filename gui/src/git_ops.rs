//! “防丢稿时光机”：把 Git 包成博士生能看懂的按钮。
//!
//! 安全规则（CONVENTIONS §6.6，Gate B 会逐条独立审计）：
//!
//! * 任何回退（rollback / restore）都**先**创建 `refs/thesis/backup-<YYYYMMDD-HHMMSS>`；
//! * 只用 `git restore --source` 恢复 `01_写作区/`，**绝不** `git reset --hard`、绝不删除
//!   未跟踪的用户文件；
//! * 备份的对象是「此刻磁盘上的全部写作区内容」（修改/新增/删除/二进制图片），不是
//!   `HEAD`；备份引用名带纳秒与序号、原子创建（已存在就换名，绝不覆盖别人的存档），
//!   创建后必须验证提交与树都可读，任何一步失败都中止且一个字节都不动工作区；
//! * 回退与恢复都会生成一条新的、人类可读的提交，时间线永远可追。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::project::{Project, WRITING_DIR};
use crate::runner;
use crate::text;

/// 备份引用命名空间（Gate B 检查 `refs/thesis/backup-*` 是否存在）。
pub const BACKUP_REF_PREFIX: &str = "refs/thesis/backup-";
/// 写作区时间线最多展示的版本数。
pub const HISTORY_LIMIT: usize = 20;

/// 首次启用本地历史时写进 `.gitignore` 的标题行。
pub const GITIGNORE_HEADER: &str = "# 论文写作助手自动维护的忽略清单：构建/预览产物与临时文件不进版本历史。\n# 下面的条目可以自行追加，但请不要删除本文件。\n";
/// 首次启用本地历史时补进 `.gitignore` 的安全条目（已存在的不会重复追加）。
pub const GITIGNORE_LINES: &[&str] = &[
    "00_模板文件/.build/",
    "02_输出成品/",
    "*.tmp",
    "*.bak",
    "~$*",
    "Thumbs.db",
    "desktop.ini",
    ".DS_Store",
];

/// 本地历史（Git）的可用状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepoState {
    /// 这台电脑找不到 git 可执行文件。
    NoGitBinary,
    /// 有 git，但项目根目录没有 `.git`（发行包刚解压出来的样子）。
    NoRepo,
    /// 已经可以直接用。
    #[default]
    Ready,
}

/// 只按 `project_root/.git` 判断本项目是否已经是仓库，**绝不**向上找父仓库。
///
/// 发行包解压到一个更大的 Git 仓库里时，`git status` 会拿父仓库的状态冒充本项目改动，
/// 这正是 ADVISOR 报告的 R1 反例之一；所以这里必须先看 `.git` 再谈别的。
pub fn repo_state(project: &Project) -> RepoState {
    if runner::resolve_program("git").is_none() {
        return RepoState::NoGitBinary;
    }
    if project.root().join(".git").exists() {
        RepoState::Ready
    } else {
        RepoState::NoRepo
    }
}

/// 一条版本记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    /// 完整 40 位哈希。
    pub hash: String,
    /// 7 位短哈希。
    pub short: String,
    /// Unix 秒级时间戳。
    pub timestamp: i64,
    /// 提交说明。
    pub subject: String,
    /// 该版本改动的文件（相对仓库根）。
    pub files: Vec<String>,
    /// 新增行数（二进制文件不计）。
    pub insertions: usize,
    /// 删除行数（二进制文件不计）。
    pub deletions: usize,
}

/// 写作区里一处未保存改动的类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus {
    /// 新增（含未跟踪的新文件）。
    Added,
    /// 修改。
    Modified,
    /// 删除。
    Deleted,
    /// 重命名。
    Renamed,
    /// 其它（冲突、类型变化等）。
    Other,
}

/// 写作区里一处未保存的改动。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// 相对仓库根的路径。
    pub path: String,
    /// 改动类型。
    pub status: ChangeStatus,
}

/// 把 `git status --porcelain` 的两字符状态折算成一种改动类型。
fn parse_status(code: &str) -> ChangeStatus {
    let mut chars = code.chars();
    let staged = chars.next().unwrap_or(' ');
    let worktree = chars.next().unwrap_or(' ');
    if staged == '?' && worktree == '?' {
        return ChangeStatus::Added;
    }
    // 优先看工作区的状态，再看暂存区。
    for ch in [worktree, staged] {
        match ch {
            'A' => return ChangeStatus::Added,
            'M' | 'T' => return ChangeStatus::Modified,
            'D' => return ChangeStatus::Deleted,
            'R' | 'C' => return ChangeStatus::Renamed,
            'U' => return ChangeStatus::Other,
            _ => {}
        }
    }
    ChangeStatus::Other
}

/// 一个可撤销的回退备份。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupEntry {
    /// 完整 ref 名（`refs/thesis/backup-…`）。
    pub reference: String,
    /// 短哈希。
    pub short: String,
    /// Unix 秒级时间戳。
    pub timestamp: i64,
    /// 备份时 HEAD 的提交说明。
    pub subject: String,
}

/// 保存进度后的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    /// 生成了一个新版本。
    Committed {
        /// 短哈希。
        short: String,
        /// 文件数量。
        files: usize,
    },
    /// 写作区没有改动，无需保存。
    NothingToDo,
}

/// 一次安全回退的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rollback {
    /// 自动创建的备份 ref。
    pub backup: String,
    /// 回退后新生成的提交短哈希。
    pub short: String,
}

/// Git 封装。
pub struct Git {
    project: Project,
    git: PathBuf,
}

impl Git {
    /// 打开项目对应的 Git 仓库包装。
    pub fn open(project: &Project) -> anyhow::Result<Self> {
        let git = runner::resolve_program("git")
            .ok_or_else(|| anyhow::anyhow!("{}", crate::text::ERR_GIT_MISSING))?;
        Ok(Self {
            project: project.clone(),
            git,
        })
    }

    /// 是否已经是 Git 仓库。
    pub fn is_repo(&self) -> bool {
        self.project.root().join(".git").exists()
    }

    /// 只在「本项目自己就是仓库」时继续；否则明确报错，绝不向上找父仓库。
    fn require_repo(&self) -> anyhow::Result<()> {
        if self.is_repo() {
            return Ok(());
        }
        anyhow::bail!("{}", text::ERR_NO_LOCAL_HISTORY)
    }

    fn run(&self, args: &[&str]) -> anyhow::Result<String> {
        let program = self.git.to_string_lossy().into_owned();
        let mut all = vec!["-c", "core.quotepath=false", "--no-pager"];
        all.extend_from_slice(args);
        let out = runner::run_hidden(&program, &all, self.project.root())
            .map_err(|err| anyhow::anyhow!("调用 git 失败：{err}"))?;
        if out.exit_code != 0 {
            anyhow::bail!(
                "git {} 失败（退出码 {}）：{}",
                args.first().unwrap_or(&""),
                out.exit_code,
                out.stderr.trim()
            );
        }
        Ok(out.stdout)
    }

    /// 写作区尚未保存的改动（相对仓库根），带改动类型，按文件名排序。
    pub fn changes(&self) -> anyhow::Result<Vec<Change>> {
        self.require_repo()?;
        let raw = self.run(&["status", "--porcelain=v1", "-uall", "--", WRITING_DIR])?;
        let mut changed = Vec::new();
        for line in raw.lines() {
            if line.len() < 3 {
                continue;
            }
            let status = parse_status(&line[..2]);
            let path = line[3..].trim();
            // 重命名显示为 "old -> new"，只记录新的名字。
            let path = path.rsplit(" -> ").next().unwrap_or(path).trim_matches('"');
            if !path.is_empty() {
                changed.push(Change {
                    path: path.to_owned(),
                    status,
                });
            }
        }
        changed.sort_by(|a, b| a.path.cmp(&b.path));
        changed.dedup_by(|a, b| a.path == b.path);
        Ok(changed)
    }

    /// 写作区尚未保存的改动路径（相对仓库根），按文件名排序。
    pub fn writing_changes(&self) -> anyhow::Result<Vec<String>> {
        Ok(self
            .changes()?
            .into_iter()
            .map(|change| change.path)
            .collect())
    }

    /// HEAD 短哈希（空仓库时返回空串）。
    pub fn head_short(&self) -> String {
        if !self.is_repo() {
            return String::new();
        }
        self.run(&["rev-parse", "--short", "HEAD"])
            .map(|s| s.trim().to_owned())
            .unwrap_or_default()
    }

    /// 保存当前进度（只提交 `01_写作区/`）。
    pub fn save_snapshot(&self, remark: &str) -> anyhow::Result<SaveOutcome> {
        self.require_repo()?;
        let changes = self.writing_changes()?;
        if changes.is_empty() {
            return Ok(SaveOutcome::NothingToDo);
        }
        let remark = remark.trim();
        let message = if remark.is_empty() {
            "写作区快照".to_owned()
        } else {
            format!("写作区快照：{remark}")
        };
        self.run(&["add", "-A", "--", WRITING_DIR])?;
        let committed = self.run(&["commit", "-m", &message, "--", WRITING_DIR]);
        match committed {
            Ok(_) => {}
            // 只有“没有可提交内容”这一种情况允许静默成功。
            Err(_) if self.writing_changes()?.is_empty() => return Ok(SaveOutcome::NothingToDo),
            Err(err) => return Err(err),
        }
        Ok(SaveOutcome::Committed {
            short: self.head_short(),
            files: changes.len(),
        })
    }

    /// 版本时间线（最新的在前），每个版本带文件清单与增删行数。
    ///
    /// 一次 `git log --numstat` 就把哈希、时间、说明、文件、增删行全部取回，
    /// 避免每个版本再起一个子进程（20 个版本就是 20 次进程创建）。
    pub fn history(&self, limit: usize) -> anyhow::Result<Vec<HistoryEntry>> {
        if !self.is_repo() {
            return Ok(Vec::new());
        }
        let raw = self.run(&[
            "log",
            &format!("-n{limit}"),
            "--numstat",
            "--format=%H%x1f%at%x1f%s",
            "--",
            WRITING_DIR,
        ])?;
        let mut entries: Vec<HistoryEntry> = Vec::new();
        for line in raw.lines() {
            if line.contains('\u{1f}') {
                let mut parts = line.split('\u{1f}');
                let Some(hash) = parts.next() else { continue };
                let timestamp = parts
                    .next()
                    .and_then(|v| v.trim().parse::<i64>().ok())
                    .unwrap_or_default();
                let subject = parts.next().unwrap_or_default().trim().to_owned();
                entries.push(HistoryEntry {
                    short: hash.chars().take(7).collect(),
                    hash: hash.to_owned(),
                    timestamp,
                    subject,
                    files: Vec::new(),
                    insertions: 0,
                    deletions: 0,
                });
                continue;
            }
            // `新增\t删除\t路径`；二进制文件用 `-` 占位。
            let Some(entry) = entries.last_mut() else {
                continue;
            };
            let mut columns = line.split('\t');
            let (Some(added), Some(removed), Some(path)) =
                (columns.next(), columns.next(), columns.next())
            else {
                continue;
            };
            let path = path.trim();
            if path.is_empty() {
                continue;
            }
            entry.insertions += added.trim().parse::<usize>().unwrap_or(0);
            entry.deletions += removed.trim().parse::<usize>().unwrap_or(0);
            entry.files.push(path.to_owned());
        }
        Ok(entries)
    }

    /// 生成一个防碰撞的备份引用名：秒级时间 + 纳秒 + 进程号 + 进程内递增序号。
    ///
    /// 旧实现只有 `%Y%m%d-%H%M%S`（秒级），同一秒里的两次备份会撞同一个 ref，
    /// 后一次把前一次悄悄覆盖掉（ADVISOR R1 反例二）。
    fn fresh_backup_reference() -> String {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        format!(
            "{BACKUP_REF_PREFIX}{}-{nanos:020}-{:x}-{sequence:04x}",
            chrono::Local::now().format("%Y%m%d-%H%M%S"),
            std::process::id()
        )
    }

    /// 全零对象名（宽度随仓库对象格式：sha1 = 40 个 0，sha256 = 64 个 0）。
    fn zero_oid(&self) -> String {
        let object_format = self
            .run(&["rev-parse", "--show-object-format"])
            .map(|value| value.trim().to_owned())
            .unwrap_or_else(|_| "sha1".to_owned());
        let width = if object_format == "sha256" { 64 } else { 40 };
        "0".repeat(width)
    }

    /// 原子创建备份 ref：`old` 传全零 → 同名的 ref 已存在时命令必然失败，
    /// 绝不覆盖已有备份；极小概率撞名时换一个编号重试。
    fn create_backup_ref_atomic(&self, commit: &str) -> anyhow::Result<String> {
        let zero = self.zero_oid();
        for _ in 0..8 {
            let reference = Self::fresh_backup_reference();
            match self.run(&["update-ref", &reference, commit, &zero]) {
                Ok(_) => return Ok(reference),
                Err(err) => {
                    let text = format!("{err:#}");
                    if text.contains("already exists") || text.contains("cannot lock ref") {
                        continue;
                    }
                    return Err(err);
                }
            }
        }
        anyhow::bail!("备份编号连续 8 次冲突，未能安全创建备份（写作区没有修改）")
    }

    /// 回退/撤销之前把「此刻磁盘上的全部写作区内容」完整备份成一个独立 ref。
    ///
    /// 与旧 `create_backup_ref`（只备份 `HEAD`）不同：这里把修改、新增、删除、
    /// 二进制图片（含被 `.gitignore` 忽略的）全部写进树对象，再用原子方式落成
    /// `refs/thesis/backup-*`，并验证提交/树/内容都真实可读。任何一步失败都会
    /// 返回明确的中文原因并中止调用方，**不会**执行 `git restore`，也不会改动工作区
    /// 的任何一个字节（最后只把暂存区恢复成 `HEAD`，让“未保存改动”的语义不变）。
    pub fn protect_worktree_before_restore(&self) -> anyhow::Result<String> {
        self.require_repo()?;
        let fail = |step: &str, err: anyhow::Error| {
            anyhow::anyhow!(
                "备份写作区失败（{step}），已中止本次操作：工作区没有修改。原因：{err:#}"
            )
        };

        // 1) 把磁盘上的全部写作区内容写进暂存区（force：`.gitignore` 里的图片也别漏）。
        self.run(&["add", "-A", "-f", "--", WRITING_DIR])
            .map_err(|err| fail("git add", err))?;

        // 2) 暂存区 → 树对象（二进制图片逐字节进树，不经过文本转换）。
        let tree = self
            .run(&["write-tree"])
            .map_err(|err| fail("git write-tree", err))?
            .trim()
            .to_owned();
        if tree.is_empty() {
            anyhow::bail!(
                "备份写作区失败（git write-tree 没有返回树对象），已中止本次操作：工作区没有修改。"
            );
        }

        // 3) 树 → 独立提交（有 HEAD 就挂为父提交，方便在日志里追溯）。
        let parent = self
            .run(&["rev-parse", "--verify", "-q", "HEAD"])
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let message = format!(
            "写作区自动备份（{}）",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
        );
        let mut commit_args: Vec<&str> = vec![
            "-c",
            "user.name=论文写作助手",
            "-c",
            "user.email=backup@local",
            "-c",
            "commit.gpgsign=false",
            "commit-tree",
            tree.as_str(),
            "-m",
            message.as_str(),
        ];
        if let Some(parent) = parent.as_deref() {
            commit_args.push("-p");
            commit_args.push(parent);
        }
        let commit = self
            .run(&commit_args)
            .map_err(|err| fail("git commit-tree", err))?
            .trim()
            .to_owned();
        if commit.is_empty() {
            anyhow::bail!(
                "备份写作区失败（git commit-tree 没有返回提交对象），已中止本次操作：工作区没有修改。"
            );
        }

        // 4) 原子、不覆盖地创建备份 ref。
        let reference = self
            .create_backup_ref_atomic(&commit)
            .map_err(|err| fail("git update-ref", err))?;

        // 5) 创建后立刻验证：提交、树、内容清单都必须真的可读。
        self.run(&["rev-parse", "--verify", &format!("{reference}^{{commit}}")])
            .map_err(|err| fail("验证备份提交", err))?;
        self.run(&["cat-file", "-e", &format!("{reference}^{{tree}}")])
            .map_err(|err| fail("验证备份树对象", err))?;
        self.run(&[
            "ls-tree",
            "-r",
            "--name-only",
            &reference,
            "--",
            WRITING_DIR,
        ])
        .map_err(|err| fail("验证备份内容", err))?;

        // 6) 暂存区恢复成 HEAD：调用方看到的“未保存改动”不变，工作区一个字节没动。
        match parent.as_deref() {
            Some(parent) => self
                .run(&["read-tree", parent])
                .map_err(|err| fail("恢复暂存区", err))?,
            None => self
                .run(&["read-tree", "--empty"])
                .map_err(|err| fail("恢复暂存区", err))?,
        };
        Ok(reference)
    }

    /// 首次启用本地历史：在**项目根目录**建立独立仓库（绝不向上找父仓库）。
    ///
    /// * 身份只写 `--local`，绝不碰用户的全局 Git 配置；
    /// * 写一份安全的 `.gitignore`（构建/预览产物、临时文件），已存在的内容不覆盖；
    /// * 立刻存一个基线版本，保证时间线从第一天就可回退。
    pub fn init_local_history(&self) -> anyhow::Result<()> {
        if self.is_repo() {
            return Ok(());
        }
        self.run(&["init", "-q", "-b", "main"])
            .map_err(|err| anyhow::anyhow!("启用本地历史失败（git init）：{err:#}"))?;
        for (key, value) in [
            ("user.name", "论文写作助手"),
            ("user.email", "thesis@local"),
            ("commit.gpgsign", "false"),
        ] {
            self.run(&["config", "--local", key, value])
                .map_err(|err| {
                    anyhow::anyhow!("启用本地历史失败（写入本地配置 {key}）：{err:#}")
                })?;
        }
        self.ensure_gitignore()?;
        self.run(&["add", "-A", "--", ".gitignore"])
            .map_err(|err| anyhow::anyhow!("启用本地历史失败（收进 .gitignore）：{err:#}"))?;
        self.run(&["add", "-A", "--", WRITING_DIR])
            .map_err(|err| anyhow::anyhow!("启用本地历史失败（收进写作区）：{err:#}"))?;
        self.run(&[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "初始版本（首次启用本地历史）",
        ])
        .map_err(|err| anyhow::anyhow!("启用本地历史失败（建立基线版本）：{err:#}"))?;
        Ok(())
    }

    /// 补一份安全的 `.gitignore`：只追加缺失条目，用户自己写的内容绝不覆盖。
    fn ensure_gitignore(&self) -> anyhow::Result<()> {
        let path = self.project.root().join(".gitignore");
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let mut content = existing;
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        let mut appended = String::new();
        for line in GITIGNORE_LINES {
            if !content.lines().any(|existing| existing.trim() == *line) {
                appended.push_str(line);
                appended.push('\n');
            }
        }
        if appended.is_empty() {
            return Ok(());
        }
        if !content.contains("论文写作助手自动维护的忽略清单") {
            if !content.is_empty() && !content.ends_with("\n\n") {
                content.push('\n');
            }
            content.push_str(GITIGNORE_HEADER);
        }
        content.push_str(&appended);
        std::fs::write(&path, content).map_err(|err| anyhow::anyhow!("写入 .gitignore 失败：{err}"))
    }

    /// 列出全部回退备份（最新的在前）。
    pub fn list_backups(&self) -> Vec<BackupEntry> {
        if !self.is_repo() {
            return Vec::new();
        }
        let raw = self
            .run(&[
                "for-each-ref",
                // 注意：for-each-ref 的 --format 不认 `%x1f`（那是 log 的 pretty 语法），
                // 必须直接写 Unicode 控制字符当分隔符，否则整行会被当成一个 ref 名。
                "--format=%(refname)\u{1f}%(objectname:short)\u{1f}%(committerdate:unix)\u{1f}%(subject)",
                "refs/thesis/",
            ])
            .unwrap_or_default();
        let mut backups = Vec::new();
        for line in raw.lines() {
            let mut parts = line.split('\u{1f}');
            let Some(reference) = parts.next() else {
                continue;
            };
            if reference.is_empty() {
                continue;
            }
            let short = parts.next().unwrap_or_default().trim().to_owned();
            let timestamp = parts
                .next()
                .and_then(|v| v.trim().parse::<i64>().ok())
                .unwrap_or_default();
            let subject = parts.next().unwrap_or_default().trim().to_owned();
            backups.push(BackupEntry {
                reference: reference.to_owned(),
                short,
                timestamp,
                subject,
            });
        }
        backups.sort_by(|a, b| b.reference.cmp(&a.reference));
        backups
    }

    /// 安全回退到指定版本：先把**磁盘上的写作区**完整备份成独立 ref，再恢复
    /// `01_写作区/` 并提交一条可追溯记录。
    ///
    /// 顺序是硬契约：备份失败就立即返回中文错误、绝不调用 `git restore`；
    /// 备份成功之后即使恢复失败，也能用返回的备份 ref 把现场完整找回来。
    pub fn rollback_to(&self, hash: &str) -> anyhow::Result<Rollback> {
        self.require_repo()?;
        self.verify_commit(hash)?;

        // 1) 备份“此刻磁盘上的全部内容”（含回退后还没快照的新稿），失败即中止。
        let backup = self.protect_worktree_before_restore()?;
        let short = hash.chars().take(7).collect::<String>();
        // 2) 只用 restore 恢复 `01_写作区/`；不 reset --hard，不删未跟踪文件。
        self.run(&[
            "restore",
            &format!("--source={hash}"),
            "--staged",
            "--worktree",
            "--",
            WRITING_DIR,
        ])
        .map_err(|err| {
            anyhow::anyhow!(
                "恢复写作区失败，但备份 {} 已保存，可随时用它撤销本次回退：{err:#}",
                short_ref(&backup)
            )
        })?;
        self.run(&["add", "-A", "--", WRITING_DIR])?;
        let message = format!("回退到版本 {short}（已备份为 {}）", short_ref(&backup));
        // `--allow-empty`：回退到当前版本时内容没有变化，但时间线仍要留一条可撤销记录。
        self.run(&["commit", "--allow-empty", "-m", &message, "--", WRITING_DIR])?;
        Ok(Rollback {
            backup,
            short: self.head_short(),
        })
    }

    /// 撤销刚才的回退：用 `refs/thesis/backup-*` 把写作区恢复到回退之前。
    ///
    /// 关键顺序（ADVISOR R1 反例一）：**先把当前磁盘内容备份**，再恢复备份。
    /// 旧实现只备份 `HEAD` 就 `restore --staged --worktree`，用户回退后又写的新稿
    /// 会被直接覆盖丢掉。
    pub fn restore_from_backup(&self, reference: &str) -> anyhow::Result<Rollback> {
        self.require_repo()?;
        if !reference.starts_with(BACKUP_REF_PREFIX) {
            anyhow::bail!("不是本程序创建的备份存档：{reference}");
        }
        let resolved = self.run(&["rev-parse", "--verify", &format!("{reference}^{{commit}}")])?;
        let hash = resolved.trim().to_owned();
        self.verify_commit(&hash)?;

        // 先保护“回退之后又写的、还没保存的”新稿，再恢复到备份里的内容。
        let backup = self.protect_worktree_before_restore()?;
        self.run(&[
            "restore",
            &format!("--source={hash}"),
            "--staged",
            "--worktree",
            "--",
            WRITING_DIR,
        ])
        .map_err(|err| {
            anyhow::anyhow!(
                "恢复写作区失败，但备份 {} 已保存，可随时用它找回撤销前的现场：{err:#}",
                short_ref(&backup)
            )
        })?;
        self.run(&["add", "-A", "--", WRITING_DIR])?;
        let message = format!(
            "撤销回退（从备份 {} 恢复，撤销前已备份为 {}）",
            short_ref(reference),
            short_ref(&backup)
        );
        // 同上：即使内容与当前一致，也要留一条可追溯的提交记录。
        self.run(&["commit", "--allow-empty", "-m", &message, "--", WRITING_DIR])?;
        Ok(Rollback {
            backup,
            short: self.head_short(),
        })
    }

    fn verify_commit(&self, hash: &str) -> anyhow::Result<()> {
        if hash.trim().is_empty() {
            anyhow::bail!("版本号为空");
        }
        self.run(&["rev-parse", "--verify", &format!("{hash}^{{commit}}")])?;
        Ok(())
    }
}

/// `refs/thesis/backup-20261208-183000` → `backup-20261208-183000`。
fn short_ref(reference: &str) -> String {
    reference.rsplit('/').next().unwrap_or(reference).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::Write;
    use std::path::Path;

    #[test]
    fn porcelain_codes_map_to_plain_chinese_status() {
        assert_eq!(parse_status("??"), ChangeStatus::Added);
        assert_eq!(parse_status(" M"), ChangeStatus::Modified);
        assert_eq!(parse_status("M "), ChangeStatus::Modified);
        assert_eq!(parse_status(" D"), ChangeStatus::Deleted);
        assert_eq!(parse_status("R "), ChangeStatus::Renamed);
        assert_eq!(parse_status("UU"), ChangeStatus::Other);
    }

    fn git_binary() -> String {
        runner::resolve_program("git")
            .expect("测试机必须有 git")
            .to_string_lossy()
            .into_owned()
    }

    fn sh(cwd: &Path, args: &[&str]) {
        let out = runner::run_hidden(&git_binary(), args, cwd).expect("git 调用失败");
        assert_eq!(
            out.exit_code,
            0,
            "git {:?} 失败：{}",
            args,
            out.stderr.trim()
        );
    }

    fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
    }

    /// CONVENTIONS/计划要求的完整生命周期：init → 快照1 → 改文件 → 快照2 → 安全回退 →
    /// 断言内容真的切回快照1、备份里完整留着快照2 → 从备份撤销 → 断言内容回到快照2。
    ///
    /// 这里是“真的跨版本切换”：回退目标必须和回退前的内容不同，否则测试会在
    /// 什么都没切换的情况下照样通过（这正是旧版本的断言弱点）。
    #[test]
    fn full_time_machine_lifecycle() {
        let root = std::env::temp_dir().join(format!("zju-git-lifecycle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(WRITING_DIR)).unwrap();

        sh(&root, &["init", "-q", "-b", "main"]);
        sh(&root, &["config", "user.email", "gui@example.com"]);
        sh(&root, &["config", "user.name", "GUI Test"]);
        sh(&root, &["config", "commit.gpgsign", "false"]);

        let draft = root.join(WRITING_DIR).join("正文.md");
        write(&draft, "第一版\n");
        sh(&root, &["add", "-A"]);
        sh(&root, &["commit", "-q", "-m", "初始稿"]);

        let git = Git::open(&Project::at(&root)).unwrap();
        assert!(git.is_repo());

        write(&draft, "第二版\n");
        let first = git.save_snapshot("快照一").unwrap();
        let SaveOutcome::Committed {
            short: first_short,
            files,
        } = first
        else {
            panic!("快照一应当生成提交");
        };
        assert_eq!(files, 1, "只改了一个文件");
        assert!(!first_short.is_empty());

        write(&draft, "第三版\n");
        let SaveOutcome::Committed {
            short: second_short,
            ..
        } = git.save_snapshot("快照二").unwrap()
        else {
            panic!("快照二应当生成提交");
        };
        assert_ne!(first_short, second_short);

        // 没有改动时不应产生空提交。
        assert_eq!(
            git.save_snapshot("空快照").unwrap(),
            SaveOutcome::NothingToDo
        );

        let history = git.history(10).unwrap();
        assert!(history.len() >= 3, "至少有 初始稿/快照一/快照二 三条记录");
        assert!(history.iter().any(|e| e.subject.contains("快照二")));
        // 时间线要带 diff 统计与文件清单（一次 git log --numstat 取回）。
        let newest = history
            .iter()
            .find(|entry| entry.subject.contains("快照二"))
            .expect("时间线里必须有快照二");
        assert_eq!(newest.insertions, 1, "第三版相对上一版新增一行：{newest:?}");
        assert_eq!(newest.deletions, 1, "旧的一行被替换：{newest:?}");
        assert!(
            newest.files.iter().any(|file| file.ends_with("正文.md")),
            "版本文件清单应包含正文.md：{:?}",
            newest.files
        );

        // 安全回退到“快照一”：当前内容是第三版，回退后必须真的变成第二版。
        let target = history
            .iter()
            .find(|e| e.subject.contains("快照一"))
            .unwrap()
            .hash
            .clone();
        let rollback = git.rollback_to(&target).unwrap();
        assert!(rollback.backup.starts_with(BACKUP_REF_PREFIX));
        assert_eq!(read(&draft), "第二版\n", "回退后应真的切回快照一的文本");
        assert_ne!(
            rollback.short, second_short,
            "回退必须生成新的可追溯版本，不能原地不动"
        );
        // 回退前的磁盘内容（第三版）必须完整留在备份里，撤销才有依据。
        assert_eq!(
            git.run(&["show", &format!("{}:01_写作区/正文.md", rollback.backup)])
                .unwrap()
                .replace("\r\n", "\n"),
            "第三版\n",
            "回退前的第三版必须已经进备份"
        );

        // 备份 ref 必须真实存在。
        let refs = git
            .run(&["for-each-ref", "--format=%(refname)", "refs/thesis/"])
            .unwrap();
        assert!(
            refs.lines().any(|r| r.trim() == rollback.backup),
            "备份 ref 不存在：{refs}"
        );

        let backups = git.list_backups();
        assert!(!backups.is_empty(), "至少一个备份");
        assert!(
            backups.iter().any(|b| b.reference == rollback.backup),
            "备份列表不匹配：backups={backups:?} rollback={rollback:?}"
        );

        // 撤销回退：用备份恢复到回退之前（写作区内容回到第三版）。
        let undo = git.restore_from_backup(&rollback.backup).unwrap();
        assert_ne!(undo.short, rollback.short);
        assert_eq!(read(&draft), "第三版\n", "撤销后应回到回退前的第三版");
        assert!(
            git.history(1).unwrap()[0].subject.contains("撤销回退"),
            "时间线应记下这次撤销"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn writing_changes_sees_modified_and_untracked_files() {
        let root = std::env::temp_dir().join(format!("zju-git-changes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(WRITING_DIR)).unwrap();
        sh(&root, &["init", "-q", "-b", "main"]);
        sh(&root, &["config", "user.email", "gui@example.com"]);
        sh(&root, &["config", "user.name", "GUI Test"]);

        let mut f = std::fs::File::create(root.join(WRITING_DIR).join("a.md")).unwrap();
        f.write_all(b"hello\n").unwrap();
        drop(f);

        let git = Git::open(&Project::at(&root)).unwrap();
        let changes = git.changes().unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].path, "01_写作区/a.md");
        assert_eq!(changes[0].status, ChangeStatus::Added, "未跟踪文件算新增");

        // 提交之后再改，就应该是「修改」。
        sh(&root, &["add", "-A"]);
        sh(&root, &["commit", "-q", "-m", "初稿"]);
        std::fs::write(root.join(WRITING_DIR).join("a.md"), "hello again\n").unwrap();
        let changes = git.changes().unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].status, ChangeStatus::Modified);

        // 删掉已跟踪文件，就是「删除」。
        std::fs::remove_file(root.join(WRITING_DIR).join("a.md")).unwrap();
        let changes = git.changes().unwrap();
        assert_eq!(changes[0].status, ChangeStatus::Deleted);

        let _ = std::fs::remove_dir_all(&root);
    }

    // ═══════════════════════════════════════════════════════════════════
    // R1 反例测试：版本恢复必须“绝对可逆”（先红后绿）
    //
    // 这 5 个测试是 R1 硬契约的验收标准，全部使用独立临时目录，跑完即删：
    //   1. 撤销必须保住“回退后又写、还没快照”的新稿；
    //   2. 同一秒内的连续备份不能撞名互相覆盖；
    //   3. 新增 / 删除 / 二进制图片都必须逐字节可恢复；
    //   4. 备份失败时任何入口都不许动工作区一个字节；
    //   5. 项目目录嵌在别人的仓库里时，本地历史必须独立、绝不碰全局配置。
    // ═══════════════════════════════════════════════════════════════════

    /// 每个 R1 测试独占一个临时根目录（进程号 + 纳秒保证并发跑也不撞车）。
    fn r1_root(tag: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.subsec_nanos())
            .unwrap_or_default();
        let root =
            std::env::temp_dir().join(format!("zju-r1-{tag}-{}-{stamp}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(WRITING_DIR)).unwrap();
        root
    }

    fn r1_cleanup(root: &Path) {
        let _ = std::fs::remove_dir_all(root);
    }

    /// 首次启用本地历史（发行包解压出来没有 `.git` 时的“第一步”）。
    ///
    /// 直接走产品的首启入口 `Git::init_local_history`，测试体与断言保持不变。
    fn r1_enable_local_history(project: &Project, _root: &Path) -> anyhow::Result<()> {
        Git::open(project)?.init_local_history()
    }

    /// 保护当前写作区并返回备份 ref（与产品里回退/撤销用的是同一个函数）。
    fn r1_protect(git: &Git) -> String {
        git.protect_worktree_before_restore()
            .expect("备份写作区必须成功")
    }

    /// 存一张快照并返回短哈希。
    fn r1_snapshot(git: &Git, remark: &str) -> String {
        match git.save_snapshot(remark).expect("保存快照必须成功") {
            SaveOutcome::Committed { short, .. } => short,
            SaveOutcome::NothingToDo => panic!("{remark} 应当产生提交"),
        }
    }

    /// 从备份 ref 里读出某个文件的文本。
    fn r1_show(git: &Git, reference: &str, path: &str) -> String {
        match git.run(&["show", &format!("{reference}:{path}")]) {
            Ok(text) => text.replace("\r\n", "\n"),
            Err(err) => format!("<读不到：{err:#}>"),
        }
    }

    /// 备份 ref 里某个文件的 blob 哈希（不存在时返回错误文本，便于断言报错）。
    fn r1_blob(git: &Git, reference: &str, path: &str) -> String {
        match git.run(&["rev-parse", &format!("{reference}:{path}")]) {
            Ok(hash) => hash.trim().to_owned(),
            Err(err) => format!("<读不到：{err:#}>"),
        }
    }

    /// 磁盘文件在 git 眼里的 blob 哈希（二进制安全）。
    fn r1_hash_file(git: &Git, path: &Path) -> String {
        git.run(&["hash-object", &path.to_string_lossy()])
            .expect("hash-object 必须成功")
            .trim()
            .to_owned()
    }

    fn r1_write_bytes(path: &Path, bytes: &[u8]) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, bytes).unwrap();
    }

    /// 一段“像 PNG 但一定不是合法 UTF-8”的二进制内容。
    fn r1_png(seed: u8) -> Vec<u8> {
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        for index in 0..96u8 {
            bytes.push(seed.wrapping_mul(37).wrapping_add(index.wrapping_mul(11)));
        }
        bytes
    }

    /// 当前仓库里全部 `refs/thesis/*`。
    fn r1_refs(git: &Git) -> Vec<String> {
        git.run(&["for-each-ref", "--format=%(refname)", "refs/thesis/"])
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// `01_写作区/` 下每个文件的相对路径 → 内容 SHA-256（证明“一个字节都没动”）。
    fn r1_worktree_hashes(root: &Path) -> BTreeMap<String, String> {
        let mut hashes = BTreeMap::new();
        let mut stack = vec![root.join(WRITING_DIR)];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let Ok(bytes) = std::fs::read(&path) else {
                    continue;
                };
                let relative = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                hashes.insert(relative, r1_sha256(&bytes));
            }
        }
        hashes
    }

    /// 测试辅助用的标准 SHA-256（crate 里没有哈希依赖，测试端自带实现）。
    fn r1_sha256(bytes: &[u8]) -> String {
        const K: [u32; 64] = [
            0x428a_2f98,
            0x7137_4491,
            0xb5c0_fbcf,
            0xe9b5_dba5,
            0x3956_c25b,
            0x59f1_11f1,
            0x923f_82a4,
            0xab1c_5ed5,
            0xd807_aa98,
            0x1283_5b01,
            0x2431_85be,
            0x550c_7dc3,
            0x72be_5d74,
            0x80de_b1fe,
            0x9bdc_06a7,
            0xc19b_f174,
            0xe49b_69c1,
            0xefbe_4786,
            0x0fc1_9dc6,
            0x240c_a1cc,
            0x2de9_2c6f,
            0x4a74_84aa,
            0x5cb0_a9dc,
            0x76f9_88da,
            0x983e_5152,
            0xa831_c66d,
            0xb003_27c8,
            0xbf59_7fc7,
            0xc6e0_0bf3,
            0xd5a7_9147,
            0x06ca_6351,
            0x1429_2967,
            0x27b7_0a85,
            0x2e1b_2138,
            0x4d2c_6dfc,
            0x5338_0d13,
            0x650a_7354,
            0x766a_0abb,
            0x81c2_c92e,
            0x9272_2c85,
            0xa2bf_e8a1,
            0xa81a_664b,
            0xc24b_8b70,
            0xc76c_51a3,
            0xd192_e819,
            0xd699_0624,
            0xf40e_3585,
            0x106a_a070,
            0x19a4_c116,
            0x1e37_6c08,
            0x2748_774c,
            0x34b0_bcb5,
            0x391c_0cb3,
            0x4ed8_aa4a,
            0x5b9c_ca4f,
            0x682e_6ff3,
            0x748f_82ee,
            0x78a5_636f,
            0x84c8_7814,
            0x8cc7_0208,
            0x90be_fffa,
            0xa450_6ceb,
            0xbef9_a3f7,
            0xc671_78f2,
        ];
        let mut state: [u32; 8] = [
            0x6a09_e667,
            0xbb67_ae85,
            0x3c6e_f372,
            0xa54f_f53a,
            0x510e_527f,
            0x9b05_688c,
            0x1f83_d9ab,
            0x5be0_cd19,
        ];
        let mut message = bytes.to_vec();
        let bit_len = (bytes.len() as u64).wrapping_mul(8);
        message.push(0x80);
        while message.len() % 64 != 56 {
            message.push(0);
        }
        message.extend_from_slice(&bit_len.to_be_bytes());
        for chunk in message.chunks(64) {
            let mut sched = [0u32; 64];
            for (index, elem) in sched.iter_mut().take(16).enumerate() {
                let offset = index * 4;
                *elem = u32::from_be_bytes([
                    chunk[offset],
                    chunk[offset + 1],
                    chunk[offset + 2],
                    chunk[offset + 3],
                ]);
            }
            for index in 16..64 {
                let s0 = sched[index - 15].rotate_right(7)
                    ^ sched[index - 15].rotate_right(18)
                    ^ (sched[index - 15] >> 3);
                let s1 = sched[index - 2].rotate_right(17)
                    ^ sched[index - 2].rotate_right(19)
                    ^ (sched[index - 2] >> 10);
                sched[index] = sched[index - 16]
                    .wrapping_add(s0)
                    .wrapping_add(sched[index - 7])
                    .wrapping_add(s1);
            }
            let mut block = [0u32; 8];
            block.copy_from_slice(&state);
            for (index, constant) in K.iter().enumerate() {
                let s1 = block[4].rotate_right(6)
                    ^ block[4].rotate_right(11)
                    ^ block[4].rotate_right(25);
                let choice = (block[4] & block[5]) ^ ((!block[4]) & block[6]);
                let temp1 = block[7]
                    .wrapping_add(s1)
                    .wrapping_add(choice)
                    .wrapping_add(*constant)
                    .wrapping_add(sched[index]);
                let s0 = block[0].rotate_right(2)
                    ^ block[0].rotate_right(13)
                    ^ block[0].rotate_right(22);
                let majority =
                    (block[0] & block[1]) ^ (block[0] & block[2]) ^ (block[1] & block[2]);
                let temp2 = s0.wrapping_add(majority);
                block[7] = block[6];
                block[6] = block[5];
                block[5] = block[4];
                block[4] = block[3].wrapping_add(temp1);
                block[3] = block[2];
                block[2] = block[1];
                block[1] = block[0];
                block[0] = temp1.wrapping_add(temp2);
            }
            for (slot, value) in state.iter_mut().zip(block.iter()) {
                *slot = slot.wrapping_add(*value);
            }
        }
        state.iter().map(|value| format!("{value:08x}")).collect()
    }

    /// 跑一条必须成功的 git 命令并返回去掉首尾空白的 stdout。
    fn r1_git_out(cwd: &Path, args: &[&str]) -> String {
        let out = runner::run_hidden(&git_binary(), args, cwd).expect("git 调用失败");
        assert_eq!(out.exit_code, 0, "git {args:?} 失败：{}", out.stderr.trim());
        out.stdout.trim().to_owned()
    }

    /// 读一条允许非零退出的 git 命令（`git config --global --list` 没有全局配置时也会非零）。
    fn r1_git_out_any(cwd: &Path, args: &[&str]) -> String {
        let out = runner::run_hidden(&git_binary(), args, cwd).expect("git 调用失败");
        format!("exit={} stdout={}", out.exit_code, out.stdout.trim())
    }

    /// 反例 1：回退之后又写、还没快照的 C 稿，点“撤销上次恢复”时绝不能丢。
    #[test]
    fn r1_undo_preserves_unsnapshotted_edit_c() {
        let root = r1_root("undo-c");
        let draft = root.join(WRITING_DIR).join("正文.md");
        write(&draft, "初始版\n");
        let project = Project::at(&root);
        r1_enable_local_history(&project, &root).expect("首次启用本地历史必须成功");
        sh(&root, &["add", "-A"]);
        sh(&root, &["commit", "--allow-empty", "-q", "-m", "初始稿"]);
        let git = Git::open(&project).unwrap();

        write(&draft, "A 稿\n");
        let snapshot_a = r1_snapshot(&git, "快照A");
        write(&draft, "B 稿\n");
        let _snapshot_b = r1_snapshot(&git, "快照B");

        let first_rollback = git.rollback_to(&snapshot_a).expect("回退到 A 必须成功");
        assert_eq!(read(&draft), "A 稿\n", "回退后写作区应停在 A 稿");

        // 关键反例：回退之后又写了 C 稿，还没保存快照，此时点“撤销上次恢复”。
        write(&draft, "C 稿\n");
        let undo = git
            .restore_from_backup(&first_rollback.backup)
            .expect("撤销上次恢复必须成功");

        assert_eq!(
            read(&draft),
            "B 稿\n",
            "撤销上次恢复后必须回到回退之前的 B 稿"
        );
        let recovered = r1_show(&git, &undo.backup, "01_写作区/正文.md");
        assert_eq!(
            recovered,
            "C 稿\n",
            "撤销前必须先把磁盘上的 C 稿备份下来（最新备份 {backup} 里读到的却是 {recovered:?}）",
            backup = undo.backup,
        );
        let newest = git
            .list_backups()
            .into_iter()
            .next()
            .map(|backup| backup.reference);
        assert_eq!(
            newest.as_deref(),
            Some(undo.backup.as_str()),
            "撤销新建的备份必须是最新一条"
        );
        r1_cleanup(&root);
    }

    /// 反例 2：同一秒内的两次备份/恢复必须各自独立、都能完整读回。
    #[test]
    fn r1_same_second_backup_refs_never_collide() {
        let root = r1_root("backup-racing");
        let draft = root.join(WRITING_DIR).join("正文.md");
        write(&draft, "第零版\n");
        let project = Project::at(&root);
        r1_enable_local_history(&project, &root).expect("首次启用本地历史必须成功");
        sh(&root, &["add", "-A"]);
        sh(&root, &["commit", "--allow-empty", "-q", "-m", "初始稿"]);
        let git = Git::open(&project).unwrap();

        // 等到“整秒刚过”再连做两次备份，保证两次都落在同一秒内：
        // 修前的秒级 ref 名会撞车，后一次把前一次悄悄覆盖掉。
        let rounded = chrono::Local::now().timestamp_subsec_millis();
        if rounded > 300 {
            std::thread::sleep(std::time::Duration::from_millis(u64::from(1000 - rounded)));
        }

        let mut created: Vec<String> = Vec::new();
        for round in 0..2 {
            let refs_before = r1_refs(&git).len();
            write(&draft, &format!("第{}轮·第一份\n", round + 1));
            let first = r1_protect(&git);
            write(&draft, &format!("第{}轮·第二份\n", round + 1));
            let second = r1_protect(&git);

            assert_ne!(
                first, second,
                "同一秒内的两次备份不能共用同一个 ref：{first}"
            );
            let listed = r1_refs(&git);
            assert_eq!(
                listed.len(),
                refs_before + 2,
                "同一秒内的两次备份必须各自落成一个独立 ref（撞名会互相覆盖）：{first} / {second}"
            );
            assert!(
                listed.contains(&first),
                "先创建的备份 ref 不存在：{first}，现有 {listed:?}"
            );
            assert!(
                listed.contains(&second),
                "后创建的备份 ref 不存在：{second}，现有 {listed:?}"
            );
            assert_eq!(
                r1_show(&git, &first, "01_写作区/正文.md"),
                format!("第{}轮·第一份\n", round + 1),
                "先创建的备份不能被后来的备份覆盖"
            );
            assert_eq!(
                r1_show(&git, &second, "01_写作区/正文.md"),
                format!("第{}轮·第二份\n", round + 1),
                "后创建的备份必须是当时的磁盘内容"
            );
            created.push(first);
            created.push(second);
        }
        let backups = git.list_backups();
        for reference in &created {
            assert!(
                backups.iter().any(|backup| &backup.reference == reference),
                "list_backups 里少了备份 {reference}"
            );
        }
        r1_cleanup(&root);
    }

    /// 反例 3：新增 .typ、删除 .typ、新增二进制 PNG 都必须逐字节可恢复。
    #[test]
    fn r1_added_deleted_and_binary_image_preserved() {
        let root = r1_root("added-deleted-image");
        let body = root.join(WRITING_DIR).join("正文.typ");
        let thanks = root.join(WRITING_DIR).join("致谢.typ");
        write(&body, "第一版正文\n");
        write(&thanks, "第一版致谢\n");
        let project = Project::at(&root);
        r1_enable_local_history(&project, &root).expect("首次启用本地历史必须成功");
        sh(&root, &["add", "-A"]);
        sh(&root, &["commit", "--allow-empty", "-q", "-m", "初始稿"]);
        let git = Git::open(&project).unwrap();

        write(&body, "A 稿正文\n");
        let snapshot_a = r1_snapshot(&git, "快照A");

        // 快照之后、回退之前的未保存状态：新增 .typ / 删除 .typ / 新增二进制 PNG。
        let added = root.join(WRITING_DIR).join("新增章节.typ");
        write(&added, "新增章节正文\n");
        std::fs::remove_file(&thanks).unwrap();
        let png_original = r1_png(0x11);
        let png_path = root.join(WRITING_DIR).join("图片").join("新图.png");
        r1_write_bytes(&png_path, &png_original);
        // 回退会按 A 版本重置工作区，先记下这两份“未保存内容”的 blob 哈希再回退。
        let added_hash = r1_hash_file(&git, &added);
        let png_hash = r1_hash_file(&git, &png_path);

        let rollback = git.rollback_to(&snapshot_a).expect("回退到 A 必须成功");
        assert_eq!(
            read(&body),
            "A 稿正文\n",
            "回退必须真的切到 A 版本（不是原地不动）"
        );
        assert_eq!(
            read(&thanks),
            "第一版致谢\n",
            "被删掉的 .typ 必须能由回退原样恢复"
        );
        assert_eq!(
            r1_blob(&git, &rollback.backup, "01_写作区/新增章节.typ"),
            added_hash,
            "回退前的新增 .typ 必须已经进备份"
        );
        assert_eq!(
            r1_blob(&git, &rollback.backup, "01_写作区/图片/新图.png"),
            png_hash,
            "回退前的二进制 PNG 必须已经进备份（逐字节）"
        );

        // 回退之后又写了一张未保存的二进制图，撤销时必须把它也备份下来。
        let png_draft = r1_png(0x22);
        let png_draft_path = root.join(WRITING_DIR).join("图片").join("回退后新图.png");
        r1_write_bytes(&png_draft_path, &png_draft);
        let draft_hash = r1_hash_file(&git, &png_draft_path);

        let undo = git
            .restore_from_backup(&rollback.backup)
            .expect("撤销上次恢复必须成功");
        assert_eq!(read(&added), "新增章节正文\n", "新增的 .typ 必须逐字节恢复");
        assert!(!thanks.exists(), "回退前已经删除的 .typ 不能在撤销后复活");
        assert_eq!(
            std::fs::read(&png_path).unwrap(),
            png_original,
            "新增的二进制 PNG 必须逐字节恢复"
        );
        assert_eq!(
            r1_blob(&git, &undo.backup, "01_写作区/图片/回退后新图.png"),
            draft_hash,
            "撤销前必须把回退后新写的二进制图备份进最新 ref"
        );
        r1_cleanup(&root);
    }

    /// 反例 4：备份失败时两个入口都必须明确报错，且工作区一个字节都不许变。
    #[test]
    fn r1_backup_failure_leaves_worktree_byte_identical() {
        // 测试端 SHA-256 自检：拿标准向量确认哈希辅助本身没写错。
        assert_eq!(
            r1_sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "测试辅助 SHA-256 与标准向量不一致"
        );

        let root = r1_root("backup-failure");
        let draft = root.join(WRITING_DIR).join("正文.md");
        let image = root.join(WRITING_DIR).join("图片").join("示意图.png");
        write(&draft, "初始版\n");
        r1_write_bytes(&image, &r1_png(0x33));
        let project = Project::at(&root);
        r1_enable_local_history(&project, &root).expect("首次启用本地历史必须成功");
        sh(&root, &["add", "-A"]);
        sh(&root, &["commit", "--allow-empty", "-q", "-m", "初始稿"]);
        let git = Git::open(&project).unwrap();

        write(&draft, "A 稿\n");
        let snapshot_a = r1_snapshot(&git, "快照A");
        let good_backup = r1_protect(&git);
        write(&draft, "B 稿（未保存）\n");

        let before = r1_worktree_hashes(&root);
        let refs_before = r1_refs(&git);

        // 注入备份失败：锁住 git 索引（另一个 Git 进程正在写），备份必然写不进去。
        let lock = root.join(".git").join("index.lock");
        std::fs::write(&lock, "locked\n").unwrap();

        let rollback_err = git
            .rollback_to(&snapshot_a)
            .expect_err("备份失败时回退必须报错");
        let rollback_text = format!("{rollback_err:#}");
        assert!(
            rollback_text.contains("备份"),
            "回退的错误必须说清是“备份”失败：{rollback_text}"
        );
        assert!(
            rollback_text.contains("没有修改"),
            "回退的错误必须说明工作区没被改动：{rollback_text}"
        );
        assert_eq!(
            r1_worktree_hashes(&root),
            before,
            "备份失败时回退不能改动工作区任何一个字节"
        );

        let undo_err = git
            .restore_from_backup(&good_backup)
            .expect_err("备份失败时撤销必须报错");
        let undo_text = format!("{undo_err:#}");
        assert!(
            undo_text.contains("备份"),
            "撤销的错误必须说清是“备份”失败：{undo_text}"
        );
        assert!(
            undo_text.contains("没有修改"),
            "撤销的错误必须说明工作区没被改动：{undo_text}"
        );
        assert_eq!(
            r1_worktree_hashes(&root),
            before,
            "备份失败时撤销不能改动工作区任何一个字节"
        );
        assert_eq!(r1_refs(&git), refs_before, "备份失败时不能留下半个备份 ref");

        // 解除占用之后两个入口都要恢复可用（不是被永久禁用）。
        std::fs::remove_file(&lock).unwrap();
        let undo = git
            .restore_from_backup(&good_backup)
            .expect("解除占用后撤销必须成功");
        assert_eq!(read(&draft), "A 稿\n", "撤销应回到备份时的内容（A 稿）");
        assert_ne!(undo.backup, good_backup, "撤销自己也要留下新备份");
        r1_cleanup(&root);
    }

    /// 反例 5：嵌在别人仓库里时，本地历史必须独立建立，父仓库与全局配置都不许动。
    #[test]
    fn r1_isolated_from_parent_repo_and_no_global_config() {
        let outer = std::env::temp_dir().join(format!("zju-r1-parent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&outer);
        std::fs::create_dir_all(&outer).unwrap();
        sh(&outer, &["init", "-q", "-b", "main"]);
        sh(&outer, &["config", "user.email", "outer@example.com"]);
        sh(&outer, &["config", "user.name", "Outer Repo"]);
        write(&outer.join("父仓库说明.txt"), "外层仓库\n");
        sh(&outer, &["add", "-A"]);
        sh(&outer, &["commit", "-q", "-m", "父仓库初始提交"]);

        // 论文项目目录：嵌在父仓库里，但自己还没有 .git。
        let paper = outer.join("论文项目");
        std::fs::create_dir_all(paper.join(WRITING_DIR)).unwrap();
        std::fs::create_dir_all(paper.join("00_模板文件").join("scripts")).unwrap();
        let body = paper.join(WRITING_DIR).join("正文.typ");
        write(&body, "初稿\n");

        let parent_head = r1_git_out(&outer, &["rev-parse", "HEAD"]);
        let parent_log = r1_git_out(&outer, &["log", "--format=%H %s", "-n", "5"]);
        let parent_status = r1_git_out(&outer, &["status", "--porcelain"]);
        let global_before = r1_git_out_any(
            &std::env::temp_dir(),
            &["config", "--global", "--list", "--show-origin"],
        );

        let project = Project::at(&paper);
        assert!(
            !paper.join(".git").exists(),
            "场景前提：论文目录里没有 .git"
        );

        // 修前缺陷：git 会顺着目录往上找到父仓库，把父仓库的状态当成这个项目的改动。
        let probe = Git::open(&project).unwrap();
        assert!(!probe.is_repo(), "仓库判断只认 project_root/.git");
        let silent = probe.changes();
        assert!(
            silent.is_err(),
            "没有本项目 .git 时不能拿父仓库的 git 状态冒充本项目改动，必须明确报错：{silent:?}"
        );

        // 首次启用：必须在这个项目目录里建立独立仓库。
        r1_enable_local_history(&project, &paper).expect("首次启用本地历史必须成功");
        assert!(
            paper.join(".git").is_dir(),
            "必须在项目根目录建立独立的 .git"
        );
        let git = Git::open(&project).unwrap();
        assert!(git.is_repo());
        assert!(!git.head_short().is_empty(), "启用时要直接建立初始基线快照");

        // 父仓库：提交历史与 HEAD 都不能被这个项目动过。
        assert_eq!(
            r1_git_out(&outer, &["rev-parse", "HEAD"]),
            parent_head,
            "父仓库 HEAD 被改动了"
        );
        assert_eq!(
            r1_git_out(&outer, &["log", "--format=%H %s", "-n", "5"]),
            parent_log,
            "父仓库提交历史被改动了"
        );
        assert_eq!(
            r1_git_out(&outer, &["status", "--porcelain"]),
            parent_status,
            "父仓库工作区状态被改动了"
        );
        // 全局 Git 配置一个字节都不能变。
        assert_eq!(
            r1_git_out_any(
                &std::env::temp_dir(),
                &["config", "--global", "--list", "--show-origin",]
            ),
            global_before,
            "不能写用户的全局 Git 配置"
        );

        // 这个项目自己能正常存快照，改动只进本项目仓库。
        write(&body, "二稿\n");
        match git.save_snapshot("首稿").unwrap() {
            SaveOutcome::Committed { .. } => {}
            SaveOutcome::NothingToDo => panic!("首稿应当生成提交"),
        }
        assert_eq!(
            r1_git_out(&outer, &["rev-parse", "HEAD"]),
            parent_head,
            "保存快照不能连累父仓库"
        );
        assert_eq!(
            r1_git_out_any(
                &std::env::temp_dir(),
                &["config", "--global", "--list", "--show-origin",]
            ),
            global_before,
            "保存快照不能写全局配置"
        );
        r1_cleanup(&outer);
    }
}
