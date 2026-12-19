//! 隐藏子进程执行：`typst` / `git` / `code` / `taskkill` 一律不弹控制台窗口。
//!
//! Windows 约定：
//!
//! 1. `CREATE_NO_WINDOW (0x0800_0000)` —— 用户是医学生，不是开发者，不能有黑框一闪而过；
//! 2. `Stdio::piped()` —— stdout/stderr 全部由父进程捕获；
//! 3. 三段解码（UTF-8 → GBK → lossy），因为 cp936 控制台或旧工具会输出 GBK 字节。
//!
//! 非零退出码是**数据**而不是错误：子进程跑了并说了「不」。只有启动失败 / 管道读失败才返回
//! [`anyhow::Error`]。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// `CREATE_NO_WINDOW`: the child gets no console window at all.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Fully captured result of a finished child process.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CmdOutput {
    /// Process exit status. `-1` when the child was terminated without a status code.
    pub exit_code: i32,
    /// Decoded stdout (see [`decode_windows_bytes`]).
    pub stdout: String,
    /// Decoded stderr (see [`decode_windows_bytes`]).
    pub stderr: String,
}

/// Run `program` with `args` in `cwd` without ever showing a console window.
pub fn run_hidden(program: &str, args: &[&str], cwd: &Path) -> anyhow::Result<CmdOutput> {
    run_hidden_path(Path::new(program), args, cwd)
        .map_err(|err| anyhow::anyhow!("`{program}`: {err}"))
}

/// Builds the hidden-window child command for `program`.
///
/// `.cmd` / `.bat`（VS Code 的 `code.cmd` 等）是脚本而不是 PE 镜像：`CreateProcess` 不能
/// 直接执行它们，要经由 `cmd /C`，与用户在终端里敲 `code` 的行为一致。
#[cfg(windows)]
fn hidden_command(program: &Path, args: &[&str]) -> Command {
    use std::os::windows::process::CommandExt;
    let is_script = program
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "cmd" | "bat"));
    let mut cmd = if is_script {
        let mut cmd = Command::new("cmd");
        cmd.arg("/C").arg(program).args(args);
        cmd
    } else {
        let mut cmd = Command::new(program);
        cmd.args(args);
        cmd
    };
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[cfg(not(windows))]
fn hidden_command(program: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd
}

/// Same contract as [`run_hidden`], but takes an already-resolved program path.
pub fn run_hidden_path(program: &Path, args: &[&str], cwd: &Path) -> anyhow::Result<CmdOutput> {
    let mut cmd = hidden_command(program, args);
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|err| anyhow::anyhow!("无法启动 `{}`: {err}", program.display()))?;

    // `wait_with_output` drains both pipes concurrently, so a child that writes a lot
    // to stderr cannot deadlock against a parent that is still reading stdout.
    let output = child
        .wait_with_output()
        .map_err(|err| anyhow::anyhow!("无法读取 `{}` 的输出: {err}", program.display()))?;

    Ok(CmdOutput {
        // `code()` is `None` on Windows only if the process was killed; report it as -1.
        exit_code: output.status.code().unwrap_or(-1),
        stdout: decode_windows_bytes(&output.stdout),
        stderr: decode_windows_bytes(&output.stderr),
    })
}

/// 带超时版本的 [`run_hidden_path`]：超时后杀掉子进程并返回错误。
///
/// 用于 `code --version` / `code --list-extensions` 这类「正常很快、偶尔卡住」的探测——
/// 界面不能因为一个第三方命令行工具没有退出就一直显示「检测中」。
pub fn run_hidden_any_timeout(
    program: &Path,
    args: &[&str],
    cwd: &Path,
    timeout: Duration,
) -> anyhow::Result<CmdOutput> {
    let mut cmd = hidden_command(program, args);
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|err| anyhow::anyhow!("无法启动 `{}`: {err}", program.display()))?;

    // 管道必须持续排空，否则子进程写满缓冲区后会阻塞，`try_wait` 永远等不到退出。
    let drain = |pipe: Option<std::process::ChildStdout>| {
        pipe.map(|mut pipe| {
            std::thread::spawn(move || {
                let mut buffer = Vec::new();
                let _ = pipe.read_to_end(&mut buffer);
                buffer
            })
        })
    };
    let stdout_handle = drain(child.stdout.take());
    let stderr_handle = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let _ = pipe.read_to_end(&mut buffer);
            buffer
        })
    });

    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    break child.wait().map_err(|err| {
                        anyhow::anyhow!("无法回收 `{}`: {err}", program.display())
                    })?;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(err) => {
                return Err(anyhow::anyhow!("等待 `{}` 失败: {err}", program.display()));
            }
        }
    };

    let join = |handle: Option<std::thread::JoinHandle<Vec<u8>>>| {
        handle
            .map(|handle| handle.join().unwrap_or_default())
            .unwrap_or_default()
    };
    let stdout = join(stdout_handle);
    let stderr = join(stderr_handle);

    if timed_out {
        anyhow::bail!(
            "`{}` 超过 {} 毫秒没有结束，已终止",
            program.display(),
            timeout.as_millis()
        );
    }

    Ok(CmdOutput {
        exit_code: status.code().unwrap_or(-1),
        stdout: decode_windows_bytes(&stdout),
        stderr: decode_windows_bytes(&stderr),
    })
}

