use anyhow::Result;
use clap::Parser;
#[cfg(unix)]
use warp_cli::WorkerCommand;
use warp_core::AppId;
use warp_core::channel::{Channel, ChannelConfig, ChannelState};

#[derive(Debug, Default, Parser, Clone)]
#[command(name = "warp-integration")]
#[clap(args_conflicts_with_subcommands = true)]
pub struct Args {
    #[cfg(unix)]
    #[command(subcommand)]
    command: Option<WorkerCommand>,
}

pub fn main() -> Result<()> {
    ChannelState::set(ChannelState::new(
        Channel::Integration,
        ChannelConfig {
            app_id: AppId::new(
                "dev",
                "warp",
                if cfg!(target_os = "macos") {
                    "Warp-Integration"
                } else {
                    "WarpIntegration"
                },
            ),
            logfile_name: "warp_integration.log".into(),
        },
    ));

    let Args {
        #[cfg(unix)]
        command,
    } = Args::parse();

    #[cfg(unix)]
    if let Some(WorkerCommand::TerminalServer(args)) = command {
        // The terminal server installs its own logger before starting its event loop.
        warp::terminal::local_tty::server::run_terminal_server(&args);
        return Ok(());
    }

    warp::run()
}
