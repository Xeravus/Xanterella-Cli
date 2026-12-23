use std::{
    fs::create_dir_all,
    path::{Path, PathBuf},
    process::Command,
};

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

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

#[derive(strum::EnumDiscriminants)]
#[strum_discriminants(name(GitServerName))]
#[strum_discriminants(derive(clap::ValueEnum))]
#[strum_discriminants(value(rename_all = "lower"))]
#[strum_discriminants(derive(Serialize, Deserialize))]
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]

pub enum GitServer {
    #[default]
    GitHub,
    Forgejo {
        api_url: String,
        owner: String,
        repo: String,
    },
    GitLab {
        api_url: String,
        project_id: u64,
    },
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
            Some(0) if porcelain.stdout.is_empty() => Ok(GitManager {
                repo: self.repo,
                directory: self.directory,
                main_br: self.main_br,
                state: Initialized,
            }),
            Some(0) => {
                eprintln!("Git-Error: Workingdirectory not empty");

                Err(EventsFailed::GitCheck(String::from_utf8_lossy(&porcelain.stdout).to_string()))
            }
            _ => Err(EventsFailed::GitCheck(String::from_utf8_lossy(&porcelain.stderr).to_string())),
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
            Some(0) if porcelain.stdout.is_empty() => Ok(GitManager {
                repo: self.repo,
                directory: self.directory,
                main_br: self.main_br,
                state: CheckedFinal,
            }),
            Some(0) => {
                eprintln!("Git-Error: Workingdirectory not empty");

                Err(EventsFailed::GitCheck(String::from_utf8_lossy(&porcelain.stdout).to_string()))
            }
            _ => Err(EventsFailed::GitCheck(String::from_utf8_lossy(&porcelain.stderr).to_string())),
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
            Some(0) => Ok(None),
            Some(1) => Ok(Some(GitManager {
                repo: self.repo,
                directory: self.directory,
                main_br: self.main_br,
                state: Diffed,
            })),
            _ => Err(EventsFailed::GitDiffCheck(String::from_utf8_lossy(&diff.stderr).into_owned())),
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

    pub async fn reset(self) -> Result<(), EventsFailed> {
        let restore = Command::new("git")
            .args(["restore", "--source=HEAD", "--staged", "--worktree", "--", "."])
            .current_dir(&self.directory)
            .output()
            .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

        if !restore.status.success() {
            return Err(EventsFailed::GitReset(String::from_utf8_lossy(&restore.stderr).to_string()));
        }

        Ok(())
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
    pub async fn pull_request(
        self,
        provider: &GitServer,
        id: i64,
        token: &str,
    ) -> Result<GitManager<Requested>, EventsFailed> {
        let head = format!("Xanterella/Generation-{}", id);

        let title = format!("Xanterella: Generation {}", id);

        let body = "Von Xanterella erstellter Konfigurationsvorschlag".to_string();

        match &provider {
            GitServer::GitHub => {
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
                        &body,
                    ])
                    .current_dir(&self.directory)
                    .env("GH_TOKEN", token)
                    .output()
                    .map_err(|err| EventsFailed::FailedCmd(err.to_string()))?;

                if !request.status.success() {
                    return Err(EventsFailed::GitHubRequest(String::from_utf8_lossy(&request.stderr).to_string()));
                }
            }
            GitServer::Forgejo {
                api_url,
                owner,
                repo,
            } => {
                let url = format!("{}/repos/{}/{}/pulls", api_url.trim_end_matches('/'), owner, repo);

                let client = Client::new();

                let response = client
                    .post(url)
                    .header("Authorization", format!("token {}", token))
                    .json(&json!({
                        "head": head,
                        "base": self.main_br,
                        "title": title,
                        "body": body,
                    }))
                    .send()
                    .await
                    .map_err(|err| {
                        eprintln!("Git-Forgejo: Could not create Pull Request: {}", err);

                        EventsFailed::GitForgejoRequest(err.to_string())
                    })?;

                if !response.status().is_success() {
                    eprintln!("Git-Forgejo: Could not create Pull Request");

                    return Err(EventsFailed::GitForgejoRequest(
                        response.text().await.expect("Git-Forgejo: Could not interprete Error"),
                    ));
                }
            }
            GitServer::GitLab {
                api_url,
                project_id,
            } => {
                let url = format!("{}/projects/{project_id}/merge_requests", api_url.trim_end_matches('/'));

                let client = Client::new();

                let response = client
                    .post(url)
                    .header("PRIVATE-TOKEN", token)
                    .json(&json!({
                        "source_branch": head,
                        "target_branch": self.main_br,
                        "title": title,
                        "description": body,
                    }))
                    .send()
                    .await
                    .map_err(|err| {
                        eprintln!("GitLab: Could not create Merge Request: {}", err);

                        EventsFailed::GitLabRequest(err.to_string())
                    })?;

                if !response.status().is_success() {
                    eprintln!("GitLab: Could not create Merge Request");

                    return Err(EventsFailed::GitLabRequest(
                        response.text().await.expect("GitLab: Could not interprete Error"),
                    ));
                }
            }
        }

        Ok(GitManager {
            repo: self.repo,
            directory: self.directory,
            main_br: self.main_br,
            state: Requested,
        })
    }
}
