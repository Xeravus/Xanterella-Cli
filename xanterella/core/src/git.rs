use std::{
    fs::create_dir_all,
    path::{Path, PathBuf},
    process::Command,
};

use crate::EventsFailed;

pub struct Initial;
pub struct Checked;
pub struct Initialized;
pub struct Fetched;
pub struct CheckedFinal;
pub struct CheckedOut;
pub struct Tracked;
pub struct Diffed;
pub struct Commited;
pub struct Pushed;
pub struct Requested;

pub enum Branches {
    Main,
    Xanterella,
}

pub struct GitManager<State> {
    pub repo: String,
    pub directory: String,
    pub main_br: String,
    pub state: State,
}

impl GitManager<Initial> {
    pub async fn new(repo: String, directory: String, main_br: String) -> Self {
        Self {
            repo: repo.trim().to_string(),
            directory,
            main_br,
            state: Initial,
        }
    }

    pub async fn init(self) -> Result<GitManager<Checked>, EventsFailed> {
        if !PathBuf::from(&self.directory).exists() {
            create_dir_all(&self.directory).map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;
        };

        let git_dir = PathBuf::from(&self.directory).join(".git");

        if !git_dir.exists() {
            eprintln!("No Git-Repo found. Repo will be initialized");

            if self.repo.is_empty() {
                eprintln!("Kein Remote Repo angegeben");
                return Err(EventsFailed::GitNoRemote);
            }
            let init = Command::new("git")
                .args(["clone", &self.repo, &self.directory])
                .output()
                .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

            if !init.status.success() {
                return Err(EventsFailed::GitClone(String::from_utf8_lossy(&init.stderr).to_string()));
            }
        } else {
            eprintln!("Repo found");
        }

        Ok(GitManager {
            repo: self.repo,
            directory: self.directory,
            main_br: self.main_br,
            state: Checked,
        })
    }
}