/// Three-stage decode of raw child-process bytes: UTF-8 → GBK → lossy.
///
/// Stage 1: strict UTF-8. Modern toolchains emit UTF-8 even on Windows.
/// Stage 2: GBK (`encoding_rs::GBK`), for a cp936-locale console or older tools.
/// Stage 3: `String::from_utf8_lossy`, so malformed/truncated bytes still produce a
///          sane string with U+FFFD replacement characters — never a panic.
pub fn decode_windows_bytes(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    let (decoded, _encoding, had_errors) = encoding_rs::GBK.decode(bytes);
    if !had_errors {
        return decoded.into_owned();
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// File suffixes tried when resolving a bare program name on Windows.
///
/// Real executables and script entry points come **before** the empty suffix: some
/// installs keep an extension-less Unix shell shim next to the Windows launcher
/// (VS Code ships both `bin/code` (bash) and `bin/code.cmd`). Picking the shim first
/// would make `CreateProcess` fail even though the tool is installed.
const WINDOWS_PROGRAM_SUFFIXES: &[&str] = &[".exe", ".cmd", ".bat", ".com", ""];

/// Resolve a bare program name (`"typst"`, `"git"`, `"code"`) to a concrete file path.
///
/// Search order:
/// 1. If `name` looks like a path (absolute, or contains a separator), use it as-is.
/// 2. `PATH`, in the order the shell would use it.
/// 3. Well-known install locations that Explorer-launched GUI programs often lack on PATH:
///    WinGet's `Links` / `Packages` (Typst), Git for Windows, VS Code per-user and system.
pub fn resolve_program(name: &str) -> Option<PathBuf> {
    let mut extras: Vec<PathBuf> = Vec::new();
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local_app_data);
        extras.push(local.join("Microsoft").join("WinGet").join("Links"));
        extras.push(local.join("Microsoft").join("WinGet").join("Packages"));
        extras.push(local.join("Programs").join("Typst").join("bin"));
        extras.push(local.join("Programs").join("Git").join("cmd"));
        extras.push(local.join("Programs").join("Microsoft VS Code").join("bin"));
    }
    if let Some(user_profile) = std::env::var_os("USERPROFILE") {
        let profile = PathBuf::from(user_profile);
        extras.push(profile.join(".cargo").join("bin"));
        extras.push(profile.join(".local").join("bin"));
    }
    // WinGet 的 InstalledPackages 回退位置（部分安装器把包放在这里）。
    if let Some(program_data) = std::env::var_os("ProgramData") {
        extras.push(
            PathBuf::from(program_data)
                .join("Microsoft")
                .join("WinGet")
                .join("Packages"),
        );
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        let pf = PathBuf::from(program_files);
        extras.push(pf.join("Typst").join("bin"));
        extras.push(pf.join("Git").join("cmd"));
        extras.push(pf.join("Git").join("bin"));
        extras.push(pf.join("Microsoft VS Code").join("bin"));
    }
    let env_path = std::env::var_os("PATH");
    resolve_program_in(name, env_path.as_deref(), &extras)
}

