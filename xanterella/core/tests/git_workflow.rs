#[path = "../../tests/support/mod.rs"]
mod support;

use std::{fs, path::Path, process::Command};

use xanterella_core::{
    EventsFailed,
    git::{CheckedOut, GitManager},
};

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git").current_dir(dir).args(args).output().unwrap();

    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));

    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "Integration Test"]);

    git(dir, &["config", "user.email", "test@example.invalid"]);

    git(dir, &["config", "commit.gpgsign", "false"]);
}

fn seed_remote(root: &Path) {
    git(root, &["init", "--bare", "--initial-branch=main", "remote.git"]);

    git(root, &["clone", "remote.git", "seed"]);

    let seed = root.join("seed");

    identity(&seed);

    fs::write(seed.join("flake.nix"), "{}").unwrap();

    git(&seed, &["add", "flake.nix"]);

    git(&seed, &["commit", "-m", "seed"]);

    git(&seed, &["push", "origin", "HEAD:main"]);
}

async fn start(root: &Path, id: i64) -> Result<GitManager<CheckedOut>, EventsFailed> {
    let manager = GitManager::new(
        root.join("remote.git").display().to_string(),
        root.join("work").display().to_string(),
        "main".into(),
    )
    .await;

    manager.init().await?.check().await?.fetch().await?.checkout(id).await
}

#[tokio::test]

async fn proposals_in_the_same_checkout_start_from_latest_remote_main() {
    let dir = support::TestDir::new();

    let root = dir.path();

    seed_remote(root);

    let work = root.join("work");

    let remote = root.join("remote.git");

    let seed = root.join("seed");

    for id in [1, 2] {
        if id == 2 {
            fs::write(seed.join("manual.nix"), "{}").unwrap();

            git(&seed, &["add", "manual.nix"]);

            git(&seed, &["commit", "-m", "manual change"]);

            git(&seed, &["push", "origin", "HEAD:main"]);
        }

        let manager = start(root, id).await.unwrap().check().await.unwrap();

        identity(&work);

        let base = git(&remote, &["rev-parse", "main"]);

        assert_eq!(git(&work, &["rev-parse", "HEAD"]), base);

        let content = format!("{{ generation = {id}; }}");

        fs::write(work.join("generated.nix"), &content).unwrap();

        let staged = manager.add().await.unwrap();

        assert!(staged.diff_show().await.unwrap().contains(&content));

        let changed = staged.diff_check().await.unwrap().expect("expected staged changes");

        changed.commit("generated").await.unwrap().push().await.unwrap();

        let branch = format!("Xanterella/Generation-{id}");

        assert_eq!(git(&remote, &["show", &format!("{branch}:generated.nix")]), content);

        assert_eq!(git(&remote, &["rev-parse", &format!("{branch}^")]), base);

        assert_eq!(git(&remote, &["rev-parse", "main"]), base);
    }
}

#[tokio::test]

async fn unchanged_checkout_has_no_proposal_to_commit() {
    let dir = support::TestDir::new();

    seed_remote(dir.path());

    let manager = start(dir.path(), 42).await.unwrap().check().await.unwrap();

    let staged = manager.add().await.unwrap();

    assert!(staged.diff_show().await.unwrap().is_empty());

    assert!(staged.diff_check().await.unwrap().is_none());

    assert!(git(&dir.path().join("remote.git"), &["branch", "--list", "Xanterella/*"]).is_empty());
}

#[tokio::test]

async fn both_cleanliness_checks_reject_untracked_files() {
    let dir = support::TestDir::new();

    seed_remote(dir.path());

    let manager = start(dir.path(), 1).await.unwrap();

    let note = dir.path().join("work/local.txt");

    fs::write(&note, "keep me").unwrap();

    assert!(matches!(manager.check().await, Err(EventsFailed::GitCheck(paths)) if paths.contains("local.txt")));

    assert!(matches!(start(dir.path(), 2).await, Err(EventsFailed::GitCheck(paths)) if paths.contains("local.txt")));

    assert_eq!(fs::read_to_string(note).unwrap(), "keep me");
}

#[tokio::test]

async fn reset_restores_staged_files_and_allows_the_next_generation() {
    let dir = support::TestDir::new();

    let root = dir.path();

    seed_remote(root);

    let manager = start(root, 1).await.unwrap().check().await.unwrap();

    let work = root.join("work");

    fs::write(work.join("flake.nix"), "invalid").unwrap();

    fs::write(work.join("generated.nix"), "{}").unwrap();

    let staged = manager.add().await.unwrap();

    let changed = staged.diff_check().await.unwrap().expect("expected staged changes");

    changed.reset().await.unwrap();

    assert_eq!(fs::read_to_string(work.join("flake.nix")).unwrap(), "{}");

    assert!(!work.join("generated.nix").exists());

    assert!(git(&work, &["status", "--porcelain"]).is_empty());

    start(root, 2).await.unwrap().check().await.unwrap();
}
