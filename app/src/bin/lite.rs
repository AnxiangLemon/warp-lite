#![cfg_attr(windows, windows_subsystem = "windows")]

use anyhow::Result;
use warp_core::AppId;
use warp_core::channel::{Channel, ChannelConfig, ChannelState};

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
    use std::path::Path;

    use warp_core::channel::ChannelState;
    use warp_core::paths;

    /// Keeps sessions, settings and logs in a `data` folder next to `warp-lite.exe`.
    ///
    /// Falls back to user profile storage if the folder is not writable.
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

        paths::set_portable_root(root);
    }

    fn ensure_writable(root: &Path) -> std::io::Result<()> {
        fs::create_dir_all(root)?;
        let probe = root.join(".write-check");
        fs::write(&probe, b"")?;
        fs::remove_file(probe)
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
