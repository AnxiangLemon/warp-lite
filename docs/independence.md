# 本地源码依赖

Warp Lite 独立维护 Windows 终端。原仓库与第三方许可证保存在源码树和 Windows 包中。

必要的 Git 源码依赖固定在 `vendor/upstream/`，Cargo 通过本地 path 引用。各包的原始仓库、commit、许可证、本地改动及文件 SHA256 记录在 [来源清单](../vendor/sources.json)。crates.io 依赖由 `Cargo.lock` 锁定。

```powershell
python .\script\verify-local-sources.py
.\script\verify-lite-dependencies.ps1
```

修改本地 vendor 时，保留原许可证和版权声明，更新对应条目的 `local_changes` 和文件 SHA256。仓库检查使用 `verify-local-sources.py --ledger-only` 校验声明和跟踪文件。Windows 构建与真实显示测试见 [开发说明](development.md)。
