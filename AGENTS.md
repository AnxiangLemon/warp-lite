# Warp Lite

Warp Lite 是独立维护的 Windows 本地终端。保持应用和开发流程精简，保留终端、设置和 SQLite 会话恢复。

- `app/` 是 GUI 和终端入口，`crates/` 是终端、UI、持久化和测试库。
- `script/run-lite.ps1` 构建和启动应用。`-Release` 选择 `lite` 优化配置，`-BuildOnly` 只构建。
- `script/package-lite.ps1 -SystemShaderCompiler` 生成便携包，保留运行文件和许可证。替换已有便携包时保留 `data` 和 `backgrounds`。
- 提交前运行 `./script/format` 和 `./script/presubmit`。后者运行三组 `-D warnings` Clippy。按变更范围执行 Windows 回归。
- SQLite schema 在 `crates/persistence/schema.sql`，更新 schema 时同步 Diesel 声明。
- 缩短终端模型锁的持有时间，避免在已持有锁的路径中重复加锁。
- 本地 vendor 改动需要同步 `vendor/sources.json`，保留许可证和版权声明。
- 将本地数据、调试产物和便携包留在 Git 工作区之外或忽略目录中。