/// `resolve_program` 的纯函数内核：显式传入 `PATH` 与额外候选目录，便于测试。
pub fn resolve_program_in(
    name: &str,
    path: Option<&std::ffi::OsStr>,
    extras: &[PathBuf],
) -> Option<PathBuf> {
    let as_path = Path::new(name);
    if as_path.is_absolute() || as_path.components().count() > 1 {
        return as_path.is_file().then(|| as_path.to_path_buf());
    }

    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(path) = path {
        dirs.extend(std::env::split_paths(path));
    }
    dirs.extend(extras.iter().cloned());

    for dir in dirs {
        for suffix in WINDOWS_PROGRAM_SUFFIXES {
            let candidate = dir.join(format!("{name}{suffix}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        // WinGet 的包目录按「发布者.包名_来源哈希」组织：Typst 包下还有一层解压目录。
        // 候选里既可能是 `.../WinGet`（含 `Packages/`），也可能直接是 `.../WinGet/Packages`。
        let packages = if dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("Packages"))
            && dir
                .parent()
                .and_then(|parent| parent.file_name())
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("WinGet"))
        {
            Some(dir.clone())
        } else if dir.file_name().and_then(|n| n.to_str()) == Some("WinGet") {
            let nested = dir.join("Packages");
            nested.is_dir().then_some(nested)
        } else {
            None
        };
        if let Some(packages) = packages
            && let Some(found) = find_in_winget_packages(&packages, name)
        {
            return Some(found);
        }
    }
    None
}

/// 在 `%LOCALAPPDATA%\Microsoft\WinGet\Packages\<Pkg>...\<sub>\<name>.exe` 里找可执行文件。
fn find_in_winget_packages(packages: &Path, name: &str) -> Option<PathBuf> {
    let Ok(entries) = std::fs::read_dir(packages) else {
        return None;
    };
    let mut packages: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| {
            path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.to_ascii_lowercase()
                    .starts_with(&name.to_ascii_lowercase())
            })
        })
        .collect();
    packages.sort();
    for package in packages {
        for suffix in [".exe", ""] {
            let direct = package.join(format!("{name}{suffix}"));
            if direct.is_file() {
                return Some(direct);
            }
        }
        let Ok(children) = std::fs::read_dir(&package) else {
            continue;
        };
        let mut subdirs: Vec<PathBuf> = children
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        subdirs.sort();
        for subdir in subdirs {
            let candidate = subdir.join(format!("{name}.exe"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The crate directory (`gui`): a stable, harmless cwd for the probes.
    fn crate_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    // ---------------------------------------------------------------- decoding

    #[test]
    fn decode_utf8_chinese_roundtrip() {
        let text = "中文摘要·参考文献 ①℃";
        assert_eq!(decode_windows_bytes(text.as_bytes()), text);
    }

    #[test]
    fn decode_gbk_chinese() {
        // "中文" in GBK/cp936. Built as a Vec so the compiler cannot const-fold the
        // `from_utf8` guard below (which would trip the `invalid_from_utf8` lint).
        let gbk: Vec<u8> = vec![0xD6, 0xD0, 0xCE, 0xC4];
        assert!(std::str::from_utf8(&gbk).is_err());
        assert_eq!(decode_windows_bytes(&gbk), "中文");
    }

    #[test]
    fn decode_invalid_and_truncated_bytes_never_panic() {
        let invalid = [0x81u8, 0x20];
        let out = decode_windows_bytes(&invalid);
        assert!(
            out.starts_with('\u{FFFD}'),
            "expected a replacement character, got {out:?}"
        );
        assert!(!decode_windows_bytes(&[0xD6]).is_empty());
        assert!(!decode_windows_bytes(&[0xE6, 0x9E]).is_empty());
        assert_eq!(decode_windows_bytes(&[]), "");
        assert_eq!(decode_windows_bytes(b"plain ascii"), "plain ascii");
    }

    // -------------------------------------------------------------- resolution

    #[test]
    fn resolves_typst_git_and_vscode_from_well_known_locations() {
        let typst = resolve_program("typst").expect("typst must be resolvable");
        let git = resolve_program("git").expect("git must be resolvable");
        let code = resolve_program("code").expect("code must be resolvable");
        assert!(typst.is_file(), "resolved typst is not a file: {typst:?}");
        assert!(git.is_file(), "resolved git is not a file: {git:?}");
        assert!(code.is_file(), "resolved code is not a file: {code:?}");
        assert!(
            resolve_program("definitely-not-an-installed-program-xyz").is_none(),
            "resolver must not invent executables"
        );
    }

    /// 模拟「从资源管理器双击启动、PATH 极简」：只靠候选目录仍能找到 typst。
    #[test]
    fn resolver_falls_back_to_winget_and_standard_dirs_without_path() {
        let local = std::env::var_os("LOCALAPPDATA").expect("Windows 必须有 LOCALAPPDATA");
        let winget = PathBuf::from(&local)
            .join("Microsoft")
            .join("WinGet")
            .join("Packages");
        // 本机通过 WinGet 安装的 typst 位于 Packages/Typst.*/*/typst.exe。
        // 若这台机器没有该布局（例如商店版），只验证候选目录的构造而不误报失败。
        if winget.is_dir() {
            let found = resolve_program_in("typst", None, std::slice::from_ref(&winget))
                .expect("即使 PATH 为空也应通过 WinGet 目录找到 typst");
            assert!(found.is_file(), "解析到的 typst 必须是真实文件：{found:?}");
            assert!(
                found
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("typst"),
                "应从 WinGet Packages 目录解析出 typst：{found:?}"
            );
        }
        // 候选目录里的子目录结构（模拟 WinGet 解压布局）：`<extras>/Packages/Typst.Typst_.../<sub>/typst.exe`。
        let fake_root = std::env::temp_dir().join(format!("zju-wg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&fake_root);
        let fake_exe_dir = fake_root
            .join("Packages")
            .join("Typst.Typst_FakeSource")
            .join("typst-x86_64");
        std::fs::create_dir_all(&fake_exe_dir).unwrap();
        std::fs::write(fake_exe_dir.join("typst.exe"), b"MZ").unwrap();
        // 直接用包目录本身作为候选；WinGet 根目录由真实环境覆盖。
        let direct = fake_exe_dir.join("typst.exe");
        assert!(resolve_program_in(&direct.to_string_lossy(), None, &[]).is_some());
        let nested = find_in_winget_packages(&fake_root.join("Packages"), "typst");
        assert_eq!(nested.as_deref(), Some(direct.as_path()));
        let _ = std::fs::remove_dir_all(&fake_root);

        // PATH 里放一个真实存在的无关目录，确认不会误报。
        let dir = std::env::temp_dir().join(format!("zju-runner-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let empty_path = std::ffi::OsString::from(dir.as_os_str());
        assert!(
            resolve_program_in(
                "definitely-not-an-installed-program-xyz",
                Some(&empty_path),
                &[]
            )
            .is_none()
        );

        // PATH 里有可执行文件（哪怕只是空壳）就能解析，且优先 .exe 而非同名无扩展名 shim。
        std::fs::write(dir.join("demo-tool.cmd"), "@echo off").unwrap();
        std::fs::write(dir.join("demo-tool"), "#!/bin/sh").unwrap();
        let found = resolve_program_in("demo-tool", Some(&empty_path), &[]).expect("PATH 命中");
        assert!(
            found.ends_with("demo-tool.cmd"),
            "应优先脚本启动器：{found:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ------------------------------------------------------ real subprocesses
    // No mocks: these spawn the real tools and assert on their real output.

    #[test]
    fn runs_real_typst_version() {
        let typst = resolve_program("typst").expect("typst not found");
        let out = run_hidden_path(&typst, &["--version"], &crate_dir())
            .expect("spawning typst --version must succeed");
        assert_eq!(
            out.exit_code, 0,
            "typst --version failed; stderr={:?}",
            out.stderr
        );
        assert!(
            out.stdout.trim().starts_with("typst"),
            "unexpected typst stdout={:?}",
            out.stdout
        );
    }

    #[test]
    fn runs_real_git_version() {
        let git = resolve_program("git").expect("git not found");
        let out = run_hidden_path(&git, &["--version"], &crate_dir())
            .expect("spawning git --version must succeed");
        assert_eq!(
            out.exit_code, 0,
            "git --version failed; stderr={:?}",
            out.stderr
        );
        assert!(
            out.stdout.to_ascii_lowercase().contains("git version"),
            "unexpected git stdout={:?}",
            out.stdout
        );
    }

    #[test]
    fn non_zero_exit_is_data_not_an_error() {
        let git = resolve_program("git").expect("git not found");
        let out = run_hidden_path(&git, &["--definitely-not-a-git-option"], &crate_dir())
            .expect("a non-zero exit must not be an error");
        assert_ne!(out.exit_code, 0, "expected a non-zero exit code");
        assert!(
            !out.stderr.is_empty(),
            "expected an error message on stderr"
        );
    }

    #[test]
    fn spawn_failure_is_an_error() {
        let err = run_hidden("definitely-not-an-installed-program-xyz", &[], &crate_dir())
            .expect_err("spawning a missing program must be an error");
        assert!(
            format!("{err:#}").contains("无法启动"),
            "error should name the spawn failure: {err:#}"
        );
    }

    #[test]
    fn timeout_runner_returns_quick_command_output() {
        let git = resolve_program("git").expect("git not found");
        let out =
            run_hidden_any_timeout(&git, &["--version"], &crate_dir(), Duration::from_secs(10))
                .expect("git --version 应在超时前结束");
        assert_eq!(out.exit_code, 0);
    }
}
