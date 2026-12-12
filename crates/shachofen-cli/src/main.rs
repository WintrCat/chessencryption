fn command() -> clap::Command {
    clap::Command::new("shachofen")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Shachofen development build. Use legacy/cli.py for v0 encoding and decoding.")
        .arg_required_else_help(true)
}

fn main() {
    command().get_matches();
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn help_exits_successfully() {
        let help = command()
            .try_get_matches_from(["shachofen", "--help"])
            .unwrap_err();
        assert_eq!(help.kind(), ErrorKind::DisplayHelp);
        assert_eq!(help.exit_code(), 0);
    }
}
