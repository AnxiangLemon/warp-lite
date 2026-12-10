# Warp Lite

Warp Lite 是面向 Windows 的本地终端，基于 [Warp](https://github.com/warpdotdev/warp) 的开源客户端独立维护。

- 使用本机安装的 PowerShell、CMD、Git Bash 和 WSL。
- 支持标签分组、固定标签、分屏、历史输出和会话恢复。
- 支持中文设置、主题、字体、自定义快捷键和背景图，以及 GPU 与 CPU 软件渲染。

## 使用

将 Windows x64 发布包完整解压后，运行 `warp-lite.exe`。当前版本使用 `terminal.sqlite3` 保存会话和终端历史，首次启动会建立新的数据库。

背景图放到程序旁的 `backgrounds` 文件夹，命名为 `background.png`、`background.jpg` 或 `background.jpeg`，重启后加载。单张文件上限为 8 MiB、边长上限为 4096 像素。在“设置 → 外观 → 图形渲染”可选择渲染设备、图形后端和帧率上限。

## 构建与打包

在 Windows x64 开发机运行以下命令。仓库固定使用 Rust 1.92.0，初始化脚本按需安装 MSVC、Windows SDK、CMake、Protobuf 和 LLVM。

```powershell
.\script\windows\bootstrap.ps1
.\script\run-lite.ps1
```

生成分发包：

```powershell
cargo install cargo-about --version 0.8.4 --locked
python script/generate-third-party-licenses.py resources/THIRD_PARTY_LICENSES.txt
.\script\package-lite.ps1 -SystemShaderCompiler
```

分发目录为 `dist\Warp Lite`，包含程序、运行依赖、shell 集成脚本和许可证。构建与测试命令见 [开发说明](docs/development.md)，反馈方式见 [贡献指南](CONTRIBUTING.md)。

## 来源与许可

保留原作者与第三方版权声明。应用沿用 [AGPL v3](LICENSE-AGPL)，`warpui` 和 `warpui_core` 沿用 [MIT](LICENSE-MIT)。本地第三方源码的许可、固定上游 commit 及文件 SHA256 见 [依赖来源清单](vendor/sources.json)。维护方式见 [源码依赖说明](docs/independence.md)。
