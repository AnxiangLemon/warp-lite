use anyhow::Result;
use lazy_static::lazy_static;
use regex::Regex;
use settings::macros::{maybe_define_setting, register_local_setting};
use settings::{ChangeEventReason, Setting, SupportedPlatforms};
use warpui::{AppContext, Entity, ModelContext, SingletonEntity};

// Cannot directly use Vec<Regex> here b/c Regex doesn't impl Eq, Serialize, and Deserialize.
maybe_define_setting!(AddedSubshellCommands, group: WarpifySettings, {
    type: Vec<String>,
    default: Vec::new(),
    supported_platforms: SupportedPlatforms::ALL,
    surface: settings::SettingSurfaces::GUI,
    private: false,
    toml_path: "warpify.subshells.added_subshell_commands",
    description: "Additional regex patterns for commands that should be recognized as subshells.",
});

maybe_define_setting!(SubshellCommandsDenylist, group: WarpifySettings, {
    type: Vec<String>,
    default: Vec::new(),
    supported_platforms: SupportedPlatforms::ALL,
    surface: settings::SettingSurfaces::GUI,
    private: false,
    toml_path: "warpify.subshells.subshell_commands_denylist",
    description: "Commands that should not trigger the subshell warpification prompt.",
});

maybe_define_setting!(SshHostsDenylist, group: WarpifySettings, {
    type: Vec<String>,
    default: Vec::new(),
    supported_platforms: SupportedPlatforms::ALL,
    surface: settings::SettingSurfaces::GUI,
    private: false,
    toml_path: "warpify.ssh.ssh_hosts_denylist",
    description: "SSH hosts that should not trigger the warpification prompt.",
});

maybe_define_setting!(EnableSshWarpification, group: WarpifySettings, {
    type: bool,
    default: true,
    supported_platforms: SupportedPlatforms::ALL,
    surface: settings::SettingSurfaces::GUI,
    private: false,
    toml_path: "warpify.ssh.enable_ssh_warpification",
    description: "Whether to enable Warp features in SSH sessions.",
});

/// Normally we use the define_settings_group! macro for singleton models of settings like this.
/// However, this model needs to do some extra processing on the added_subshell_commands and store
/// an enriched representation in parsed_added_subshell_commands.
pub struct WarpifySettings {
    /// A list of regexes that users can add to define new subshell-compatible commands. This
    /// represents the raw, serialized value. Therefore, it is Vec<String>.
    pub added_subshell_commands: AddedSubshellCommands,
    /// This is added_subshell_commands compiled to actual executable Regex. This is a Result as we
    /// cannot guarantee the values are valid regex. Even if we prevent them in the UI from entering
    /// invalid regex, it's possible that the serialized value in user-defaults is invalid. This
    /// needs to be kept up-to-date as added_subshell_commands changes. See the Self::register
    /// method for how this is done.
    pub parsed_added_subshell_commands: Vec<Result<Regex, regex::Error>>,
    /// A list of commands that we shouldn't attempt to warpify. These can be added either b/c the
    /// "don't ask again" button was clicked in the trigger banner, or it was added explicitly on
    /// the Warpify settings page. This represents the raw, serialized value.
    pub subshell_command_denylist: SubshellCommandsDenylist,
    /// This is subshell_command_denylist compiled to actual executable Regex. This is a Result as we
    /// cannot guarantee the values are valid regex. Even if we prevent them in the UI from entering
    /// invalid regex, it's possible that the serialized value in user-defaults is invalid. This
    /// needs to be kept up-to-date as subshell_command_denylist changes. See the Self::register
    /// method for how this is done.
    pub parsed_subshell_command_denylist: Vec<Result<Regex, regex::Error>>,

    /// A list of hosts that we shouldn't attempt to warpify. This supports regex.
    /// These can be added either b/c the "don't ask again" button was clicked in the trigger banner,
    /// or it was added explicitly on the Warpify settings page.
    /// While this could live in the `SshSettings` group, the custom processing shared with the other
    /// subshell logic better justifies it living in the `WarpifySettings` group.
    pub ssh_hosts_denylist: SshHostsDenylist,
    /// This is ssh_hosts_denylist compiled to actual executable Regex. This is a Result as we
    /// cannot guarantee the values are valid regex. Even if we prevent them in the UI from entering
    /// invalid regex, it's possible that the serialized value in user-defaults is invalid. This
    /// needs to be kept up-to-date as ssh_hosts_denylist changes. See the Self::register
    /// method for how this is done.
    pub parsed_ssh_hosts_denylist: Vec<Result<Regex, regex::Error>>,

