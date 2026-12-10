use settings::SupportedPlatforms;
use settings::macros::define_settings_group;

define_settings_group!(CodeSettings, settings: [
    show_hidden_files: ShowHiddenFiles {
        type: bool,
        default: true,
        supported_platforms: SupportedPlatforms::ALL,
        surface: settings::SettingSurfaces::GUI,
        private: false,
        toml_path: "code.editor.show_hidden_files",
        description: "Whether hidden files (dotfiles) are included in file search.",
    },
]);
