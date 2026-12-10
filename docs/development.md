# Warp Lite 开发说明

## 本地构建

在 Windows x64 使用仓库固定的 Rust、MSVC 和 Windows SDK。通过 `script/windows/bootstrap.ps1` 安装缺少的工具。

```powershell
.\script\run-lite.ps1
.\script\run-lite.ps1 -Release -BuildOnly
cargo check -p warp --bin warp-lite --locked
```

`warp-lite` 是应用入口，`warp_lite` 默认启用。Git Bash 可使用 `./script/run-lite --release`。优化构建使用 `lite` profile，输出在 `target/lite/`。

## 会话与数据

程序目录可写时，终端会话和历史存入 `data/state/terminal.sqlite3`。程序目录不可写时使用用户状态目录。
`WARP_DATA_PROFILE` 使用独立目录。名称接受 1 到 64 个 ASCII 字母、数字、下划线或连字符。

## 验证

```powershell
python .\script\verify-local-sources.py
.\script\verify-lite-dependencies.ps1
cargo clippy --workspace --exclude warp_completer --all-targets --tests --locked -- -D warnings
cargo clippy -p warp --all-targets --tests --locked -- -D warnings
cargo clippy -p warp_completer --all-targets --tests --locked -- -D warnings
cargo test -p warp --lib --locked lite_
cargo build -p integration --bin integration --no-default-features --features warp_lite --locked
$env:WARPUI_USE_REAL_DISPLAY_IN_INTEGRATION_TESTS = '1'
.\target\debug\integration.exe test_lite_terminal_smoke
.\target\debug\integration.exe test_lite_terminal_management
.\target\debug\integration.exe test_lite_close_confirmation
Remove-Item Env:WARPUI_USE_REAL_DISPLAY_IN_INTEGRATION_TESTS
```

真实 GUI 测试使用独立的测试应用标识和数据目录。`test_lite_restore_saved_tabs` 使用 `WARP_LITE_RESTORE_DATABASE` 指定含已保存标签页的测试数据库，使用 `WARP_LITE_RESTORE_DIRECTORY` 指定数据库中保存的工作目录。

提交前在 Git Bash 运行 `./script/format` 和 `./script/format --check`。其他检查见 `script/presubmit`。性能排查可以使用 `script/measure-lite-memory.ps1` 采样进程内存，或设置 `RUST_LOG=info,warp::startup=debug,warpui::startup=debug` 记录启动阶段。

## 打包

```powershell
python .\script\generate-third-party-licenses.py resources/THIRD_PARTY_LICENSES.txt
.\script\package-lite.ps1 -SystemShaderCompiler
```

`dist\Warp Lite` 用于分发。提交代码时排除 `dist/`、构建输出和本地数据。源码与许可证维护说明见 [本地依赖](independence.md)。
