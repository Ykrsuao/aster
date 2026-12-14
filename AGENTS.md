# Repository Guidelines

## 项目结构与模块组织

Aster（`aster`）是 Rust 2021 + GPUI 桌面工作台，目前仅实现界面；根包为单 binary crate。

- `src/main.rs` 负责启动，`src/app.rs` 装配界面；交互与状态按模块拆分。
- 模块内 `mod tests`、`src/app/tests/` 和各模块的 `lifecycle_tests.rs` 放行为测试；`tests/` 检查文档引用与 vendor 补丁。
- `assets/` 放 SVG，`resources/windows/` 放系统图标；`examples/` 放诊断程序，`scripts/` 放验收脚本。

改模块前，先读现有注释、测试及 [CLAUDE.md](CLAUDE.md) 指向的 [架构说明](docs/architecture/)。

## 构建、测试与开发命令

使用 `rust-toolchain.toml` 固定的工具链；Windows 需要 MSVC C++ Build Tools。在仓库根目录运行：

| 命令 | 用途 |
| --- | --- |
| `cargo check` | 快速类型检查 |
| `cargo build` / `cargo run` | 链接程序 / 启动桌面窗口 |
| `cargo fmt --check` | 检查 rustfmt 格式 |
| `cargo clippy --all-targets -- -D warnings` | 检查所有目标，警告视为错误 |
| `cargo test` | 运行本项目测试 |
| `cargo test edge_gesture::` | 按模块过滤测试 |

Windows CI 执行 fmt、clippy、根包测试、Windows 裁剪与组件库行为测试、build。Linux CI 执行 clippy。此包没有 lib target，测试不要加 `--lib`。

## 编码风格与命名

采用 rustfmt 默认的四空格缩进。模块、函数用 `snake_case`，类型用 `PascalCase`，常量用 `SCREAMING_SNAKE_CASE`。注释与文档使用中文，说明当前理由，避免日期和改动流水。界面采用 flex；尺寸与颜色复用 `src/chrome.rs`、`src/icon_asset.rs`、`src/theme.rs` 的定义。

## 测试与验收

纯逻辑用 `#[test]`，调度与窗口行为用 `#[gpui::test]`。测试名描述行为，例如 `blank_pages_never_release_the_sidebar`。修改决策应补回归用例，并确认故意破坏规则会使测试失败；当前没有覆盖率百分比门槛。

生命周期变更可在 PowerShell 复跑多个调度种子，结束后清理环境变量：

```powershell
$env:ITERATIONS = '50'
cargo test lifecycle_tests
Remove-Item Env:ITERATIONS
```

单个失败种子可用 `$env:SEED = '3'` 重现，测试后执行 `Remove-Item Env:SEED`。

Windows 测试前关闭 `aster.exe`，避免链接文件被占用。UI 改动须通过零警告检查；运行应用后执行 `powershell -File scripts/shot.ps1`，检查并提供 `.local/visual-checks/shot.png` 真机截图。

## 提交与 Pull Request

沿用 conventional 前缀加中文摘要，例如 `fix: 修正面板调宽边界`；常见前缀包括 `feat`、`fix`、`refactor`、`docs`、`test`、`polish`、`chore`、`ci`。PR 写清问题、行为变化和验证结果，关联相关 GitHub issue；界面改动附截图，并通过 CI。

## 依赖与本地配置

组件库修改落在 `vendor/gpui-component/`；升级时保持根包与 vendor 的 GPUI 版本一致，保留本地补丁。vendor 单测在 Git Bash 执行 `bash scripts/vendor-test.sh tooltip`，根 `cargo test` 不包含这些测试。

调试产物放 `.local/`；保留本地 `.nooa/` 与 `.claude/settings.local.json`，保持它们不入库。
