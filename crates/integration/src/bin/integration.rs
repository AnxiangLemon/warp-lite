use std::collections::HashMap;
use std::env;

use anyhow::Result;
use clap::Parser;
use integration::Builder;
#[cfg(target_os = "windows")]
use integration::test::*;
#[cfg(unix)]
use warp_cli::WorkerCommand;
use warp_core::AppId;
use warp_core::channel::{Channel, ChannelConfig, ChannelState};

/// The Warp integration test runner.
#[derive(Debug, Default, Parser, Clone)]
#[command(name = "warp-integration-test")]
#[clap(args_conflicts_with_subcommands = true)]
pub struct Args {
    #[cfg(unix)]
    #[command(subcommand)]
    command: Option<WorkerCommand>,

    /// Integration test name.
    #[arg(value_name = "INTEGRATION_TEST_NAME", required = true)]
    // This is an Option<String> because it's not set if a subcommand is requested.
    integration_test_name: Option<String>,
}

pub fn main() -> Result<()> {
    let application_name = if cfg!(target_os = "windows") && warp::features::IS_LITE_BUILD {
        let run_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        format!("WarpIntegrationLiteSmoke-{}-{run_id}", std::process::id())
    } else if cfg!(target_os = "macos") {
        "Warp-Integration".to_owned()
    } else {
        "WarpIntegration".to_owned()
    };
    ChannelState::set(ChannelState::new(
        Channel::Integration,
        ChannelConfig {
            app_id: AppId::new("dev", "warp", application_name),
            logfile_name: "warp_integration.log".into(),
        },
    ));

    let args = Args::parse();

    #[cfg(unix)]
    if let Some(WorkerCommand::TerminalServer(args)) = &args.command {
        // The terminal server installs its own logger before starting its event loop.
        warp::terminal::local_tty::server::run_terminal_server(args);
        return Ok(());
    }

    let tests = register_tests();
    let test_name = args
        .integration_test_name
        .as_deref()
        .expect("Integration test name is required");

    if (!warp::features::IS_LITE_BUILD || !cfg!(target_os = "windows"))
        && matches!(
            test_name,
            "test_lite_terminal_smoke"
                | "test_lite_terminal_management"
                | "test_lite_chinese_settings"
                | "test_lite_software_rendering"
                | "test_lite_software_rendering_background"
                | "test_lite_software_shader_pixels"
                | "test_lite_multiterminal_stability"
                | "test_lite_multiterminal_background_stability"
                | "test_lite_wsl_directory_search"
                | "test_lite_close_confirmation"
                | "test_lite_fixed_background"
                | "test_lite_jpeg_background"
                | "test_lite_missing_background"
                | "test_lite_corrupt_background"
                | "test_lite_oversized_background"
                | "test_lite_restore_saved_tabs"
        )
    {
        println!("Skipping Windows Lite integration test on this build: {test_name}");
        return Ok(());
    }

    if cfg!(target_os = "windows") && warp::features::IS_LITE_BUILD {
        let app_name = ChannelState::app_id().application_name().to_owned();
        for directory in [
            warp_core::paths::state_dir(),
            warp_core::paths::config_local_dir(),
        ] {
            assert!(
                directory
                    .components()
                    .any(|component| component.as_os_str() == std::ffi::OsStr::new(&app_name)),
                "Lite test data must stay in its dedicated application namespace: {directory:?}"
            );
            println!("Lite integration data directory: {}", directory.display());
        }
    }

    println!("Running integration test: {test_name}");
    let Some(builder) = tests.get(test_name).map(|func| func()) else {
        panic!("test not found for args: {:#?}", env::args());
    };
    #[cfg_attr(not(unix), allow(unused_variables))]
    let driver = builder.build(test_name, true);

    // Before actually running the test, make sure we won't accidentally stop
    // on any of the real user's configuration or rcfiles.
    cfg_if::cfg_if! {
        if #[cfg(unix)] {
            let home =
                std::env::var("HOME").expect("Should have a value for the HOME environment variable");
            let original_home = std::env::var("ORIGINAL_HOME").expect(
                "Integration test binary should have set an ORIGINAL_HOME environment variable",
            );
            assert_ne!(home, original_home, "HOME should not be the same as ORIGINAL_HOME!");
        } else if #[cfg(target_os = "windows")] {
            if !warp::features::IS_LITE_BUILD {
                unimplemented!("Need to add support for hermetic integration tests for the current platform!");
            }
        } else {
            unimplemented!("Need to add support for hermetic integration tests for the current platform!");
        }
    }

    #[cfg_attr(not(unix), allow(unreachable_code))]
    warp::run_integration_test(driver)
}

/// Type of a function that produces an integration test builder.
type BoxedBuilderFn = Box<dyn Fn() -> Builder>;

fn register_tests() -> HashMap<&'static str, BoxedBuilderFn> {
    #[cfg(target_os = "windows")]
    {
        HashMap::from([
            (
                "test_lite_terminal_smoke",
                Box::new(test_lite_terminal_smoke) as BoxedBuilderFn,
            ),
            (
                "test_lite_terminal_management",
                Box::new(test_lite_terminal_management) as BoxedBuilderFn,
            ),
            (
                "test_lite_chinese_settings",
                Box::new(test_lite_chinese_settings) as BoxedBuilderFn,
            ),
            (
                "test_lite_software_rendering",
                Box::new(test_lite_software_rendering) as BoxedBuilderFn,
            ),
            (
                "test_lite_software_shader_pixels",
                Box::new(test_lite_software_shader_pixels) as BoxedBuilderFn,
            ),
            (
                "test_lite_software_rendering_background",
                Box::new(test_lite_software_rendering_background) as BoxedBuilderFn,
            ),
            (
                "test_lite_multiterminal_stability",
                Box::new(test_lite_multiterminal_stability) as BoxedBuilderFn,
            ),
            (
                "test_lite_multiterminal_background_stability",
                Box::new(test_lite_multiterminal_background_stability) as BoxedBuilderFn,
            ),
            (
                "test_lite_wsl_directory_search",
                Box::new(test_lite_wsl_directory_search) as BoxedBuilderFn,
            ),
            (
                "test_lite_close_confirmation",
                Box::new(test_lite_close_confirmation) as BoxedBuilderFn,
            ),
            (
                "test_lite_fixed_background",
                Box::new(test_lite_fixed_background) as BoxedBuilderFn,
            ),
            (
                "test_lite_jpeg_background",
                Box::new(test_lite_jpeg_background) as BoxedBuilderFn,
            ),
            (
                "test_lite_missing_background",
                Box::new(test_lite_missing_background) as BoxedBuilderFn,
            ),
            (
                "test_lite_corrupt_background",
                Box::new(test_lite_corrupt_background) as BoxedBuilderFn,
            ),
            (
                "test_lite_oversized_background",
                Box::new(test_lite_oversized_background) as BoxedBuilderFn,
            ),
            (
                "test_lite_restore_saved_tabs",
                Box::new(test_lite_restore_saved_tabs) as BoxedBuilderFn,
            ),
        ])
    }
    #[cfg(not(target_os = "windows"))]
    {
        HashMap::new()
    }
}
