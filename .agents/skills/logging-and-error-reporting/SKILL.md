---
name: logging-and-error-reporting
description: Choose local log levels, preserve typed error chains, and keep sensitive data out of Warp Lite diagnostics.
---

# Local logging and error reporting

Warp Lite writes diagnostics to a log file or stderr. Use `report_error!` at the point where an
error stops propagating. It logs at Error level for actionable failures and Warn level for
registered expected failures. Use `report_if_error!` when processing can continue after an error.

- Preserve the typed error chain with `anyhow::Context` when attaching a short description.
- Put incidental values in the optional `extra: { ... }` fields. Use `%value` for Display or
  `?value` for Debug.
- Use `ReportErrorLogMode::OncePerRun` for a repeated failure on a hot path.
- Use `log::warn!` for recoverable conditions, `log::info!` for lifecycle milestones, and
  `log::debug!` or `log::trace!` for detailed and high-frequency diagnostics.
- Keep credentials, command contents, and private user data out of logs. Use the `safe_*`
  macros when development and release builds need different context.
