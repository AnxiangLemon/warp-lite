use itertools::Itertools;
use warp_util::path::ShellFamily;

use super::shell::ShellType;

pub(crate) fn serialize_variables_for_shell<'a>(
    variables: impl IntoIterator<Item = (&'a str, &'a str)>,
    shell_type: ShellType,
) -> String {
    let shell_family = ShellFamily::from(shell_type);
    variables
        .into_iter()
        .map(|(name, value)| {
            let name = shell_family.escape(name);
            match shell_type {
                ShellType::Fish => format!("set -x {name} {};", shell_family.escape(value)),
                ShellType::Bash | ShellType::Zsh => {
                    format!("{name}={}", shell_family.escape(value))
                }
                ShellType::PowerShell => format!("$env:{name} = '{}';", value.replace('\'', "''")),
            }
        })
        .join(" ")
}
