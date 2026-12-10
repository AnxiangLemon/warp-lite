# Warp Lite

Warp Lite 是独立维护的 Windows 本地终端。支持 PowerShell、CMD、Git Bash 和 WSL，以及标签分组、分屏、会话恢复、中文设置和自定义快捷键。

## 使用

完整解压 Windows x64 便携包后运行 `warp-lite.exe`。`Ctrl+,` 打开设置。程序目录可写时，终端会话和历史保存在 `data/state/terminal.sqlite3`，否则使用用户状态目录。更新便携版时保留程序旁的 `data` 和自定义 `backgrounds` 目录。

将背景图放入程序旁的 `backgrounds` 目录，文件名使用 `background.png`、`background.jpg` 或 `background.jpeg`，单张不超过 8 MiB，边长不超过 4096 像素。重启后生效。

## 构建与打包

Windows x64 开发机使用 Git for Windows、Python 和仓库固定的 Rust 工具链。初始化脚本安装所需的本地构建工具。

```powershell
./script/bootstrap.ps1
./script/run-lite.ps1
```

生成 Windows x64 便携包。

```powershell
cargo install cargo-about --version 0.8.4 --locked
python script/generate-third-party-licenses.py target/lite/resources/THIRD_PARTY_LICENSES.txt
./script/package-lite.ps1 -SystemShaderCompiler
```

默认输出为 `dist\Warp Lite`。`target` 存放可重新生成的构建产物。

## 验证

在 Git Bash 运行 `./script/format` 和 `./script/presubmit`。后者检查格式及三组严格 Clippy。Windows 依赖和持久化回归可在 PowerShell 中运行。

```powershell
python script/verify-local-sources.py
./script/verify-lite-dependencies.ps1
cargo test --locked -p warp --lib persistence::sqlite
cargo build --locked -p integration --bin integration --no-default-features --features warp_lite
$env:WARPUI_USE_REAL_DISPLAY_IN_INTEGRATION_TESTS = '1'
./target/debug/integration.exe test_lite_terminal_smoke
./target/debug/integration.exe test_lite_terminal_management
Remove-Item Env:WARPUI_USE_REAL_DISPLAY_IN_INTEGRATION_TESTS
```

会话恢复用例 `test_lite_restore_saved_tabs` 需要通过 `WARP_LITE_RESTORE_DATABASE` 提供测试数据库，并通过 `WARP_LITE_RESTORE_DIRECTORY` 提供其中记录的工作目录。

## 许可证与反馈

应用源自 Warp 开源客户端，沿用 [AGPL v3](LICENSE-AGPL)，`warpui` 和 `warpui_core` 沿用 [MIT](LICENSE-MIT)。本地依赖的许可证、版本和文件哈希记录在 [来源清单](vendor/sources.json)。

反馈问题时请提供版本、Windows 版本、shell 和复现步骤。安全问题使用 [私有报告渠道](SECURITY.md)。
