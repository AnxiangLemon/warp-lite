//! Tests that need to run against every supported shell.
//!
//! Add a test to this module if any of the following are true:
//! * It needs to run against every shell.
//! * It needs to run against a _specific_ shell or set of shells.
//!
//! When adding a test to this module, please add a brief comment indicating
//! why it belongs here.

use super::integration_tests;

integration_tests! {
    // Windows Lite uses the native PowerShell bootstrap and isolated test application data.
    #[cfg(target_os = "windows")]
    test_lite_terminal_smoke,
    #[cfg(target_os = "windows")]
    #[ignore = "Requires a completed first-stage Lite smoke database and its project directory"]
    test_lite_restore_saved_tabs,
}
