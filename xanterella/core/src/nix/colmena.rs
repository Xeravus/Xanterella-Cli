use std::path::Path;

use crate::{Events, EventsFailed, Xanterella, xanterella::CommandRunner};

impl<C: CommandRunner> Xanterella<C> {
    pub fn colmena_apply<T: AsRef<str>, P: AsRef<Path>>(&mut self, hosts: &[T], dir: P) -> Result<(), EventsFailed> {
        self.log_event(Events::RunColmenaApply);

        let dir = dir.as_ref().to_str().unwrap();

        if !self.debug {
            if !hosts.is_empty() {
                let host_string: Vec<&str> = hosts.iter().map(|s| s.as_ref()).collect();

                let host_string = host_string.join(",");

                let colmena = self
                    .execute("colmena", &["apply", "--on", &host_string], dir)
                    .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

                if !colmena.status.success() {
                    return Err(EventsFailed::ColmenaApply(String::from_utf8_lossy(&colmena.stderr).to_string()));
                }
            } else {
                let colmena =
                    self.execute("colmena", &["apply"], dir).map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

                if !colmena.status.success() {
                    return Err(EventsFailed::ColmenaApply(String::from_utf8_lossy(&colmena.stderr).to_string()));
                };
            }
        }

        self.log_event(Events::OkColmenaApply);

        Ok(())
    }
}

#[cfg(test)]

mod tests {

    use crate::{
        test_helpers::{mock_app, mock_ok},
        xanterella::MockCommandRunner,
    };

    #[test]

    fn test_mock_colmena_apply_no_hosts() {
        let mut mock = MockCommandRunner::new();

        mock.expect_run_cmd()
            .withf(|program, args, dir| dir == "generated/flake" && program == "colmena" && args == ["apply"])
            .times(1)
            .returning(|_, _, _| mock_ok(""));

        let mut xanterella = mock_app(mock);

        let result = xanterella.colmena_apply::<&str, _>(&[], "generated/flake");

        assert!(result.is_ok());
    }

    #[test]

    fn test_mock_colmena_apply_hosts() {
        let mut mock = MockCommandRunner::new();

        mock.expect_run_cmd()
            .withf(|program, args, dir| {
                dir == "generated/flake" && program == "colmena" && args == ["apply", "--on", "test"]
            })
            .times(1)
            .returning(|_, _, _| mock_ok(""));

        let mut xanterella = mock_app(mock);

        let result = xanterella.colmena_apply(&["test"], "generated/flake");

        assert!(result.is_ok());
    }
}
