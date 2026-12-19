# 浙大论文助手（`gui/`）

纯 Typst 收束版桌面程序：Rust + eframe 0.38（glow 后端，accesskit 无障碍树）。
产物为 `gui/target/release/zju-thesis-assistant.exe`，发布时由 lead 复制为 `浙大论文助手.exe`。

## 它做什么

- **编译出版**：一次点击，按顺序直调 `typst`（cwd = 项目根，`--root .`，全部相对路径）：
  1. `typst compile --root . 01_写作区/main.typ 02_输出成品/博士论文.pdf`
  2. `typst query --root . 01_写作区/main.typ "<zju-pages>" --one --field value` → 实测页数 `N`
     （`typst query` 不可用时回退为数主论文 PDF 的页对象；两路都失败则中止，绝不用猜测的页数）
  3. `typst compile --root . --input pages=<N> 00_模板文件/spine.typ 02_输出成品/书脊.pdf`
  成品卡列出 `博士论文.pdf` 与 `书脊.pdf`；右侧 5 个快捷入口：打开写作区 / 打开输出成品 /
  用 VS Code 打开 / 快速上手指南 / 模板使用手册（项目根 `模板使用手册.pdf`），并提示
  `01_写作区/main.typ` + `Ctrl+K V`。
- **版本管理**：完整保留参考实现的 P0 保护——原子快照、回退/撤销前先把「此刻磁盘上的
  全部写作区内容」原子备份成独立 `refs/thesis/backup-*`（纳秒 + PID + 序号防碰撞）、
  只 `git restore --source` 恢复 `01_写作区/`、绝不 `git checkout -- .` / `reset --hard`、
  备份失败即中止且工作区零字节改动、只认 `project_root/.git`（不向上找父仓库）、
  身份只写 `--local`（不碰全局 Git 配置）。
- **环境状态**：三项纯 Typst 就绪检查——`typst` 命令行 / `VS Code + Tinymist` / `git`；
  字体与文献库只作补充信息。`typst` 解析顺序：`PATH` → WinGet Links/Packages → 常见目录；
  Tinymist 先扫 `%USERPROFILE%\.vscode\extensions\myriad-dreamin.tinymist-*`，再问
  `code --list-extensions`。本项目自己的 `.git` 是可选状态行（发行包刚解压时没有，
  在版本管理页一键启用即可），不把顶栏就绪检查标红。

## 单一拓扑

开发仓与发行包只有一种目录布局：项目根同时有 `01_写作区/` 与 `00_模板文件/`，
两份文档 `快速上手指南.pdf`、`模板使用手册.pdf` 与 `浙大论文助手.exe` 都在项目根。
`Project::discover()` 依次尝试：`ZJU_THESIS_ROOT` 覆写 → 可执行文件所在目录及其祖先
（exe 在仓库根、`release/`、`gui/target/release/` 都成立）→ cwd 及其祖先 → 编译期
`CARGO_MANIFEST_DIR` 向上。没有 `is_release_layout` / `core_dir` 之类的双拓扑分支或间接层。

## 构建与门禁

```powershell
cargo test --manifest-path gui/Cargo.toml
cargo clippy --manifest-path gui/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path gui/Cargo.toml --check
cargo build --release --manifest-path gui/Cargo.toml
```

`cargo test` 含真实 `typst` 流水线测试（只复制输入到 `%TEMP%`，不碰仓库成品）：
`compile main → query pages → compile spine`，断言两份 PDF 落盘、页数一致、书脊宽度
`max(8, ceil(N/2)*0.1 + 2) mm`，并验证 `--input pages=200` 得到 12 mm、坏 `main.typ` 明确失败。

## 命令行

- `浙大论文助手.exe`：正常打开窗口（标题 `浙大论文助手`）。
- `浙大论文助手.exe --smoke-test`：无头自检（`MissingGlyphPolicy::Panic` 排版全部界面字符串
  + 动态样例，零缺字；校验嵌入图标、无窗布局、项目根发现与入口文件、三项就绪检查、成品状态）。
  全部通过才退出 0；缺字体 / 缺就绪项 / 找不到项目根 → 打印 `[smoke-test] FAIL: …` 并退出 1。
  成品是否已生成只如实打印，不阻断自检。
- `浙大论文助手.exe --capture <目录>`：自动依次截取 `01-publish.png`、`02-history.png`、
  `03-env-modal.png`、`04-confirm-rollback.png` 后退出。第 4 张只在确实存在可回退的旧版本
  （或可撤销的备份）时拍摄，否则打印 `[capture] 跳过 …` 并只产出前三张。

## 源码地图

| 文件 | 职责 |
| --- | --- |
| `src/main.rs` | 入口、`--smoke-test`、`--capture`、运行时系统字体链（`C:\Windows\Fonts`，不内嵌字体） |
| `src/app.rs` | 顶栏 / 两个视图 / 环境状态、日志、确认弹窗 / 截图状态机 |
| `src/builder.rs` | 纯 Typst 三步流水线、命令构造、页数解析、PDF 页数回退、诊断、成品状态 |
| `src/env_check.rs` | 三项就绪检查 + 字体/文献库只读探测 + 打开 VS Code |
| `src/git_ops.rs` | 版本管理 P0 实现与 R1 测试（移植自参考实现） |
| `src/project.rs` | 单一拓扑项目根发现与路径常量 |
| `src/runner.rs` | 隐藏子进程（`CREATE_NO_WINDOW`）、UTF-8→GBK→lossy 解码、程序解析 |
| `src/text.rs` | 全部界面文案与动态样例（`--smoke-test` 逐字查字形） |
| `src/theme.rs` | 浙大蓝 / 白卡 / WCAG AA 对比度 token 与组件（含对比度守门测试） |
