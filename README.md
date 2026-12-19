# zju-thesis-typst

[MIT License](LICENSE)

浙江大学学位论文纯 Typst 模板与 Windows 桌面助手。项目提供完整的论文版式、双语国标参考文献、自动测宽书脊以及本地图形化编译与版本管理工具，零外部扩展包，支持全程离线写作与出稿。

![浙大论文助手主界面（编译出版页）](docs/assets/gui-preview.png)

## 核心特性

* **纯 Typst 单栈离线编译**：不依赖在线扩展包、外部脚本或中间格式转换，安装 Typst 与系统字体后即可离线编译；VS Code 实时预览与正式出稿共用同一份源码与引擎。
* **完整学位论文版式**：内置中文封面、中英文题名页（题名过长时自动缩号避让校徽）、独创性声明、中英文摘要、自动三目录（目录、图目录、表目录）、双面打印镜像页边距与奇数页起章支持。
* **双语 GB/T 7714 参考文献**：内置 GB/T 7714—2025（默认）与 GB/T 7714—2015 两套本地 CSL 样式，并在纯 Typst 渲染层实现中英文条目自动识别（中文保留「等」与全角标点，英文输出 `et al.`、半角标点与 `3rd ed.` 版次）。
* **自动测宽书脊**：根据主论文实测总页数按 `max(8, ceil(N / 2) × 0.1 + 2) mm` 自动计算宽度并独立生成 `书脊.pdf`，同时支持通过配置项指定印厂实测厚度。
* **桌面图形助手（`浙大论文助手.exe`）**：基于 Rust + egui 编写，提供一键编译论文与书脊、三项环境就绪检测与基于本机 Git 的可视化快照回退功能。

## 快速开始

### 1. 下载发行包

前往 [Releases](../../releases) 页面下载 `zju-thesis-typst-v1.0.0-win-x64.zip` 并解压至任意目录（支持中文路径）。

解压后的顶层目录包含六项：

| 条目 | 说明 |
| --- | --- |
| `00_模板文件/` | 模板核心模块、两版国标 CSL 样式与校徽资源（日常写作无需修改） |
| `01_写作区/` | 整书入口 `main.typ`、论文信息、前置页、正文各章、后置页、插图与 `references.bib` |
| `02_输出成品/` | 编译生成的 `博士论文.pdf` 与 `书脊.pdf` |
| `浙大论文助手.exe` | 桌面图形程序，提供一键编译、版本管理与环境检测 |
| `快速上手指南.pdf` | 8 页横版入门文档，覆盖安装、预览、基础语法与编译流程 |
| `模板使用手册.pdf` | 完整技术参考，覆盖全部配置项、组件接口、版式定制与常见问题 |

### 2. 运行环境

* **Typst CLI `0.15.1`**：从 [typst.app](https://typst.app/) 下载并将可执行目录加入系统 `PATH`。
* **VS Code + Tinymist `0.15.14`**（实时预览）：在 VS Code 扩展市场安装 `myriad-dreamin.tinymist`。
* **Git**（可选）：用于桌面助手的「版本管理」功能；未安装不影响正文写作与 PDF 编译。
* **系统字体**：Times New Roman、仿宋（FangSong）、宋体（SimSun）、黑体（SimHei）、楷体（KaiTi）；代码块使用 Consolas 或 Cascadia Mono。

### 3. 编辑与编译

1. 用 VS Code 打开解压后的**项目根目录**，打开 `01_写作区/main.typ` 后按 `Ctrl+K V` 启动整书实时预览。
2. 在 `01_写作区/01_前置/00_论文信息.typ` 中填写题名、作者、导师、学院与排版选项，并在 `01_写作区/02_正文/` 下编写各章内容。
3. 双击 `浙大论文助手.exe` 点击「编译论文与书脊」，或在项目根目录执行以下命令行：

```powershell
# 编译主论文 PDF
typst compile --root . 01_写作区/main.typ 02_输出成品/博士论文.pdf

# 查询主论文实测总页数 N
typst query --root . 01_写作区/main.typ "<zju-pages>" --one --field value

# 按实测页数生成书脊 PDF（将 31 替换为实际页数）
typst compile --root . --input pages=31 00_模板文件/spine.typ 02_输出成品/书脊.pdf
```

## 配套文档

* [快速上手指南.pdf](快速上手指南.pdf)：8 页横版，覆盖环境安装、实时预览、常用 `.typ` 语法、图表与文献写法及出稿流程。
* [模板使用手册.pdf](模板使用手册.pdf)：完整参考手册，覆盖全部 `thesis-info` 配置项、`#zju-*` 模板组件接口、双语著录规则、`tokens.typ` 版式定制与常见问题解答。

## 从源码构建（开发者）

仓库仅保留源码与文档，Windows 可执行文件随 [Releases](../../releases) 分发。如需自行构建桌面助手与完整发行包：

```powershell
# 1. 编译桌面图形助手（需 Rust 工具链）
cargo build --manifest-path gui/Cargo.toml --release
copy gui\target\release\zju-thesis-assistant.exe 浙大论文助手.exe

# 2. 编译两份配套 PDF 文档
typst compile --root . docs/guide/main.typ 快速上手指南.pdf
typst compile --root . docs/manual/main.typ 模板使用手册.pdf

# 3. 打包发行目录并运行全量校验
python tools/build_release.py --out release --force
uv run --with pymupdf python tools/verify_release.py --negative-tests
```

## 许可证

本项目基于 [MIT License](LICENSE) 开源。学位论文最终格式要求请以浙江大学研究生院及所在学院当年发布的规定为准。