    /// This setting controls whether we should ever warpify ssh sessions.
    pub enable_ssh_warpification: EnableSshWarpification,
}

#[cfg(windows)]
lazy_static! {
    /// Matches `wsl` commands which is for Windows Subsystem for Linux. Calling this can open
    /// interactive shells into Linux VMs.
    pub static ref WSL_SUBSHELL_REGEX: Regex = Regex::new(r"^wsl(\.exe)?($|\s)").expect("wsl regex must compile");
    /// We filter out `wsl` commands that are not for opening interactive shells.
    pub static ref WSL_IGNORE_REGEX: Regex = Regex::new(r" --(default-user|enable-wsl1|export|help|import|import-in-place|inbox|install|list|mount|no-distribution|no-launch|set-default|shutdown|status|terminate|uninstall|unmount|unregister|update|version|web-download)").expect("wsl ignore regex invalid");
}

lazy_static! {
    pub static ref POETRY_SUBSHELL_COMMAND_REGEX: Regex  = Regex::new(r"^poetry\s+shell").expect("Poetry subshell regex invalid");
    pub static ref PIPENV_SUBSHELL_COMMAND_REGEX: Regex  = Regex::new(r"^pipenv\s+shell").expect("pipenv subshell regex invalid");

    /// These are known compatible subshell commands
    static ref SUBSHELL_COMMAND_REGEXES: Vec<Regex> = vec![
        // Matches "bash", "/bin/bash", any "./any/path/to/bash", plus the zsh/fish equivalents
        Regex::new(r"^/?([\w\.-]+/)*(bash|zsh|fish)$").expect("Direct shell regex invalid"),

        // Matches "docker/podman run [whatever args] bash", plus zsh/fish equivalents.
        // Optionally allows single or double quotes around the shell name.
        Regex::new(r#"^(docker|podman)\s+run\s+.*?['"]?(bash|zsh|fish)['"]?$"#).expect("docker/podman run regex invalid"),

        // Matches "docker/podman exec [whatever args] bash", plus zsh/fish equivalents.
        // Optionally allows single or double quotes around the shell name.
        Regex::new(r#"^(docker|podman)\s+exec\s+.*?['"]?(bash|zsh|fish)['"]?$"#).expect("docker/podman exec regex invalid"),

        // Matches commands that spawn a poetry subshell.
        POETRY_SUBSHELL_COMMAND_REGEX.clone(),

        // Matches commands that spawn a pipenv subshell.
        PIPENV_SUBSHELL_COMMAND_REGEX.clone(),

        // https://github.com/warpdotdev/Warp/issues/2736
        Regex::new(r"^aws-vault\s+exec\b").expect("aws-vault regex invalid"),

        // https://flox.dev/docs/reference/command-reference/flox-activate/
        // https://github.com/flox/flox/issues/2784
        Regex::new(r"^flox\s+(-\S+\s+)*activate\b").expect("flox activate regex invalid"),
    ];
}

/// There are two impl blocks for SubshellSettings. This block is an inlined version of the
/// define_settings_group! macro, which is the basic template for user-defaults-backed settings.
/// I have separated this stuff from the other impl block, which contains the subshell-specific
/// logic, because this is basically boilerplate.
impl WarpifySettings {
    fn new_from_storage(ctx: &mut ModelContext<Self>) -> Self {
        let added_subshell_commands = AddedSubshellCommands::new_from_storage(ctx);
        let subshell_command_denylist = SubshellCommandsDenylist::new_from_storage(ctx);
        let ssh_hosts_denylist = SshHostsDenylist::new_from_storage(ctx);
        Self {
            parsed_added_subshell_commands: Self::parse_added_subshell_commands(
                &added_subshell_commands,
            ),
            added_subshell_commands,
            parsed_subshell_command_denylist: Self::parse_subshell_command_denylist(
                &subshell_command_denylist,
            ),
            subshell_command_denylist,
            parsed_ssh_hosts_denylist: Self::parse_ssh_hosts_denylist(&ssh_hosts_denylist),
            ssh_hosts_denylist,
            enable_ssh_warpification: EnableSshWarpification::new_from_storage(ctx),
        }
    }

    /// This is different from the typical register method, as it also ensures
    /// that our parsed regexes stay in sync with the underlying data by
    /// subscribing to the model's change events at the app level.
    pub fn register(ctx: &mut AppContext) {
        let handle = ctx.add_singleton_model(Self::new_from_storage);
        ctx.subscribe_to_model(&handle, |settings, event, ctx| {
            settings.update(ctx, |me, _| match event {
                WarpifySettingsChangedEvent::AddedSubshellCommands { .. } => {
                    me.parsed_added_subshell_commands =
                        Self::parse_added_subshell_commands(&me.added_subshell_commands)
                }
                WarpifySettingsChangedEvent::SubshellCommandsDenylist { .. } => {
                    me.parsed_subshell_command_denylist =
                        Self::parse_subshell_command_denylist(&me.subshell_command_denylist)
                }
                WarpifySettingsChangedEvent::SshHostsDenylist { .. } => {
                    me.parsed_ssh_hosts_denylist =
                        Self::parse_ssh_hosts_denylist(&me.ssh_hosts_denylist)
                }
                WarpifySettingsChangedEvent::EnableSshWarpification { .. } => {}
            });
        });

        register_local_setting!(
            WarpifySettings,
            added_subshell_commands,
            AddedSubshellCommands,
            handle.clone(),
            ctx
        );

        register_local_setting!(
            WarpifySettings,
            subshell_command_denylist,
            SubshellCommandsDenylist,
            handle.clone(),
            ctx
        );

        register_local_setting!(
            WarpifySettings,
            enable_ssh_warpification,
            EnableSshWarpification,
            handle.clone(),
            ctx
        );

        register_local_setting!(
            WarpifySettings,
            ssh_hosts_denylist,
            SshHostsDenylist,
            handle,
            ctx
        );
    }
}

/// This is also something that would normally be generated by
/// define_settings_group!(WarpifySettings). Since we didn't use that macro we define it manually
/// here. It's the event emitted by the setter methods when a setting value changes.
pub enum WarpifySettingsChangedEvent {
    AddedSubshellCommands {
        change_event_reason: ChangeEventReason,
    },
    SubshellCommandsDenylist {
        change_event_reason: ChangeEventReason,
    },
    SshHostsDenylist {
        change_event_reason: ChangeEventReason,
    },
    EnableSshWarpification {
        change_event_reason: ChangeEventReason,
    },
}

impl Entity for WarpifySettings {
    type Event = WarpifySettingsChangedEvent;
}

impl SingletonEntity for WarpifySettings {}

/// This is the other impl block for this model. This one contains the actual subshell-specific
/// logic.
impl WarpifySettings {
    fn parse_added_subshell_commands(
        added_subshell_commands: &AddedSubshellCommands,
    ) -> Vec<Result<Regex, regex::Error>> {
        added_subshell_commands
            .iter()
            .map(|user_pattern| Regex::new(user_pattern))
            .collect()
    }

    fn parse_subshell_command_denylist(
        subshell_command_denylist: &SubshellCommandsDenylist,
    ) -> Vec<Result<Regex, regex::Error>> {
        subshell_command_denylist
            .iter()
            .map(|user_pattern| Regex::new(user_pattern))
            .collect()
    }

    fn parse_ssh_hosts_denylist(
        ssh_hosts_denylist: &SshHostsDenylist,
    ) -> Vec<Result<Regex, regex::Error>> {
        ssh_hosts_denylist
            .iter()
            .map(|user_pattern| Regex::new(user_pattern))
            .collect()
    }

    /// The user has indicated that they don't want to be asked to bootstrap a subshell for this
    /// command, so save it in user-defaults.
    pub fn denylist_subshell_command(
        &mut self,
        command_to_denylist: &str,
        ctx: &mut ModelContext<Self>,
    ) {
        let mut new_denylist = self.subshell_command_denylist.to_vec();
        new_denylist.push(command_to_denylist.trim().to_owned());
        self.subshell_command_denylist
            .set_value(new_denylist, ctx)
            .expect("subshell_command_denylist failed to serialize");

        ctx.notify();
    }

    /// The user has indicated that they don't want to be asked to bootstrap an ssh session
    /// for this host, so save it in user-defaults.
    pub fn denylist_ssh_host(&mut self, host_to_denylist: &str, ctx: &mut ModelContext<Self>) {
        let mut new_denylist = self.ssh_hosts_denylist.to_vec();
        new_denylist.push(host_to_denylist.trim().to_owned());
        self.ssh_hosts_denylist
            .set_value(new_denylist, ctx)
            .expect("ssh_hosts_denylist failed to serialize");

        ctx.notify();
    }

    /// Check if the user has asked us to remember a command and avoid asking to warpify a subshell.
    pub fn is_denylisted_subshell_command(&self, command: &str) -> bool {
        let command = command.trim();
        self.parsed_subshell_command_denylist
            .iter()
            .flatten()
            .any(|command_regex| command_regex.is_match(command))
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
