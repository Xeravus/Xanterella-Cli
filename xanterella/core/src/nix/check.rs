use crate::{Events, EventsFailed, Xanterella, xanterella::CommandRunner};

impl<C: CommandRunner> Xanterella<C> {
    pub fn check_nix_flake(&mut self) -> Result<(), EventsFailed> {
        self.log_event(Events::RunCheckNix);

        eprintln!("Starte Check");
        if !self.debug {
            let dir = &self.load_config().config_directory;
            let cmd = self
                .execute("nix", &["flake", "check", "--impure", "--no-write-lock-file", "--no-update-lock-file"], dir)
                .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

            if !cmd.status.success() {
                return Err(EventsFailed::CheckNix(String::from_utf8_lossy(&cmd.stderr).to_string()));
            };
        };

        eprintln!("Beende Check");
        self.log_event(Events::OkCheckNix);
        Ok(())
    }
}

#[cfg(test)]
mod tests {

    use crate::{
        EventsFailed, Xanterella,
        test_helpers::{mock_err, mock_ok},
        xanterella::MockCommandRunner,
    };

    #[test]
    fn test_mock_check_nix_flake() {
        let mut mock = MockCommandRunner::new();

        mock.expect_run_cmd()
            .withf(|program, args, _dir| {
                program == "nix"
                    && args == ["flake", "check", "--impure", "--no-write-lock-file", "--no-update-lock-file"]
            })
            .times(1)
            .returning(|_, _, _| mock_ok(""));

        let mut xanterella = Xanterella::new(mock);
        let result = xanterella.check_nix_flake();
        assert!(result.is_ok());
    }

    #[test]
    fn failed_flake_check_preserves_nix_diagnostic() {
        let mut mock = MockCommandRunner::new();
        mock.expect_run_cmd().once().returning(|_, _, _| mock_err("lock file requires an update"));
        let result = Xanterella::new(mock).check_nix_flake();
        assert_eq!(result, Err(EventsFailed::CheckNix("lock file requires an update".into())));
    }

    #[test]
    fn debug_mode_skips_the_external_check() {
        let mut app = Xanterella::new(MockCommandRunner::new());
        app.set_debug(true);
        assert_eq!(app.check_nix_flake(), Ok(()));
    }
}
