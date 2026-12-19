// 资源嵌入：把 `assets/app_icon.rc` 编译成 `.res` 并交给 MSVC 链接器。
//
// 为什么不用 `winres` / `embed-resource` 这类 crate：二者都会引入额外的依赖树，
// 而这个项目要求离线可构建。`rc.exe` 是 Windows SDK 自带的资源编译器，`link.exe`
// 直接接受 `.res` 作为输入，所以只要找到 rc.exe、编译、把路径作为
// `cargo:rustc-link-arg-bins=` 传给链接器就够了——全部是标准库代码。
//
// 找不到 rc.exe（例如只装了 Rust、没装 Windows SDK）时**不失败**：打印一条 cargo
// 警告、跳过图标资源，GUI 依旧能编译运行，只是 exe 没有文件图标。
//
// 资源内容见 `assets/app_icon.rc`：`1 ICON "app_icon.ico"`（资源 ID 1 = 组图标
// 的常规 ID，Windows 资源管理器按 `RT_GROUP_ICON` 取）。
use std::path::{Path, PathBuf};
use std::process::Command;

/// `CREATE_NO_WINDOW`：编译期也不弹控制台窗口。
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app_icon.rc");
    println!("cargo:rerun-if-changed=assets/app_icon.ico");

    // 只有 Windows 目标才需要资源；其它平台直接跳过（保留可移植性）。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR 总是由 cargo 提供"),
    );
    let assets = manifest_dir.join("assets");
    let source = assets.join("app_icon.rc");
    let icon = assets.join("app_icon.ico");
    if !source.is_file() || !icon.is_file() {
        println!(
            "cargo:warning=图标资源缺失，跳过 exe 图标：{}",
            source.display()
        );
        return;
    }

    let Some(rc) = find_rc() else {
        println!(
            "cargo:warning=没有找到 Windows SDK 的 rc.exe，exe 将不带自定义图标（界面不受影响）。\
             需要图标时安装 Windows SDK，或把 rc.exe 所在目录加入 PATH。"
        );
        return;
    };

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR 总是由 cargo 提供"));
    let res = out_dir.join("app_icon.res");
    // rc.exe 解析 .rc 里的相对路径（"app_icon.ico"）以 .rc 所在目录为基准，
    // 因此把工作目录设成 assets/，只传文件名而不是绝对路径。
    let mut command = Command::new(&rc);
    command
        .current_dir(&assets)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("app_icon.rc");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    match command.status() {
        Ok(status) if status.success() && res.is_file() => {
            // MSVC link.exe 直接接受 .res 输入；`-bins` 保证只作用于可执行文件。
            println!("cargo:rustc-link-arg-bins={}", res.display());
            println!("cargo:rerun-if-changed={}", icon.display());
        }
        Ok(status) => println!(
            "cargo:warning=rc.exe 编译图标资源失败（退出码 {status}），exe 将不带自定义图标。"
        ),
        Err(err) => println!(
            "cargo:warning=无法启动 rc.exe（{}）：{err}；exe 将不带自定义图标。",
            rc.display()
        ),
    }
}

/// 找到可用的 `rc.exe`：显式 `RC` 环境变量 → `PATH` → Windows SDK 版本目录。
fn find_rc() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("RC") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }

    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for suffix in ["", ".exe"] {
                let candidate = dir.join(format!("rc{suffix}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };
    sdk_roots()
        .iter()
        .filter_map(|root| newest_version_dir(root))
        .map(|bin| bin.join(arch).join("rc.exe"))
        .find(|candidate| candidate.is_file())
}

/// Windows SDK `bin` 目录的常见安装位置。
fn sdk_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for variable in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(base) = std::env::var_os(variable) {
            roots.push(
                PathBuf::from(base)
                    .join("Windows Kits")
                    .join("10")
                    .join("bin"),
            );
        }
    }
    roots.push(PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin"));
    roots
}

/// SDK `bin` 下按版本号从新到旧排序，取第一个存在的目录（如 `10.0.26100.0`）。
fn newest_version_dir(root: &Path) -> Option<PathBuf> {
    let mut versions: Vec<PathBuf> = std::fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    versions.sort_by_key(|path| std::cmp::Reverse(version_key(path)));
    let newest = versions.into_iter().next()?;
    newest.is_dir().then_some(newest)
}

/// 把目录名解析成可比较的版本号元组，非数字段按 0 计（保证排序稳定）。
fn version_key(path: &Path) -> Vec<u64> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| {
            name.split('.')
                .map(|part| part.parse::<u64>().unwrap_or(0))
                .collect()
        })
        .unwrap_or_default()
}
