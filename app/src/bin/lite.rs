#![cfg_attr(windows, windows_subsystem = "windows")]

use anyhow::Result;
use warp_core::AppId;
use warp_core::channel::{Channel, ChannelConfig, ChannelState, OzConfig, WarpServerConfig};

/// Local-only terminal build. Uses the real Warp terminal stack but points every
/// server-backed subsystem at loopback, so no login, cloud, or telemetry is used.
fn main() -> Result<()> {
    if std::env::args().any(|arg| arg == "--version") {
        println!("Warp Lite 0.1.0");
        return Ok(());
    }

    let state = ChannelState::new(
        Channel::Oss,
        ChannelConfig {
            app_id: AppId::new("dev", "warp", "WarpLite"),
            logfile_name: "warp-lite.log".into(),
            server_config: WarpServerConfig::local_only(),
            oz_config: OzConfig::local_only(),
            telemetry_config: None,
            crash_reporting_config: None,
            autoupdate_config: None,
            mcp_static_config: None,
        },
    );
    ChannelState::set(state);
    #[cfg(windows)]
    portable::use_data_directory_beside_executable();

    warp::run()
}

#[cfg(windows)]
mod portable {
    use std::fs;
    use std::path::{Path, PathBuf};

    use warp_core::channel::ChannelState;
    use warp_core::paths;

    /// Keeps sessions, settings and logs in a `data` folder next to `warp-lite.exe`.
    ///
    /// The first time a folder is used, the previous per-user data is copied in so existing tabs
    /// and settings carry over. Nothing is ever overwritten or deleted. If the folder is not
    /// writable, the per-user directories stay in use.
    pub(super) fn use_data_directory_beside_executable() {
        let Some(exe_dir) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
        else {
            return;
        };
        let mut root = exe_dir.join("data");
        if let Some(profile) = ChannelState::data_profile() {
            root = root.join("profiles").join(profile);
        }
        if let Err(err) = ensure_writable(&root) {
            // Logging isn't initialized yet.
            eprintln!(
                "Keeping data in the user profile; {} is not writable: {err}",
                root.display()
            );
            return;
        }

        let legacy = [
            (paths::config_local_dir(), "config"),
            (paths::state_dir(), "state"),
            (paths::data_dir(), "user"),
        ];
        let first_use = legacy.iter().all(|(_, name)| !root.join(name).exists());
        paths::set_portable_root(root.clone());
        if first_use {
            for (source, name) in legacy {
                copy_missing(&source, &root.join(name));
            }
        }
    }

    fn ensure_writable(root: &Path) -> std::io::Result<()> {
        fs::create_dir_all(root)?;
        let probe = root.join(".write-check");
        fs::write(&probe, b"")?;
        fs::remove_file(probe)
    }

    /// Recursively copies files from `source` into `target`, skipping logs and existing files.
    fn copy_missing(source: &Path, target: &PathBuf) {
        let Ok(entries) = fs::read_dir(source) else {
            return;
        };
        if fs::create_dir_all(target).is_err() {
            return;
        }
        for entry in entries.filter_map(Result::ok) {
            let from = entry.path();
            let to = target.join(entry.file_name());
            if entry.file_name() == paths::WARP_LOGS_DIR {
                continue;
            }
            if from.is_dir() {
                copy_missing(&from, &to);
            } else if !to.exists() {
                let _ = fs::copy(&from, &to);
            }
        }
    }
}

#[cfg(target_os = "macos")]
embed_plist::embed_info_plist_bytes!(r#"
    <?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
    <plist version="1.0">
    <dict>
    <key>CFBundleDevelopmentRegion</key><string>English</string>
    <key>CFBundleDisplayName</key><string>Warp Lite</string>
    <key>CFBundleExecutable</key><string>warp-lite</string>
    <key>CFBundleIdentifier</key><string>dev.warp.WarpLite</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>Warp Lite</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
    <key>NSHighResolutionCapable</key><true/>
    </dict>
    </plist>
"#.as_bytes());
