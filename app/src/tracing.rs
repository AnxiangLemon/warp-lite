use tracing::subscriber;

pub fn init() -> anyhow::Result<Initialization> {
    {
        install_no_subscriber()?;
        Ok(Initialization::default())
    }
}

pub fn start_auth_refresh(
    client: std::sync::Arc<dyn warp_managed_secrets::client::ManagedSecretsClient>,
    ctx: &mut warpui::AppContext,
) {
    let _ = (client, ctx);
}

fn install_no_subscriber() -> anyhow::Result<()> {
    // Configure the global tracing subscriber to not care about any spans or
    // events.
    //
    // This is done so that we prevent the `tracing` crate from writing out log
    // lines for spans and trace events.
    subscriber::set_global_default(subscriber::NoSubscriber::new())?;
    Ok(())
}

#[derive(Default)]
pub struct Initialization {
    initialization_warning: Option<anyhow::Error>,
}

impl Initialization {
    pub fn log_initialization_warning(&mut self) {
        if let Some(err) = self.initialization_warning.take() {
            log::warn!("Failed to initialize cloud-agent OpenTelemetry exporting: {err:#}");
        }
    }

    pub(crate) fn shutdown(&mut self) {}
}

impl Drop for Initialization {
    fn drop(&mut self) {
        self.shutdown();
    }
}
