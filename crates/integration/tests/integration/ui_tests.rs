//! Tests that cover application UI interactions and not external integrations.
//!
//! If any of the following are true, a test DOES NOT belong here:
//! * It needs to run against every shell.
//! * It needs to run against a _specific_ shell or set of shells.

use super::integration_tests;

integration_tests! {
    #[cfg(target_os = "windows")]
    test_lite_chinese_settings,
    #[cfg(target_os = "windows")]
    test_lite_software_rendering,
    #[cfg(target_os = "windows")]
    test_lite_software_rendering_background,
    #[cfg(target_os = "windows")]
    test_lite_software_shader_pixels,
    #[cfg(target_os = "windows")]
    test_lite_multiterminal_stability,
    #[cfg(target_os = "windows")]
    test_lite_multiterminal_background_stability,
    #[cfg(target_os = "windows")]
    #[ignore = "Requires an installed WSL distribution"]
    test_lite_wsl_directory_search,
    #[cfg(target_os = "windows")]
    test_lite_close_confirmation,
    #[cfg(target_os = "windows")]
    test_lite_fixed_background,
    #[cfg(target_os = "windows")]
    test_lite_jpeg_background,
    #[cfg(target_os = "windows")]
    test_lite_missing_background,
    #[cfg(target_os = "windows")]
    test_lite_corrupt_background,
    #[cfg(target_os = "windows")]
    test_lite_oversized_background,
    #[cfg(target_os = "windows")]
    test_lite_terminal_management,
}