impl GitManager<Checked> {
    pub async fn check(self) -> Result<GitManager<Initialized>, EventsFailed> {
        let rev_parse = Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !rev_parse.status.success() {
            return Err(EventsFailed::GitRevParse(String::from_utf8_lossy(&rev_parse.stderr).to_string()));
        }

        let repo_root = Path::new(&String::from_utf8_lossy(&rev_parse.stdout).to_string().trim_end_matches('\n'))
            .canonicalize()
            .map_err(|err| EventsFailed::FailedPath(err.to_string()))?;
        let root =
            Path::new(&self.directory).canonicalize().map_err(|err| EventsFailed::FailedPath(err.to_string()))?;
        if repo_root != root {
            return Err(EventsFailed::GitRevParseNotMatching);
        }

        let remote = Command::new("git")
            .args(["remote", "get-url", "origin"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !remote.status.success() {
            return Err(EventsFailed::GitRemoteCheck(String::from_utf8_lossy(&remote.stderr).to_string()));
        }

        if String::from_utf8_lossy(&remote.stdout).trim() != self.repo.trim() {
            return Err(EventsFailed::GitRemoteCheckNotMatching);
        }

        let porcelain = Command::new("git")
            .args(["status", "--porcelain=v1", "--untracked-files=all", "--ignored"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        match porcelain.status.code() {
            Some(0) if porcelain.stdout.is_empty() => {
                return Ok(GitManager {
                    repo: self.repo,
                    directory: self.directory,
                    main_br: self.main_br,
                    state: Initialized,
                });
            }
            Some(0) => {
                eprintln!("Git-Error: Workingdirectory not empty");
                return Err(EventsFailed::GitCheck(String::from_utf8_lossy(&porcelain.stdout).to_string()));
            }
            _ => return Err(EventsFailed::GitCheck(String::from_utf8_lossy(&porcelain.stderr).to_string())),
        }
    }
}

impl GitManager<Initialized> {
    pub async fn fetch(self) -> Result<GitManager<Fetched>, EventsFailed> {
        let fetch = Command::new("git")
            .args(["fetch", "--prune", "origin"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !fetch.status.success() {
            return Err(EventsFailed::GitFetch(String::from_utf8_lossy(&fetch.stderr).to_string()));
        }
        Ok(GitManager {
            repo: self.repo,
            directory: self.directory,
            main_br: self.main_br,
            state: Fetched,
        })
    }
}

impl GitManager<Fetched> {
    pub async fn checkout(self, generation: i64) -> Result<GitManager<CheckedOut>, EventsFailed> {
        let base = format!("Xanterella/Generation-{}", generation);
        let branch = format!("origin/{}", self.main_br);

        let switch = Command::new("git")
            .args(["switch", "--no-track", "-c", &base, &branch])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !switch.status.success() {
            return Err(EventsFailed::GitCheckoutCreate(String::from_utf8_lossy(&switch.stderr).to_string()));
        }
        Ok(GitManager {
            repo: self.repo,
            directory: self.directory,
            main_br: self.main_br,
            state: CheckedOut,
        })
    }
}

impl GitManager<CheckedOut> {
    pub async fn check(self) -> Result<GitManager<CheckedFinal>, EventsFailed> {
        let rev_parse = Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !rev_parse.status.success() {
            return Err(EventsFailed::GitRevParse(String::from_utf8_lossy(&rev_parse.stderr).to_string()));
        }

        let repo_root = Path::new(&String::from_utf8_lossy(&rev_parse.stdout).to_string().trim_end_matches('\n'))
            .canonicalize()
            .map_err(|err| EventsFailed::FailedPath(err.to_string()))?;
        let root =
            Path::new(&self.directory).canonicalize().map_err(|err| EventsFailed::FailedPath(err.to_string()))?;
        if repo_root != root {
            return Err(EventsFailed::GitRevParseNotMatching);
        }

        let remote = Command::new("git")
            .args(["remote", "get-url", "origin"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !remote.status.success() {
            return Err(EventsFailed::GitRemoteCheck(String::from_utf8_lossy(&remote.stderr).to_string()));
        }

        if String::from_utf8_lossy(&remote.stdout).trim() != self.repo.trim() {
            return Err(EventsFailed::GitRemoteCheckNotMatching);
        }

        let porcelain = Command::new("git")
            .args(["status", "--porcelain=v1", "--untracked-files=all", "--ignored"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        match porcelain.status.code() {
            Some(0) if porcelain.stdout.is_empty() => {
                return Ok(GitManager {
                    repo: self.repo,
                    directory: self.directory,
                    main_br: self.main_br,
                    state: CheckedFinal,
                });
            }
            Some(0) => {
                eprintln!("Git-Error: Workingdirectory not empty");
                return Err(EventsFailed::GitCheck(String::from_utf8_lossy(&porcelain.stdout).to_string()));
            }
            _ => return Err(EventsFailed::GitCheck(String::from_utf8_lossy(&porcelain.stderr).to_string())),
        }
    }
}

impl GitManager<CheckedFinal> {
    pub async fn add(self) -> Result<GitManager<Tracked>, EventsFailed> {
        let add = Command::new("git")
            .args(["add", "-A"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !add.status.success() {
            return Err(EventsFailed::GitAdd(String::from_utf8_lossy(&add.stderr).to_string()));
        }
        Ok(GitManager {
            repo: self.repo,
            directory: self.directory,
            main_br: self.main_br,
            state: Tracked,
        })
    }
}

impl GitManager<Tracked> {
    pub async fn diff_show(&self) -> Result<String, EventsFailed> {
        let diff = Command::new("git")
            .args(["diff", "--cached"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !diff.status.success() {
            return Err(EventsFailed::GitDiffShow(String::from_utf8_lossy(&diff.stderr).to_string()));
        }

        Ok(String::from_utf8_lossy(&diff.stdout).to_string())
    }

    pub async fn diff_check(self) -> Result<Option<GitManager<Diffed>>, EventsFailed> {
        let diff = Command::new("git")
            .args(["diff", "--cached", "--quiet"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        match diff.status.code() {
            Some(0) => return Ok(None),
            Some(1) => {
                return Ok(Some(GitManager {
                    repo: self.repo,
                    directory: self.directory,
                    main_br: self.main_br,
                    state: Diffed,
                }));
            }
            _ => {
                return Err(EventsFailed::GitDiffCheck(String::from_utf8_lossy(&diff.stderr).into_owned()));
            }
        }
    }
}

impl GitManager<Diffed> {
    pub async fn commit(self, msg: &str) -> Result<GitManager<Commited>, EventsFailed> {
        let commit = Command::new("git")
            .args(["commit", "-m", msg])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !commit.status.success() {
            return Err(EventsFailed::GitCommit(String::from_utf8_lossy(&commit.stderr).to_string()));
        }
        Ok(GitManager {
            repo: self.repo,
            directory: self.directory,
            main_br: self.main_br,
            state: Commited,
        })
    }
}

impl GitManager<Commited> {
    pub async fn push(self) -> Result<GitManager<Pushed>, EventsFailed> {
        let push = Command::new("git")
            .args(["push", "-u", "origin", "HEAD"])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !push.status.success() {
            return Err(EventsFailed::GitPush(String::from_utf8_lossy(&push.stderr).to_string()));
        }
        Ok(GitManager {
            repo: self.repo,
            directory: self.directory,
            main_br: self.main_br,
            state: Pushed,
        })
    }
}

impl GitManager<Pushed> {
    pub async fn pull_request(self, id: i64, token: &str) -> Result<GitManager<Requested>, EventsFailed> {
        let head = format!("Xanterella/Generation-{}", id);
        let title = format!("Xanterella: Generation {}", id);
        let request = Command::new("gh")
            .args([
                "pr",
                "create",
                "--base",
                &self.main_br,
                "--head",
                &head,
                "--title",
                &title,
                "--body",
                "Von Xanterella erstellter Konfigurationsvorschlag",
                "-a",
                "@me",
                "-l",
                "Xanterella",
            ])
            .current_dir(&self.directory)
            .env("GH_TOKEN", token)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !request.status.success() {
            return Err(EventsFailed::GitHubRequest(String::from_utf8_lossy(&request.stderr).to_string()));
        }
        Ok(GitManager {
            repo: self.repo,
            directory: self.directory,
            main_br: self.main_br,
            state: Requested,
        })
    }
}
