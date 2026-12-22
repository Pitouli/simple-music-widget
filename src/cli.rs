//! Command line: a few options for whoever installs the widget, not for its user.

#[derive(Debug, PartialEq)]
pub enum Command {
    Run(RunOptions),
    /// Close the running widget.
    Quit,
    /// Close the running widget and remove it from the automatic start.
    Uninstall,
}

#[derive(Debug, Default, PartialEq)]
pub struct RunOptions {
    /// Changes the "always on top" setting.
    pub always_on_top: Option<bool>,
    /// Internal: relaunched because Explorer restarted and took the window down.
    pub relaunched: bool,
}

pub const RELAUNCHED: &str = "--relaunched";

/// The French names are those of the first version, kept for existing shortcuts and scripts.
pub fn parse(args: impl IntoIterator<Item = String>) -> Command {
    let mut options = RunOptions::default();
    for arg in args {
        match arg.as_str() {
            "--quit" | "--quitter" => return Command::Quit,
            "--uninstall" | "--desinstaller" => return Command::Uninstall,
            "--always-on-top" | "--topmost" | "--premier-plan" => options.always_on_top = Some(true),
            "--desktop" | "--colle-au-bureau" | "--collé-au-bureau" => options.always_on_top = Some(false),
            RELAUNCHED => options.relaunched = true,
            _ => {}
        }
    }
    Command::Run(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_all(args: &[&str]) -> Command {
        parse(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn no_argument_runs_the_widget() {
        assert_eq!(parse_all(&[]), Command::Run(RunOptions::default()));
    }

    #[test]
    fn french_names_of_the_first_version_still_work() {
        assert_eq!(parse_all(&["--quitter"]), parse_all(&["--quit"]));
        assert_eq!(parse_all(&["--desinstaller"]), Command::Uninstall);
        assert_eq!(parse_all(&["--premier-plan"]), parse_all(&["--always-on-top"]));
        assert_eq!(parse_all(&["--colle-au-bureau"]), parse_all(&["--desktop"]));
    }

    #[test]
    fn options_can_be_combined() {
        let expected = RunOptions { always_on_top: Some(true), relaunched: true };
        assert_eq!(parse_all(&["--relaunched", "--always-on-top", "--unknown"]), Command::Run(expected));
    }
}
