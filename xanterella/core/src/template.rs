use std::{
    fs::{read_to_string, write},
    path::PathBuf,
};

use crate::{EventsFailed, Xanterella, xanterella::CommandRunner};

pub struct TemplateBlocks {
    pub start: String,
    pub ending: String,
}

impl TemplateBlocks {
    pub(crate) fn serialize<T: AsRef<str>>(input: T) -> Option<Self> {
        match input.as_ref().split_once("=== Xanterella ===") {
            Some((start, ending)) => Some(Self {
                start: start.to_owned(),
                ending: ending.to_owned(),
            }),
            None => None,
        }
    }
}

impl<C: CommandRunner> Xanterella<C> {
    pub fn get_templates(&self) -> Result<(TemplateBlocks, TemplateBlocks), EventsFailed> {
        let dir: PathBuf = match self.paths.template_dir {
            Some(ref d) => PathBuf::from(d),
            None => return Err(EventsFailed::FalseDeviceType),
        };
        let hosts_path = dir.join("hosts");
        let colmena_path = dir.join("colmena_hosts");

        let hosts_content = match read_to_string(&hosts_path) {
            Ok(h) => h,
            Err(_) => {
                let hosts_string = String::from(
                    "{inputs, withSystem}: { perSystem = {system}: {_module.args = { pkgs-new = import inputs.nixpkgs-new { system = system; config = { allowUnfree = true; }; }; pkgs-unstable = import inputs.nixpkgs-unstable { system = system; config = { allowUnfree = true; permittedInsecurePackages = [ \"olm-3.2.16\" \"garage-1.3.1\" ]; }; }; pkgs-bleeding = import inputs.nixpkgs-bleeding-edge { system = system; config = { allowUnfree = true; permittedInsecurePackages = [ \"olm-3.2.16\" \"garage-1.3.1\" ]; }; }; }; }; flake = { nixosConfigurations = { === Xanterella === }; }; }",
                );
                write(hosts_path, &hosts_string).map_err(|err| EventsFailed::Fs(err.to_string()))?;
                eprintln!("Template-Error: Default Fallback");
                hosts_string
            }
        };
        let colmena_content = match read_to_string(&colmena_path) {
            Ok(c) => c,
            Err(_) => {
                let colmena_string = String::from(
                    "{inputs,systemarch,taruser,commonSSHKeys,pkgs-new,pkgs-unstable,pkgs-bleeding}:{meta={nixpkgs = import inputs.nixpkgs { system = systemarch; config = { allowUnfree = true; }; purity = \"impure\"; }; specialArgs = { inputs = inputs; pkgs-new = pkgs-new; pkgs-unstable = pkgs-unstable; pkgs-bleeding = pkgs-bleeding; }; }; === Xanterella === }",
                );
                write(colmena_path, &colmena_string).map_err(|err| EventsFailed::Fs(err.to_string()))?;
                eprintln!("Template-Error: Default Fallback");
                colmena_string
            }
        };

        let hosts = match TemplateBlocks::serialize(hosts_content) {
            Some(h) => h,
            None => return Err(EventsFailed::Template),
        };
        let colmena = match TemplateBlocks::serialize(colmena_content) {
            Some(c) => c,
            None => return Err(EventsFailed::Template),
        };
        Ok((hosts, colmena))
    }
}
